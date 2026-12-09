# 本地 Cursor 服务器

基于 [cursor-byok](https://github.com/leookun/cursor-byok) 的本地模型网关，将 Cursor Agent 和 TAB 请求接入自己配置的模型 API。

**当前桌面版本：`3.29.9-protocol-fix`。** 使用 Rust / Tauri 2 / React / TypeScript，提供桌面应用和独立 Rust 服务。已核验的 Cursor 客户端版本为 `3.29.9`；应用版本与 Cursor 版本分别管理。

本 fork 的主要区别是移除广告、私人推广和原版软件更新机制，并提供内置 TAB、可配置数据目录、数据库空间回收、自定义压缩提示词、活跃大盘及按模型和服务商分组的统计。

## 与原仓库的区别

以下对照以原仓库在本项目采用的代码基线 [`31e9f5c`](https://github.com/leookun/cursor-byok/tree/31e9f5c) 为准，不代表原仓库最新分支的功能状态。

| 项目 | 原仓库基线 | 本 fork 当前版本 |
| --- | --- | --- |
| 应用名称与标识 | `Cursor BYOK` / `dev.cursorbyok.desktop` | `本地cursor服务器` / `com.local-cursor-server` |
| 桌面版本 | `1.0.1` | `3.29.9-protocol-fix` |
| 广告 | 菜单和浮动广告、广告拉取、图片缓存、反馈及广告设备标识 | 移除整条广告链路 |
| 私人推广 | 作者项目、教程、社群入口及私人彩蛋 | 移除推广入口，保留开源来源和必要署名 |
| 软件更新 | 自动与手动检查、安装更新、便携版替换、更新签名与清单 | 移除应用内更新机制，不连接原版更新渠道；自行构建或安装本 fork 的安装包 |
| TAB | 默认作者公共服务，也可官方直连或自定义服务 | 默认官方直连；可选择已配置模型使用内置 TAB，或自定义 TAB 服务 |
| 数据目录 | 固定默认根目录 `~/.cursor-byok-v3/` | 保留默认目录，支持设置界面与 `CURSOR_DATA_DIR` 指定根目录，数据库与搜索缓存可单独覆盖 |
| 存储管理 | 统计记录清理 | 显示数据库、WAL 和可复用空闲页大小，提供独立的数据库空间回收操作 |
| 上下文压缩 | 内置提示词 | 手动和自动压缩均可读取数据目录下的 `prompts/compaction.md` |
| Cursor Agent 上行 | 非空 `data_binary` 被拒绝，解码使用 hex `data` | 接受原始 protobuf `data_binary` 和 hex `data`，覆盖初始请求、工具结果与 Blob 确认 |
| 调用与用量统计 | 调用记录、Token 分类及总量统计 | 调用记录显示服务商；首页和活跃大盘支持按模型、服务商分组，首页保留按 Token 类型分组 |
| 活跃大盘 | 无独立活跃大盘 | 展示当前并发、近一分钟请求、近 30 分钟活动、模型分布和最近调用；支持全屏及暂停动画 |
| Windows 构建 | npm / Cargo / Tauri 构建入口 | 增加根目录 `build.ps1`，统一安装依赖、构建与检查 |
| 许可范围 | 主项目 MIT | 主项目 MIT；活跃大盘的 HALOFLUX 渲染器使用独立的非商业许可证 |

Rust / Tauri / React 架构、模型协议适配、Agent 工具调用、插件、外部 API、托盘和开机启动等是双方共有的基础能力。维护规则与上游合并信息单独记录在 [FORK-MAINTENANCE.md](./FORK-MAINTENANCE.md)。

## 当前能力

- 接入 OpenAI Chat Completions、OpenAI Responses 和 Anthropic 兼容 API，配置请求地址、模型标识、密钥、请求头、上下文窗口、输出限制、推理强度及额外参数。
- 添加、复制、排序、分组、测试、导入与导出模型；支持插件提供的模型服务。
- 适配 Cursor Agent 多轮会话、工具调用、Skills、MCP、交互和 checkpoint 持久化。
- 提供官方直连、自定义服务、已配置模型三种 TAB 使用方式；内置 TAB 支持局部补全、替换和当前文件内的光标预测。
- 查看调用明细、Token 用量、缓存命中率、按模型或服务商分组的统计，以及实时活跃大盘。
- 在设置中启用带访问密钥的外部 API，供其他本地应用调用模型。
- 提供托盘、开机启动、静默启动、数据目录设置、统计清理与数据库空间回收。

本项目独立于 Cursor 官方。密钥和配置保存在本机，实际模型请求会发送到所配置的服务商，费用由服务商收取。

## 使用

1. 构建本仓库并启动桌面应用。原仓库的安装包不包含本 fork 的差异。
2. 打开「模型配置 → Cursor」，按界面提示初始化并信任本地 CA，然后添加模型服务地址、协议、模型标识和密钥，执行模型测试。
3. 在 Cursor 页面启用接管。首次配置或 Cursor 升级后，完全退出并重新启动 Cursor，在新会话中选择已配置模型。
4. 在「系统设置 → TAB 设置」选择官方直连、自定义服务或已配置模型。选择模型并保存即可使用内置 TAB；它复用该模型的 API 和鉴权配置。Cursor 未刷新配置时可重新加载窗口。
5. 从「活跃大盘」查看运行中的调用和活动分布；从「调用详细」查看模型、服务商与请求明细。需要向其他应用提供模型时，在系统设置中启用外部 API 并配置密钥。

### 活跃大盘与用量

活跃大盘在页面可见时每次请求完成后间隔 2 秒刷新，切换页面或窗口进入后台时停止轮询。统计窗口包含当前分钟及之前 29 个分钟桶；进行中调用即使早于窗口也会计入并发数。暂停动画后数据仍继续刷新，全屏展示沿用同一份数据。

首页用量图支持按模型、服务商或 Token 类型分组；活跃大盘支持按模型或服务商分组。模型分组同时保留模型配置与服务商身份，同名模型不会仅因名称相同而被合并。缺少服务商名称的调用以服务地址辅助识别。

HALOFLUX 光环和光束用于表示活动强弱，画布内部的小图表与文字是装饰。实际统计由画布外的页面面板展示。渲染器的许可范围见本文末尾。

### 自定义压缩提示词

在当前数据根目录创建 UTF-8 文件 `prompts/compaction.md`，例如：

```text
总结对话，保留用户目标、约束、关键决定、修改过的文件、验证结果与未完成事项。
不要调用工具，只输出可供下一轮继续工作的简洁摘要。
```

默认位置是 `~/.cursor-byok-v3/prompts/compaction.md`。手动和自动压缩均使用该文件，普通 Agent 对话不使用它。文件修改在下一次压缩时生效，无需重启；已经发出的压缩请求继续使用原内容。文件不存在或只有空白时使用内置提示词，读取失败或 UTF-8 无效时返回错误；删除文件即可恢复默认。

## 数据与存储

应用使用 SQLite 保存模型、设置和调用数据。根目录按以下优先级确定：

1. 环境变量 `CURSOR_DATA_DIR`。
2. `~/.local-cursor-server/storage.json` 的 `data_dir`。
3. 默认目录 `~/.cursor-byok-v3/`。

可在「系统设置 → 存储管理」保存绝对目录，例如 `E:\LocalCursorServerData`，完全退出并重新启动应用后生效。设置了 `CURSOR_DATA_DIR` 时，界面的目录保存按钮禁用。`storage.json` 仅保存启动位置，不保存模型密钥或数据库内容：

```json
{"data_dir":"E:\\LocalCursorServerData"}
```

数据库、日志、证书、规则、插件和 Web / 代码搜索缓存跟随当前根目录；Windows / Linux 的 WebView 配置与缓存也位于根目录下。目录无效、配置损坏或权限不足时返回错误。应用运行期间目录固定。

| 环境变量 | 作用 |
| --- | --- |
| `CURSOR_DATA_DIR` | 覆盖应用数据根目录 |
| `CURSOR_DATABASE_URL` | 单独覆盖数据库位置，桌面端和独立服务均支持 |
| `SEMBLE_CACHE_LOCATION` | 单独覆盖代码搜索缓存位置 |
| `CURSOR_LISTEN_ADDR` | 独立服务监听地址，默认 `127.0.0.1:3000` |
| `CURSOR_CONSOLE_DIR` | 独立服务使用的前端静态资源目录 |

单独覆盖数据库或搜索缓存后，相应文件不受根目录设置控制。桌面端的服务和代理端口由持久化设置管理，端口为 `0` 时动态分配。

### 更换数据目录

1. 在存储管理中记下当前目录，保存目标目录。
2. 从托盘菜单退出应用，并停止独立运行的 `cursor-server`。关闭主窗口不会停止后台服务。
3. 将当前目录的全部内容复制到目标目录，包括可能存在的数据库 `-wal` / `-shm` 文件、证书及插件。
4. 重新启动，检查实际路径、模型、历史和 Cursor 连接，确认无误后再自行处理旧目录。

程序不会自动移动或删除原目录；未复制数据就切换目录会打开新的空数据库。复制操作须在应用和服务完全退出后进行，不能只复制 `.db` 文件。目录包含密钥和证书私钥，应使用专用目录。

### 清理与空间回收

「清理记录」删除所选统计内容；「回收数据库空间」执行 SQLite `VACUUM` 并处理 WAL 检查点，将可回收空间归还文件系统。删除记录通常不会立即缩小数据库文件。

空间回收保留仍在使用的模型、设置和会话，不保证数据库缩小到固定体积。操作前停止模型请求并预留额外临时空间；数据库占用或回收失败会返回错误。大数据库可在退出后先复制到空间充足的磁盘，再执行清理与回收。

模型页支持从 `~/.cursor-local-assistant-v2/config.yaml` 预览并导入模型配置。该入口仅导入模型，不承担旧版调用历史、证书或代理设置的完整迁移。

## 构建与开发

需要 Rust stable、Node.js 22.12+ 和 npm。Windows 还需要 Visual Studio C++ 桌面开发组件、Windows SDK、WebView2，以及原生依赖使用的 CMake / Ninja；macOS / Linux 需要对应平台的 Tauri 2 构建依赖。

### Windows

从仓库运行：

```powershell
# Release NSIS 安装包
.\build.ps1

# 调试版可执行文件
.\build.ps1 -Debug -NoBundle

# 前端检查、服务端构建、完整检查
.\build.ps1 -Target Frontend
.\build.ps1 -Target Server
.\build.ps1 -Target Check
```

脚本使用 `npm ci` 安装锁定依赖，任一子命令失败即停止。设置 `CARGO_HOME` 而未设置 `CARGO_TARGET_DIR` 时，构建产物写入 `$CARGO_HOME/target/local-cursor-server`；可通过 `CARGO_TARGET_DIR` 自行指定位置。

### 直接使用 npm 与 Cargo

以下命令从仓库根目录运行：

```bash
npm --prefix apps/desktop ci

# 桌面开发，随应用启动本地服务
npm --prefix apps/desktop run tauri:dev

# 独立服务
cargo build --locked --release --package cursor-server --bin cursor-server

# 桌面构建，不生成安装包
npm --prefix apps/desktop run tauri:build -- --no-bundle
```

检查入口：

```bash
node --test scripts/fork-policy.test.mjs
npm --prefix apps/desktop run check
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace --all-targets
```

`Makefile` 提供 `check`、`dev-web`、`dev-server`、`dev-desktop`、`build-web`、`build-server` 和 `build-desktop` 入口；`make check` 还会检查高危及以上 npm 依赖漏洞。运行测试时应通过 `CURSOR_DATA_DIR` 指向隔离目录。

当前 `Dockerfile` 未复制工作区所需的 `crates/semble-core/` 和 `support/benchmarks/semble/`，`make build-docker` 尚不能作为可用构建入口。

## 目录与请求路径

```text
apps/desktop/                       # 桌面应用
├── src/features/                   # 模型、调用记录、活跃大盘、插件和设置页面
├── src/shell/                      # 窗口框架与导航
├── src/shared/                     # 通用 UI、API 与状态
├── src/i18n/                       # 本地化目录与运行时
└── src-tauri/                      # 桌面生命周期、原生能力与托盘
server/                             # 本地服务
├── src/api/                        # Cursor 与外部应用的 HTTP 入口
├── src/cursor/                     # Cursor 协议、会话、工具与 TAB 适配
├── src/run/                        # 模型调用、工具回合与压缩循环
├── src/provider/                   # 模型服务协议适配
├── src/control/                    # 桌面管理 API
├── src/store/                      # SQLite 持久化与存储管理
├── src/config/                     # 数据目录解析与配置
├── src/plugin/                     # 插件运行时
└── src/search/                     # Web 与代码搜索接入
crates/semble-core/                 # 本地代码索引和检索
protocols/cursor/                   # Cursor 协议定义与版本证据
scripts/                            # 协议探查与 fork 规则检查
support/                            # 协议辅助工具与检索基准
build.ps1                           # Windows 构建入口
Makefile                            # 开发与检查入口
FORK-MAINTENANCE.md                  # fork 维护规则与上游合并记录
```

```text
Cursor Agent 输入 / 工具结果 / Blob 确认
  -> 本地代理 -> Cursor HTTP 入口 -> 按 request_id 排序与会话编译
  -> Agent 模型 / 工具回合循环
       -> provider/ -> 已配置模型 API -> 模型输出
       -> cursor/tools/ -> Cursor 执行工具 -> 结果回到同一运行
  -> checkpoint / 调用记录 -> SQLite 与 Blob 同步
  -> RunSSE -> Cursor 文本、工具状态与结束消息

桌面页面 -> control/ -> SQLite -> 调用记录、用量与活跃大盘
TAB 请求 -> 官方直连 / 自定义服务 / 内置 TAB -> 补全与光标预测
外部应用 -> api/byok/ -> 已配置模型 API -> 外部 API 响应
```

模型协议扩展位于 `server/src/provider/`，Cursor 工具扩展位于 `server/src/cursor/tools/`，插件位于 `server/plugins/`。协议编码、会话生命周期与支持边界见 [Cursor 协议说明](protocols/cursor/README.md)；检索对比方法见 [Semble 基准说明](support/benchmarks/semble/README.md)。

## 许可证与来源

主项目代码采用 [MIT License](./LICENSE)，保留原仓库及第三方组件的版权与许可声明。

**活跃大盘的 HALOFLUX 渲染器不适用主项目的 MIT 许可。** 它改编自 [HALOFLUX by Ryder191](https://github.com/Ryder191/haloflux)，使用独立的 [非商业许可证及 Required Notice](apps/desktop/src/features/activity/halo/haloflux/LICENSE.txt)。使用或分发该部分须遵守其非商业用途及署名要求；具体集成范围见 [渲染器说明](apps/desktop/src/features/activity/halo/haloflux/README.md)。

Semble 代码检索的来源与模型信息见 [UPSTREAM.md](./UPSTREAM.md)。
