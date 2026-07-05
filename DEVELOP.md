# ggufy-web 开发方案
1. 项目概述
ggufy-web 是一个基于 Rust 的轻量级 Web 应用，旨在为本地大模型文件（GGUF 格式）提供统一的磁盘别名管理。它通过扫描多个目录（包括 Ollama 的哈希存储目录），读取模型元数据，并通过 Web 界面让用户为模型创建、修改、删除软链接（别名），从而简化模型调用路径。

目标：替代 ggufy 命令行工具，提供直观的图形化操作。

原则：仅管理存储层的软链接，不涉及模型服务运行时（启动、日志、监控），与 llamaMan/Ollama Web UI 等工具形成互补。

交付物：单一静态编译的二进制文件，无任何运行时依赖。

2. 技术选型与依赖管理
2.1 编程语言与编译器
Rust (Edition 2021)

目标平台：Linux (x86_64, aarch64), Windows (x86_64), macOS (x86_64, aarch64)

静态链接目标：

Linux: x86_64-unknown-linux-musl / aarch64-unknown-linux-musl

Windows: x86_64-pc-windows-msvc + crt-static

macOS: 默认静态链接

2.2 核心依赖 Crate
Crate	版本	用途
gguf	0.2+	解析 GGUF 文件头部，读取元数据（general.architecture, general.name 等）
axum	0.8	异步 Web 框架，提供 REST API
tokio	1.0	异步运行时
tower	0.5	中间件（CORS, 日志等）
serde / serde_json	1.0	序列化 API 响应
walkdir	2.0	递归扫描目录
symlink	0.1	跨平台软链接操作（创建、删除、读取）
anyhow	1.0	错误处理
thiserror	1.0	自定义错误类型
clap	4.0	命令行参数解析（端口、扫描目录、链接目录）
tracing / tracing-subscriber	0.1	结构化日志
askama (可选)	0.12	服务端模板渲染，用于内嵌前端 HTML
include_dir (可选)	0.7	将静态文件（CSS/JS）嵌入二进制
说明：

若前端采用独立 SPA（如 Vue/React），则无需 askama 和 include_dir，但需单独部署或嵌入构建产物。

推荐使用 askama 实现简单的模板页面，以保持二进制自包含。

2.3 开发与构建工具
cargo：构建与依赖管理

cargo-watch：开发时热重载

cargo-audit：安全检查

cargo-bloat：分析二进制大小

3. 项目结构
text
ggufy-web/
├── Cargo.toml                   # 项目清单与依赖
├── .cargo/
│   └── config.toml              # 构建配置（可选，用于静态链接设置）
├── src/
│   ├── main.rs                  # 程序入口，解析命令行，启动服务
│   ├── config.rs                # 配置结构（扫描目录、链接目录、端口）
│   ├── error.rs                 # 自定义错误类型
│   ├── model/
│   │   ├── mod.rs               # 模型数据结构导出
│   │   ├── metadata.rs          # GGUF 元数据读取与解析
│   │   └── registry.rs          # 模型注册表（扫描、缓存、查询）
│   ├── link/
│   │   ├── mod.rs               # 软链接操作导出
│   │   ├── manager.rs           # 创建、删除、更新软链接
│   │   └── resolver.rs          # 路径解析与冲突检测
│   ├── api/
│   │   ├── mod.rs               # API 路由注册
│   │   ├── handlers.rs          # 请求处理函数（/models, /links 等）
│   │   └── response.rs          # 统一响应结构
│   ├── web/
│   │   ├── mod.rs               # Web 静态资源与路由
│   │   ├── templates/           # Askama 模板文件（*.html）
│   │   └── static/              # 嵌入式 CSS/JS（若使用 include_dir）
│   └── utils/
│       ├── mod.rs               # 工具函数
│       └── fs.rs                # 文件系统辅助（检查路径、权限等）
├── tests/                       # 集成测试
│   ├── api_test.rs
│   └── link_test.rs
└── README.md                    # 项目说明与编译指南
4. 模块划分与职责
4.1 config 模块
定义 AppConfig 结构，包含：

scan_dirs: Vec<PathBuf>（默认包含 ~/.ollama/models/blobs/ 和当前目录）

link_dir: PathBuf（默认 ~/.ggufy/models）

port: u16（默认 8080）

从命令行参数（clap）解析并合并默认值。

提供 create_link_dir() 方法确保链接目录存在。

4.2 error 模块
定义全局错误类型 AppError（使用 thiserror），涵盖：

IO 错误

GGUF 解析错误

软链接操作错误（已存在、无权限等）

配置错误

实现 axum::response::IntoResponse，将错误转换为 HTTP 状态码 + JSON 消息。

4.3 model 模块
metadata.rs：

定义 ModelMeta 结构：{ path: PathBuf, arch: String, name: String, size: Option<String> }。

实现 read_gguf_metadata(path: &Path) -> Result<ModelMeta>，使用 gguf crate 解析。

registry.rs：

定义 ModelRegistry，内部使用 Vec<ModelMeta> 或 HashMap<PathBuf, ModelMeta>。

方法：

scan(scan_dirs: &[PathBuf]) -> Self：遍历所有目录，收集有效 GGUF 文件。

list(&self) -> &[ModelMeta]：返回所有模型。

find_by_path(&self, path: &Path) -> Option<&ModelMeta>。

refresh()：重新扫描（可选，用于动态更新）。

4.4 link 模块
manager.rs：

定义 LinkManager，持有 link_dir: PathBuf。

方法：

create(source: &Path, alias: &str) -> Result<PathBuf>：创建软链接，返回链接路径。

delete(alias: &str) -> Result<()>：删除软链接（仅当是链接且指向存在）。

