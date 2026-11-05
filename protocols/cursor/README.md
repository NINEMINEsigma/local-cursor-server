# Cursor Agent 协议与 3.29.9 兼容更新

探查日期：2026-11-06（Asia/Hong_Kong）。本文记录本仓库实现的协议及本机 Cursor 的可核验证据，不代表 Cursor 官方的完整协议承诺。

## 结论与证据范围

本次会话启动失败的直接原因是：Cursor 3.29.9 通过 `BidiAppendRequest.data_binary` 发送 protobuf 字节，而更新前的 `server/src/api/cursor/bidi.rs::decode` 遇到非空 `data_binary` 就返回 400，甚至没有进入模型路由和 Agent 运行阶段。

证据分为三类，不能互相替代：

| 证据 | 已确认的事实 | 边界 |
| --- | --- | --- |
| 本机服务器日志 `cursor-byok.2026-11-05.log` | 11 月 6 日 01:54–02:17（香港时间）反复出现 `BidiAppend data_binary is not part of the captured protocol` | 未保存此次被拒请求的原始请求体；仅凭日志不能重建用户输入 |
| Cursor 扩展日志 `20261106T021700` | 02:17:13 的首条上行在 `seqno=0` 失败，`transportMode=http1_sse`、`targetMethod=RunSSE`、`connectCode=InvalidArgument`；扩展记录代理地址 `127.0.0.1:60600` | 60600 是该日志中的代理端口，不是协议固定端口；本次检查时没有该端口的监听进程 |
| 已安装客户端静态分析 | 两个扩展的 21 个相关消息描述一致；发送器把 `value.toBinary()` 原样放入 `dataBinary`，另一个分支为 hex；二进制禁用开关默认 false | 仅确认该安装版本；不能据此确定最早切换版本或所有服务端行为 |

客户端身份和三个 bundle 的 SHA-256、描述符、位置、发送器片段保存在 [evidence/3.29.9.json](evidence/3.29.9.json)：

- Cursor `3.29.9`，commit `306d153d51d714882ab7b1bc49649cab624e8a30`。
- distro `d5c0e77a0214208f36b56d42e8e787de88d02ea4`，VS Code 基础版本 `1.128.0`。
- 来源：`extensions/cursor-agent-host/dist/main.js`、`extensions/cursor-always-local/dist/main.js`、`out/vs/workbench/workbench.desktop.main.js`。

另外，日志中较早出现的 `invalid wire type value: 7` 没有关联路径和请求体，不能归因于 `data_binary`。仓库已有 HTTP gzip 解压和对应测试；本次不会把这些旧日志解释成已经定位的第二个根因。

## 目录与变更边界

```text
protocols/cursor/                              # Cursor 协议定义和证据
├── README.md                                  # 协议说明、故障证据、支持边界与验证步骤（新增）
├── evidence/                                  # 按客户端版本归档的静态证据（新增）
│   └── 3.29.9.json                            # 客户端身份、源码校验值和相关描述符（新增）
├── agent_v1.proto                             # Agent 消息定义；构建时生成 Rust 类型
├── aiserver_v1.proto                          # 提取的 aiserver 定义；Bidi 使用手写 Rust 子集
└── tab.proto                                  # TAB 定义；不属于本次 Agent 修复
scripts/cursor-protocol/                       # 协议维护工具（新增）
└── probe.mjs                                  # 只读提取已安装客户端的相关描述符与发送器证据（新增）
server/                                       # 本地服务器
├── build.rs                                   # 生成 Agent/TAB 类型并检查 Bidi 子集声明
├── src/                                       # 运行时实现
│   ├── local_app/proxy.rs                     # 截获 Cursor 主机的指定路径并转入本地后端
│   ├── api/cursor/                            # Cursor HTTP 边界
│   │   ├── handlers.rs                        # 请求解压、模型路由和 HTTP 应答
│   │   ├── bidi.rs                            # 解码 payload 并投递有序上行（本次修改）
│   │   ├── run_sse.rs                         # 下行订阅、连接释放与结束标记
│   │   └── proxy.rs                           # 官方模型请求转发
│   ├── cursor/                               # Cursor 与本地 Agent 的适配
│   │   ├── protocol/                          # protobuf 类型、Connect 帧和实时事件
│   │   ├── transport/                         # request_id 路由、有序输入和输出重放
│   │   ├── conversation/                      # Run 世代、动作消费和终态所有权
│   │   ├── compile/                           # Cursor 输入到本地请求的编译
│   │   ├── tools/                             # 工具请求、客户端执行结果和交互
│   │   ├── checkpoint/                        # 会话状态编解码与持久化协调
│   │   └── services/blob_sync.rs              # checkpoint Blob 读写及客户端确认
│   ├── run/                                  # 模型调用和工具回合循环
│   ├── provider/                             # 模型供应商适配
│   └── store/                                # SQLite 会话、消息、运行及 Blob 持久化
└── tests/                                    # 协议与生命周期回归
    ├── connect_wire.rs                       # Connect 帧、已有 wire 样本及 gzip 边界
    └── cursor_binary_transport.rs            # 二进制解码和 HTTP/RunSSE/Blob 确认闭环（新增）
```

