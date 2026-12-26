// theme-lint: 0
//! One isolated Codex CLI request. Credentials stay with the installed CLI.
//! Neither the question nor binary-derived text is interpolated into a command.
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Failure {
    Missing,
    Launch,
    Login,
    Quota,
    Version,
    Empty,
    Timeout,
    Failed,
    Io,
}
type Answer = Result<String, Failure>;

pub(super) struct Task {
    receive: mpsc::Receiver<Answer>,
    cancel: Arc<AtomicBool>,
}

impl Task {
    pub(super) fn start(ctx: egui::Context, prompt: String) -> Result<Self, Failure> {
        let (send, receive) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        std::thread::Builder::new()
            .name("zword-codex".into())
            .spawn(move || {
                let result = run(&prompt, &flag);
                if send.send(result).is_ok() {
                    ctx.request_repaint();
                }
            })
            .map_err(|_| Failure::Launch)?;
        Ok(Self { receive, cancel })
    }

    pub(super) fn poll(&self) -> Option<Answer> {
        match self.receive.try_recv() {
            Ok(value) => Some(value),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(Failure::Failed)),
        }
    }
}

impl Drop for Task {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}

fn locate() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("ZWORD_CODEX_PATH") {
        let path = PathBuf::from(path);
        return (path.is_absolute() && path.is_file()).then_some(path);
    }
    #[cfg(windows)]
    if let Some(path) = desktop_cli() {
        return Some(path);
    }
    let exe = if cfg!(windows) { "codex.exe" } else { "codex" };
    std::env::split_paths(&std::env::var_os("PATH")?)
        .filter(|p| p.is_absolute())
        .map(|dir| dir.join(exe))
        .find(|p| p.is_file())
}

#[cfg(windows)]
fn desktop_cli() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Storage::Packaging::Appx::{
        GetPackagePathByFullName, GetPackagesByPackageFamily,
    };
    let family: Vec<u16> = "OpenAI.Codex_2p2nqsd0c76g0\0".encode_utf16().collect();
    let (mut count, mut len) = (0u32, 0u32);
    // SAFETY: zero lengths request the sizes. During the second call the
    // array of name pointers and the backing UTF-16 storage stay allocated.
    unsafe {
        GetPackagesByPackageFamily(
            family.as_ptr(),
            &mut count,
            std::ptr::null_mut(),
            &mut len,
            std::ptr::null_mut(),
        )
    };
    if count == 0 || count > 128 || len == 0 || len > 65536 {
        return None;
    }
    let mut buf = vec![0u16; len as usize];
    let mut names = vec![std::ptr::null_mut(); count as usize];
    let status = unsafe {
        GetPackagesByPackageFamily(
            family.as_ptr(),
            &mut count,
            names.as_mut_ptr(),
            &mut len,
            buf.as_mut_ptr(),
        )
    };
    if status != 0 {
        return None;
    }
    for name in names
        .into_iter()
        .take(count as usize)
        .filter(|p| !p.is_null())
    {
        let mut wide = vec![0u16; 32768];
        let mut size = wide.len() as u32;
        // SAFETY: name points into buf, still alive. size is in UTF-16 units.
        if unsafe { GetPackagePathByFullName(name, &mut size, wide.as_mut_ptr()) } == 0 {
            let end = wide.iter().position(|&ch| ch == 0)?;
            let dir = PathBuf::from(std::ffi::OsString::from_wide(&wide[..end]));
            let path = dir.join(r"app\resources\codex.exe");
            if path.is_absolute() && path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

fn failure(log: &str) -> Failure {
    let log = log.to_ascii_lowercase();
    if [
        "not logged in",
        "codex login",
        "unauthorized",
        "401",
        "invalid_api_key",
        "refresh token",
        "authentication failed",
    ]
    .iter()
    .any(|s| log.contains(s))
    {
        Failure::Login
    } else if ["rate limit", "usage limit", "quota", "429"]
        .iter()
        .any(|s| log.contains(s))
    {
        Failure::Quota
    } else if log.contains("unexpected argument") || log.contains("unknown feature") {
        Failure::Version
    } else {
        Failure::Failed
    }
}

/// Keep draining stderr to avoid a pipe deadlock, but never echo a log that
/// might contain prompts, account data or private local paths into the GUI.
fn diagnostic(mut pipe: std::process::ChildStderr) -> Failure {
    let mut buf = [0u8; 4096];
    let mut tail = Vec::new();
    while let Ok(len) = pipe.read(&mut buf) {
        if len == 0 {
            break;
        }
        tail.extend_from_slice(&buf[..len]);
        if tail.len() > 16384 {
            tail.drain(..tail.len() - 16384);
        }
    }
    failure(&String::from_utf8_lossy(&tail))
}

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn run(prompt: &str, cancel: &AtomicBool) -> Answer {
    let exe = locate().ok_or(Failure::Missing)?;
    let dir = tempfile::Builder::new()
        .prefix("zword-cn-")
        .tempdir()
        .map_err(|_| Failure::Io)?;
    let output = dir.path().join("answer.txt");
    let mut cmd = Command::new(exe);
    cmd.current_dir(dir.path())
        .args([
            "exec",
            "--ephemeral",
            "--ignore-user-config",
            "--skip-git-repo-check",
            "--sandbox",
            "read-only",
            "--web-search",
            "disabled",
            "--no-subagents",
            "--no-read-memories",
            "--disable",
            "shell_tool",
            "--disable",
            "unified_exec",
            "--disable",
            "apps",
            "--disable",
            "plugins",
            "--disable",
            "hooks",
            "--effort",
            "low",
            "--color",
            "never",
            "-o",
        ])
        .arg(&output)
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    if cancel.load(Ordering::Acquire) {
        return Err(Failure::Failed);
    }
    let mut child = Running(cmd.spawn().map_err(|_| Failure::Launch)?);
    let pipe = child.0.stderr.take().ok_or(Failure::Io)?;
    let log = std::thread::Builder::new()
        .spawn(move || diagnostic(pipe))
        .map_err(|_| Failure::Io)?;
    let mut stdin = child.0.stdin.take().ok_or(Failure::Io)?;
    let input = prompt.as_bytes().to_owned();
    let sent = std::thread::Builder::new()
        .spawn(move || stdin.write_all(&input))
        .map_err(|_| Failure::Io)?;
    let start = Instant::now();
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err(Failure::Failed);
        }
        if start.elapsed() > Duration::from_secs(150) {
            return Err(Failure::Timeout);
        }
        if let Some(status) = child.0.try_wait().map_err(|_| Failure::Io)? {
            if !status.success() {
                return Err(log.join().unwrap_or(Failure::Failed));
            }
            if !matches!(sent.join(), Ok(Ok(()))) {
                return Err(Failure::Io);
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(85));
    }
    let mut body = String::new();
    std::fs::File::open(output)
        .map_err(|_| Failure::Empty)?
        .take(128 * 1024)
        .read_to_string(&mut body)
        .map_err(|_| Failure::Io)?;
    let body = body.trim();
    if body.is_empty() {
        return Err(Failure::Empty);
    }
    Ok(body.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn errors_are_classified_without_showing_stderr() {
        assert_eq!(failure("401 Unauthorized: user stuff"), Failure::Login);
        assert_eq!(failure("quota exceeded"), Failure::Quota);
        assert_eq!(failure("unexpected argument"), Failure::Version);
        assert_eq!(failure("session failed"), Failure::Failed);
    }
}
