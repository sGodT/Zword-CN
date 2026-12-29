// theme-lint: 0
//! Client setup and explicit, temporary stdio health checks.
use super::*;
use crate::mcp::client::{McpClient, ServerConfig};
use std::sync::mpsc::{self, TryRecvError};
mod config;

const BASIC: [&str; 3] = ["import_artifact", "list_functions", "decompile"];
struct Snapshot {
    version: String,
    protocol: String,
    tools: Vec<String>,
    elapsed: u128,
}

impl Snapshot {
    fn missing(&self) -> Vec<&'static str> {
        BASIC
            .into_iter()
            .filter(|k| !self.tools.iter().any(|t| t == k))
            .collect()
    }
    // Do not copy arbitrary server strings, local paths, client IDs or tool descriptions.
    fn report(&self) -> String {
        fn numbers(s: &str) -> &str {
            if s.len() <= 24
                && s.bytes()
                    .all(|x| x.is_ascii_digit() || matches!(x, b'.' | b'-'))
            {
                s
            } else {
                "?"
            }
        }
        format!(
            "Zword-CN {} | stdio compact | engine {} | MCP {} | tools/list {} | {}/3 | {} ms",
            env!("CARGO_PKG_VERSION"),
            numbers(&self.version),
            numbers(&self.protocol),
            self.tools.len(),
            3 - self.missing().len(),
            self.elapsed
        )
    }
}

// The Windows build appends its commit and target to the release number.
fn release_number(version: &str) -> &str {
    version.split_ascii_whitespace().next().unwrap_or("?")
}

type Check = Result<Snapshot, &'static str>;
fn probe(executable: PathBuf) -> Check {
    let start = Instant::now();
    let dir = tempfile::tempdir()
        .map_err(|_| "Cannot create the temporary store. Check the system temp folder.")?;
    let store = dir.path().join("store");
    let import_root = dir.path().join("empty");
    for path in [&store, &import_root] {
        std::fs::create_dir(path)
            .map_err(|_| "Cannot create the temporary store. Check the system temp folder.")?;
    }
    let client = McpClient::start_probe(ServerConfig {
        executable,
        store,
        import_root,
        jobs: Some(1),
    })
    .map_err(|_| "Unable to start or initialize MCP. Check the executable and engine version.")?;
    let result = client.list_tools();
    let _ = client.shutdown();
    let mut tools =
        result.map_err(|_| "MCP initialized but tools/list failed. Check engine compatibility.")?;
    tools.sort_unstable();
    tools.dedup();
    Ok(Snapshot {
        version: release_number(&client.info().version).to_owned(),
        protocol: client.info().protocol_version.clone(),
        tools,
        elapsed: start.elapsed().as_millis(),
    })
}

#[derive(Default)]
pub(super) struct Hub {
    page: usize,
    server: Option<PathBuf>,
    pending: Option<Receiver<Check>>,
    check: Option<Check>,
    config: config::Config,
    filter: String,
}

