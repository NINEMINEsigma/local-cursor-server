# Semble / CodeGraph 检索基准

当前工具包为 `semble-benchmark 0.1.0`，使用工作区内的 `semble-core 0.1.0`。它在固定的 React、Vue 提交上对比本地代码定位效果与性能，输出 JSON 和 Markdown 报告。

该工具沿用 cursor-byok 原仓库的基准实现，工具包版本与桌面版 `3.29.9-protocol-fix` 分别维护。Semble 的来源和嵌入模型信息见 [UPSTREAM.md](../../../UPSTREAM.md)。

## 对比范围

| 轨道 | Semble 入口 | CodeGraph 入口 | 输入 |
| --- | --- | --- | --- |
| `natural_language` | `search` | `codegraph_explore` | 相同的自然语言查询 |
| `literal` | 产品级搜索 | 产品级搜索 | 多词代码片段、错误文本或相邻标识符 |
| `symbol` | `search` | `searchNodes` | 相同的精确符号名 |

三条轨道复用人工标注的实现位置。结果路径相同且代码行范围覆盖标注行才算命中；运行前检查标注文件存在、行号有效及源仓库提交匹配。

本基准评价代码定位，不评价生成答案。CodeGraph 的图扩展与源码读取计入工具耗时；callers、callees 和 impact 等独立能力不在比较范围内。

## 运行

需要 Rust、Git；完整对比还需要 Node.js 和 `PATH` 中可执行的 `codegraph`。默认会拉取固定的源仓库提交，首次运行需要准备嵌入模型资源。所有命令均从本仓库根目录执行。

```sh
# 完整对比并生成报告
cargo run --locked --release -p semble-benchmark

# 完整对比并检查质量与性能门槛
cargo run --locked --release -p semble-benchmark -- --check

# 只运行 Semble，不调用 CodeGraph
cargo run --locked --release -p semble-benchmark -- --semble-only --check
```

已有精确提交的工作副本可通过 `--source` 指定，下面示例使用 POSIX shell 续行：

```sh
cargo run --locked --release -p semble-benchmark -- \
  --source react=/path/to/react \
  --source vue=/path/to/vue \
  --repetitions 5
```

| 参数 | 作用 |
| --- | --- |
| `--source NAME=PATH` | 复用指定套件的精确提交工作副本 |
| `--repetitions N` | 每条查询的计时次数，默认 5，必须大于 0 |
| `--semble-only` | 跳过 CodeGraph |
| `--check` | 写入报告后检查门槛，未达到时返回失败 |
| `--keep-indexes` | 保留已有 Semble 索引；不保留 CodeGraph 的临时工作副本 |
| `--cache-dir PATH` | 指定隔离的 Semble 模型与索引缓存 |
| `--codegraph PATH` | 指定 CodeGraph 可执行文件 |
| `--quality-gates PATH` | 指定质量和性能门槛配置 |
| `--json PATH` / `--markdown PATH` | 指定报告位置 |
| `--help` | 查看全部选项 |

## 文件与隔离边界

```text
support/benchmarks/semble/                   # 基准工具
├── Cargo.toml                              # 工具包与依赖
├── cases/                                  # 固定提交、查询和人工标注
├── src/                                    # 执行与报告
│   ├── main.rs                             # 参数、运行流程与 Semble 测量
│   ├── repository.rs                       # 固定提交校验与隔离工作副本
│   ├── codegraph.rs                        # CodeGraph 执行与计时
│   ├── gates.rs                            # 质量和性能门槛
│   ├── metrics.rs                          # 检索与延迟指标
│   └── report.rs                           # JSON 与 Markdown 报告格式
├── codegraph_adapter.cjs                    # CodeGraph 查询适配
├── quality-gates.json                       # 当前门槛配置
└── results/                                # 默认报告输出
    ├── latest.json                         # 机器可读结果
    └── latest.md                           # 人工审阅报告
target/                                     # 基准运行数据，路径相对仓库根目录
├── semble-benchmark-sources/                # 自动准备的固定提交源仓库
├── semble-benchmark-codegraph-sources/      # CodeGraph 专用工作副本
└── semble-benchmark-cache/                  # 模型与索引缓存
```

默认报告写入 `support/benchmarks/semble/results/latest.json` 和 `support/benchmarks/semble/results/latest.md`。报告记录运行环境、源提交、参数、指标及逐查询结果。

```text
cases/ 固定提交与标注
  -> 自动准备源仓库 / 校验 --source 工作副本
       +-> Semble 隔离缓存 -> 冷索引 -> 缓存加载 -> 查询与刷新计时
       +-> CodeGraph 专用工作副本 -> 重建图 -> 加载与查询计时
  -> 路径和行范围命中判定 -> 检索指标与延迟指标
  -> results/latest.json + latest.md -> 可选门槛检查与退出码
```

默认清空隔离的 Semble 索引并保留模型缓存。CodeGraph 在自己的工作副本中构建和重置 `.codegraph`，不会创建、覆盖或删除 `--source` 工作副本中的 `.codegraph`。

## 指标与门槛

性能指标包括冷启动到可查询、冷索引、索引单元吞吐、持久索引加载、索引体积，以及热查询的 min、max、mean、标准差、P50、P95、P99。Semble 另记录显式刷新索引后执行符号查询的延迟。

检索指标包括 Recall@1 / 3 / 5 / 10、MRR@10、nDCG@10，以及每条查询的首个命中排名和 Top 10 明细。

`--check` 按 [quality-gates.json](quality-gates.json) 检查每个 Semble 轨道的质量下限。完整双系统报告还要求 Semble 缓存加载时间、符号查询 P50 和 P95 均不超过 CodeGraph 对应值的 90%；`--semble-only` 不进行双系统性能比较。

## 结果解释

Semble 持久化增量快照和可直接反序列化的运行时索引，加载后在固定一秒刷新窗口内复用已检查的内存索引。窗口到期后的首次查询或显式 `refresh` 扫描文件元数据，仅重新处理变化文件；报告分别记录缓存查询和刷新加符号查询。CodeGraph 的加载指标针对已经准备好的图数据库。

每条普通查询先执行一次不计时预热，再按 `--repetitions` 计时。人工标注集规模有限，分数用于比较这组代码定位任务与发现回退，不能代表全部 React/Vue 开发任务的准确率。跨版本性能比较应在同一机器和相同电源状态下至少重复三轮。
