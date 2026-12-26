# Zword-CN 快速入门

Zword-CN 0.2.0-dev 是基于 sai2fast/zword 0.2.5 的非官方中文桌面版，适用于 Windows x64。只处理你有权分析的文件。

## 第一次打开

1. 先用 PowerShell 的 `Get-FileHash -Algorithm SHA256 .\压缩包名.zip` 对照同一版本的 `SHA256SUMS`。二进制没有代码签名。来源或哈希无法确认时请停止运行。
2. 完整解压到一个新文件夹。双击 `zword-gui.exe`。完整包已经带有配套的 `zword-mcp.exe` 和 `zword.exe`，请保留所有许可文件。
3. 首页语言框选择 **简体中文**、**English** 或 **跟随系统**。中文系统区域默认使用简体中文。打开文件后也能从 **文件 → 设置 → 外观 → 语言** 切换，点击 **应用**，无须重启引擎。
4. 按 Ctrl+O 选择自己的程序或目标文件，也可拖到窗口里。左栏选择函数，中间阅读伪代码，右栏核对反汇编和原始字节。菜单中的 **分析** 可进一步处理当前文件。伪代码属于推断，部分索引可能遗漏结果。
5. 如果只下载了 GUI 版，在 **文件 → 设置** 指定上游 0.2.5 的 `zword-mcp.exe`，或放在同一目录并保留原有声明。GUI 版也会查找 PATH 中的引擎。

## 直接用内嵌面板提问

打开文件后点击顶部 **Codex**，选择伪代码或汇编。核对预览后输入问题，按 Ctrl+Enter。勾选 **自动解释** 可让选区停留一秒后自动发送。点击 **生成注释 → 填入标注 → 保存** 可以记录中文说明。使用本机已登录的 Codex，选区、问题及相关对话会发给模型服务。详见同目录的 CODEX.md。

## 与外部 Codex 共用会话（可选）

已经配置 Zword MCP 的电脑可以直接复用。让 Codex 先在同一个对话中读取你允许的样例，再在 Zword-CN 里选 **文件 → 连接智能体会话**，找到对应会话。连接后让 Codex 定位到某个函数，然后从 GUI 选择几行，点 **询问 AI**，把剪贴板里的会话、文件标识和坐标粘贴回该对话。此按钮只复制提示词，不会自动发送文件或调用模型。

首次配置可在 Codex 用户配置 `%USERPROFILE%\.codex\config.toml` 合并下面这一段，按实际安装位置替换全部路径。先准备专用样例目录，分析库选择当前用户独占的目录。已有 `[mcp_servers.zword]` 时编辑原段，避免重复声明。

```toml
[mcp_servers.zword]
command = 'D:\Tools\Zword-CN\zword-mcp.exe'
args = ['--store', 'C:\Users\YOUR_NAME\AppData\Local\zword\store', '--import-root', 'D:\ZwordSamples', '--tools', 'compact']

[mcp_servers.zword.env]
ZWORD_STATE_DIR = 'C:\Users\YOUR_NAME\AppData\Local\zword'
```

重新加载 Codex 后，在新对话中验证能否列出 Zword 工具。MCP 从指定样例目录读取相对路径。状态目录应与 GUI 一致，Windows 默认值为 `%LOCALAPPDATA%\zword`。选择连接会话时保持 Codex 对话有效。若有多个 GUI 版本，请明确指定本版 exe 的绝对路径。

```powershell
.\zword-gui.exe --attach <会话ID>
```

将上面的占位符连同尖括号一起替换为当前会话 ID。若未找到会话，先核对 Windows 账户、状态目录和会话是否仍在运行。隐藏的私有会话不会出现在普通发现列表中。避免把日志、会话标识、样例或本机路径贴到公开 Issue。

## 配置与卸载

- 界面和工作区默认位于 `%APPDATA%\zword-cn\data`，导入暂存位于 `%LOCALAPPDATA%\zword-cn\imports`。指定 `--profile` 时请使用独立的绝对目录。`ZWORD_GUI_PROFILE_DIR` 环境变量也会覆盖默认目录。
- 默认分析库为 `%LOCALAPPDATA%\zword\store`。使用相同分析库的客户端可能看到相同的注释和修改。需要隔离时在设置里另选分析库，或启动时指定 `--store`。
- 跟随系统时，`ZWORD_CN_LANG=zh-CN` 或 `en-US` 可临时指定语言。已手动选择的语言优先。
- 退出程序后可以移除解压目录和自行创建的快捷方式。保留仍供原版或 Codex 使用的引擎、状态目录和分析库。
