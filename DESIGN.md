
# ggufy-web：基于 Rust 的统一模型管理 Web 界面
## 一、背景与目标
### 1.1 问题现状
llama.cpp 和 Ollama 是目前最常用的本地大模型推理平台，但两者对模型文件的存储方式不同：

llama.cpp：用户指定任意路径的 .gguf 文件。

Ollama：将模型存储在 ~/.ollama/models/blobs/ 下，文件名是哈希值（如 sha256-abc...），无法直观识别模型。

日常使用中，用户希望用简洁、一致的名称（如 llama3.1-8b）调用模型，而无需记住复杂路径或哈希值。

### 1.2 已有工具及其局限
ggufy：命令行工具，通过扫描目录、读取 .gguf 元数据，在统一目录下创建软链接（别名），实现了模型文件名的统一管理。但缺少图形化界面，操作不够直观。

llamaMan 和 Ollama Web UI：专注于运行时管理（启动/停止服务、查看日志、监控 GPU），但不涉及磁盘文件的统一别名管理。

### 1.3 项目目标
开发一个 Web 界面的轻量级管理工具（ggufy-web），专门解决模型文件的“存储层”统一管理问题：

自动扫描指定目录（包括 Ollama 的哈希目录），识别所有 .gguf 模型文件。

读取模型内部元数据（架构、模型名称、参数大小等），提供友好的展示。

允许用户在 Web 界面中为任一模型创建、重命名、删除软链接（别名），所有软链接集中存放在一个目录下。

该目录可被 llama.cpp、Ollama（通过导入软链接）或任何其他工具直接使用。

运行时管理（服务启停、日志）仍交由 llamaMan/Ollama Web UI 等专业工具处理，本工具不涉及，保持分层解耦。

## 二、技术选型
### 2.1 为什么选择 Rust？
编译为 静态链接的单一二进制文件，无任何运行时依赖（如 Python 解释器、JVM），拷贝即用。

内存安全、并发性能好，适合文件 I/O 密集型操作。

生态中有成熟的 GGUF 解析库。

2.2 主要依赖库

功能|Rust crate|	说明
-|-|-
GGUF 元数据解析	|gguf-rs|	或 gguf-rs-lib，纯 Rust，支持零拷贝读取 general.architecture、general.name 等字段
Web 框架	|axum |或 actix-web	异步、高性能，生态完善
目录遍历	|walkdir|	递归扫描目录，效率高
软链接操作	|symlink|	跨平台创建符号链接
序列化	|serde + serde_json|	API 数据交换
日志	|tracing	|结构化日志，便于调试
前端（可选）	|Askama（模板）| 或 Yew/Dioxus（全栈）	若希望纯后端提供 API，前端可单独用 Vue/React；若希望二进制内嵌前端，可用模板或编译为 WASM

## 三、系统架构
```text
┌─────────────────────────────────────────────────────┐
│                    ggufy-web                        │
│  ┌─────────────┐  ┌─────────────┐  ┌───────────┐ │
│  │   Web UI    │  │  REST API   │  │  核心逻辑  │ │
│  │ (HTML/JS)   │◄─┤ (axum/      │  │ - 扫描    │ │
│  │             │  │  serde)     │  │ - 元数据  │ │
│  └─────────────┘  └─────────────┘  │ - 软链接  │ │
│         │               │          └───────────┘ │
└─────────┼───────────────┼────────────────────────┘
          │               │
          ▼               ▼
┌─────────────────────────────────────────────┐
│         文件系统（磁盘）                    │
│  ┌─────────────────┐  ┌─────────────────┐  │
│  │ Ollama blobs/   │  │ 用户自定义目录  │  │
│  │ (哈希文件名)    │  │ (常规 .gguf)    │  │
│  └─────────────────┘  └─────────────────┘  │
│                    │                        │
│                    ▼                        │
│         ┌───────────────────┐              │
│         │ 统一软链接目录    │              │
│         │ (如 ~/my_models/) │              │
│         │  - llama3.1.gguf  │              │
│         │  - qwen2.5.gguf   │              │
│         └───────────────────┘              │
└─────────────────────────────────────────────┘
```

- 存储层：扫描多个源目录，读取模型元数据，维护一个内存中的模型注册表。

- 管理层：提供 REST API 用于查询模型、创建/删除软链接。

- 表示层：Web 界面展示模型列表，提供别名输入和操作按钮。


## 配置架构

配置系统由 4 个来源按优先级合并而成：

```text
                    ┌──────────────────┐
                    │  CLI  (c1)       │ 最高优先级
                    ├──────────────────┤
                    │ ─config INI (c2) │  文件必须存在
                    ├──────────────────┤
                    │ 默认 INI  (c3)   │  文件可不存在
                    ├──────────────────┤
                    │ 内置默认  (c4)   │  全部 Some(...)
                    └──────┬───────────┘
                           │ merge: c4←c3←c2←c1
                           ▼
                    ┌──────────────────┐
                    │   CONFIG static  │
                    └──────────────────┘
```