更新前后：

```text
更新前：HTTP 解压 -> BidiAppendRequest -> data_binary 非空 -> 400 -> 客户端终止首条 append
更新后：HTTP 解压 -> BidiAppendRequest -> 选择 payload -> AgentClientMessage -> 原有路由及运行链路
```

本次没有模块移动、合并、拆分或删除。删除的是“二进制字段不属于协议”的拒绝分支；不会添加版本探测、按版本分流或新的持久化格式。hex 是 3.29.9 当前发送器仍有的编码分支，不是为旧版另建的兼容层。

## 完整数据路径与所有权

```text
Cursor 输入 / 工具执行结果 / Blob 确认
  |
  | HTTPS，经本地代理截获指定 RPC
  v
local_app/proxy -> api/cursor/handlers
  |                  |
  |                  +-- 官方模型 -> 官方上游 -> 原样转发下行
  |                  |
  |                  +-- 本地模型 -> bidi::decode / append
  |                                      |
  |                         TransportRegistry [request_id]
  |                                      |
  |                         ConversationRuntime transport actor
  |                         [append_seqno 排序、当前 Run 世代]
  |                                      |
  |                         compile -> RunEngine
  |                                      |
  |                         +------------+-------------+
  |                         |                          |
  |                         v                          v
  |                    Provider 请求              工具分发
  |                         |                          |
  |                         |                  Cursor Exec / 交互请求
  |                         |                          |
  |                         |                  BidiAppend 执行结果
  |                         +------------+-------------+
  |                                      | 下一个模型/工具回合，直到完成或取消
  |                                      v
  |                         ConversationOutput / CheckpointWorker
  |                              |                   |
  |                              v                   v
  |                         SQLite Store         Blob 同步 / 确认
  |                              |                   |
  |                              +---------+---------+
  |                                        v
  +<-- RunSSE <-- OutputHub [重放 + 实时消息 + 唯一结束帧]
```

模型扩展放在 `provider/`，工具扩展放在 `cursor/tools/`；wire 编码放在 HTTP/`cursor/protocol/` 边界。二进制解码不会修改上下文编译、消息身份、提示词、历史前缀或 checkpoint 语义。

## BidiAppend 上行

路径：`POST /aiserver.v1.BidiService/BidiAppend`。

标准请求类型为 `application/proto`，HTTP `Content-Encoding: gzip` 时先对整个 HTTP body 解压，再解码 protobuf。不要把 HTTP 压缩与 Connect 流帧压缩混为一谈。

```proto
message BidiRequestId {
  string request_id = 1;
}
message BidiAppendRequest {
  string data = 1;
  BidiRequestId request_id = 2;
  int64 append_seqno = 3;
  bytes data_binary = 4;
}
message BidiAppendResponse {}
```

| 字段 | 解释 |
| --- | --- |
| `request_id.request_id` | 必须非空；关联该上行通道和 RunSSE，下行先到时等待此 ID 的路由建立 |
| `append_seqno` | 从 0 开始、逐消息递增；可并发发送；actor 缓存乱序输入，按顺序消费，忽略重复序号 |
| `data_binary` | 原始 `AgentClientMessage.toBinary()`，不做 hex/base64 转换，不包含 Connect 5 字节头 |
| `data` | 相同消息 protobuf 字节的 hex 文本；当前客户端禁用二进制编码时使用 |

本地解码选择规则：非空 `data_binary` 优先；否则解码非空 `data`；两者均空时报错。客户端正常发送时二选一；两字段同时出现时二进制优先是本服务器的确定性处理规则，不是已观察到的客户端行为。二进制解码失败直接报错，不尝试另一个字段。

客户端开关名是 `bidi_append_binary_encoding_disabled`，默认 false。发送器通过 `!disabled.isOn` 计算二进制编码开关，并在每次开始投递输入时读取。探查工具保存两个扩展中相应片段，避免只凭字段存在就推断字段用途。

`AgentClientMessage` 顶层 oneof 的字段号在当前快照与仓库一致：

