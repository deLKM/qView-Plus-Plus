# qView++ 文档索引

当前仓库仅保留 Rust 实现。旧 Qt 版本可通过 Git 历史查阅。

| 文档 | 用途 |
| --- | --- |
| [Windows 安装与默认应用](WINDOWS_INSTALL.md) | 安装、图片关联、无终端启动与卸载 |
| [构建说明](BUILDING.md) | 原生工具链、开发检查、Windows 打包 |
| [项目架构](ARCHITECTURE.md) | 核心库、界面、后台任务、缓存和平台入口 |
| [性能报告](RUST_PERFORMANCE.md) | Release 对照、十倍门槛和原始计时 |
| [后续开发计划](RUST_REWRITE_PLAN.md) | 动画、文件操作、色彩和跨平台路线 |
| [Rust 工作区](../rust/README.md) | 快捷键及验证记录 |
| [0.2.0 发布记录](RELEASE_0.2.0.md) | Windows 安装卸载和发布验证 |
| [双击启动分析](STARTUP_ANALYSIS.md) | 与原版的启动对照、首帧分段与十倍优化判断 |
| [原生启动优化](NATIVE_STARTUP.md) | 0.3.0 Windows 绘制路径、实现方法和新对照 |
| [0.3.1 更新记录](RELEASE_0.3.1.md) | 拖动闪烁修复、窗口置顶和验证记录 |
| [0.3.2 更新记录](RELEASE_0.3.2.md) | 高分辨率照片支持及解码限制 |

## 源码阅读顺序

1. [启动入口](../rust/crates/qview-desktop/src/main.rs)：参数、窗口、图标和错误处理。
2. [应用界面](../rust/crates/qview-desktop/src/app.rs)：交互、显示、设置和最近文件。
3. [后台加载](../rust/crates/qview-core/src/loader.rs)：请求替换、缓存和结果。
4. [目录逻辑](../rust/crates/qview-core/src/album.rs)、[解码](../rust/crates/qview-core/src/decode.rs)、[视图计算](../rust/crates/qview-core/src/view.rs)。
5. [Windows 入口](../rust/crates/qview-desktop/src/platform.rs) 和 [安装脚本](../packaging/windows/qview-plus-plus.iss)。
