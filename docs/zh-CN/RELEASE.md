# Zword-CN v1.0.0 · Windows x64

本版基于 [sai2fast/zword v0.2.5](https://github.com/sai2fast/zword/releases/tag/v0.2.5)。社区 GUI 版本独立，命令行、引擎和 MCP 保持上游 0.2.5。

- 新增项目文件清单、分类笔记、搜索、撤销移除和笔记版本回退，保留引擎内的书签与标注。
- 项目报告支持 Markdown、离线 HTML 和内嵌中文字体的 PDF。分享前请核对预览。
- 内嵌 Codex 面板逐段接收回答，可只看当前选区，按文件保存历史。保存默认关闭，启用后选中的代码与问答以明文保存在本机。需要支持隔离会话的 Codex CLI 并已登录。详情见 CODEX.md。
- 新增连接诊断和石墨黑、午夜蓝、纸白主题。中文与英文各 1200 条界面资源。部分引擎诊断、系统窗口和高级面板保留原文。

## 安装与更新

| 文件 | 用途 |
| --- | --- |
| `Zword-CN-v1.0.0-windows-x64.zip` | 首次使用首选，包含 GUI、CLI 和 MCP |
| `Zword-CN-v1.0.0-windows-x64-gui-only.zip` | 已有 0.2.5 引擎的用户 |
| `SHA256SUMS` | 两份 ZIP 的 SHA-256 校验值 |

核验压缩包后完整解压，运行 `zword-gui.exe`。二进制未经代码签名。请保留随附的许可和声明。详见包内 QUICKSTART.md 与 UPSTREAM.md。社区构建与上游独立维护。

完整包解压后可以直接启动，也可从解压目录运行 PowerShell 脚本 `./Install-Zword-CN.ps1` 安装到当前用户目录并创建快捷方式。使用 `-CheckOnly` 只核验文件。升级前先保存工作并关闭旧版，安装脚本将旧安装目录保留为同级的 `Zword-CN.backup-*`，不会替换原版 Zword 或改动 PATH。回退时先退出新版，保留新版目录，恢复原目录名称即可。界面配置与分析库独立于安装目录，升级前建议另行备份。连接诊断里的版本入口可打开 GitHub Releases 手动检查更新。
