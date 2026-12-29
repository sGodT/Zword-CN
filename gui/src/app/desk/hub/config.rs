// theme-lint: 0
//! Standalone snippets. No access to the user's client profiles.
use super::*;
use std::io::{self, Write};

#[derive(Default, Copy, Clone, PartialEq, Eq)]
enum Format {
    #[default]
    Codex,
    Harness,
    Json,
}
impl Format {
    fn filename(self) -> &'static str {
        match self {
            Self::Codex => "zword-codex.toml",
            Self::Harness => "zword.yml",
            Self::Json => "zword-mcp.json",
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        let state =
            crate::mcp::session::session_directory().and_then(|p| p.parent().map(Path::to_owned));
        let store = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|p| cfg!(windows) && p.is_absolute())
            .or_else(|| state.as_deref()?.parent().map(Path::to_owned))
            .map(|p| p.join("zword-cn").join("mcp-store"));
        Self {
            id: "zword".into(),
            samples: None,
            store,
            state,
            format: Format::default(),
            confirmed: false,
            feedback: "",
        }
    }
}

fn valid_id(id: &str) -> bool {
    (1..=32).contains(&id.len())
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

fn overlaps(a: &Path, b: &Path) -> bool {
    #[cfg(windows)]
    let (a, b) = (
        PathBuf::from(a.to_string_lossy().to_lowercase().replace('/', "\\")),
        PathBuf::from(b.to_string_lossy().to_lowercase().replace('/', "\\")),
    );
    a.starts_with(&b) || b.starts_with(&a)
}

// Compare resolved paths even when a default store hasn't been created yet.
fn resolved(p: &Path) -> PathBuf {
    for parent in p.ancestors() {
        if let Ok(base) = parent.canonicalize() {
            return base.join(p.strip_prefix(parent).unwrap());
        }
    }
    p.to_owned()
}

fn scoped(samples: &Path, store: &Path, state: &Path, engine: &Path) -> bool {
    let root = resolved(samples);
    if samples.parent().is_none()
        || root.parent().is_none()
        || overlaps(&root, &resolved(store))
        || overlaps(&root, &resolved(state))
        || resolved(engine).starts_with(&root)
    {
        return false;
    }
    if let Some(profile) = crate::paths::profile_override()
        && overlaps(&root, &resolved(profile))
    {
        return false;
    }
    for key in [
        "HOME",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "SystemRoot",
    ] {
        if let Some(dir) = std::env::var_os(key)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            && resolved(&dir).starts_with(&root)
        {
            return false;
        }
    }
    true
}

fn path_string(p: &Path) -> Result<&str, &'static str> {
    p.to_str()
        .filter(|s| p.is_absolute() && !s.contains("${") && !s.chars().any(char::is_control))
        .ok_or("Choose absolute paths without control characters or variable placeholders.")
}

impl Config {
    fn render(&self, server: &Path) -> Result<String, &'static str> {
        if !valid_id(&self.id) {
            return Err("Use 1–32 letters (A–Z), digits, underscores or hyphens.");
        }
        let (Some(samples), Some(store), Some(state)) = (&self.samples, &self.store, &self.state)
        else {
            return Err("Select a dedicated sample folder and check the store and state paths.");
        };
        if !samples.is_dir()
            || !server.is_file()
            || (store.exists() && !store.is_dir())
            || (state.exists() && !state.is_dir())
        {
            return Err(
                "Check that the engine and sample folder exist and the store is a directory.",
            );
        }
        if !scoped(samples, store, state, server) {
            return Err(
                "Use a separate sample folder outside the engine, profile, store and session directories.",
            );
        }
        let id = &self.id;
        let command = path_string(server)?;
        let state = path_string(state)?;
        let args = [
            "--store",
            path_string(store)?,
            "--import-root",
            path_string(samples)?,
            "--tools",
            "compact",
        ];
        let quote = |s: &str| serde_json::to_string(s).unwrap();
        let argv = serde_json::to_string(&args).unwrap();
        let cmd = quote(command);
        let env = quote(state);
        Ok(match self.format {
            Format::Codex=>format!("[mcp_servers.{id}]\ncommand = {cmd}\nargs = {argv}\n\n[mcp_servers.{id}.env]\nZWORD_STATE_DIR = {env}\n"),
            Format::Harness=>format!("- insert:\n    - id: mcp-{id}-cn\n      name: '@deepseek-ai/dsh-mcp-manager/server'\n      config:\n        serverName: {}\n        transport: stdio\n        command: {cmd}\n        args: {argv}\n        env:\n          ZWORD_STATE_DIR: {env}\n",quote(id)),
            Format::Json=>serde_json::to_string_pretty(&serde_json::json!({"mcpServers":{(id):{"command":command,"args":args,"env":{"ZWORD_STATE_DIR":state}}}})).unwrap()+"\n"
        })
    }

    pub(super) fn reset(&mut self) {
        self.confirmed = false;
        self.feedback = "";
    }
    pub(super) fn show(&mut self, ui: &mut Ui, server: &Path) {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            for (format, label) in [
                (Format::Codex, "Codex · TOML"),
                (Format::Harness, "DeepSeek Harness Web · YAML"),
                (Format::Json, "mcpServers · JSON"),
            ] {
                changed |= ui
                    .selectable_value(&mut self.format, format, label)
                    .changed();
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Server ID"));
            changed |= ui
                .add(
                    egui::TextEdit::singleline(&mut self.id)
                        .desired_width(115.)
                        .char_limit(32),
                )
                .changed();
            if ui.button(tr("Choose samples")).clicked()
                && let Some(p) = crate::file_dialog::new().pick_folder()
            {
                self.samples = Some(p);
                changed = true;
            }
            if ui.button(tr("Choose store")).clicked()
                && let Some(p) = crate::file_dialog::new().pick_folder()
            {
                self.store = Some(p);
                changed = true;
            }
        });
        if changed {
            self.reset();
        }
        for (label, p) in [
            ("Sample folder", &self.samples),
            ("Analysis store", &self.store),
            ("Session directory base", &self.state),
        ] {
            ui.horizontal_wrapped(|ui| {
                ui.label(text::caption(tr(label)));
                if let Some(p) = p {
                    ui.label(text::code_meta(p.display().to_string()));
                } else {
                    ui.label("—");
                }
            });
        }
        ui.label(text::caption(tr("Clients can read files under the sample folder. Compact mode is not a permission boundary.")));
        let snippet = match self.render(server) {
            Ok(s) => s,
            Err(e) => {
                self.reset();
                ui.label(tr(e));
                return;
            }
        };
        egui::ScrollArea::both()
            .id_salt("mcp.preview")
            .max_height(125.)
            .show(ui, |ui| {
                ui.monospace(&snippet);
            });
        ui.checkbox(
            &mut self.confirmed,
            tr("I checked these paths and the client may access this sample folder."),
        );
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(self.confirmed, |ui| {
                if ui.button(tr("Copy configuration")).clicked() {
                    ui.ctx().copy_text(snippet.clone());
                    self.feedback = "Configuration copied";
                }
                if ui.button(tr("Export new file")).clicked()
                    && let Some(path) = crate::file_dialog::new()
                        .set_file_name(self.format.filename())
                        .save_file()
                {
                    self.feedback = match save(&path, &snippet) {
                        Ok(()) => "Configuration exported",
                        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                            "File exists. Choose another name."
                        }
                        Err(_) => "Export failed. Check the destination folder.",
                    };
                }
            });
            if !self.feedback.is_empty() {
                ui.label(tr(self.feedback));
            }
        });
        ui.label(text::caption(tr(match self.format {
            Format::Harness => {
                "Load this patch with dsh --profile web --patch. It contains no model credentials."
            }
            Format::Codex => "Merge into config.toml once per server ID, then restart the client.",
            Format::Json => {
                "For clients that support the mcpServers schema. Check your client before merging."
            }
        })));
    }
}

