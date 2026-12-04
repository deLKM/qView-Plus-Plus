# qView++ 项目架构

qView++ 使用 Rust、egui 和 eframe 实现。`qview-core` 不依赖 GUI，`qview-desktop` 负责窗口、纹理和交互；后台任务只拥有 CPU 数据，不借用窗口对象。

## 目录

| 路径 | 职责 |
| --- | --- |
| `rust/crates/qview-core` | 解码、目录、后台任务、缓存和视图几何 |
| `rust/crates/qview-desktop` | 启动、界面、设置、纹理及平台适配 |
| `assets/` | 应用图标 |
| `packaging/windows/` | Inno Setup 安装和关联登记 |
| `scripts/` | Windows 打包与第三方声明生成 |
| `.github/workflows/` | Rust 检查和 Windows 打包 |

## 调用关系

```mermaid
flowchart TD
    Main[main.rs] --> App[Viewer 窗口与交互]
    Main --> Platform[Windows 应用标识]
    App --> Loader[Loader 单工作线程]
    Loader --> Album[AlbumCache 目录快照]
    Loader --> Cache[图片缓存]
    Loader --> Decode[解码为 CPU RGBA]
    Decode --> Result[Arc DecodedImage]
    Result --> App
    App --> Texture[主线程纹理上传与绘制]
    App --> Settings[设置及最近文件]
```

## 图片加载与生命周期

请求经 `Viewer::open()` 进入 `Loader`。后台完成目录解析、缓存检查和解码，返回 `Loaded`。UI 主线程创建纹理，更新路径与索引，重置适应窗口状态。

加载器只有一个可替换的待处理请求和一个结果槽。连续请求保留最新选择，过期结果不会覆盖新选择。窗口关闭通知线程停止，当前任务结束后自行退出，不在 UI 线程等待解码。

## 目录和缓存

`Album.files` 是 `Arc<[PathBuf]>`，窗口和后台共享不可变列表，分别维护当前索引。目录时间戳变化、快照超过 3 秒、显式打开目录或 F5 时重建快照。

图片缓存按 RGBA 字节数计费，上限 96 MiB，校验路径、文件大小与修改时间。超过缓存预算的图片可在像素和设备限制内查看，但不会进入缓存。

## 解码与显示

`image` 处理格式识别、解码、EXIF 自动方向和 RGBA 转换，预先检查文件大小、尺寸和分配限额。当前不播放动画，也不提供完整 ICC 显示器转换。

`Viewer` 在主线程创建纹理。旋转和镜像通过纹理坐标完成，避免复制整张图片。鼠标为缩放锚点，原始尺寸按屏幕像素比例校正。

## Windows 集成

Windows 二进制使用 GUI 子系统，诊断参数才连接父终端。`platform.rs` 设置 AppUserModelID，通过 ShellExecute 打开默认应用设置。`build.rs` 嵌入图标和版本资源。

安装器按用户安装，登记 Capabilities、RegisteredApplications、OpenWithProgids、开始菜单和卸载入口。用户在系统设置中选择默认图片应用。

## 修改入口

| 功能 | 位置 |
| --- | --- |
| 格式、方向、限制 | `qview-core/src/decode.rs` |
| 目录、排序、导航 | `qview-core/src/album.rs` |
| 后台任务与缓存 | `qview-core/src/loader.rs` |
| 显示与操作 | `qview-desktop/src/app.rs`、`qview-core/src/view.rs` |
| 系统设置入口 | `qview-desktop/src/platform.rs` |
| 安装和图片关联 | `packaging/windows/qview-plus-plus.iss` |
