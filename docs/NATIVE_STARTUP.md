# qView++ Windows 原生启动优化

## 已实现的变化

0.3.0 将 Windows 默认界面改为 Win32 原生窗口和 GDI 位图绘制。新进程直接创建窗口、显示 CPU 位图，不再建立 OpenGL 上下文、egui 字体图集或 GPU 纹理。图片解码在线程启动后立即进行，与窗口建立并行。

安装后的同机同图 7 次启动对照中，原版窗口进入空闲中位数为 140.13 毫秒，新版为 61.97 毫秒，约快 2.3 倍；旧 Rust 版为 222.14 毫秒。新版首张图片完成绘制并经过 GDI 和 DWM 刷新检查点，中位数为 46.20 毫秒。

这里没有宣称十倍收益，也没有把缓存切图计时当成进程启动时间。当前结果覆盖本机生成的 1200 × 800 PNG，不代表所有格式、机器和大图都以相同比例加速。

## 原版为什么较快

历史源码 `b8b993a` 的 `QVGraphicsView` 使用普通 `QGraphicsView`，没有将视口替换为 `QOpenGLWidget`。Qt 文档说明它默认使用普通 QWidget 视口，OpenGL 是显式可选路径：[QGraphicsView 文档](https://doc.qt.io/qt-6/qgraphicsview.html)。

0.2.0 Rust 版使用 eframe/glow，在 `Viewer::new()` 前要初始化原生窗口和图形上下文，然后同步登记系统中文字体，最后才发出图片加载请求。此前分段计时中，窗口和图形框架建立约占 200 毫秒；小 PNG 解码只需几毫秒。

因此主要问题是所选显示架构及启动顺序，而非 Rust 语言本身慢。0.3.0 采用与静态看图需求更匹配的原生位图显示路径。

## Rust 实现方法

1. **省去 OpenGL 初始化。** `native.rs` 以 Win32 窗口和消息循环作为 Windows 默认界面，GDI `StretchDIBits` 绘制像素。参考 [Windows 位图接口](https://learn.microsoft.com/en-us/windows/win32/gdi/device-independent-bitmaps)。
2. **解码与窗口建立并行。** 加载器在窗口创建前开始工作，结果通过 `PostMessageW` 通知 UI，不借用窗口对象。主线程也检查提前完成的结果，避免丢失唤醒。
3. **减少启动转换。** 默认 Windows 构建不链接 egui 后端；中文文字由系统原生字体绘制，不读取约 19 MB 的中文字体包。首次无变换图片使用连续内存的 RGBA 到 BGRA 转换，并对不透明像素走快速分支。
4. **保留使用能力。** 接回目录浏览、滚轮缩放、拖动、适应、原始尺寸、旋转、镜像、全屏、原生打开对话框、拖放、最近文件和默认应用入口。
5. **兼容已有配置。** 首次运行读取旧 egui 配置中的最近文件、循环和平滑缩放选项，之后保存到 `native-settings.json`。原配置保留。

Windows 可通过 `--features egui-backend` 构建旧后端，再用 `QVIEW_RENDERER=egui` 选择。macOS 和 Linux 默认继续使用 egui。

## 测量结果

环境：Windows 11 x64、Ryzen 7 7840H、Rust GNU 1.100.1，三个程序均为 Release 版本，分别使用各自窗口设置。交替启动原版 qView、新版和已安装的 0.2.0，未清空系统缓存。

| 指标 | 原版 qView | Rust 0.2.0 | Rust 0.3.0 |
| --- | ---: | ---: | ---: |
| 创建进程到窗口输入空闲，中位数 ms | 140.13 | 222.14 | 61.97 |
| 样本数 | 7 | 7 | 7 |
| 首张图绘制及刷新检查点，中位数 ms | 未插桩 | 未插桩 | 46.20 |

`WaitForInputIdle` 衡量窗口消息队列的就绪状态，不等于显示器精确呈现时间。新版首图检查点在 `StretchDIBits`、`GdiFlush` 和 `DwmFlush` 后记录，起点为进入原生后端，未包含此前进程加载工作。两种指标分别记录，不相互替代。参考 [DwmFlush 说明](https://learn.microsoft.com/en-us/windows/win32/dwm/functions)。

原始数据见 [安装后启动记录](performance/native-installed-0.3.json)，可用 [测量脚本](../scripts/measure-startup.py) 重复。窗口空闲对照已经包含进程创建开销，首图检查点包含额外的刷新等待。

安装前使用构建产物测得原版 170.36、旧 Rust 248.98、新版 71.74 毫秒，方向一致；见 [构建产物启动记录](performance/native-startup-0.3.json)。当前 Release 二进制约 2.1 MB，旧版约 8.2 MB。

一个生成的 6000 × 4000、约 12 MB JPEG 在新版完成首图检查点约需 292 毫秒；没有对该样本宣称快于原版。首次解码大图仍受格式和像素数量影响。

## 功能与正确性验证

- 18 项自动测试通过，覆盖解码、目录、缓存、图像方向、位图旋转、透明合成及旧配置迁移。
- 已在独立测试程序中检查 PNG/JPEG 显示、中文路径、首末和左右导航、滚轮缩放、拖动、旋转、镜像、适应和全屏。
- 检查中发现中文输入法会吞掉画布快捷键，已只对无文本输入的画布解除输入法上下文。原生文件对话框保留独立输入法能力。
- Windows 仍使用 GUI 子系统，安装目录、AppId 和默认应用候选项保持兼容。

当前仍是静态图片查看器；GIF/WebP 显示首帧，TIFF 显示首页。完整 ICC、动画、文件编辑等后续功能范围不因本次启动优化改变。

## 代码入口

| 文件 | 职责 |
| --- | --- |
| [main.rs](../rust/crates/qview-desktop/src/main.rs) | Windows 默认原生入口与可选 egui 分支 |
| [native.rs](../rust/crates/qview-desktop/src/native.rs) | Win32 窗口、绘制、菜单、输入、生命周期和设置 |
| [bitmap.rs](../rust/crates/qview-desktop/src/bitmap.rs) | 位图通道转换、透明合成及旋转映射 |
| [Cargo.toml](../rust/crates/qview-desktop/Cargo.toml) | 后端按平台拆分依赖 |

本次本地构建版本为 0.3.0。未重新发布 GitHub Release；本地安装包位于 `artifacts/`。

已升级当前用户的本地安装，安装文件与被测 Release 的 SHA256 一致，安装后的版本和 PNG 解码诊断通过。基本交互已验证，大图连续缩放帧率和其他机器仍需单独测量。
