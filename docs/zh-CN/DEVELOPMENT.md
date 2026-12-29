# 开发与验证

## 代码位置

项目清单、笔记和本机诊断在 gui/src/app/desk.rs 及其子模块中。PDF 导出复用内嵌字体和锁定的 ttf-parser。聊天历史和流式事件分别在 gui/src/tab/codex/history.rs 与 client.rs。Windows 安装脚本随完整包分发，使用 -CheckOnly 可仅校验解压内容。

Codex 面板由 gui/src/tab/codex.rs 管理选区、请求与草稿，codex/client.rs 调用本机 CLI，codex/panel.rs 负责界面。自动化单元测试使用内存样例，不请求在线模型。验证真实会话时只使用授权的练习片段，检查停止、跨选区隔离和确认保存。

| 路径 | 职责 |
| --- | --- |
| `gui/src/i18n.rs` | 语言选择、系统检测、按原文回退、一次性占位符替换、资源测试 |
| `gui/locales/en-US.json` 与 `zh-CN.json` | 相同键名，英文原文唯一。构建时嵌入，编辑后重新编译 |
| `gui/src/model.rs` 与 `gui/src/views/settings.rs` | 保存语言和应用设置 |
| `gui/src/theme/fonts.rs` | 比例字体与等宽字体的中文回退 |
| `gui/src/tab/input.rs` | 复制只含已校验会话标识、文件标识与位置的提示词 |
| `gui/scripts/notices.rs` 与 `package_cn.py` | 提取实际依赖声明、核验字体与二进制、生成两套 ZIP 和完整安装程序 |

新增译文时在两份 JSON 中加入同一个稳定键名。只将界面自身定义的字符串传给 `crate::i18n::tr`。动态内容传给 `render`，使用具名占位符。禁止将翻译用作命令 ID、会话字段、快捷键定义或二进制数据。缺少译文时显示英文。尽量只修改 GUI 工作区，避免在同步上游时改动引擎。

## 在 Windows x64 上构建

Windows 安装程序使用系统 .NET Framework 4.x 的 64 位 csc.exe 编译 gui/scripts/Setup.cs，内嵌完整包并在构建后执行 --check-only。

使用 Rust GNU 1.101.0、MinGW-w64 工具（含 windres、dlltool、gcc、strip）和 Python 3.10 以上版本。先将工具加入当前终端 PATH。以下命令在仓库根目录的 PowerShell 运行。使用独立工具链，保留上游引擎工具链配置。

```powershell
$env:RUSTUP_TOOLCHAIN = '1.101.0-x86_64-pc-windows-gnu'
rustup toolchain install $env:RUSTUP_TOOLCHAIN --profile minimal --component rustfmt,rust-docs
Set-Location gui
$gui = (Get-Location).Path
$env:CARGO_ENCODED_RUSTFLAGS = @("-Clink-self-contained=yes","--remap-path-prefix=$gui=/src/gui","--remap-path-prefix=$env:USERPROFILE=/build") -join [char]31
cargo fetch --locked
cargo fmt --all --check
cargo test --locked --offline --release
cargo test --locked --offline --release --features qa
cargo build --locked --offline --release --bin zword-gui
```

带有 `qa` 的构建仅供测试。常规测试默认跳过需要真实引擎和指定输入的用例。引擎测试与平台细节见 [原有开发文档](../../gui/DEVELOPMENT.md)，本版 GUI 默认目录名改为 `zword-cn`。

## 生成发行包

在上一步的 gui 目录继续。下列命令创建新目录，第二个脚本从上游下载固定版本并校验，或通过 `--engine` 指向完整解压的官方 Windows x64 引擎目录。两个脚本都拒绝覆盖已有输出。

```powershell
$dest = Join-Path $env:TEMP ("Zword-CN-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $dest | Out-Null
cargo run --locked --offline --release --example notices -- "$dest\gui"
python scripts/package_cn.py --gui "$dest\gui" --out "$dest\release"
Get-Content "$dest\release\SHA256SUMS"
```

