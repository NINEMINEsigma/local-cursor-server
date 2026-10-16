# Fork 维护与上游同步

## 同步基线

| 项目 | 值 |
| --- | --- |
| 上游 | `https://github.com/leookun/cursor-byok.git` |
| 同步分支 | `upstream/main` |
| 本次目标提交 | `31e9f5c` |
| 同步日期 | 2026-10-16 |
| 同步前 fork 提交 | `57828fc` |
| 上一次合入的上游提交 | `7a67e76`（v0.0.47 时期） |

本次采用普通 Git merge 接入完整上游历史，从旧 Go / Wails / Vue 架构迁移到 Rust / Tauri / React。接受上游删除旧运行时代码；原有删减改动在新架构中按功能重新实施，而不是保留已经废弃的旧文件。

## 本 fork 必须保留的差异

1. **广告完整移除**：界面、状态、API、服务端拉取、图片缓存、广告反馈、广告设备标识均不保留；不能只隐藏展示而继续请求广告服务。
2. **私人推广移除**：README 私人项目、社群、作者教程入口，以及程序内的私人彩蛋和预设作者服务地址。TAB 保留官方直连与用户自定义服务，默认直连。
3. **原版更新完整移除**：自动检查、手动检查与安装、便携版替换流程、Tauri updater 插件和权限、原版更新地址及公钥、更新签名密钥生成要求。不从原版发布渠道覆盖本 fork。
4. **正常功能保留**：模型适配、Agent 执行、配置导入、插件、调用统计、原生开机启动、静默启动、托盘、版本显示和正常安装包构建。保留原 fork 的应用名称“本地cursor服务器”和应用标识 `com.local-cursor-server`，避免使用原版的安装标识。
5. **开源声明保留**：MIT 许可证和上游版权、第三方许可证、插件作者元数据、协议与辅助工具必需的 Go 模块路径不属于广告，不能因全文搜索命中作者名而删除。

## 后续同步步骤

先确保工作区干净，然后获取上游并创建独立分支：

```bash
git status --short --branch
git fetch upstream --prune
git switch -c merge/upstream-YYYYMMDD
git log --oneline HEAD..upstream/main
git merge --no-commit --no-ff upstream/main
```

逐项解决冲突：

- 上游正常业务功能及修复优先保留。
- 上游已删除的旧运行时文件不复活。
- 对广告、更新、私人推广涉及的新入口重新检查，而不是对全部冲突使用 `ours` 或 `theirs`。
- 保留 `LICENSE` 及第三方来源文件。
- 更新本文件的目标提交和日期。

验证完成后，显式完成 merge commit，使后续 Git 能识别已经同步的上游历史：

```bash
git diff --check
git diff --name-only --diff-filter=U
git add -A
git commit -m "Merge upstream/main into fork; preserve local customizations"
git merge-base --is-ancestor <本次上游提交> HEAD
```

最后一条命令必须成功。推送、将合并分支纳入 `main` 以及发布安装包应在用户审查后执行。

## 验证要求

```bash
node --test scripts/fork-policy.test.mjs
npm --prefix apps/desktop ci
npm --prefix apps/desktop run i18n:scan
npm --prefix apps/desktop run check
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace --all-targets
npm --prefix apps/desktop run tauri:build -- --debug --no-bundle
```

调整依赖后重新生成并提交 `Cargo.lock`、`apps/desktop/package-lock.json`；后续构建使用锁定依赖。国际化目录由扫描生成，新增文案需要补齐翻译。

还应检查：

- 运行时无广告请求、广告接口和作者服务的预设地址。
- 无 updater 插件、更新定时器、原版更新 URL 和签名公钥。
- 模型配置、插件、统计与系统设置仍能正常编译。
- 默认 TAB 不连接作者公共服务，用户可以选择直连或自定义服务。
- 用量分解只展示真实类别，分类 Token 合计与总量一致。
- 保留必要的原生权限，删除更新专用权限。
- 启动验证使用隔离数据，避免修改现有用户配置、系统证书或实际 Cursor 设置。

## 依赖补丁

安装依赖时 npm 报告了 8 项漏洞（其中 2 项严重）。在不使用 `--force`、不跨主版本的前提下，更新兼容的直接及间接依赖，并将原有 DOMPurify 覆盖版本从 `3.4.14` 升级为 `3.4.17`。依赖变更必须同时通过 `npm audit`、前端检查和桌面构建。CI、`make check` 和 `build.ps1 -Target Check` 会在发现高危及以上依赖漏洞时失败，提醒维护者更新兼容补丁。

## 本次验证中修正的上游测试

`server/tests/cursor_trace_queue.rs` 原先只等到 64 条附件写入，就立即断言追踪状态为 `completed`。附件写入和 Finish 事件是两个异步持久化步骤，因此 Windows 上实测存在状态仍为 `running` 的竞态。测试现改为在原有超时范围内同时等待附件齐全与状态完成，不改变生产代码，也不弱化顺序和字节统计断言。

此外，`prefix_stability` 测试发现 Windows 的自动 CRLF 检出会改变提示词实际字节。新增 `.gitattributes` 对提示词资源固定 LF，并统一当前工作区换行，不放宽原有提示词断言。此规则同时防止不同平台构建出不同的提示词和缓存前缀。

## 本次验证结果

- `cargo fmt --all -- --check`：通过。
- `cargo clippy --locked --workspace --all-targets -- -D warnings`：通过。
- `cargo test --locked --workspace --all-targets --no-fail-fast`：通过。
- fork 保留规则自动检查：6 项全部通过。
- 前端 TypeScript / Node 配置类型检查及 Vite 生产构建：通过。
- 更新兼容依赖后的 `npm audit`：0 项漏洞。
- `build.ps1 -Target Frontend`、`build.ps1 -Debug -NoBundle`：实测通过。
- 模拟数据界面：导航、默认 TAB 直连及自定义选项验证通过，无广告和软件更新入口。
- 调试版程序：`E:\Development\Rust\cargo\target\local-cursor-server\debug\cursor-byok-desktop.exe`。

前端分包体积及动态导入提示、Cargo 的 Windows PDB 文件名冲突提示为非阻塞告警。尚未验证正式安装包、macOS / Linux 构建及真实 Cursor 接管；未启动桌面程序修改实际配置或证书。

## Windows 本机工具布局

本次安装将 `CARGO_HOME` 设置为 `E:\Development\Rust\cargo`，将 `RUSTUP_HOME` 设置为 `E:\Development\Rust\rustup`，并将 Cargo 的 `bin` 加入用户 PATH。重开终端后生效；`build.ps1` 也会读取用户级配置。

- Rustup 工具链：`E:\Development\Rust\rustup`
- Cargo 可执行文件与 crate 缓存：`E:\Development\Rust\cargo`
- 默认脚本构建缓存：`E:\Development\Rust\cargo\target\local-cursor-server`
- 本次前端依赖下载缓存：`E:\Development\Caches\npm`

Visual Studio C++ 工具和 Windows SDK 使用本机已有安装，不额外安装到 C 盘。系统安装器本身可能仍会使用 Windows 的少量安装记录及临时文件。
