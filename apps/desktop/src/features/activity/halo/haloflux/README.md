# HALOFLUX 活动渲染器

本目录为桌面版 `3.29.9-protocol-fix` 的活跃大盘提供画布渲染。来源为 **HALOFLUX by Ryder191 (RYDER CODE / Ms MAIKEBAIs CAT)**，采用 [原项目](https://github.com/Ryder191/haloflux) 提交 `016bef651c4f911f08039ba159d36a6f246ff5d2` 的 `lab.html` 主舞台脚本。

**本目录使用独立的 [LICENSE.txt](LICENSE.txt)，含非商业用途限制与 Required Notice，不适用主应用的 MIT 许可。** 活跃大盘显示原作者署名、来源链接及随应用打包的许可证链接。

## 与原渲染器的区别

| 项目 | 原项目主舞台 | 当前集成 |
| --- | --- | --- |
| 运行方式 | HTML 页面中的舞台脚本 | React 组件持有独立实例，宿主管理事件和动画帧 |
| 几何尺寸 | 页面舞台布局 | 固定 `1856 × 544` 逻辑尺寸，由宿主等比缩放并裁切 |
| 定时任务 | 按真实时间触发 | 使用模拟时间队列，仅在宿主推进画面时执行 |
| 活动输入 | 演示场景 | 并发调用数控制环速，近一分钟请求数控制光束亮度，平滑过渡 |
| 页面内容 | 原项目的演示面板、控制台、音频、标注和设置 | 仅保留光场渲染；统计和交互由活跃大盘负责 |
| 外部资源 | 原页面资源与字体 | 不加载音频、远程字体或 localStorage 设置 |

## 文件与所有权

```text
activity/                               # 真实数据、页面与交互
├── ActivityPage.tsx                     # 分组、全屏、暂停及署名入口
├── ActivityPanels.tsx                   # 真实统计面板和调用详情入口
├── useActivity.ts                      # 页面可见时轮询活动快照
├── ActivityHalo.tsx                     # 实例生命周期、动画帧与画布呈现
└── halo/                               # 画面呈现与渲染
    ├── viewport.ts                     # 等比缩放与裁切
    └── haloflux/                       # 本许可证覆盖的渲染器
        ├── renderer.js                 # 光场模拟和绘制
        ├── renderer.d.ts               # 宿主调用接口
        ├── README.md                   # 集成边界与来源说明
        └── LICENSE.txt                 # 原作者许可证与 Required Notice
```

```text
本地活动 API -> useActivity -> ActivityPage
                                +-> ActivityPanels -> 真实统计
                                +-> ActivityHalo -> setActivity(running, requestsLastMinute)
                                                     -> step(deltaSeconds)
                                                     -> viewport 等比呈现 -> 页面画布
```

`createHalofluxRenderer()` 创建实例。宿主调用 `setActivity()` 更新目标活动强度、`step()` 推进模拟并绘制、`dispose()` 释放实例。渲染器不自行发起网络请求，也不自行注册全局监听器或运行独立动画循环。

## 可见性、暂停与全屏

- 正常可见时，宿主以最高约 30 FPS 推进模拟；设备像素比上限为 2。
- 页面不活跃、窗口进入后台、启用减少动态效果、连接出错或用户暂停时，宿主停止动画帧推进，模拟时间队列也随之停止。
- 暂停动画后仍可刷新真实数据；缩放或切换全屏仅重新呈现已有画面，不重建或推进模拟。
- 组件卸载时取消动画帧、移除宿主监听器、断开尺寸观察并释放实例。

光环内部的小图表与文字属于原画面装饰，不代表遥测数据。实际请求数、Token、并发数和调用状态均由画布外的统计面板显示。渲染器内部的像素尺寸描述画面几何，应用字体由页面样式管理。
