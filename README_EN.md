# Zword-CN

[简体中文](README.md) · [Illustrated user guide in Chinese](docs/zh-CN/USER-GUIDE.md) · [Upstream README](README.upstream.md) · [Source and notices](docs/zh-CN/UPSTREAM.md)

Zword-CN is an independent community edition of [sai2fast/zword](https://github.com/sai2fast/zword) v0.2.5. Version 5.1.0 focuses on the Windows x64 desktop. The CLI, engine and MCP protocol retain the upstream version.

![Zword-CN showing the same function with English controls and a Chinese filename](docs/zh-CN/en-main.png)

## MCP center

Choose **MCP center** on the start screen or run `zword-gui.exe --mcp-center`. Check the local stdio handshake in a temporary store, filter the compact tool list, or attach to a trusted agent session. Generate a Codex TOML snippet, a DeepSeek Harness Web patch or mcpServers JSON for a dedicated sample directory. The exporter creates new files only. Verify the connection in the client separately. [Setup guide in Chinese](docs/zh-CN/MCP.md).

## Desktop workspace

Version 5 integrates the 4.1 and 4.5 milestones. Pin functions and switch between them, detach the assistant, explore verified notes in the project graph and customize the Markdown report. Background batches can resume from an opt-in checkpoint after manual confirmation. The local index combines text matches with offline vectors. Import a small Word2Vec text file for word similarity. PDF text import requires an optional local Python environment. The dashboard shows project counts, a session-only timeline and a Chinese report based on verified notes. Drag rail headers to an edge to dock or to the center to float. Move or hide toolbar commands in Workspace layout. Share layout JSON without sharing project content. Imported layouts leave the local update policy unchanged. Use the navigation rail on wide screens and the task center to check open documents, model activity and Windows GUI memory usage. Workspace layout controls docking, separate graph, agents and log windows, and five remappable shortcuts. Ctrl + Alt + F1 opens Projects by default.

**Try it with a sample you own.** Select a function and open Code assistant. Test a connection with a fixed message, preview a segment of up to 6,000 UTF-8 bytes and ask a question. For a second opinion, explicitly select two different models. Both receive the same excerpt without earlier turns. Each response retains a source snapshot. Ordinary history and favorites each hold 128 entries.

**Project memory** stores background notes and imported UTF-8 documents in the project, encrypted on Windows. Search by words, prepare an excerpt, then attach it to one question. Review notes and export verified findings as Markdown, HTML or PDF. Local models only limits the panel to the two loopback routes and hides update checks. A local model server must be configured separately.

[Report a problem](https://github.com/sGodT/Zword-CN/issues/new/choose) with reproduction steps and a redacted screenshot. Keep file paths, sample data, credentials and chat text out of public reports.

The workspace toolbar opens a navigable call map, control flow, search, notes and a function index comparison across up to eight tabs. Names, addresses and lengths are based on loaded rows. A missing row can reflect an incomplete index. Use the detailed pair view for a closer comparison.

Dock the assistant on either side or float it. Review suggested names before saving. Search, favorite or export conversations, jump to addresses in replies, and add a chosen reply to a project. Prompt templates and manual exports may contain plain text. Windows uses current-user DPAPI for saved chats. Back up your profile before upgrading. If saving is enabled, the optional import button copies the old shared history into an empty project archive. The original is retained. Windows encrypts each changed reply and the draft index in the background. Project notes, imported text, note drafts and templates are still plain text.

Use Projects to group file references, keep categorized notes with revision history and export a reviewed Markdown, offline HTML or PDF report. Graphite, Midnight and Paper themes are available. Connection check shows local paths and the active engine. Codex replies stream through the local CLI. Saving selected code and chats is opt-in and disabled in private sessions. The full archive includes a per-user PowerShell installer that retains the previous installation.

## A short walkthrough

1. Open a file you own and select a few pseudocode lines. In Project memory, import UTF-8 text and search it once to build the local index. Use Retrieve local references to preview cited lines. No hosted embedding service is required.
2. Under Context and batches, preview the outgoing question or prepare up to 24 segments. Sending an N-part summary takes N requests plus one consolidation request for multi-part input. Per-line comments are reviewable drafts. Stop cancels the remaining queue. Model suggestions require manual confirmation in the editor.
3. Second opinion sends the selection to two chosen models. The extra review option sends both answer excerpts back to the primary model. Check the provider before enabling it. Review and mark notes as verified, then export from Dashboard.
4. Check the local package against SHA256SUMS in Connection check. Only use artifacts and manifests obtained from a trusted release. Setup supports `--check-backup` and `--rollback` after an in-place upgrade. Rollback prompts before restoring the backed-up application. Back up your profile separately. The Windows binaries are unsigned.

## DeepSeek Harness

The [Chinese setup guide](docs/zh-CN/DEEPSEEK-HARNESS.md) covers desktop settings, an optional Web profile overlay and a tested sample. Harness starts the local Zword MCP server. Attach Zword-CN to that session to follow along. The embedded DeepSeek API option uses separate credentials.

## Embedded Codex panel

Click Codex on the toolbar after opening a file. Select pseudocode or assembly, review the preview, and ask a question with Ctrl+Enter. Replies are in Simplified Chinese. Optional automatic explanations send a stable selection after one second. The comment action opens an editable draft for explicit review and saving. The default provider requires a signed-in local Codex CLI. Optional providers include Ollama, LM Studio, OpenAI API and DeepSeek API. Choose a provider and enter its model ID. Cloud API providers use their corresponding OPENAI_API_KEY or DEEPSEEK_API_KEY environment variable. JSON prompt extensions are disabled on import and only fill in the draft question. Selected code, location, the question and recent matching turns are sent to the model service. See [the panel guide](docs/zh-CN/CODEX.md).

## Start

1. Run the Windows x64 setup executable for per-user installation or upgrade. For portable use, choose the full Windows x64 archive for a first install or the GUI-only archive if you already use the v0.2.5 engine. Verify SHA-256 against the release manifest. Binaries are unsigned.
2. Extract into a new directory. Keep all notices. Launch `zword-gui.exe`. In the GUI-only edition, place `zword-mcp.exe` and its notices alongside the GUI or select the matching executable under File → Settings.
3. Select English, 简体中文 or Follow system on the start screen. In an open workspace use File → Settings → Appearance → Language → Apply. The desktop uses a separate `zword-cn` profile. Clients using the same store share analysis data.
4. Open an authorized sample. Use File → Attach to Agent Session to join an active local Codex session. Ask Agent copies a location prompt for you to review and paste into the same conversation. It does not automatically send your file.

Interface translations preserve disassembly, identifiers, pseudocode, comments and raw engine data. Some dynamic diagnostics and advanced screens remain in English. The bilingual catalogs are compiled into the executable. See [build and contribution notes](docs/zh-CN/DEVELOPMENT.md) and [the GUI source](gui/).

The original project and this fork are licensed under [Apache-2.0](LICENSE). Fonts and other dependencies have separate notices. See [GUI notices](gui/NOTICES.md). Upstream authors do not endorse or sign this build.