| 字段号 | 消息 | 用途 |
| --- | --- | --- |
| 1 | `run_request` | 选择模型、会话状态和初始动作 |
| 2 / 5 | `exec_client_message` / `exec_client_control_message` | 工具结果、流式输出和执行控制 |
| 3 | `kv_client_message` | Blob 读写结果确认 |
| 4 | `conversation_action` | 用户后续动作、取消、上下文注入等 |
| 6 | `interaction_response` | 客户端交互结果 |
| 7 | `client_heartbeat` | 心跳 |
| 8 | `prewarm_request` | 预热消息；不等价于开始本地模型调用 |

最小 payload 示例（protobuf 字节的十六进制表示）：

```text
3a 00                   # AgentClientMessage { client_heartbeat: {} }
1a 04 08 01 1a 00       # AgentClientMessage { kv_client_message: { id: 1, set_blob_result: {} } }
```

首次选择模型时读取 `requested_model.model_id`，没有时读取 `model_details.model_id`。命中本地配置的模型 ID 或插件模型前缀走本地；其他模型走官方上游。后续确认及工具结果按已有 `request_id` 路由，无需每次重复选择模型。

本地成功应答为 `200`、`Content-Type: application/proto`，body 是零字节的空 protobuf。不是五字节空帧，也不是 JSON `{}`。解码错误为 `400` 和 Connect 风格 JSON 错误（`code=invalid_argument`）。

## RunSSE 下行

路径：`POST /agent.v1.AgentService/RunSSE`，输入为 `BidiRequestId`。Connect 流式请求使用 `application/connect+proto`，请求消息带五字节 envelope；当前本地解码器也接受裸 protobuf。

当前 Cursor 客户端接受 `text/event-stream` 作为二进制流类型。服务器延续此响应类型，附带 `Cache-Control: no-cache` 与 `connect-protocol-version: 1`。body 是 Connect 二进制帧序列，不使用浏览器 EventSource 的 `data:` 文本行。

```text
1 byte flags | 4 bytes payload length（大端）| N bytes payload
     0x00                                  AgentServerMessage protobuf
     0x02                                  EndStream JSON
```

正常结束帧完整字节为 `02 00 00 00 02 7b 7d`（payload `{}`）；失败结束帧 payload 为 `{"error":{"code":"...","message":"...","details":[...]}}`，无 details 时可省略。不能将 EndStream JSON 当作 protobuf。

下行包含文本、思考、工具卡片/执行请求、交互查询、checkpoint、Blob 操作等。`turn_ended` 是应用消息，Connect EndStream 才结束该 HTTP 流。HTTP chunk、TLS record 与消息帧不保证一一对应，消费方必须按长度增量拼帧。