所有字段用 `Option<T>` 表示，`merge_from` 仅覆盖 `Some(v)`，`None` 不穿透。合并结果存入 `OnceLock<AppConfig>` 全局静态变量，三步初始化：`println!()` → 日志 → 业务。


## 四、核心功能实现
### 4.1 模型扫描与元数据提取
扫描目录（可配置多个，包括 ~/.ollama/models/blobs/ 和用户自定义路径）。

对每个文件：

若为 .gguf 后缀或哈希文件（无后缀），使用 gguf-rs 打开并读取：

general.architecture（如 llama、qwen2）

general.name（如 Llama-3.1-8B-Instruct）

general.size_label（可选，如 8B）

记录文件路径、真实模型名、架构、文件大小等。

若读取失败（非 GGUF 格式），则跳过。

### 4.2 软链接管理
统一链接目录：通过配置指定（默认 ~/.ggufy/models）。

创建链接：用户指定别名（如 my-llama），程序在链接目录下创建指向源文件的符号链接，文件名 = 别名 + .gguf（或保留后缀）。

更新别名：可删除旧链接后重新创建。

删除链接：仅删除软链接本身，绝不触碰源文件。

冲突检查：若别名已存在，提示用户确认覆盖。

### 4.3 Web API 设计

方法|路径|功能
-|-|-
GET|/api/models|返回所有发现的模型列表（含源路径、元数据、是否已创建链接）
POST|/api/links|为指定模型创建软链接（请求体 {source_path, alias}）
PUT|/api/links/{alias}|修改已有链接的目标（更新别名）
DELETE|/api/links/{alias}|删除指定的软链接
GET|/api/links|列出当前所有软链接及指向

所有 API 返回 JSON 格式。

### 4.4 前端界面（极简）
单页应用，使用原生 JavaScript + Bootstrap 样式（可内联到二进制中）。

展示表格：模型名称 | 架构 | 源路径 | 当前别名 | 操作（输入框 + 创建/更新/删除按钮）。

可配置“扫描目录”并刷新列表。

## 五、编译与部署
### 5.1 静态编译（无运行时依赖）
- Linux (x86_64)：

```bash
rustup target add x86_64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl
```

- Windows：

```bash
RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --target x86_64-pc-windows-msvc
```

- macOS：

```bash
RUSTFLAGS="-C target-feature=+crt-static" cargo build --release
```

### 5.2 运行
单二进制文件，可放置在任何位置。

启动命令：./ggufy-web --port 8080 --scan-dirs /path1,/path2 --link-dir ~/my_links

若无参数，提供默认配置（自动扫描 Ollama 默认目录和当前目录）。

## 六、与现有生态的协作关系
ggufy-web 仅负责 存储层别名管理。

运行时服务管理 继续使用：

llamaMan 管理 llama.cpp 的启动、日志、GPU 监控。

Ollama 原生 CLI/Web UI 管理 Ollama 服务。

两者通过 统一的软链接目录 对接：

llama.cpp 启动时指定 -m ~/my_links/llama3.1.gguf。

Ollama 可通过 ollama create 导入软链接文件，或直接配置 Modelfile 指向软链接。

分层清晰，各司其职，互不干扰。

## 七、开发路线图（建议）
MVP（最小可行产品）：

实现扫描目录 + 读取 GGUF 元数据。

实现创建/删除软链接的基本 API。

提供最简单的 HTML 表格界面。

增强功能：

支持配置多个扫描目录（配置文件或启动参数）。

支持批量创建别名（自动根据 general.name 生成）。

增加搜索/筛选模型功能。

可选高级功能：

模型下载（从 HuggingFace 直接下载 GGUF 到目录）。

软链接目录的自动监控（inotify），实时刷新。

## 八、总结
ggufy-web 是一个专注、轻量、自包含的 Web 工具，旨在解决多推理平台下模型文件命名混乱的问题。它采用 Rust 开发，编译为无依赖的静态二进制，通过简单的 Web 界面即可完成模型的发现与别名管理。它与现有的运行时管理工具（llamaMan、Ollama UI）形成互补，共同构建一个清晰、高效的本机大模型管理生态。

附录：关键代码示例（伪代码）

```rust
// 使用 gguf-rs 解析元数据
use gguf::GGUFReader;

fn read_model_metadata(path: &Path) -> Result<ModelMeta, Error> {
    let reader = GGUFReader::open(path)?;
    let arch = reader.get_value("general.architecture")?.as_string()?;
    let name = reader.get_value("general.name")?.as_string()?;
    Ok(ModelMeta { path, arch, name })
}

// 创建软链接
fn create_symlink(src: &Path, link_dir: &Path, alias: &str) -> Result<(), Error> {
    let link_path = link_dir.join(format!("{}.gguf", alias));
    std::os::unix::fs::symlink(src, link_path)?;
    Ok(())
}
```
