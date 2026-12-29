// theme-lint: 0
//! The user explicitly starts a metadata-only GitHub request. Never run a download.
use super::*;
use semver::Version;
type ResultList = Result<Option<(Version, bool)>, ()>;
#[derive(Default)]
pub(super) struct Check {
    pending: Option<std::sync::mpsc::Receiver<ResultList>>,
    result: Option<ResultList>,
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
impl Check {
    pub(super) fn show(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui|{
            if ui.add_enabled(self.pending.is_none(),egui::Button::new(tr("Check for updates"))).on_hover_text(tr("Query public GitHub releases")).clicked(){
                let (tx,rx)=std::sync::mpsc::channel();
                let ctx=ui.ctx().clone();
                self.pending=Some(rx);self.result=None;
                let _=std::thread::Builder::new().name("zword-public-releases".into()).spawn(move||{
                    let _=tx.send(public_versions());ctx.request_repaint();
                });
            }
            if let Some(rx)=&self.pending{
                match rx.try_recv(){
                    Ok(v)=>{self.result=Some(v);self.pending=None;}
                    Err(std::sync::mpsc::TryRecvError::Disconnected)=>{ self.result=Some(Err(()));self.pending=None; }
                    Err(_)=>{ui.spinner();}
                }
            }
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
fn version_check_filters_drafts_previews_and_unrelated_tags() {
    let v=newest(br#"[{"draft":true,"prerelease":false,"tag_name":"cn-v4.0.0"},
        {"draft":false,"prerelease":false,"tag_name":"v5.0.0"},
        {"draft":false,"prerelease":false,"tag_name":"cn-v3.0.0-alpha"},
        {"draft":false,"prerelease":false,"tag_name":"cn-v2.1.0"},
        {"draft":false,"prerelease":false,"tag_name":"cn-v2.10.0","assets":[{"state":"uploaded","name":"Zword-CN-v2.10.0-windows-x64-setup.exe"}]}]"#).unwrap();
    assert_eq!(v, Some((Version::new(2, 10, 0), true)));
    assert!(newest(b"{}").is_err());
}