impl Hub {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        tab: Option<&Tab>,
        settings: &Settings,
        options: &LaunchOptions,
        sessions: &[SessionEntry],
        action: &mut Option<Action>,
    ) {
        let configured = options.server.as_deref().or_else(|| {
            (!settings.server_path.trim().is_empty())
                .then(|| Path::new(settings.server_path.trim()))
        });
        let server = locate::find_server(configured).map(|s| s.path().to_owned());
        if self.server != server {
            self.server = server;
            self.check = None;
            self.pending = None;
            self.config.reset();
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(res) => {
                    self.check = Some(res);
                    self.pending = None;
                }
                Err(TryRecvError::Empty) => {
                    ui.ctx().request_repaint_after(Duration::from_millis(180))
                }
                Err(TryRecvError::Disconnected) => {
                    self.check = Some(Err("Check interrupted. Retry the local check."));
                    self.pending = None;
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(text::title(tr("MCP center")));
            for (i, name) in [
                "Engine check",
                "Client configuration",
                "Tool list",
                "Agent sessions",
            ]
            .into_iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.page, i, tr(name));
            }
        });
        if self.page == 3 {
            self.sessions(ui, settings, sessions, action);
            return;
        }
        let Some(server) = self.server.clone() else {
            ui.label(
                text::ui(tr(
                    "MCP executable not found. Check the server path in Settings.",
                ))
                .color(DARK.bad),
            );
            if ui.button(tr("Settings")).clicked() {
                *action = Some(Action::Settings);
            }
            return;
        };
        if self.page == 1 {
            self.config.show(ui, &server);
            return;
        }
        if self.page == 0 {
            ui.horizontal_wrapped(|ui| {
                ui.label(text::caption(tr("Current tab")));
                if let Some(c) = tab.and_then(|t| t.worker.client()).filter(|c| c.is_alive()) {
                    ui.label(text::ui(tr("MCP connected")).color(DARK.observed));
                    ui.label(text::code_meta(format!(
                        "{} · {}",
                        c.info().version,
                        c.info().protocol_version
                    )));
                } else {
                    ui.label(tr("No active MCP connection in this tab"));
                }
            });
            widgets::rule(ui);
            ui.horizontal_wrapped(|ui| {
                ui.label(text::title(tr("Local engine")));
                ui.label(text::code_meta("stdio  /  compact"));
                if ui.button(tr("Settings")).clicked() {
                    *action = Some(Action::Settings);
                }
                if ui.button(tr("Connection check")).clicked() {
                    *action = Some(Action::Diagnostics);
                }
            });
            ui.collapsing(tr("Executable path"), |ui| {
                ui.label(text::code_meta(server.display().to_string()));
            });
            ui.label(text::caption(tr("Check initialize and tools/list in an empty temporary store. No files are imported and no model is called.")));
            ui.label(text::caption(tr(
                "Client configuration and model access must be verified in the client.",
            )));
        }
        ui.horizontal_wrapped(|ui| {
            if self.pending.is_some() {
                ui.spinner();
                ui.label(tr("Checking the local MCP engine…"));
            } else if ui.button(tr("Run local check")).clicked() {
                let (tx, rx) = mpsc::channel();
                let ctx = ui.ctx().clone();
                self.check = None;
                self.pending = Some(rx);
                std::thread::spawn(move || {
                    let _ = tx.send(probe(server));
                    ctx.request_repaint();
                });
            }
            if let Some(Ok(s)) = &self.check {
                ui.label(text::ui(tr("Handshake complete")).color(DARK.observed));
                ui.label(text::code_meta(format!(
                    "{} · MCP {} · {} ms",
                    s.version, s.protocol, s.elapsed
                )));
                if ui.button(tr("Copy anonymous summary")).clicked() {
                    ui.ctx().copy_text(s.report());
                }
            }
        });
        match &self.check {
            Some(Err(e)) => {
                ui.label(text::ui(tr(e)).color(DARK.bad));
            }
            Some(Ok(s)) => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr("Tools returned"));
                    ui.label(text::code_meta(s.tools.len().to_string()));
                    let missing = s.missing();
                    if missing.is_empty() {
                        ui.label(
                            text::ui(tr("All three tutorial tools are listed"))
                                .color(DARK.observed),
                        );
                    } else {
                        ui.label(text::ui(tr("Missing tutorial tools")).color(DARK.bad));
                        ui.monospace(missing.join(", "));
                    }
                    if self.page == 0 && ui.button(tr("Tool list")).clicked() {
                        self.page = 2;
                    }
                });
                if self.page == 2 {
                    ui.label(text::caption(tr("These are the names advertised by compact mode. Selecting a name copies it without calling the tool.")));
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.filter)
                                .hint_text(tr("Filter tool names"))
                                .desired_width(215.)
                                .char_limit(80),
                        );
                        if ui.button(tr("Clear")).clicked() {
                            self.filter.clear();
                        }
                    });
                    let needle = self.filter.trim().to_lowercase();
                    ui.horizontal_wrapped(|ui| {
                        let mut any = false;
                        for t in s
                            .tools
                            .iter()
                            .filter(|t| t.to_lowercase().contains(&needle))
                        {
                            any = true;
                            if ui.button(text::code_meta(t)).clicked() {
                                ui.ctx().copy_text(t.clone());
                            }
                        }
                        if !any {
                            ui.label(tr("No matching tools"));
                        }
                    });
                }
            }
            None if self.page == 2 && self.pending.is_none() => {
                ui.label(tr("Run a local check to load the compact tool list."));
            }
            _ => {}
        }
    }

    fn sessions(
        &self,
        ui: &mut Ui,
        settings: &Settings,
        sessions: &[SessionEntry],
        action: &mut Option<Action>,
    ) {
        if settings.private_session {
            ui.label(tr("Private mode hides agent sessions in the MCP center."));
            return;
        }
        ui.label(text::caption(tr("Keep the client running. Only attach to trusted sessions using the same local account and state directory.")));
        let mut any = false;
        for session in sessions.iter().filter(|e| {
            valid_session_id(&e.session_id)
                && e.clients.iter().any(|c| c.role == SessionRole::Agent)
        }) {
            any = true;
            ui.horizontal_wrapped(|ui| {
                ui.label(text::code_meta(session_label(session)));
                ui.label(tr("Open files"));
                ui.label(session.open_binaries.len().to_string());
                if ui.button(tr("Attach")).clicked() {
                    *action = Some(Action::Attach(session.session_id.clone()));
                }
            });
        }
        if !any {
            ui.label(tr(
                "No agent session found. Start a client and make a Zword tool call first.",
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_only_copies_numeric_versions_and_counts() {
        assert_eq!(
            release_number("0.2.5 (commit abc, x86_64-pc-windows-msvc)"),
            "0.2.5"
        );
        assert_eq!(release_number("0.2.5"), "0.2.5");
        let s = Snapshot {
            version: "C:/sensitive".into(),
            protocol: "2025-06-18".into(),
            tools: vec!["import_artifact".into(), "secret".into()],
            elapsed: 2,
        };
        assert_eq!(s.missing(), ["list_functions", "decompile"]);
        let report = s.report();
        assert!(report.contains("1/3") && report.contains("2025-06-18"));
        assert!(!report.contains("sensitive") && !report.contains("secret"));
    }
    #[test]
    fn missing_engine_fails_without_exposing_path() {
        let d = tempfile::tempdir().unwrap();
        let Err(error) = probe(d.path().join("sensitive-file")) else {
            panic!("missing engine passed")
        };
        assert!(!error.contains("sensitive-file"));
    }

    #[test]
    #[ignore = "requires the pinned local zword-mcp and an empty export directory"]
    fn live_mcp_setup() {
        let engine = PathBuf::from(std::env::var_os("ZCN_PROBE_ENGINE").unwrap());
        let dir = PathBuf::from(std::env::var_os("ZCN_EXPORT_DIR").unwrap());
        let s = probe(engine.clone()).unwrap();
        println!("{}", s.report());
        assert!(s.missing().is_empty());
        assert_eq!(s.version, "0.2.5");
        config::tests::export(&dir, &engine);
    }
}