update(alias: &str, new_source: &Path) -> Result<()>：删除旧链接，创建新链接（原子性需考虑）。

list_links() -> Result<Vec<LinkEntry>>：列出当前链接目录下的所有链接及其目标。

resolver.rs：

处理别名冲突（如 alias 是否合法，是否已存在）。

规范化路径（绝对路径、去除非法的文件名字符）。

4.5 api 模块
使用 axum 定义路由：

GET /api/models → list_models_handler：返回所有模型列表（含是否已有链接）。

POST /api/links → create_link_handler：请求体 { "source_path": "...", "alias": "..." }。

DELETE /api/links/:alias → delete_link_handler。

PUT /api/links/:alias → update_link_handler（可更改目标）。

GET /api/links → list_links_handler：返回所有链接。

每个处理器接受 State<AppState>（包含 ModelRegistry 和 LinkManager）。

实现 CORS 中间件（允许前端跨域，若前后端分离）。

统一响应格式：{ "success": bool, "data": ..., "error": ... }。

4.6 web 模块
提供前端界面：

若使用 askama：在 templates/ 下编写 index.html，通过 askama::Template 渲染（可注入模型列表作为初始数据）。

若嵌入静态文件：使用 include_dir 将 static/ 目录编译进二进制，通过 axum::Router::nest_service 提供 /static/* 路由。

前端功能（纯 JS）：

表格展示模型（名称、架构、路径、当前别名）。

每个模型行提供输入框（输入别名）和按钮（创建/更新）。

所有操作调用后台 REST API，异步刷新。

使用 Bootstrap 或类似 CSS 框架快速美化（可嵌入 CDN 或内联）。

4.7 utils 模块
文件系统辅助函数：

ensure_dir_exists(path: &Path) -> Result<()>

is_symlink(path: &Path) -> bool

resolve_symlink(path: &Path) -> Result<PathBuf>

get_absolute_path(path: &Path) -> Result<PathBuf>

5. 核心流程
5.1 启动流程
解析命令行参数 → 生成 AppConfig。

初始化日志（tracing_subscriber）。

创建链接目录（若不存在）。

扫描所有 scan_dirs，构建 ModelRegistry。

创建 LinkManager。

构建 axum 路由，注册 API 和 Web 静态资源/模板。

启动 tokio 运行时，监听端口。

5.2 模型列表 API 流程
调用 ModelRegistry::list() 获取所有模型元数据。

对每个模型，检查其路径是否已被链接（通过 LinkManager::list_links() 反向查找）。

返回 JSON，包含每个模型的 path, arch, name, size, alias（若存在）。

5.3 创建链接流程
验证 source_path 存在于注册表中。

检查 alias 是否合法（不含路径分隔符等）。

检查链接目录下是否已有同名链接 → 若存在，返回错误（或增加 force 参数覆盖）。

调用 LinkManager::create() 创建软链接。

返回成功或错误。

5.4 删除链接流程
检查链接是否存在。

调用 LinkManager::delete()。

返回成功。

6. 编译与部署方案
6.1 静态编译配置（Linux 示例）
在项目根目录创建 .cargo/config.toml：

toml
[target.x86_64-unknown-linux-musl]
rustflags = ["-C", "target-feature=+crt-static"]
构建命令：

bash
rustup target add x86_64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl
生成的二进制位于 target/x86_64-unknown-linux-musl/release/ggufy-web，可拷贝至任何同架构 Linux 系统运行。

6.2 Windows 静态链接
bash
RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --target x86_64-pc-windows-msvc
需安装 MSVC 工具链。

6.3 macOS
bash
RUSTFLAGS="-C target-feature=+crt-static" cargo build --release
6.4 运行示例
bash
./ggufy-web --port 8080 --scan-dirs /home/user/models,/home/user/.ollama/models/blobs --link-dir /home/user/my_links
若无参数，使用默认配置（扫描当前目录 + Ollama 默认目录，链接目录为 ~/.ggufy/models）。

7. 开发计划（里程碑）
阶段	任务	预计时间
1	项目初始化，添加依赖，实现配置解析	0.5 天
2	实现 model 模块（GGUF 解析 + 扫描）	1 天
3	实现 link 模块（软链接操作）	0.5 天
4	实现 REST API（api 模块）	1 天
5	实现前端界面（模板/静态文件）	1 天
6	集成测试与错误处理完善	0.5 天
7	编译测试（多平台）与文档编写	0.5 天
总计约 5 个工作日。

8. 注意事项与风险控制
权限问题：软链接操作可能要求对源目录和链接目录有读写权限，需在错误处理中明确提示。

Ollama 哈希文件：Ollama 的 blobs 文件无后缀，但仍然是 GGUF 格式，gguf crate 可直接打开，需确保扫描时不跳过无后缀文件。

Windows 符号链接：在 Windows 上创建符号链接可能需要管理员权限或启用开发人员模式，需在文档中说明。

别名冲突：若用户指定的别名与系统保留名（如 con, nul）冲突，需提示。

并发安全：若多个请求同时操作链接，需使用 tokio::sync::Mutex 保护 LinkManager 内部状态，或确保操作原子性（如先删除再创建，避免中间状态）。

9. 扩展性考虑
模型下载功能：未来可添加从 HuggingFace 下载 GGUF 到扫描目录的功能（集成 reqwest 和 indicatif）。

多用户支持：当前为单用户本地工具，无需考虑多用户隔离，但链接目录可配置为共享。

配置文件：支持从 ~/.config/ggufy-web/config.toml 读取默认配置，便于持久化。

本方案提供了从设计到实现的全栈指引，遵循“分层解耦、单一职责”的原则，确保 ggufy-web 成为轻量、高效、易用的模型别名管理工具。