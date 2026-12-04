# qView++

使用 Rust 编写的简洁桌面图片查看器，支持后台加载、自然排序、缓存切图、缩放、旋转和全屏。

0.3.0 在 Windows 上默认使用原生窗口与 GDI 位图绘制，启动时不再建立 OpenGL 上下文；macOS 和 Linux 继续使用 egui。Windows 的 egui 后端改为可选构建。

本仓库已移除旧 Qt C++ 实现、Qt 翻译与资源，以及原版构建部署脚本。当前程序由 `rust/` 构建，原始 Git 历史和 GPL 许可证保留。

## Windows 安装

从 [Releases](https://github.com/deLKM/qView-Plus-Plus/releases) 下载 Windows x64 安装包。安装后从开始菜单打开 **qView++**，不会弹出终端窗口。

安装程序按当前用户安装，无需管理员权限，提供默认应用候选项和卸载入口。在程序 **Settings → Set default image app...** 中打开 Windows 设置，选择图片关联。

详细操作见 [Windows 安装与默认应用](docs/WINDOWS_INSTALL.md)。便携 ZIP 用于直接运行，不登记系统关联。

当前版本为 0.3.2，本地构建包在 `artifacts/`；在线下载时请核对 Release 版本。

## 当前功能

- 原生文件选择、拖放、命令行打开图片或目录。
- PNG、JPEG、BMP、TIFF 首页、ICO，以及 GIF、WebP 首帧。
- EXIF 自动方向、后台加载、96 MiB 图片缓存。
- 自然排序、首末张、上一张、下一张、循环浏览。
- 缩放、平移、适应窗口、原始尺寸、旋转、镜像、翻转、全屏。
- 最近文件、平滑缩放及目录循环设置。
- Windows 拖动双缓冲绘制、右上角窗口置顶开关（Ctrl+T）。
- Windows 图标、版本资源、安装卸载和默认应用登记。

尚未提供动画播放、ICC 显示器色彩管理、SVG、多窗口、删除撤销、重命名、URL 下载和完整国际化。图片限制为 1.28 亿像素、256 MiB 文件。Windows 原生后端最大边长为 32768 像素，egui 后端另受设备单纹理尺寸限制。

## 性能

同一 Release 工具链和生成图片集的测试中，万图目录的扫描排序约快 24 倍。缓存切图的后台准备阶段从约 443 毫秒降至 0.157 毫秒。

这些结果不含 GPU 上传和界面呈现，JPEG 首次解码基本不变。环境、样本和原始记录见 [性能报告](docs/RUST_PERFORMANCE.md)。

首次打开专项优化与原版对照见 [原生启动优化](docs/NATIVE_STARTUP.md)。

## 从源码运行

需要 Rust 1.92 或以上，以及相应平台的编译依赖。

```sh
cargo run --locked --manifest-path rust/Cargo.toml -p qview-desktop -- path/to/image.png
cargo test --locked --manifest-path rust/Cargo.toml --workspace
cargo build --locked --manifest-path rust/Cargo.toml --release -p qview-desktop
```

Windows 打包见 [构建说明](docs/BUILDING.md)。macOS 和 Linux 保留源码构建支持，发布包和原生交互需按平台验证。

## 文档与许可证

- [文档索引](docs/README.md)
- [项目架构](docs/ARCHITECTURE.md)
- [后续计划](docs/RUST_REWRITE_PLAN.md)
- [GPL v3 许可证](LICENSE) 与 [来源声明](NOTICE)

qView++ 源自 [qView](https://github.com/jurplel/qView) 的设计与行为，图标保留自原项目。第三方依赖声明随 Windows 发布包分发。
