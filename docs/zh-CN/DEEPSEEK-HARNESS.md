# 用 DeepSeek Harness 连接 Zword-CN

适用于 Windows x64。本文用 DeepSeek Harness（简称 DSH）0.4.0-rc.2、Zword-CN 5.0.0 / 5.1.0 和 zword-mcp 0.2.5 验证。练习只读取自己编译的加七样例，无需运行目标文件。

| 你需要的效果 | 选哪条路径 | 在哪边提问 |
| --- | --- | --- |
| 在 Harness 中查看函数列表，读懂 `add_seven`，在 Zword-CN 对照结果 | [Harness 通过 MCP 使用 Zword](#准备练习文件) | Harness 的对话框 |
| 在 Zword-CN 里框选代码，让 DeepSeek 解释或生成注释 | [内嵌面板直连 DeepSeek API](#内嵌面板直连-deepseek-api) | Zword-CN 的 **Codex** 面板 |

第一种方式由 Harness 启动完整安装包里的 `zword-mcp.exe`，Zword-CN 桌面窗口可以加入这个会话。第二种方式由 Zword-CN 直接请求模型接口。**Harness 的登录状态不会自动传给 Zword-CN 的 DeepSeek API 选项。** 两条路径可以独立使用。

## 准备练习文件

1. 确认 Zword-CN 已安装完整包并能正常打开。只下载 GUI 包的用户需要另备配套的 `zword-mcp.exe`。使用下文的 Web 路径时，先在 PowerShell 执行 `dsh.cmd --version` 确认命令可用。
2. 解压离线练习包，在 **examples** 文件夹打开 PowerShell。该文件夹应有 `zword-handbook-demo.o` 和 [zword-dsh.patch.yml](examples/zword-dsh.patch.yml)。从 GitHub 下载源码的用户可在 `docs\zh-CN\examples` 下使用 GCC 编译[练习源码](examples/zword-demo.c)。

```powershell
gcc -O2 -c .\zword-demo.c -o .\zword-handbook-demo.o
```

已有目标文件时跳过编译。下面的命令按当前用户的默认安装位置准备专用目录，只在目标文件不存在时复制。请在同一个 PowerShell 窗口完成后续步骤。

```powershell
$base = Join-Path $env:LOCALAPPDATA 'zword-cn\dsh-guide'
$root = Join-Path $base 'samples'
$exe = Join-Path $env:LOCALAPPDATA 'Programs\Zword-CN\zword-mcp.exe'
if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw "找不到 $exe，请先确认完整安装路径" }
if (!(Test-Path -LiteralPath '.\zword-handbook-demo.o' -PathType Leaf)) { throw '请先准备练习目标文件' }
if (!(Test-Path -LiteralPath $root)) { New-Item -ItemType Directory -Path $root | Out-Null }
$dest = Join-Path $root 'zword-handbook-demo.o'
if (!(Test-Path -LiteralPath $dest)) { Copy-Item -LiteralPath '.\zword-handbook-demo.o' -Destination $dest }
Get-ChildItem -LiteralPath $root -Force
"Command = $exe"
"Store   = $base\store"
"Root    = $root"
"State   = $env:LOCALAPPDATA\zword"
```

**检查目录清单。** 导入目录中的文件都可能被该服务读取。练习目录只应放自己的目标文件，避免使用桌面、下载目录或用户主目录。示例使用单独的分析库，保持日常项目数据分开。若使用便携版，请在上面以及生成的 YAML 中都改用实际的 MCP 程序路径。

## 方式一　在 Harness 桌面端添加服务

在 Harness 设置中查找 **MCP** 或 **MCP 服务器**。如果当前版本提供添加入口，选择本地 **stdio** 类型。不同版本的名称可能略有变化。没有入口时直接按下一节使用 Web 方式，两个入口选一个即可。

| 字段 | 填写内容 |
| --- | --- |
| 服务名 / serverName | `zword`，同一个配置中保持唯一 |
| 传输 / transport | `stdio` |
| 命令 / command | 上一步打印的 Command 完整路径，结尾是 `zword-mcp.exe`，不要选择 `zword-gui.exe` |
| 参数 / args | 按下表顺序填入 6 个独立字符串 |
| 环境变量 / env | 名称为 `ZWORD_STATE_DIR`，值填上一步的 State 完整路径 |
| 工作目录 / cwd | 可选。使用绝对路径时可以留空 |

| 参数位置 | 内容 |
| --- | --- |
| 1 | `--store` |
| 2 | 上一步输出的 Store 路径 |
| 3 | `--import-root` |
| 4 | 上一步输出的 Root 路径 |
| 5 | `--tools` |
| 6 | `compact` |

逐项输入时，带空格的路径也只填一项。只复制等号右侧的实际路径，不要在字段中填 `$env:LOCALAPPDATA`。MCP 服务本身不需要 DeepSeek 的 API 密钥。保存、启用，再检查连接状态。工具加载完成后新建对话。

桌面配置由 Electron 管理。安装版的 `dsh.cmd --profile desktop` 会拒绝从命令行管理桌面配置。下面的 Web 配置单独生效，不会给已打开的桌面窗口增加服务。详见 [Harness 官方 MCP 管理器说明](https://github.com/deepseek-ai/deepseek-harness/blob/master/packages/mcp/mcp-manager/README.md)。

## 方式二　从 PowerShell 启动 Harness Web

这条路径在本机实测过。它使用 `--patch` 为本次启动添加一项服务，保留已有服务器清单。先阅读 [YAML 模板](examples/zword-dsh.patch.yml)，确认命令仅启动预期的本机程序。已有同名服务时避免重复添加。

### 用 5.1 的 MCP 中心导出

打开 [MCP 中心](MCP.md)，运行本机自检，选择 **客户端配置 → DeepSeek Harness Web · YAML**。选择上面准备的样本目录，确认路径后将文件导出为 `zword.yml`。在保存该文件的文件夹打开 PowerShell，执行 `$patch = (Resolve-Path -LiteralPath '.\zword.yml').Path`，然后直接跳到[启动与停用](#启动与停用)。下次使用时同样指向自己保存的文件。下面的模板方式可以跳过。

### 生成本机配置

```powershell
$template = Get-Content -LiteralPath '.\zword-dsh.patch.yml' -Encoding UTF8 -Raw
$patch = Join-Path $base 'zword.local.yml'
if (Test-Path -LiteralPath $patch) { throw "文件已存在，请先检查 $patch，不要覆盖已有配置" }
$yaml = $template.Replace('__LOCALAPPDATA__', $env:LOCALAPPDATA.Replace("'", "''"))
[IO.File]::WriteAllText($patch, $yaml, [Text.UTF8Encoding]::new($false))
Get-Content -LiteralPath $patch -Encoding UTF8
```

核对生成文件中的命令和三个目录。模板里的 `__LOCALAPPDATA__` 应已替换为真实路径。如果自定义了 Zword 的状态目录，请把 YAML 里的 `ZWORD_STATE_DIR` 改为 GUI 实际使用的同一目录。

### 启动与停用

```powershell
dsh.cmd --profile web --patch "$patch" --host 127.0.0.1 --port 0 --no-open
```

- 等待终端显示本机访问地址，在浏览器打开该地址。端口 0 表示自动分配可用端口。只在本机打开，勿分享完整启动链接或终端日志。
- 保持终端运行。使用 Harness 自己的模型设置，等 MCP 工具加载后新建对话。此时到下节验证。
- 结束时先保存工作，在该终端按 **Ctrl + C**。下次普通启动时不传 `--patch` 即可停用这份临时配置。下次需要继续使用时，可在新终端直接执行下面的命令。

```powershell
$patch = Join-Path $env:LOCALAPPDATA 'zword-cn\dsh-guide\zword.local.yml'
dsh.cmd --profile web --patch "$patch" --host 127.0.0.1 --port 0 --no-open
```

## 在 Harness 验证工具

在 Harness 里检查服务名和工具列表。以 `zword` 为服务名时，工具通常以 `mcp__zword__` 开头。服务刚启动时工具发现可能尚未完成，等加载结束后再新建对话。见 [Harness 官方中文 MCP 示例](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/user/guide/mcp-memory.zh.md)。

复制下面这段练习问题。根据实际权限提示逐次核对，只允许读这个样例所需的操作。

```text
请只用 zword 这台 MCP 服务，读取导入目录下的 zword-handbook-demo.o。
1. 用 import_artifact 导入，告诉我识别到的文件类型。
2. 用 list_functions 列出当前索引中的函数名、地址和大小。
3. 用 decompile 读取 name 为 add_seven 的伪代码。
4. 用中文说明输入 5 时的返回值，区分实际结果和推断出的类型。
不要运行目标文件，不修改标注。如果工具不可用，请说明停在哪一步，不要猜结果。
```

| 检查点 | 离线练习包中样例的结果 |
| --- | --- |
| 导入 | 类型为 `coff_object`，文件大小为 678 字节 |
| 列出函数 | 能看到 `add_seven`，本例地址为 `0x10001000`，大小为 4 字节 |
| 读取伪代码 | 返回表达式包含 `+ 7`，输入 5 时得到 12 |
| 核对来源 | 查看 Harness 的工具调用记录，检查文件名、参数和返回内容。只有一段自然语言回答时，不能确认工具真的被调用 |

自己编译的目标文件可能具有不同大小、寄存器与地址。若要核对传参，三个工具可分别使用以下对象。文件名相对于导入目录，无需把电脑上的整个绝对路径写进对话。

| 工具 | 参数示例 |
| --- | --- |
| `mcp__zword__import_artifact` | `{"path":"zword-handbook-demo.o"}` |
| `mcp__zword__list_functions` | `{"path":"zword-handbook-demo.o"}` |
| `mcp__zword__decompile` | `{"path":"zword-handbook-demo.o","name":"add_seven"}` |

**工具范围。** `compact` 会缩短首批展示的工具列表，同时保留发现与调用其他工具的能力。它无法强制只读。请在 Harness 中复核调用权限，只处理获准分享的资料。模型可能收到 MCP 返回的文件名、符号、伪代码等内容。

## 在 Zword-CN 打开同一会话

1. 保持 Harness 和它启动的 MCP 服务运行，先在 Harness 完成样例导入。
2. 打开 Zword-CN。首页有 **活动会话** 时选择对应条目，或在 **文件 → 连接智能体会话** 中选择该会话。找不到时先刷新，再确认两个程序使用相同的 Windows 账户和状态目录。
3. 对照函数列表中的 `add_seven`，选择中间的返回语句，并检查右侧反汇编。下图是同一练习文件的工作台参考图，实际会话的窗口标题和状态栏可能不同。

![Zword-CN 中的加七函数、返回表达式与反汇编](cn-v5-exercise.png)

4. 想让 Harness 继续解释当前代码时，在 GUI 点 **询问 AI**。先检查剪贴板内容，再粘贴到刚才的 Harness 对话，补上具体问题。此按钮只复制定位提示，不会自动发送。请勿把包含会话标识和本机目录的提示贴到公开渠道。
5. 如果只想在本地对照代码，也可以按 **Ctrl + O** 打开同一文件。独立打开文件时，窗口与 Harness 可能使用不同分析库，当前选区也不会自动同步。

连接的是 Zword 服务会话。Harness 对话记录、模型配置和费用不会随之导入 GUI。关闭附加窗口后，服务仍由 Harness 管理。

## 内嵌面板直连 DeepSeek API

如果只是要在 Zword-CN 里用 DeepSeek 解释选区，可以跳过上面的 Harness 配置。

1. 确保启动 Zword-CN 的进程能读取 `DEEPSEEK_API_KEY`。已有 Harness 登录并不代表该变量存在。配置后完全退出再启动 Zword-CN。不要把密钥写进项目、YAML 模板、聊天或截图。
2. 打开文件，点顶部 **Codex → 模型 → DeepSeek API**，输入账号当前可用的 **模型标识**。启用 **仅使用本机模型** 时，面板会隐藏云端服务。仅在允许发送该资料时更改这一设置。
3. 点 **测试连接（不发送代码）**。这个测试仍会发出一次固定的 API 请求，可能计费。测试成功后选择练习文件中的返回语句，确认预览内容再点 **解释选区**。
4. 点 **生成注释 → 填入标注**，核对位置与文字后再保存。若希望让 Harness 直接参与对话，回到 Harness 的对话框提问。

可在 PowerShell 用下面一行检查当前终端能否看到密钥，输出只有 True 或 False。它不会检查余额、模型权限或另一个已打开进程的环境。

```powershell
![string]::IsNullOrWhiteSpace($env:DEEPSEEK_API_KEY)
```

## 故障排查

| 现象 | 先检查什么 |
| --- | --- |
| 找不到 `dsh.cmd` | 确认安装了 Harness 的 CLI 并重新打开 PowerShell。桌面端有 MCP 管理入口时也可直接按表格配置 |
| 看到 `desktop is managed exclusively` 一类提示 | 换用桌面设置，或者明确选择 `--profile web`。两者是独立配置 |
| MCP 服务启动失败 | 核对选择的是 `zword-mcp.exe`。确认命令和参数分开、路径存在、引号没有作为参数值传入，且当前用户可以访问对应目录 |
| 服务在线却没有工具 | 确认在实际启动的 Harness 窗口查看，等待工具发现后新建对话。排查同名服务或工具权限 |
| 找不到练习文件 | 在上面打印的 Root 目录检查文件名。导入参数只填 `zword-handbook-demo.o`，避免重复加 `samples` |
| 返回 `unknown_argument` | 本例的 `decompile` 按名称定位使用 `name` 字段，传 `function` 会报错 |
| 能调用三个工具，GUI 却连不上 | 核对 `--tools compact`、账户和 `ZWORD_STATE_DIR`。只列出练习用的三个工具会缺少 GUI 建立会话所需的调用。避免使用 `--no-local-session` |
| 已连接但看不到文件 | 先检查 Harness 的导入结果和 GUI 选中的会话。退出其他测试会话后再刷新，不要将空会话与导入过文件的会话混淆 |
| GUI 的模型测试报错，Harness 仍能回答 | 两套模型配置分别检查。GUI 直连需要可用的 API 密钥和模型标识，MCP 联动不需要设置 GUI 的 API 密钥 |

## 验证范围

在隔离的 Windows 测试目录，使用 Harness Web 临时配置启动 Zword MCP，并核对 Zword-CN 加入后同一会话同时存在 agent 和 gui 两个客户端。另用独立的本机 MCP 客户端验证上表三个调用及其结果。未使用个人账号发起在线模型请求，未逐项操作桌面端的添加服务界面。

相关资料：[图文使用手册](USER-GUIDE.md) · [代码助手与模型配置](CODEX.md) · [快速入门](QUICKSTART.md) · [DeepSeek Harness MCP 管理器](https://github.com/deepseek-ai/deepseek-harness/blob/master/packages/mcp/mcp-manager/README.md)
