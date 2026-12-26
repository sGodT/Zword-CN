# 来源、修改与许可

Zword-CN 是独立社区维护的衍生版本。原项目为 [sai2fast/zword](https://github.com/sai2fast/zword)，本版基于 [v0.2.5](https://github.com/sai2fast/zword/tree/913f9cd1616eaf5c0772249135f147866ea02f65)。原作者及贡献者的版权、许可证与声明随源代码保留。上游没有为本分支提供背书或签名。

| 项目 | 本版处理 |
| --- | --- |
| 引擎、CLI、MCP | 保留上游源码和协议，完整包直接使用上游 Windows x64 MSVC 引擎 |
| GUI | 修改语言资源、菜单、视图、设置、字体、图标、身份、定位提示词、内嵌 Codex 面板、打包脚本和测试 |
| 文档 | 中文项目首页、英文简介、使用说明、开发与发布说明。上游首页完整保留为 README.upstream.md |
| 源码许可 | 沿用 Apache License 2.0，全文见 LICENSE。修改的源码文件带有变更标记 |
| 图标 | 社区版新增 zword-cn.svg、PNG 与 ICO，沿用项目许可证。上游图标在源代码中保留 |
| 字体 | Han UI CN Regular 基于 Google Fonts 中的 Noto Sans SC，固定字重 400 并改名。来源、散列和 SIL OFL 1.1 全文见 fonts/README 与 fonts/NotoSC-OFL.txt，源码中位于 gui/assets/fonts |

GUI 构建清单和许可证见 NOTICES.md、THIRD-PARTY-NOTICES.txt、DEPENDENCIES.tsv、COPYRIGHT-library.html 和 fonts 目录。完整包还保留 engine-notices 下的上游许可、第三方声明及原发行包内部清单。原清单涵盖上游发行包的其他文件，核验本社区版压缩包请使用本版同级的 SHA256SUMS。

## 上游引擎校验

来源为 [Zword v0.2.5 的 Windows x64 发行包](https://github.com/sai2fast/zword/releases/download/v0.2.5/zword-v0.2.5-x86_64-pc-windows-msvc.zip)。

```text
4e2518cd4dcf91865cba6732dd13a2447f99c79b7c43e81b143d1ae109327eb6  zword-v0.2.5-x86_64-pc-windows-msvc.zip
0c302f04abba7929da90f4e63d8788fde19b3dcdc54ef9615d955aa617f3364f  zword.exe
0eaaa0a3379e5baab9a78d62dfb33781d5d794d1f7c62c4cba4f1160b8d8936b  zword-mcp.exe
```
