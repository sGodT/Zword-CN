// theme-lint: 0
//! The user explicitly starts a metadata-only GitHub request. Never run a download.
use super::*;
use semver::Version;
type ResultList = Result<Option<(Version, bool)>, ()>;
#[derive(Default)]
pub(super) struct Check {
    pending: Option<std::sync::mpsc::Receiver<ResultList>>,
    result: Option<ResultList>,
    verification: Option<std::sync::mpsc::Receiver<bool>>,
    verified: Option<bool>,
}

fn newest(data: &[u8]) -> ResultList {
    if data.len() > 2 * 1024 * 1024 {
        return Err(());
    }
    let releases: Vec<serde_json::Value> = serde_json::from_slice(data).map_err(|_| ())?;
    Ok(releases
        .iter()
        .filter_map(|v| {
            if v["draft"] != false || v["prerelease"] != false {
                return None;
            }
            let name = v["tag_name"].as_str()?.strip_prefix("cn-v")?;
            let ver = Version::parse(name).ok()?;
            if !ver.pre.is_empty() || !ver.build.is_empty() {
                return None;
            }
            let file = format!("Zword-CN-v{ver}-windows-x64-setup.exe");
            let has = v["assets"].as_array().is_some_and(|a| {
                a.iter()
                    .any(|item| item["name"] == file && item["state"] == "uploaded")
            });
            Some((ver, has))
        })
        .max_by(|a, b| a.0.cmp(&b.0)))
}
fn public_versions() -> ResultList {
    #[cfg(windows)]
    let exe = PathBuf::from(std::env::var_os("SystemRoot").ok_or(())?)
        .join("System32")
        .join("curl.exe");
    #[cfg(not(windows))]
    let exe = PathBuf::from("/usr/bin/curl");
    let mut cmd = std::process::Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    let result = cmd
        .args([
            "--disable",
            "--silent",
            "--fail",
            "--proto",
            "=https",
            "--max-time",
            "12",
            "--max-filesize",
            "2097152",
            "https://api.github.com/repos/sGodT/Zword-CN/releases?per_page=30",
        ])
        .output()
        .map_err(|_| ())?;
    if !result.status.success() {
        return Err(());
    }
    newest(&result.stdout)
}
fn verify_file(path: &std::path::Path) -> bool {
    use sha2::{Digest, Sha256};
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if !name.starts_with("Zword-CN-v") || !(name.ends_with(".zip") || name.ends_with("-setup.exe"))
    {
        return false;
    }
    let manifest = path.with_file_name("SHA256SUMS");
    if !manifest
        .metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= 65536)
    {
        return false;
    }
    let Ok(s) = std::fs::read_to_string(manifest) else {
        return false;
    };
    let mut found = s
        .lines()
        .filter_map(|l| l.split_once("  "))
        .filter(|(_, n)| *n == name);
    let Some((expected, _)) = found.next() else {
        return false;
    };
    if found.next().is_some() || expected.len() != 64 {
        return false;
    }
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher).is_ok()
        && expected.eq_ignore_ascii_case(&format!("{:x}", hasher.finalize()))
}
impl Check {
    pub(super) fn verify(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.verification.is_none(),
                    egui::Button::new(tr("Verify local package")),
                )
                .clicked()
                && let Some(path) = crate::file_dialog::new()
                    .add_filter("Zword-CN", &["zip", "exe"])
                    .pick_file()
            {
                let (tx, rx) = std::sync::mpsc::channel();
                self.verified = None;
                self.verification = Some(rx);
                let ctx = ui.ctx().clone();
                let _ = std::thread::Builder::new().spawn(move || {
                    let _ = tx.send(verify_file(&path));
                    ctx.request_repaint();
                });
            }
            if let Some(rx) = &self.verification {
                match rx.try_recv() {
                    Ok(ok) => {
                        self.verified = Some(ok);
                        self.verification = None;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        self.verified = Some(false);
                        self.verification = None;
                    }
                    Err(_) => {
                        ui.spinner();
                    }
                }
            }
            if let Some(ok) = self.verified {
                ui.label(
                    text::caption(tr(if ok {
                        "SHA-256 matches the local manifest"
                    } else {
                        "Missing manifest or SHA-256 mismatch"
                    }))
                    .color(if ok { DARK.ok } else { DARK.warn }),
                );
            }
        });
        ui.label(text::caption(tr("Keep SHA256SUMS beside the package. To restore the backup, exit and run Setup with --rollback.")));
    }
    pub(super) fn once(&mut self, ctx: &egui::Context) {
        if self.pending.is_some() || self.result.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let repaint = ctx.clone();
        self.pending = Some(rx);
        let _ = std::thread::Builder::new()
            .name("cn-updates".into())
            .spawn(move || {
                let _ = tx.send(public_versions());
                repaint.request_repaint();
            });
    }
    pub(super) fn tick(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(v) => {
                    self.result = Some(v);
                    self.pending = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.result = Some(Err(()));
                    self.pending = None;
                }
                Err(_) => {}
            }
            if let Some(Ok(Some((v, true)))) = &self.result
                && Version::parse(env!("CARGO_PKG_VERSION")).is_ok_and(|now| now < *v)
            {
                widgets::flash(ctx, tr("New version available in connection check"));
            }
        }
    }
    pub(super) fn show(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui|{
            if ui.add_enabled(self.pending.is_none(),egui::Button::new(tr("Check for updates"))).on_hover_text(tr("Query public GitHub releases")).clicked(){
                self.result=None;self.once(ui.ctx());
            }
            self.tick(ui.ctx());if self.pending.is_some(){ui.spinner();}
            match &self.result{
                Some(Ok(Some((v,available))))=>{
                    ui.label(format!("{}  v{v}",tr("Latest public version")));
                    if *available && Version::parse(env!("CARGO_PKG_VERSION")).is_ok_and(|now|now<*v){
                        ui.hyperlink_to(tr("Download setup"),format!("https://github.com/sGodT/Zword-CN/releases/download/cn-v{v}/Zword-CN-v{v}-windows-x64-setup.exe"));
                    }else if !*available{
                        ui.hyperlink_to(tr("Open release page"),format!("https://github.com/sGodT/Zword-CN/releases/tag/cn-v{v}"));
                    }
                }
                Some(Ok(None))=>{ui.label(tr("No public stable release found."));}
                Some(Err(()))=>{ui.label(tr("Update check failed. Open the release page."));}
                None=>{}
            }
        });
    }
}