标准 Connect 的 unary 裸消息、五字节流帧和结束帧定义见 [Connect Protocol Reference](https://connectrpc.com/docs/protocol/)。其中标准流式 Content-Type 是 `application/connect+proto`；这里的 `text/event-stream` 是已核验的 Cursor 客户端特殊处理，不能直接推广到其他 Connect 客户端。

## 时序、生命周期与 Blob 确认

```text
Cursor                     HTTP / transport actor           Run / Store
  | RunSSE(request_id) ------------>| 等待上行决定路由            |
  | BidiAppend(seq=0, run) -------->| 建立本地 transport -------->| 编译并开始 Run
  |<-------------------------------| 文本 / 工具 / Blob 请求 <---|
  | BidiAppend(seq=1..N, result) -->| 有序投递 ------------------>| 继续同一 Run
  |<-------------------------------| checkpoint / turn_ended <--| 持久化完成
  |                                | 等待后续动作的窗口          |
  | 后续 action（如有） ---------->| 同一 transport 内继续协调   |
  |                                | 或空闲约 2 秒后关闭准入      |
  |<-------------------------------| EndStream；关闭输出与路由    |
```

`RunSSE` 也可以在 `BidiAppend` 之后发起；`OutputHub` 先重放已缓存帧，再接收实时帧。订阅不会重新创建 Run。连接被丢弃时由 guard 发出断开命令，actor 负责取消和终态清理；registry 按 transport 世代清理，旧连接不能清除新世代路由。

同一 transport 的新 `run_request` 会替换当前 Run 世代；同一 Run 里的工具结果、Blob 确认与普通消息投递不因此创建新世代。Run 已经完成、transport 尚等待动作时的后续动作可以启动下一次 Run。transport 关闭后重新开始是新的 transport 生命周期，序号重新从 0 开始；不能把已结束 HTTP 流当作无限续传通道。

checkpoint 通过 Blob 引用构成：服务器在本地 Store 写入 Blob，同时向客户端发送 `KvServerMessage.SetBlobArgs`，客户端以相同 `id` 回送 `KvClientMessage.SetBlobResult`。该确认也经 BidiAppend，必须支持二进制编码。仅修复第一条 run 请求而漏掉这些后续消息，会导致最终 checkpoint 等待确认。

## 尚未宣称支持的部分

- 客户端同时包含 HTTP/2 `Run`、HTTP/1 SSE 和 Poll 等传输代码。本仓库在本地代理中实现的是 `BidiAppend + RunSSE`；没有实现本地 `RunPoll`、HTTP/2 双向 `Run` 或 WebSocket。静态发现这些路径不等于已经完成它们的适配。
- 3.29.9 的 `AgentRunRequest` 还有仓库未建模的字段 28–37，例如 `system_prompt_spec`、`client_llm_gateway_credential`、`next_interaction_query_id`、`emit_model_call_usage`。此次按现有 protobuf 解码器跳过未知字段，未添加这些功能语义。
- 现有 `agent_v1.proto` 是已有功能的生成输入，不是 3.29.9 全量协议快照。未知字段在解码并重新编码后可能丢失；不能宣称完整无损的跨版本状态转存。
- 自动化闭环回归使用隔离数据库和 FakeProvider，覆盖请求路由、文本下行、二进制 Blob 确认、checkpoint 持久化和 EndStream。另已完成下表记录的单次真实 Cursor 试用；这些验证不覆盖所有工具类型。
- 本次未读取关联 Codex 聊天：当前会话没有提供 `read_thread` 工具。结论依赖上述本地证据。

## 重复探查与验证

```powershell
node scripts/cursor-protocol/probe.mjs --app 'E:/Programs/cursor/resources/app' --out protocols/cursor/evidence/3.29.9.json
cargo test --locked -p cursor-server --test cursor_binary_transport --test connect_wire --test cursor_transport_lifecycle
cargo test --locked -p cursor-server --lib
cargo clippy --locked -p cursor-server --lib --tests -- -D warnings
cargo fmt --all -- --check
git diff --check
```

探查器不会执行 bundle，也不读取账号设置、模型密钥、聊天内容或系统代理配置。输出包含版本、文件校验值、21 个消息的紧凑描述符和发送器片段。描述符中的 `#N` 是客户端本地类型引用索引，`?` 表示 optional，`*` 表示 repeated；它不是可直接交给 protoc 的类型定义。位置单位见 JSON 中的 `offsetUnit`。

当目标消息缺失、同名描述符冲突、两个扩展描述符不同或关键发送器片段不再出现时，探查器失败退出，需要重新审查客户端格式。字段的增删仍需比较报告后人工审查；工具不会自动更新服务端 schema。不要为了让探查通过而把证据不明的字段猜测加入 `.proto`。

以后更新客户端时，以新的版本名另存证据，核对 Bidi 外层、Agent 顶层消息、模型选择、工具结果和 checkpoint 路径；保留已有版本证据以便比较。手工验收时启动包含本次修复的构建，确认一次新会话能显示文本、执行工具、完成 checkpoint，再检查服务端不再出现本次 `data_binary` 拒绝。端口从实际运行日志或监听列表获取，不硬编码为 60600。

2026-11-06 本次验证结果：

| 检查 | 结果 |
| --- | --- |
| 修复前回归 | 二进制解码测试复现拒绝；gzip 二进制 HTTP 请求同样被拒绝 |
| `cursor_binary_transport` / `connect_wire` / `cursor_transport_lifecycle` | 6 + 6 + 2 项通过 |
| 服务端 `--lib` | 171 项通过 |
| 服务端 `clippy --lib --tests -- -D warnings` | 通过 |
| `cargo fmt --all -- --check` / `git diff --check` | 通过 |
| `node --test scripts/fork-policy.test.mjs` | 6 项通过 |
| 探查器语法检查与重复提取 | 通过；重复提取的 JSON 与版本证据逐字节一致 |
| Windows x64 本地构建 | 前端类型检查、生产资源构建、桌面 release 构建及 NSIS 打包通过 |
| Cursor 3.29.9 真实试用（03:07–03:09，香港时间） | 客户端记录 success、0 次重试；10 次模型调用完成、9 轮工具回合结算、31 次工具结果提交，最终 checkpoint 落库 |

真实试用未出现二进制上行拒绝、protobuf 解码错误或 checkpoint 失败。两次工具错误分别是 Grep 使用不支持的正则前瞻和 Read 读取不存在的文件，均正常返回错误结果，未阻断会话。客户端首包约 11.3 秒，含约 2 秒 hooks 等待；不能把等待提示当作协议失败。该结果只代表已观察到的单次会话，不是对全部新增协议功能的验收。