fn save(path: &Path, data: &str) -> io::Result<()> {
    let mut file =
        tempfile::NamedTempFile::new_in(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    file.write_all(data.as_bytes())?;
    file.as_file().sync_all()?;
    file.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    fn example(dir: &Path) -> Config {
        let samples = dir.join("中文 samples");
        std::fs::create_dir(&samples).unwrap();
        Config {
            samples: Some(samples),
            store: Some(dir.join("my store")),
            state: Some(dir.join("state")),
            ..Config::default()
        }
    }
    pub(in crate::app::desk::hub) fn export(dir: &Path, engine: &Path) {
        let mut cfg = example(dir);
        for f in [Format::Codex, Format::Harness, Format::Json] {
            cfg.format = f;
            save(&dir.join(f.filename()), &cfg.render(engine).unwrap()).unwrap();
        }
    }
    #[test]
    fn scoped_exports_keep_separate_arguments_and_never_overwrite() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let engine = dir.join("my engine");
        save(&engine, "dummy").unwrap();
        export(dir, &engine);
        let toml = std::fs::read_to_string(dir.join(Format::Codex.filename())).unwrap();
        let yaml = std::fs::read_to_string(dir.join(Format::Harness.filename())).unwrap();
        let json = std::fs::read_to_string(dir.join(Format::Json.filename())).unwrap();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let args = &v["mcpServers"]["zword"]["args"];
        assert_eq!(args[3], dir.join("中文 samples").to_str().unwrap());
        assert_eq!(args[5], "compact");
        for data in [&toml, &yaml] {
            assert!(data.contains(&args.to_string()));
            assert!(data.contains("ZWORD_STATE_DIR"));
        }
        assert!(yaml.contains("transport: stdio") && toml.contains("[mcp_servers.zword.env]"));
        assert!(save(&engine, "changed").is_err());
        assert_eq!(std::fs::read_to_string(engine).unwrap(), "dummy");
        assert!(!dir.join("my store").exists());
    }
    #[test]
    fn reject_oversized_roots_and_conflicting_paths() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let mut cfg = example(dir);
        let engine = dir.join("mcp");
        save(&engine, "dummy").unwrap();
        let samples = cfg.samples.clone().unwrap();
        cfg.samples = Some(dir.into());
        assert!(cfg.render(&engine).is_err());
        cfg.samples = Some(samples.clone());
        cfg.store = Some(samples.join("not-created"));
        assert!(cfg.render(&engine).is_err());
        cfg.store = Some(dir.into());
        assert!(cfg.render(&engine).is_err());
        cfg.store = Some(dir.join("store"));
        cfg.state = Some(samples.clone());
        assert!(cfg.render(&engine).is_err());
        cfg.samples = None;
        assert!(cfg.render(&engine).is_err());
        assert!(path_string(Path::new("relative")).is_err());
    }
    #[test]
    fn reject_config_injection() {
        for bad in [
            "",
            "name.bad",
            "bad]\nother",
            "a #",
            "a/b",
            "键",
            &"x".repeat(33),
        ] {
            assert!(!valid_id(bad));
        }
        assert!(valid_id("zword_2-cn"));
    }
}
pub(super) struct Config {
    id: String,
    samples: Option<PathBuf>,
    store: Option<PathBuf>,
    state: Option<PathBuf>,
    format: Format,
    confirmed: bool,
    feedback: &'static str,
}
