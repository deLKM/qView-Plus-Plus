# qView++ 构建说明

工作区为 `rust/Cargo.toml`，最低 Rust 版本为 1.92，依赖由 `Cargo.lock` 锁定。程序不依赖 Qt、CMake 或 WebView。

## 平台依赖

- Windows MSVC：Visual Studio C++ Build Tools 和 Windows SDK。
- Windows GNU：Rust GNU 工具链及 MinGW，确保 `gcc`、`windres`、`ar` 位于 `PATH`。
- macOS：Xcode Command Line Tools。
- Linux：CI 使用 `pkg-config libxkbcommon-dev libwayland-dev libgl1-mesa-dev libdbus-1-dev`。

`winresource` 为 Windows 嵌入图标和版本信息：MSVC 使用 `rc.exe`，GNU 使用 `windres`。

Windows 默认构建为原生 Win32/GDI 后端，不包含 egui/OpenGL。macOS 和 Linux 默认仍构建 egui 界面。

## 开发检查

从仓库根目录运行：

```powershell
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo test --locked --manifest-path rust/Cargo.toml --workspace
cargo clippy --locked --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
cargo build --locked --manifest-path rust/Cargo.toml --release -p qview-desktop
```

输出为 `rust/target/release/qview-plus-plus.exe`，其他平台不带 `.exe`。本机 GNU 环境在 `cargo` 后加入 `+stable-x86_64-pc-windows-gnu`，并把 MinGW 的 `bin` 加入 `PATH`。

Windows 如需保留旧 egui 后端，构建时加 `--features egui-backend`，运行时设置 `QVIEW_RENDERER=egui`；常规 Windows 安装包使用原生后端。

## Windows 发布包

另需 Python 3 和 Inno Setup 6 或 7：

```powershell
./scripts/build-windows.ps1
./scripts/build-windows.ps1 -Toolchain stable-x86_64-pc-windows-gnu -IsccPath 'C:/path/to/ISCC.exe'
```

输出在 `artifacts/`：安装包、便携 ZIP、第三方声明和 SHA256。产物不会提交到 Git，可上传到 GitHub Release。

打包脚本支持 `CARGO_TARGET_DIR`，会从 Cargo 元数据读取实际产物位置。

用户操作见 [Windows 安装说明](WINDOWS_INSTALL.md)。
