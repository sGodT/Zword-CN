# Zword-CN

[简体中文](README.md) · [Upstream README](README.upstream.md) · [Source and notices](docs/zh-CN/UPSTREAM.md)

Zword-CN is an independent community edition of [sai2fast/zword](https://github.com/sai2fast/zword) v0.2.5. Version 1.0.0 focuses on the Windows x64 desktop. The CLI, engine and MCP protocol retain the upstream version.

![Zword-CN showing the same function with English controls and a Chinese filename](docs/zh-CN/en-main.png)

## Desktop workspace

Use Projects to group file references, keep categorized notes with revision history and export a reviewed Markdown, offline HTML or PDF report. Graphite, Midnight and Paper themes are available. Connection check shows local paths and the active engine. Codex replies stream through the local CLI. Saving selected code and chats is opt-in and disabled in private sessions. The full archive includes a per-user PowerShell installer that retains the previous installation.

## Embedded Codex panel

Click Codex on the toolbar after opening a file. Select pseudocode or assembly, review the preview, and ask a question with Ctrl+Enter. Replies are in Simplified Chinese. Optional automatic explanations send a stable selection after one second. The comment action opens an editable draft for explicit review and saving. A signed-in local Codex CLI is required. Selected code, location, the question and recent matching turns are sent to the model service. See [the panel guide](docs/zh-CN/CODEX.md).

## Start

1. Choose the full Windows x64 archive for a first install or the GUI-only archive if you already use the v0.2.5 engine. Verify SHA-256 against the release manifest. Binaries are unsigned.
2. Extract into a new directory. Keep all notices. Launch `zword-gui.exe`. In the GUI-only edition, place `zword-mcp.exe` and its notices alongside the GUI or select the matching executable under File → Settings.
3. Select English, 简体中文 or Follow system on the start screen. In an open workspace use File → Settings → Appearance → Language → Apply. The desktop uses a separate `zword-cn` profile. Clients using the same store share analysis data.
4. Open an authorized sample. Use File → Attach to Agent Session to join an active local Codex session. Ask Agent copies a location prompt for you to review and paste into the same conversation. It does not automatically send your file.

Interface translations preserve disassembly, identifiers, pseudocode, comments and raw engine data. Some dynamic diagnostics and advanced screens remain in English. The bilingual catalogs are compiled into the executable. See [build and contribution notes](docs/zh-CN/DEVELOPMENT.md) and [the GUI source](gui/).

The original project and this fork are licensed under [Apache-2.0](LICENSE). Fonts and other dependencies have separate notices. See [GUI notices](gui/NOTICES.md). Upstream authors do not endorse or sign this build.
