# Cursor Agent 协议

适用于本仓库桌面版本 `3.29.9-protocol-fix`。当前已核验客户端为 Cursor `3.29.9`，commit `306d153d51d714882ab7b1bc49649cab624e8a30`。客户端身份、bundle SHA-256、消息描述符和发送器片段见 [版本证据](evidence/3.29.9.json)。

本文描述本地实现的 wire 格式、路由和会话生命周期，不是 Cursor 官方的完整协议定义。

## 与原仓库的区别

对照范围为 cursor-byok 的 [`31e9f5c`](https://github.com/leookun/cursor-byok/tree/31e9f5c) 代码基线。

| 环节 | 原仓库基线 | 当前实现 |
| --- | --- | --- |
| BidiAppend `data_binary` | 非空时拒绝请求 | 直接解码为 `AgentClientMessage` protobuf |
| BidiAppend `data` | 解码 hex 字符串 | 保留当前客户端仍使用的 hex 编码分支 |
| 两字段同时非空 | 因二进制字段存在而拒绝 | 二进制优先；二进制无效时直接报错 |
| 工具结果与 Blob 确认 | 二进制编码同样被拒绝 | 与初始请求共用二进制 / hex 解码入口 |
| 协议维护 | 既有 proto 与 wire 测试 | 提供客户端静态探查器、版本证据和二进制闭环测试 |

输入排序、模型路由、RunSSE 输出重放、Agent 运行与 checkpoint 所有权沿用原仓库的模块边界。当前实现不按客户端版本分流。

## 目录与职责

```text
protocols/cursor/                         # Cursor 协议定义与客户端证据
├── README.md                            # 当前 wire 格式、生命周期和验证入口
├── agent_v1.proto                       # Agent 消息定义，构建时生成 Rust 类型
├── aiserver_v1.proto                     # 提取的 aiserver 定义，提供 Bidi 子集依据
├── tab.proto                            # TAB 消息定义
└── evidence/3.29.9.json                  # 已核验客户端的静态证据
scripts/cursor-protocol/probe.mjs         # 只读提取客户端描述符与发送器证据
server/                                  # 协议运行时与回归测试
├── build.rs                             # 生成 Agent/TAB 类型并核对 Bidi 子集
├── src/local_app/proxy.rs                # 截获指定 Cursor RPC 并转入本地后端
├── src/api/cursor/                       # HTTP 边界
│   ├── handlers.rs                      # HTTP 解压、路由及应答
│   ├── bidi.rs                          # BidiAppend 解码与有序输入投递
│   ├── run_sse.rs                       # 下行订阅、断开处理与结束帧
│   └── proxy.rs                         # 官方模型的上游转发
├── src/cursor/                          # Cursor 与本地 Agent 的适配
│   ├── protocol/                        # protobuf 类型、Connect 帧与实时事件
│   ├── transport/                       # request_id 路由、输入排序与输出重放
│   ├── conversation/                    # Run 世代、动作消费与终态所有权
│   ├── compile/                         # Cursor 输入编译
│   ├── tools/                           # 工具请求、执行结果与交互
│   ├── checkpoint/                      # 会话状态编解码与持久化协调
│   └── services/blob_sync.rs             # Blob 读写及客户端确认
├── src/run/                             # 模型调用、工具回合与压缩循环
├── src/provider/                        # 模型服务适配
├── src/store/                           # 会话、消息、运行及 Blob 持久化
└── tests/                               # 协议回归
    ├── connect_wire.rs                  # Connect 帧、wire 样本与 gzip 边界
    ├── cursor_binary_transport.rs       # 二进制解码与 HTTP/RunSSE/Blob 闭环
    └── cursor_transport_lifecycle.rs    # 传输生命周期
```

## 请求与输出路径

```text
Cursor 输入 / 工具结果 / Blob 确认
  -> local_app/proxy -> api/cursor/handlers
       +-> 官方模型 -> 官方上游 -> 原样返回
       +-> 本地模型 -> bidi::decode / append
            -> TransportRegistry [request_id]
            -> ConversationRuntime [append_seqno 排序、当前 Run 世代]
            -> compile -> RunEngine
                 +-> provider/ -> 模型 API -> 模型输出
                 +-> cursor/tools/ -> Cursor 工具执行 -> BidiAppend 结果
                 +----------------- 下一模型 / 工具回合，直到完成或取消
            -> ConversationOutput / CheckpointWorker
                 +-> SQLite Store
                 +-> Blob 同步 -> Cursor 确认 -> BidiAppend
            -> OutputHub [重放、实时消息、唯一结束帧]
            -> RunSSE -> Cursor
```

模型协议扩展位于 `server/src/provider/`，工具扩展位于 `server/src/cursor/tools/`；wire 编解码留在 HTTP 与 `cursor/protocol/` 边界。

## BidiAppend 上行

路径：`POST /aiserver.v1.BidiService/BidiAppend`。

请求类型为 `application/proto`。HTTP `Content-Encoding: gzip` 时，先解压整个 body，再解码 protobuf；HTTP 压缩与 Connect 帧压缩分别处理。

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

| 字段 | 当前语义 |
| --- | --- |
| `request_id.request_id` | 必须非空，关联上行通道与 RunSSE |
| `append_seqno` | 从 0 开始逐消息递增；缓存乱序输入，按序消费并忽略重复序号 |
| `data_binary` | 原始 `AgentClientMessage.toBinary()` 字节，不含 Connect 五字节头 |
| `data` | 相同 protobuf 字节的 hex 文本 |

非空 `data_binary` 优先；否则读取非空 `data`；两者均空时报错。二进制解码失败不会再尝试 hex 字段。两字段同时出现时的优先级是本服务器的处理规则，已核验的客户端正常发送时二选一。

Cursor 3.29.9 的开关 `bidi_append_binary_encoding_disabled` 默认为 false，默认发送二进制；禁用二进制后发送 hex。

`AgentClientMessage` 顶层消息：

| 字段号 | 消息 | 用途 |
| --- | --- | --- |
| 1 | `run_request` | 模型选择、会话状态与初始动作 |
| 2 / 5 | `exec_client_message` / `exec_client_control_message` | 工具结果、流式输出与执行控制 |
| 3 | `kv_client_message` | Blob 读写结果确认 |
| 4 | `conversation_action` | 后续用户动作、取消及上下文注入 |
| 6 | `interaction_response` | 客户端交互结果 |
| 7 | `client_heartbeat` | 心跳 |
| 8 | `prewarm_request` | 预热，不等于开始模型调用 |

最小 payload 示例，以十六进制展示 protobuf 字节：

```text
3a 00                   # AgentClientMessage { client_heartbeat: {} }
1a 04 08 01 1a 00       # AgentClientMessage { kv_client_message: { id: 1, set_blob_result: {} } }
```

首次模型选择优先读取 `requested_model.model_id`，为空时读取 `model_details.model_id`。命中本地模型配置或插件模型前缀时走本地，其余模型转发至官方上游。后续工具结果和确认按已有 `request_id` 路由。

本地成功应答为 `200`、`Content-Type: application/proto`，body 是零字节的空 protobuf。解码错误返回 `400` 和 Connect 风格 JSON 错误，`code=invalid_argument`。

## RunSSE 下行

路径：`POST /agent.v1.AgentService/RunSSE`，输入为 `BidiRequestId`。Connect 流式请求使用 `application/connect+proto` 和五字节 envelope；本地解码器也接受裸 protobuf。

响应为 `text/event-stream`，附带 `Cache-Control: no-cache` 和 `connect-protocol-version: 1`。body 使用 Connect 二进制帧，不使用 EventSource 的 `data:` 文本行。

```text
1 byte flags | 4 bytes payload length（大端）| N bytes payload
     0x00                                  AgentServerMessage protobuf
     0x02                                  EndStream JSON
```

正常结束帧为 `02 00 00 00 02 7b 7d`，payload 是 `{}`。错误结束帧的 payload 形如 `{"error":{"code":"...","message":"...","details":[...]}}`，无 details 时可省略。

下行包含文本、思考、工具请求、交互、checkpoint 和 Blob 操作。`turn_ended` 是应用消息，Connect EndStream 才结束 HTTP 流。消费方须按帧长度增量拼接，不能假定 HTTP chunk 与消息帧一一对应。

标准格式见 [Connect Protocol Reference](https://connectrpc.com/docs/protocol/)。本实现的 `text/event-stream` 响应类型对应已核验的 Cursor 客户端处理方式。

## 会话生命周期与 Blob 确认

```text
Cursor                     HTTP / transport actor            Run / Store
  | RunSSE(request_id) ----------->| 等待上行确定路由              |
  | BidiAppend(seq=0, run) ------->| 建立本地 transport ---------->| 开始 Run
  |<------------------------------| 文本 / 工具 / Blob 请求 <-----|
  | BidiAppend(seq=1..N, result) ->| 按序投递 -------------------->| 继续同一 Run
  |<------------------------------| checkpoint / turn_ended <----| 持久化
  |                               | 等待后续动作                  |
  | 后续 action（如有） ---------->| 在同一 transport 内协调       |
  |                               | 或空闲约 2 秒后关闭准入        |
  |<------------------------------| EndStream，关闭输出与路由      |
```

- RunSSE 可先于或晚于 BidiAppend 建立。订阅先重放缓存帧，再接收实时输出，不重新创建 Run。
- 工具结果、Blob 确认及普通消息继续当前 Run。新 `run_request` 替换当前 Run 世代；Run 完成但 transport 尚未关闭时，后续动作可以启动下一次 Run。
- transport 关闭后重新开始属于新生命周期，序号从 0 开始。已结束的 HTTP 流不能继续使用。
- 连接断开由 guard 通知 actor 取消并清理终态；registry 按 transport 世代清理，旧连接不会清除新世代的路由。

checkpoint 使用 Blob 引用。服务器持久化 Blob 并发送 `KvServerMessage.SetBlobArgs`，客户端以同一 `id` 回送 `KvClientMessage.SetBlobResult`。该确认经 BidiAppend，与初始消息使用相同的编码规则。

## 支持边界

- 本地传输实现为 `BidiAppend + RunSSE`，没有实现本地 `RunPoll`、HTTP/2 双向 `Run` 或 WebSocket。
- `agent_v1.proto` 覆盖本地已实现的功能，未完整建模 Cursor 3.29.9 的 `AgentRunRequest` 字段 28–37，例如 `system_prompt_spec`、`client_llm_gateway_credential` 和 `emit_model_call_usage`。
- protobuf 解码器跳过未知字段，重新编码时可能丢失这些字段，不保证任意版本状态的无损转存。
- 版本证据只对应所标注的客户端。自动化 FakeProvider 测试覆盖路由、文本输出、二进制 Blob 确认、checkpoint 和 EndStream，不覆盖全部真实模型、工具及客户端版本。

## 探查与验证

从仓库根目录运行，将客户端路径替换为实际安装位置：

```sh
node scripts/cursor-protocol/probe.mjs --app /path/to/Cursor/resources/app --out cursor-protocol-report.json
```

探查器只读取 bundle，不执行客户端代码，也不读取账号、密钥、聊天或系统代理配置。输出包含客户端身份、文件校验值、21 个消息的紧凑描述符及发送器片段。`#N` 是 bundle 内的类型引用索引，`?` 表示 optional，`*` 表示 repeated；报告不是可直接编译的 proto。

目标消息缺失、同名描述符冲突、两个扩展描述符不同或关键发送器片段缺失时，探查失败。核对字段和发送路径后，将报告以实际客户端版本名保存到 `evidence/`；工具不会自动修改服务端 schema。

协议回归入口：

```sh
cargo test --locked -p cursor-server --test cursor_binary_transport --test connect_wire --test cursor_transport_lifecycle
cargo test --locked -p cursor-server --lib
cargo clippy --locked -p cursor-server --lib --tests -- -D warnings
cargo fmt --all -- --check
```

测试使用隔离数据；端口从运行日志或实际监听列表获取。真实客户端验收应覆盖新会话文本、工具执行、Blob 确认、checkpoint 持久化及流结束。
