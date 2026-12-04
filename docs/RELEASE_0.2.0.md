# qView++ 0.2.0 发布记录

## 本次变化

- Windows 使用 GUI 子系统，正常启动没有额外终端窗口。
- 统一 qView++ 名称、图标、版本资源和 AppUserModelID。
- 提供按用户安装的安装包和便携 ZIP。
- 注册 11 种图片扩展名的默认应用候选项和“打开方式”。
- 在 Settings 内增加默认图片应用设置入口。
- 删除当前源码树中的 Qt C++ 代码、翻译、资源和构建部署脚本。
- 保留 GPL 许可证、来源说明及原始 Git 历史。

## 本机验证

2026 年 12 月 4 日，Windows 11 x64，Rust GNU 1.100.1 和 MinGW：

| 检查 | 结果 |
| --- | --- |
| 核心测试 | 14 项通过 |
| Clippy 和格式 | 通过 |
| Release 构建和 Inno Setup 编译 | 通过 |
| PE 子系统 | 值为 2，即 Windows GUI |
| 图标与版本资源 | ProductName 为 qView++，版本 0.2.0 |
| 隔离目录试安装 | 程序、格式能力和卸载入口存在 |
| 试卸载 | 应用注册键与自有 ProgID 清除 |
| 当前用户正式安装 | 安装到 `%LOCALAPPDATA%\Programs\qViewPlusPlus` |
| 安装文件校验 | 与 Release 构建 SHA256 一致 |
| 默认应用保护 | 11 个扩展名的现有 UserChoice 未改变 |
| 安装后诊断 | 版本输出和 PNG 解码通过 |
| 文档本地链接 | 通过 |

安装包约 4.7 MB，便携 ZIP 约 4.1 MB。正式产物以 `SHA256SUMS.txt` 校验。

默认图片应用仍需用户在 Windows 设置中选择；安装器仅登记候选项。此版本没有代码签名，未完成其他机器及平台的完整 UI 验收。

## 功能范围

当前提供静态看图。GIF、WebP 为首帧，TIFF 为首页。动画播放、完整 ICC、多窗口及文件编辑操作尚未提供。