手动发布前检查中文路径、语言切换、打开样例、代码文本和 Codex 会话定位。请将安装程序、两份压缩包和校验文件一起放到草稿，检查来源、版本号和未签名提示。仓库自带的上游发布流程面向上游引擎，社区版本使用 `cn-v5.1.0` 一类的标签。社区工作流只生成构建产物，不自动发布。

## 签名与验收

Windows 构建可使用证书存储中的代码签名证书。将 Windows SDK 的 signtool.exe 加入构建进程 PATH，设置 `ZWORD_CN_SIGN_CERT` 为证书指纹，按需设置 `ZWORD_CN_TIMESTAMP_URL` 为 HTTPS 时间戳服务。使用 `ZWORD_CN_REQUIRE_SIGNATURE=1` 强制缺失证书时中止。签名发生在 GUI 去符号后和安装程序编译后，校验通过后再生成 SHA-256 清单。默认不签名，请在发布说明中保留真实的签名状态。

日常测试跳过在线调用。本机登录后，可在 gui 目录运行 `cargo test --release --locked --lib live_codex_connection -- --ignored`，只发送固定连通性问题。使用自有示例分别验收安装版和便携版，检查旧目录回退、配置、中文显示和 MCP。

## v5.1 MCP 回归

- `gui/src/app/desk/hub.rs` 负责自检、工具清单和会话，`hub/config.rs` 负责三种格式及防覆盖导出。`gui/src/mcp/client.rs` 的临时自检单独选择 compact 模式，常规 GUI 仍使用完整工具集。
- 在 gui 目录运行 `cargo test --locked --lib app::desk::hub`。手动集成测试先将 `ZCN_PROBE_ENGINE` 指向可信的 0.2.5 服务端，将 `ZCN_EXPORT_DIR` 指向空测试目录，再运行 `cargo test --locked --lib live_mcp_setup -- --ignored --nocapture`。核对三份文件中的中文路径、分离参数和状态目录。请勿提交测试输出。
- 分别检查引擎缺失、私密模式、同名导出、已存在分析库和中文目录。外部会话验收请参考 [MCP 中心](MCP.md)。

## v5 回归

使用指向合成文本 PDF 的 ZCN_PDF_SAMPLE 环境变量和快速入门中的可选环境，单独执行 pdf_local_sample 忽略测试，PDF 应包含 Local sample。常规测试使用内存向量表，检查同义词召回、不变分段复用、损坏备份拒绝、旧项目标识迁移与失败请求保留。桌面和命令行引擎独立发布，本版引擎和 MCP 锁定 0.2.5。

## v4 回归

- `gui/src/tab/codex/history.rs` 管理按项目存储的记录与加密写入线程。测试覆盖跨项目、冲突、草稿和未更改对象复用。
- `library.rs` 管理文本索引，`flow.rs` 管理批量队列和交叉复核。使用 `python scripts/test_model_flow.py` 配合编译好的 GUI 单元测试文件，两个本机测试响应器只返回合成文本，验证三次请求的顺序与数据边界。
- 对比上一个发行包的引擎哈希，分别用新旧工作区打开同一自有样例，检查函数索引、伪代码、界面恢复与模型来源。更换引擎需要同步更新安装程序、打包脚本及协议测试。
- 安装程序 `--check-only` 在临时目录执行模拟恢复。实际升级后用 `--check-backup` 验证可回退，再检查快捷方式与配置一致性。

## 贡献和同步

以 `cn/main` 为稳定分支，`cn/dev` 集成功能，主题分支使用 `feature/` 前缀。候选版与正式版分开标识，验收前保留为草稿。

- 反馈翻译问题时提供菜单路径、屏幕缩放比例、当前文案及预期文案。截图请遮盖私有路径、会话信息和样例数据。涉及敏感信息时不要在公开 Issue 上传文件。
- 将原仓库保存为 `upstream`，社区仓库保存为 `origin`。社区开发使用 `cn/main`。先在临时分支合并新的上游标签，逐项核对 GUI 变化、协议版本、引擎校验值、字体记录和第三方许可，测试完成后再并入社区分支。
- 上游 0.2.5 的原版首页和开发资料保留在仓库。未来候选工作包括完善高级面板的动态提示、增加中文工作流示例和改进高分屏显示，具体范围以每次发版记录为准。
