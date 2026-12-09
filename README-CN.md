# local-cursor-server

[English](./README.md) | **简体中文**

让 Cursor Agent 和 TAB 使用你自己配置的模型 API。local-cursor-server 是基于 [cursor-byok](https://github.com/leookun/cursor-byok) 的本地模型网关与桌面应用，使用 Rust、Tauri 2、React 和 TypeScript 构建。

**桌面版本：** `3.32.25` · **Cursor Agent 协议证据：** `3.29.9` · **Tab gzip 请求帧：** Grok Build `3.32.25`

[下载安装包](https://github.com/NINEMINEsigma/local-cursor-server/releases) · [快速开始](#快速开始) · [从源码构建](#从源码构建) · [协议说明](./protocols/cursor/README.md)

## 功能

- **接入自己的模型。** 支持 OpenAI Chat Completions、OpenAI Responses 和 Anthropic 兼容 API，可配置服务地址、密钥、请求头、上下文窗口、输出限制、推理强度与额外参数。
- **使用 Cursor Agent。** 本地服务处理多轮会话、工具调用、Skills、MCP、交互请求与 checkpoint 持久化。
- **选择 TAB 的运行方式。** 支持官方直连、自定义 TAB 服务器，或使用已配置模型进行内置补全、替换和当前文件内的光标预测。
- **集中管理模型。** 添加、复制、排序、分组、测试、导入和导出模型，也支持插件提供的模型服务。
- **查看用量与实时活动。** 提供调用明细、Token 用量、缓存命中率、模型与服务商分组统计，以及支持全屏和暂停动画的活跃大盘。
- **管理本地数据。** 自选数据目录、清理调用记录、回收 SQLite 磁盘空间，并自定义会话压缩提示词。
- **桌面集成。** 支持托盘、开机启动、静默启动，以及供其他本地应用使用的外部 API。

本项目独立于 Cursor 官方。配置与密钥保存在本机，模型请求会发送到你选择的服务商，费用由服务商收取。桌面应用与 Cursor 客户端分别管理版本；上述已核验版本不代表对其他版本的兼容保证。

## 本 fork 的改动

以下对照以上游代码基线 [`31e9f5c`](https://github.com/leookun/cursor-byok/tree/31e9f5c) 为准：

| 方面 | 本 fork 的改动 |
| --- | --- |
| 应用标识 | 使用 `local-cursor-server` 名称与 `com.local-cursor-server` 应用标识。 |
| 广告与推广 | 移除广告、广告拉取与追踪、私人推广及相关界面入口，保留开源来源署名。 |
| 软件更新 | 移除原版应用内更新机制与更新渠道，改为自行安装本 fork 的安装包或从源码构建。 |
| TAB | 默认官方直连；在自定义 TAB 服务之外，增加使用已配置模型的内置 TAB。 |
| 存储与压缩 | 增加可配置数据根目录、数据库空间统计与回收，以及 `prompts/compaction.md` 自定义提示词。 |
| 活动与用量 | 增加活跃大盘、调用记录中的服务商信息，以及按模型和服务商分组的统计。 |
| Cursor 协议 | 接受 Agent 输入、工具结果和 Blob 确认中的 protobuf `data_binary` 与 hex `data`。 |
| Windows 构建 | 增加根目录 `build.ps1` 构建入口。 |

该对照不代表上游最新分支的功能状态。同步历史与维护规则见 [FORK-MAINTENANCE.md](./FORK-MAINTENANCE.md)。

## 快速开始

1. 在本 fork 的 [Releases](https://github.com/NINEMINEsigma/local-cursor-server/releases) 中选择已提供的对应平台安装包，或[从源码构建](#从源码构建)。原仓库的安装包不包含本 fork 的改动。
2. 启动桌面应用，进入 **模型配置 → Cursor**，按提示初始化并信任本地 CA，供本地 HTTPS 代理使用。
3. 添加模型：选择 API 协议，填写服务地址、模型标识和 API 密钥，然后执行模型测试。
4. 在同一页面开启 Cursor 接管。完全退出并重新启动 Cursor，在新会话中选择已配置的模型。首次配置或 Cursor 升级后都需要重新启动。
5. 在 **系统设置 → TAB 设置** 中选择官方直连、自定义服务或已配置模型并保存。如果 Cursor 尚未刷新配置，重新加载窗口。
6. 通过 **调用详细** 检查请求，通过 **活跃大盘** 查看运行中的调用。需要让其他本地应用使用模型时，在设置中启用 **外部 API**，使用界面显示的基础地址。设置 API 密钥后，每个外部请求都必须提供该密钥；留空则不校验密钥。

关闭主窗口后，应用仍在托盘中运行。需要彻底停止服务时，请通过托盘菜单退出。

### TAB 模式

| 模式 | 行为 |
| --- | --- |
| 官方直连（默认） | 将 TAB 请求直接发送到 Cursor 官方服务。 |
| 自定义 TAB 服务器 | 将 TAB 请求发送到你填写的服务器地址。 |
| 已配置模型 | 使用该模型的 API 与鉴权设置运行内置 TAB。 |

### 用量与活跃大盘

首页用量支持按模型、服务商或 Token 类型分组。活跃大盘支持按模型或服务商分组，展示当前并发、近一分钟请求、近 30 分钟活动与最近调用。同名模型保留各自的模型配置和服务商身份，不会仅因名称相同而合并。

大盘在页面可见时，每次轮询完成后间隔 2 秒刷新；页面隐藏或窗口进入后台时停止轮询。暂停动画后，数据仍继续更新。光环用于表示活动强弱，其内部文字与小图表属于装饰；实际统计以周围的数据面板为准。

## 配置与数据

### 数据目录

数据根目录在启动时确定，优先级由高到低为：

1. 环境变量 `CURSOR_DATA_DIR`。
2. `~/.local-cursor-server/storage.json` 中的 `data_dir`。
3. 默认目录 `~/.cursor-byok-v3/`。

`~` 表示当前用户的主目录。在 **系统设置 → 存储管理** 中保存绝对目录，完全退出并重新启动后生效。设置了 `CURSOR_DATA_DIR` 时，应修改该环境变量，不能通过界面更改目录。启动配置文件仅保存目录位置：

```json
{"data_dir":"E:\\LocalCursorServerData"}
```

数据根目录保存 SQLite 数据库、日志、证书、规则、插件，以及 Web / 代码搜索缓存。Windows 和 Linux 的 WebView 数据也位于该目录下。路径无效、配置损坏或权限不足时会返回错误；进程退出前，实际使用的目录保持不变。

| 环境变量 | 作用 |
| --- | --- |
| `CURSOR_DATA_DIR` | 覆盖应用数据根目录。 |
| `CURSOR_DATABASE_URL` | 单独覆盖 SQLite 数据库位置，桌面端和独立服务均支持。 |
| `SEMBLE_CACHE_LOCATION` | 单独覆盖代码搜索缓存目录。 |
| `CURSOR_LISTEN_ADDR` | 独立服务监听地址，默认 `127.0.0.1:3000`。 |
| `CURSOR_CONSOLE_DIR` | 独立服务使用的前端静态资源目录。 |

单独指定的数据库和搜索缓存位置不受数据根目录设置控制。桌面端的服务与代理端口由持久化设置管理；端口为 `0` 时动态分配。

### 搬移已有数据

1. 在存储管理中记下当前目录，保存新目录。
2. 通过托盘退出应用，并停止所有独立运行的 `cursor-server` 进程。
3. 将旧目录的全部内容复制到新目录，包括可能存在的数据库 `-wal` / `-shm` 文件、证书与插件。
4. 重新启动，确认实际路径、模型、历史和 Cursor 连接正常后，再自行处理旧数据。

更改设置不会自动移动或删除文件；未复制数据就切换目录会打开新的空数据库。复制必须在应用与服务完全退出后进行，并复制整个目录，不能只复制 `.db` 文件。目录包含 API 密钥与证书私钥，应使用专用位置。

### 清理记录与回收空间

**清理记录** 删除所选统计内容；**回收数据库空间** 执行 SQLite `VACUUM` 并处理 WAL 检查点，将可回收空间归还文件系统。仅删除记录通常不会立即缩小数据库文件。

空间回收保留仍在使用的模型、设置与会话。操作前应停止模型请求，并预留额外临时磁盘空间。数据库占用或回收失败会返回错误，不保证回收后缩小到固定体积。

模型页支持从 `~/.cursor-local-assistant-v2/config.yaml` 预览并导入模型配置。该入口仅导入模型，不迁移旧版调用历史、证书或代理设置。

### 自定义压缩提示词

在当前数据根目录下创建 UTF-8 文件 `prompts/compaction.md`，默认完整位置为 `~/.cursor-byok-v3/prompts/compaction.md`。

```text
总结对话，保留用户目标、约束、关键决定、修改过的文件、验证结果与未完成事项。
不要调用工具，只输出可供下一轮继续工作的简洁摘要。
```

手动和自动压缩都会读取该文件，普通 Agent 对话不使用它。修改后在下一次压缩请求时生效，无需重启；已经发出的请求继续使用原提示词。文件不存在或只有空白时使用内置提示词；读取失败或 UTF-8 无效时返回错误。删除文件即可恢复默认。

## 从源码构建

以下命令均从仓库根目录运行。需要 Rust stable、Node.js 22.12+、npm，以及对应平台的 Tauri 2 原生构建依赖。Windows 还需要 Visual Studio C++ 桌面开发组件、Windows SDK、WebView2，以及原生依赖使用的 CMake / Ninja。

### Windows

```powershell
# Release NSIS 安装包
.\build.ps1

# 调试版可执行文件，不生成安装包
.\build.ps1 -Debug -NoBundle

# 前端检查、独立服务构建或完整检查
.\build.ps1 -Target Frontend
.\build.ps1 -Target Server
.\build.ps1 -Target Check
```

脚本按需通过 `npm ci` 安装锁定的前端依赖，任一子命令失败即停止。设置了 `CARGO_HOME` 而未设置 `CARGO_TARGET_DIR` 时，产物写入 `$CARGO_HOME/target/local-cursor-server`；也可通过 `CARGO_TARGET_DIR` 指定其他位置。

### npm 与 Cargo

```bash
npm --prefix apps/desktop ci

# 桌面开发，随应用启动本地服务
npm --prefix apps/desktop run tauri:dev

# 桌面构建，不生成安装包
npm --prefix apps/desktop run tauri:build -- --no-bundle

# 构建独立服务
cargo build --locked --release --package cursor-server --bin cursor-server
```

浏览器界面与本地服务联调可运行 `npm --prefix apps/desktop run dev:web`。如果需要由独立服务托管构建后的界面，先运行 `npm --prefix apps/desktop run build`，将 `CURSOR_CONSOLE_DIR` 设为 `apps/desktop/dist` 的绝对路径，再运行 `cargo run --locked --package cursor-server --bin cursor-server`。

### 检查

运行工作区测试前，将 `CURSOR_DATA_DIR` 指向专用测试目录。

```bash
node --test scripts/fork-policy.test.mjs
npm --prefix apps/desktop audit --audit-level=high
npm --prefix apps/desktop run check
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace --all-targets
```

[Makefile](./Makefile) 还提供 `check`、`dev-web`、`dev-server`、`dev-desktop`、`build-web`、`build-server` 与 `build-desktop` 入口。`make check` 和 `build.ps1 -Target Check` 均包含高危及以上 npm 依赖漏洞检查。

当前 Dockerfile 未复制工作区必需的 `crates/semble-core/` 与 `support/benchmarks/semble/`，Docker 构建暂不能作为可用的安装方式。

## 目录结构

```text
apps/desktop/                  # 桌面应用
├── src/features/              # 模型、调用、活跃大盘、插件与设置页面
├── src/shell/                 # 窗口布局与导航
├── src/shared/                # 通用 UI、API 客户端与应用状态
├── src/i18n/                  # 翻译目录与本地化运行时
└── src-tauri/                 # 原生应用生命周期、系统集成与托盘
server/                        # 本地后端
├── src/local_app/             # 本地代理与 Cursor 配置
├── src/api/                   # Cursor 和外部应用的 HTTP 入口
├── src/cursor/                # Cursor 协议、会话、工具与 TAB
├── src/run/                   # 模型、工具回合与压缩执行循环
├── src/provider/              # 模型 API 协议适配
├── src/control/               # 桌面管理 API
├── src/store/                 # SQLite 持久化与存储管理
├── src/config/                # 数据目录解析与存储设置
├── src/plugin/                # 插件运行时
├── src/search/                # Web 与代码搜索接入
└── plugins/                   # 随仓库提供的插件实现
crates/semble-core/            # 本地代码索引与检索
protocols/cursor/              # 协议定义与客户端版本证据
scripts/                       # 协议探查与 fork 规则检查
support/                       # 协议辅助工具与检索基准
build.ps1                      # Windows 构建与检查入口
Makefile                       # 开发与检查命令
FORK-MAINTENANCE.md             # fork 规则与上游同步历史
```

```text
Cursor Agent 输入 / 工具结果 / Blob 确认
  -> local_app/ 代理 -> api/cursor/ -> 有序输入与会话编译
  -> run/ 模型与工具循环
       -> provider/ -> 已配置模型 API -> 模型输出
       -> cursor/tools/ -> Cursor 执行工具 -> 结果回到同一运行
       -> 下一模型 / 工具回合，直到完成或取消
  -> checkpoint 与调用记录 -> store/ SQLite + Blob 同步
  -> RunSSE -> Cursor 中的文本、工具状态与结束消息

桌面页面 -> control/ -> store/ SQLite -> 设置、用量与活动面板
TAB 请求 -> 官方直连 / 自定义服务 / 内置 TAB -> 编辑与光标预测
外部应用 -> api/byok/ -> 已配置模型 API -> API 响应
```

模型协议扩展位于 `server/src/provider/`，Cursor 工具扩展位于 `server/src/cursor/tools/`，插件位于 `server/plugins/`。编码格式与会话生命周期见 [Cursor 协议说明](./protocols/cursor/README.md)，检索对比方法见 [Semble 基准说明](./support/benchmarks/semble/README.md)。

## 许可证与来源

主项目使用 [MIT License](./LICENSE)，保留上游与第三方组件的版权声明。

**活跃大盘的 HALOFLUX 渲染器采用独立的非商业许可证，不适用 MIT。** 该部分改编自 [HALOFLUX by Ryder191](https://github.com/Ryder191/haloflux)，使用范围与署名要求见其 [许可证及 Required Notice](./apps/desktop/src/features/activity/halo/haloflux/LICENSE.txt) 和 [集成说明](./apps/desktop/src/features/activity/halo/haloflux/README.md)。

项目基础来自 [cursor-byok](https://github.com/leookun/cursor-byok)。Semble 代码搜索的来源与模型信息见 [UPSTREAM.md](./UPSTREAM.md)。
