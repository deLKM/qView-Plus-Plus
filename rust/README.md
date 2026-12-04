# qView++ Rust 工作区

`qview-core` 提供与 GUI 无关的图片和目录逻辑，`qview-desktop` 提供桌面窗口。当前版本为 0.3.2，可执行文件名为 `qview-plus-plus`。Windows 默认使用原生 Win32/GDI，其他桌面平台使用 egui。

## 构建

需要 Rust 1.92 或以上及平台工具链，从本目录运行：

```powershell
cargo run --locked -p qview-desktop -- "C:/Pictures/example.png"
cargo run --locked -p qview-desktop -- --check "C:/Pictures/example.png"
cargo build --locked --release -p qview-desktop
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

本机 GNU 环境在 cargo 后加入 `+stable-x86_64-pc-windows-gnu`，并设置 MinGW 的 PATH。详细依赖见 [构建说明](../docs/BUILDING.md)。

Windows 输出为 `target/release/qview-plus-plus.exe`，使用 GUI 子系统启动。诊断选项只连接已有终端，不创建新终端。

## 安装与默认应用

使用安装包登记开始菜单、卸载入口、图片“打开方式”和默认应用候选项。进入 `Settings → Set default image app...`，在 Windows 设置中选择关联。

说明见 [Windows 安装](../docs/WINDOWS_INSTALL.md)。便携程序不会自动登记关联。

## 快捷键

| 操作 | 快捷键 |
| --- | --- |
| 打开 | Ctrl+O，macOS 为 Command+O |
| 上一张、下一张 | Left、Right |
| 首张、末张 | Home、End |
| 缩放 | 滚轮、加号、减号 |
| 平移 | 鼠标拖动 |
| 适应窗口 | F、双击 |
| 原始尺寸 | 1 |
| 顺时针、逆时针旋转 | R、Shift+R |
| 水平、垂直翻转 | H、V |
| 全屏、退出全屏 | F11、Escape |
| 窗口置顶 / 取消置顶（Windows 原生后端） | Ctrl+T、右上角 📌 置顶 |
| 从磁盘重载并刷新目录 | F5 |

## 功能边界

PNG、JPEG、BMP、TIFF 首页、ICO，以及 GIF、WebP 首帧。支持内容识别、EXIF 方向、自然排序、后台加载、缓存、显示变换、最近文件和设置持久化。

动画、ICC 显示器色彩管理、SVG、多窗口、文件操作、剪贴板和 URL 下载尚未实现。文件限制为 256 MiB、1.28 亿像素。Windows 原生后端最大边长为 32768 像素，不创建 GPU 纹理；egui 后端另受设备纹理边长限制。

## 验证记录

2026 年 12 月 4 日，Windows GNU 工具链下，目录优化后的 14 项核心测试、Clippy、格式和 Release 构建通过。用户报告首版手动交互测试正常。

Windows 0.2.0 已验证 GUI 子系统标志、图标与版本资源、安装和卸载、11 个图片扩展名的登记，以及保留现有 UserChoice。已安装到当前用户的应用目录，安装后版本与图片解码诊断通过。详情见 [发布验证记录](../docs/RELEASE_0.2.0.md)。跨平台原生 UI 仍需分别验收。

性能环境、样本组成及原始记录见 [性能报告](../docs/RUST_PERFORMANCE.md)。

0.3.0 的启动对照、18 项自动测试和原生界面验证见 [原生启动优化](../docs/NATIVE_STARTUP.md)。

0.3.1 的拖动双缓冲和窗口置顶见 [更新记录](../docs/RELEASE_0.3.1.md)。

0.3.2 将像素上限提高至 1.28 亿，验证见 [大图支持记录](../docs/RELEASE_0.3.2.md)。

## 许可证


沿用仓库 [GPL v3](../LICENSE)，来源见 [NOTICE](../NOTICE)。Windows 发布包附带锁定依赖的第三方声明。
