// --- API Helpers ---
async function fetchModels() {
    const resp = await fetch('/api/models');
    const data = await resp.json();
    if (!data.success) throw new Error(data.error || 'Failed to fetch models');
    return data.data;
}

async function createLink(sourcePath, alias) {
    const resp = await fetch('/api/links', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ source_path: sourcePath, alias })
    });
    const data = await resp.json();
    if (!data.success) throw new Error(data.error);
    return data.data;
}

async function deleteLink(alias) {
    const resp = await fetch('/api/links/' + encodeURIComponent(alias), { method: 'DELETE' });
    const data = await resp.json();
    if (!data.success) throw new Error(data.error);
    return data.data;
}

// --- UI Helpers ---
function getInputId(path) {
    return 'alias-' + path.replace(/[^a-zA-Z0-9]/g, '_');
}

function showLoading(show) {
    document.getElementById('loading').style.display = show ? 'block' : 'none';
}

// --- Render List ---
async function refreshList() {
    const container = document.getElementById('models-list');
    showLoading(true);
    container.innerHTML = '';

    try {
        const models = await fetchModels();
        showLoading(false);

        if (!models || models.length === 0) {
            container.innerHTML = '<div class="alert">No GGUF models found in scanned directories.</div>';
            return;
        }

                let html = `
            <div class="model-header">
                <div class="model-info"><span class="header-label">模型名称 / 架构</span></div>
                <div class="model-path"><span class="header-label">文件路径</span></div>
                <div class="model-actions"><span class="header-label">操作</span></div>
            </div>
        `;
        models.forEach(model => {
            const alias = model.alias || '';
            const inputId = getInputId(model.path);
            const pathEscaped = model.path.replace(/\\/g, '\\\\'); // escape backslashes for JS string

            html += `
                <div class="model-item">
                    <div class="model-info">
                        <span class="model-name">${model.name}</span>
                        <span class="model-format">GGUF</span>
                        <span class="model-arch">${model.arch}</span>
                    </div>
                    <div class="model-path">${model.path}</div>
                    <div class="model-actions">
                        <input type="text" class="alias-input" placeholder="Enter alias" value="${alias}" id="${inputId}">
                        ${alias ? `
                            <button class="btn btn-delete" onclick="deleteAlias('${alias}')">Delete</button>
                            <button class="btn btn-update" onclick="updateAlias('${pathEscaped}', '${alias}')">Update</button>
                        ` : `
                            <button class="btn btn-create" onclick="createAlias('${pathEscaped}')">Create</button>
                        `}
                    </div>
                </div>
            `;
        });
        container.innerHTML = html;
    } catch (err) {
        showLoading(false);
        container.innerHTML = `<div class="alert" style="background:#fee2e2;color:#b91c1c;">Error: ${err.message}</div>`;
    }
}

async function updateScanDirs() {
    const input = document.getElementById('scanDirsInput');
    const raw = input.value.trim();
    if (!raw) { alert('请输入至少一个目录路径。'); return; }
    const dirs = raw.split(',').map(s => s.trim()).filter(s => s.length > 0);
    try {
        const resp = await fetch('/api/config/scan_dirs', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ dirs })
        });
        const data = await resp.json();
        if (!data.success) throw new Error(data.error);
        document.getElementById('scanDirsStatus').textContent = '当前目录: ' + data.data.join(', ');
        alert('目录已更新，请点击“重新扫描”按钮刷新模型列表。');
    } catch (err) {
        alert('更新目录失败: ' + err.message);
    }
}

// --- 新增：重新扫描模型 ---
async function reloadModels() {
    try {
        const resp = await fetch('/api/reload', { method: 'POST' });
        const data = await resp.json();
        if (!data.success) throw new Error(data.error);
        await refreshList();
        document.getElementById('scanDirsStatus').textContent += ` (已扫描，共 ${data.data} 个模型)`;
    } catch (err) {
        alert('重新扫描失败: ' + err.message);
    }
}

// --- Global Actions (called from HTML onclick) ---
window.createAlias = async function(sourcePath) {
    const input = document.getElementById(getInputId(sourcePath));
    const alias = input.value.trim();
    if (!alias) { alert('Please enter an alias.'); return; }
    try {
        await createLink(sourcePath, alias);
        await refreshList();
    } catch (err) { alert('Error: ' + err.message); }
};

window.deleteAlias = async function(alias) {
    if (!confirm(`Delete alias '${alias}'?`)) return;
    try {
        await deleteLink(alias);
        await refreshList();
    } catch (err) { alert('Error: ' + err.message); }
};

window.updateAlias = async function(sourcePath, oldAlias) {
    const input = document.getElementById(getInputId(sourcePath));
    const newAlias = input.value.trim();
    if (!newAlias) { alert('Alias cannot be empty.'); return; }
    if (newAlias === oldAlias) { alert('Alias unchanged.'); return; }

    // Atomic update: delete old, create new
    try {
        await deleteLink(oldAlias);
        await createLink(sourcePath, newAlias);
        await refreshList();
    } catch (err) { alert('Update failed: ' + err.message); }
};

// --- Initialization ---
document.addEventListener('DOMContentLoaded', () => {
    const input = document.getElementById('scanDirsInput');
    if (input.value.trim()) {
        document.getElementById('scanDirsStatus').textContent = '当前目录: ' + input.value;
    }
    refreshList();
});