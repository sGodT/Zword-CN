<p align="center">
  <img src="gui/assets/zword-cn.png" alt="Zword-CN" width="96">
</p>

<h1 align="center">Zword-CN</h1>
<p align="center">Windows x64 中文桌面社区版 · v0.2.0-dev · 基于 Zword 0.2.5</p>
<p align="center"><a href="README_EN.md">English</a> · <a href="docs/zh-CN/QUICKSTART.md">快速上手</a> · <a href="docs/zh-CN/DEVELOPMENT.md">参与开发</a> · <a href="README.upstream.md">上游原文</a></p>

Zword-CN 在 [sai2fast/zword](https://github.com/sai2fast/zword) 的基础上修改桌面界面，提供简体中文、English 和跟随系统三种语言选项。在同一个窗口里选择函数、阅读伪代码、对照反汇编，也可以把当前位置交给 Codex 继续解释。项目由社区独立维护。

![中文界面显示加七示例、函数列表、伪代码和实际指令](docs/zh-CN/cn-main.png)

## 内嵌 Codex 对话

打开一个文件，点工具栏的 **Codex**，在主伪代码或反汇编窗格选中代码。右侧可以直接中文提问、开启自动解释和预览注释。点击 **填入标注** 后核对内容，确认保存才会写入分析库。使用本机已登录的 Codex CLI。选区、问题和相关对话会发送给模型服务，自动解释默认关闭。详见[对话面板使用指南](docs/zh-CN/CODEX.md)。

![选中代码后提问并生成中文注释](docs/zh-CN/codex-chat.png)

## 从打开文件到询问 Codex

1. **选择安装包。** 首次使用选择完整包 `Zword-CN-v0.2.0-dev-windows-x64.zip`。已有 0.2.5 引擎时可选 `-gui-only.zip`。核对 `SHA256SUMS` 后解压，双击 `zword-gui.exe`。二进制未经代码签名。可在本仓库的 Releases 页面查看已公开的版本，或[从源码构建](docs/zh-CN/DEVELOPMENT.md)。
2. **切换语言。** 在首页下拉框选择简体中文，或通过 **文件 → 设置 → 外观 → 语言** 更改。程序会记住选择。默认界面配置与原版分开，使用同一分析库时双方仍可看到已保存的分析结果。
3. **查看代码。** 用 Ctrl+O 打开获授权的样例。选择左侧函数，对照中间的伪代码与右侧原始指令。上图中的 `add_seven` 保留英文符号，右侧可以核对加七操作。
4. **连接外部 Codex 会话（可选）。** 配置 Zword MCP 后，在 **文件 → 连接智能体会话** 选择当前会话。选中代码，点击 **询问 AI**，检查并把定位提示词粘贴到同一对话。详见[配置示例](docs/zh-CN/QUICKSTART.md)。

<details>
<summary>查看首页和语言选择器</summary>

![Zword-CN 启动页](docs/zh-CN/cn-home.png)

</details>

## 当前范围

两份语言文件各含 1,129 个条目，主要覆盖菜单、导航、函数列表、伪代码与反汇编面板、设置和智能体会话。内置中文回退字体，支持显示中文路径。函数名、指令、伪代码、用户注释和 MCP 字段保留原文。部分动态诊断、系统对话框和高级视图仍可能出现英文。

| 位置 | 内容 |
| --- | --- |
| [本次变更](docs/zh-CN/RELEASE.md) | 首版功能、下载文件和限制 |
| [英文资源](gui/locales/en-US.json) · [中文资源](gui/locales/zh-CN.json) | 翻译与占位符 |
| [开发说明](docs/zh-CN/DEVELOPMENT.md) | 编译、测试、打包、上游同步与贡献 |
| [上游与修改说明](docs/zh-CN/UPSTREAM.md) | 基线提交、引擎散列和许可 |

项目沿用 [Apache-2.0](LICENSE)。原版文档与版权声明保留，字体及第三方库按各自许可分发。参见 [GUI 许可清单](gui/NOTICES.md)。提交反馈前请隐藏本机路径、会话信息和样例内容。
