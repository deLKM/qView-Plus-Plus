# qView++ Windows 安装与默认图片应用

## 安装

运行本地 `artifacts/qView-Plus-Plus-0.3.0-windows-x64-setup.exe` 可安装本次原生绘制优化版。在线版本见 [GitHub Releases](https://github.com/deLKM/qView-Plus-Plus/releases)，请核对版本标签。安装程序按当前用户安装，无需管理员权限。

默认位置为 `%LOCALAPPDATA%\Programs\qViewPlusPlus`。安装后可从开始菜单打开 qView++，也可以在“设置 → 应用 → 已安装的应用”中查找和卸载。升级时运行新版安装包即可。

便携压缩包适合直接运行；它不会自动登记默认应用、开始菜单或卸载入口。要与系统集成，请使用安装包。

## 设为默认图片应用

1. 安装 qView++。
2. 在程序的 `Settings` 中点击 `Set default image app...`。
3. Windows 打开“默认应用”设置后选择 qView++，将需要的图片扩展名关联到它。

也可以手动进入“设置 → 应用 → 默认应用”，搜索 qView++；或右键图片，选择“打开方式 → 选择其他应用 → qView++ → 始终”。Windows 的具体按钮名称可能随版本不同。

安装包注册 PNG、JPG、JPEG、JPE、JFIF、BMP、GIF、WebP、TIF、TIFF 和 ICO。GIF、WebP 和 TIFF 当前仅显示首帧或首页。

Windows 要求默认应用由用户选择。安装包仅登记支持的格式，不修改受保护的 UserChoice，不静默替换现有默认应用。参考 [Microsoft 默认应用设置接口](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-default-apps-settings)。

## 启动时没有终端窗口

Windows 版本使用 GUI 子系统，双击程序、开始菜单启动和双击关联图片均不会额外创建终端。`--help`、`--version` 和 `--check` 诊断命令会尝试连接已有的父终端。

## 卸载与设置

从“已安装的应用”卸载 qView++，会移除程序、开始菜单快捷方式和它登记的关联候选项。不会删除你的图片，也不会删除其他应用的关联。

程序设置和最近文件保留在当前用户的应用数据目录中。卸载后如原默认图片应用未自动恢复，可在 Windows 默认应用设置中重新选择。

## 从源码打包

0.3.0 原生界面将设置存入 `%APPDATA%\qView++\native-settings.json`。首次运行会读取旧 egui 配置中的最近文件、循环及平滑缩放选项，旧配置文件保留。

需要 Rust 1.92 或以上、匹配的 Windows 编译工具链、Python 3，以及 Inno Setup 6 或 7。

```powershell
./scripts/build-windows.ps1
# 本机使用 GNU Rust 与 MinGW 时：
./scripts/build-windows.ps1 -Toolchain stable-x86_64-pc-windows-gnu
```

输出在 `artifacts/`：安装包、便携包、第三方声明和 SHA256 校验记录。构建脚本不会上传产物。