#[test]
fn checksums_match_only_the_selected_name_and_bytes() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("Zword-CN-v4.0.0-test.zip");
    std::fs::write(&p, "abc").unwrap();
    assert!(!verify_file(&p));
    std::fs::write(d.path().join("SHA256SUMS"),"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  Zword-CN-v4.0.0-test.zip").unwrap();
    assert!(verify_file(&p));
    std::fs::write(&p, "xyz").unwrap();
    assert!(!verify_file(&p));
}
#[test]
fn version_check_filters_drafts_previews_and_unrelated_tags() {
    let v=newest(br#"[{"draft":true,"prerelease":false,"tag_name":"cn-v4.0.0"},
        {"draft":false,"prerelease":false,"tag_name":"v5.0.0"},
        {"draft":false,"prerelease":false,"tag_name":"cn-v3.0.0-alpha"},
        {"draft":false,"prerelease":false,"tag_name":"cn-v2.1.0"},
        {"draft":false,"prerelease":false,"tag_name":"cn-v2.10.0","assets":[{"state":"uploaded","name":"Zword-CN-v2.10.0-windows-x64-setup.exe"}]}]"#).unwrap();
    assert_eq!(v, Some((Version::new(2, 10, 0), true)));
    assert!(newest(b"{}").is_err());
}
