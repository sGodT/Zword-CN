# Zword-CN v0.2.0-dev · Windows x64

本地开发预览版，基于 [sai2fast/zword v0.2.5](https://github.com/sai2fast/zword/releases/tag/v0.2.5)。

- 新增内嵌 Codex 侧栏。选中伪代码或反汇编后可直接中文提问、连续追问、解释选区和生成注释。需要已登录的 Codex CLI。
- 自动解释默认关闭。发送时会将预览代码、位置、问题和相关历史交给 Codex。注释可编辑并须人工保存，详见 CODEX.md。
- 首页与设置支持简体中文、English 和跟随系统，语言偏好保存在独立的界面配置中。
- 1,129 条双语资源覆盖菜单、函数列表、伪代码、反汇编、分析状态、会话和设置等界面，内置中文字体。
- 复用本地 Zword MCP 会话。用“询问 AI”复制中文定位提示词后，可粘贴给 Codex。
- 上游引擎、命令行和 MCP 保持 0.2.5。函数名、汇编、伪代码、用户注释和原始返回值保留原文。部分动态诊断信息、系统对话框和高级面板仍可能显示英文。

| 文件 | 用途 |
| --- | --- |
| `Zword-CN-v0.2.0-dev-windows-x64.zip` | 首次使用首选，包含 GUI、CLI 和 MCP |
| `Zword-CN-v0.2.0-dev-windows-x64-gui-only.zip` | 已有 0.2.5 引擎的用户 |
| `SHA256SUMS` | 两份 ZIP 的 SHA-256 校验值 |

核验压缩包后完整解压，运行 `zword-gui.exe`。二进制未经代码签名。请保留随附的许可和声明。详见包内 QUICKSTART.md 与 UPSTREAM.md。社区构建与上游独立维护。
