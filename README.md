# 本地 Cursor 服务器

这是 [cursor-byok](https://github.com/leookun/cursor-byok) 的去广告 fork，用于在本机将 Cursor 的模型请求接入自己配置的模型 API。

本仓库同步上游正式功能与补丁，同时移除广告、私人推广以及连接原版发布渠道的软件更新机制。上游来源、MIT 许可证和必要版权署名予以保留。本项目不是 Cursor 官方产品，模型服务费用由所配置的服务商收取。

## 当前同步基线

- 上游仓库：`https://github.com/leookun/cursor-byok.git`
- 上游分支：`main`
- 本次同步提交：`31e9f5c`
- 上游桌面版本：`1.0.1`，并包含该版本之后新增的本地应用外部 API。
- 技术栈已从 Go / Wails / Vue 升级为 Rust / Tauri 2 / React / TypeScript。

合并策略与后续维护步骤见 [FORK-MAINTENANCE.md](./FORK-MAINTENANCE.md)。

## 功能

- 自定义 OpenAI Chat Completions、OpenAI Responses、Anthropic 兼容模型 API。
- 模型添加、复制、排序、分组、测试与导入导出。
- 自定义请求地址、API Key、请求头、推理强度、上下文窗口和额外参数。
- Cursor Agent 协议适配、工具调用、Skills、MCP、插件及多轮会话处理。
- 本地调用记录、Token 使用量、缓存命中率和统计数据。
- TAB 补全直连或自定义服务，不预置作者的公共服务。
- 本地应用外部 API，可在设置中启用并配置访问密钥。
- Tauri 桌面界面、托盘、开机启动、静默启动与独立 Rust 服务。

应用不拉取或展示广告，不包含广告反馈接口，也不会从上游下载并安装覆盖本 fork 的更新。

## 工作原理

```text
Cursor 客户端
    │ Agent 请求与工具结果
    ▼
本地代理与 Cursor 协议适配
    │ 规范化请求与工具调用
    ▼
本地 Agent 执行与模型适配
    │ OpenAI / Anthropic 兼容协议
    ▼
你配置的模型 API
```

模型密钥和配置保存在本机，实际模型请求仍会发送到你选择的服务商。本地服务包含证书和 Cursor 集成功能，请在了解影响后通过应用界面启用。

## 构建环境

- 当前 Rust stable 工具链，Windows 使用 `x86_64-pc-windows-msvc`。
- Node.js 22.12+ 或受支持的较新 LTS 版本，以及 npm。
- Windows：Visual Studio C++ 桌面开发组件、Windows SDK 和 WebView2。
- Rust 原生依赖编译所需的 CMake / Ninja。
- macOS / Linux：对应平台的 Tauri 2 构建依赖。

### Windows 构建

仓库根目录提供 PowerShell 构建入口，工作目录自动切换到仓库根目录，任何子命令失败都会中止：

```powershell
# 默认构建 Windows NSIS 安装包
.\build.ps1

# 仅构建调试版可执行文件，不打包安装器
.\build.ps1 -Debug -NoBundle

# 分别验证前端、构建服务、执行完整检查
.\build.ps1 -Target Frontend
.\build.ps1 -Target Server
.\build.ps1 -Target Check
```

脚本会通过 `npm ci` 使用锁定依赖，不需要原来的 Go / Wails / Task 构建工具，也不需要原版更新签名密钥。

可以通过 `CARGO_HOME`、`RUSTUP_HOME` 把工具链与依赖缓存放到非系统盘。脚本在设置了 `CARGO_HOME` 且未指定 `CARGO_TARGET_DIR` 时，将构建产物放到 `$CARGO_HOME/target/local-cursor-server`；也可以自行指定 `CARGO_TARGET_DIR`。

### 跨平台开发与检查

```bash
npm --prefix apps/desktop ci
npm --prefix apps/desktop run check
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace --all-targets
```

```bash
# 桌面开发（会启动本地服务）
npm --prefix apps/desktop run tauri:dev

# 服务端构建
cargo build --locked --release --package cursor-server --bin cursor-server

# 桌面构建，不生成安装包
npm --prefix apps/desktop run tauri:build -- --no-bundle
```

也可以使用 `Makefile` 中的 `check`、`dev-web`、`dev-server`、`dev-desktop`、`build-web`、`build-server`、`build-desktop`、`build-docker`。

## 使用与数据

1. 自行构建本 fork 并启动桌面应用。上游发布的安装包不包含本仓库的删减改动。
2. 在模型配置界面填写模型服务地址、协议、模型标识和密钥，先执行测试。
3. 通过 Cursor 集成界面启用本地服务，并在 Cursor 中选择自己配置的模型。
4. 需要 TAB 补全时，选择官方直连或填写自己信任的 TAB 服务地址。
5. 需要让其他本地应用使用模型时，在设置中启用外部 API 并配置密钥。

新版默认数据目录为 `~/.cursor-byok-v3/`，使用 SQLite 保存模型、设置和调用数据。旧版目录为 `~/.cursor-local-assistant-v2/`，新版保留从其中的 `config.yaml` 预览并导入模型配置的能力。

**模型配置导入不等于完整数据迁移。** 升级前请备份旧目录；旧版调用历史、证书和代理设置不能假定会自动迁移。导入和接管 Cursor 应由用户在界面中明确操作。

服务模式可以使用 `CURSOR_LISTEN_ADDR`、`CURSOR_DATABASE_URL`、`CURSOR_CONSOLE_DIR` 等上游配置项。桌面端的服务和代理端口由持久化设置管理，端口为 `0` 时动态分配。遇到端口冲突应检查占用来源，不应直接结束未知进程。

## 项目结构

```text
apps/desktop/
├── src/features/       # 模型、调用记录、插件及设置界面
├── src/shell/          # 窗口框架和页面导航
├── src/shared/         # UI、API、状态和平台能力
├── src/i18n/           # 本地化目录与运行时
└── src-tauri/          # Tauri 桌面生命周期和托盘
server/
├── src/cursor/         # Cursor 协议适配
├── src/run/            # Agent 执行与工具调用
├── src/provider/       # 模型服务协议适配
├── src/control/        # 本地管理 API
├── src/api/byok/       # 供本地应用调用的外部 API
├── src/store/          # SQLite 存储
├── src/plugin/         # 插件运行时
└── src/search/         # 搜索接入
crates/semble-core/     # 本地代码索引和搜索
protocols/cursor/       # Cursor 协议定义
support/                # 协议提取、抓取及基准测试工具
build.ps1               # Windows 构建入口
Makefile                # 跨平台开发和检查入口
FORK-MAINTENANCE.md     # fork 定制与持续同步流程
```

## 许可证

采用 [MIT License](./LICENSE)。保留上游及第三方组件的必要版权和许可证声明。移除私人推广不意味着移除开源来源或法律要求的署名。
