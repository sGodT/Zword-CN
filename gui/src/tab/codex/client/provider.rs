// theme-lint: 0
//! Fixed endpoints. Only a provider explicitly selected for this tab receives the preview.
use super::*;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Provider {
    #[default]
    Codex,
    Ollama,
    LmStudio,
    OpenAI,
    DeepSeek,
}
impl Provider {
    pub(crate) const ALL: [Self; 5] = [
        Self::Codex,
        Self::Ollama,
        Self::LmStudio,
        Self::OpenAI,
        Self::DeepSeek,
    ];
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Ollama => "Ollama",
            Self::LmStudio => "LM Studio",
            Self::OpenAI => "OpenAI API",
            Self::DeepSeek => "DeepSeek API",
        }
    }
    pub(crate) fn endpoint(self) -> (&'static str, Option<&'static str>) {
        match self {
            Self::Codex => ("Codex CLI", None),
            Self::Ollama => ("http://127.0.0.1:11434/v1/chat/completions", None),
            Self::LmStudio => ("http://127.0.0.1:1234/v1/chat/completions", None),
            Self::OpenAI => (
                "https://api.openai.com/v1/chat/completions",
                Some("OPENAI_API_KEY"),
            ),
            Self::DeepSeek => (
                "https://api.deepseek.com/chat/completions",
                Some("DEEPSEEK_API_KEY"),
            ),
        }
    }
}

fn payload(model: &str, prompt: &str) -> Result<Vec<u8>, Failure> {
    let model = model.trim();
    if model.is_empty() || model.len() > 200 || model.chars().any(char::is_control) {
        return Err(Failure::Model);
    }
    serde_json::to_vec(
        &json!({"model":model,"stream":false,"messages":[{"role":"user","content":prompt}]}),
    )
    .map_err(|_| Failure::Io)
}
fn decode(data: &[u8]) -> Answer {
    if data.len() > 1_048_576 {
        return Err(Failure::Provider);
    }
    let decoded: Value = serde_json::from_slice(data).map_err(|_| Failure::Provider)?;
    let message = decoded
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if message.is_empty() || message.len() > 64000 {
        return Err(Failure::Provider);
    }
    Ok(message.to_owned())
}

pub(super) fn request(
    provider: Provider,
    model: &str,
    prompt: &str,
    cancel: &AtomicBool,
) -> Answer {
    let body = payload(model, prompt)?;
    let (url, key) = provider.endpoint();
    if provider == Provider::Codex {
        return Err(Failure::Provider);
    }
    send(&body, url, key, cancel)
}
fn send(body: &[u8], url: &str, key: Option<&str>, cancel: &AtomicBool) -> Answer {
    let body = body.to_vec();
    #[cfg(windows)]
    let exe = PathBuf::from(std::env::var_os("SystemRoot").ok_or(Failure::Provider)?)
        .join("System32")
        .join("curl.exe");
    #[cfg(not(windows))]
    let exe = PathBuf::from("/usr/bin/curl");
    // No curlrc, redirected requests, shell interpolation, credentials or prompts in argv.
    let mut cmd = Command::new(exe);
    cmd.args([
        "--disable",
        "--silent",
        "--fail",
        "--connect-timeout",
        "10",
        "--max-time",
        "145",
        "--max-filesize",
        "1048576",
        "--header",
        "Content-Type: application/json",
        "--data-binary",
        "@-",
    ])
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    if key.is_none() {
        cmd.args(["--noproxy", "*"]);
    }
    if let Some(name) = key {
        let value = std::env::var(name).map_err(|_| Failure::ApiKey)?;
        if value.trim().is_empty() || value.chars().any(char::is_control) {
            return Err(Failure::ApiKey);
        }
        cmd.args([
            "--proto",
            "=https",
            "--variable",
            &format!("%{name}"),
            "--expand-header",
            &format!("Authorization: Bearer {{{{{name}}}}}"),
        ]);
    } else {
        cmd.args(["--proto", "=http", "--noproxy", "*"]);
    }
    for name in ["OPENAI_API_KEY", "DEEPSEEK_API_KEY"] {
        if key != Some(name) {
            cmd.env_remove(name);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    if cancel.load(Ordering::Acquire) {
        return Err(Failure::Failed);
    }
    let mut child = Running(cmd.arg(url).spawn().map_err(|_| Failure::Provider)?);
    let mut input = child.0.stdin.take().ok_or(Failure::Io)?;
    let output = child.0.stdout.take().ok_or(Failure::Io)?;
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .spawn(move || {
            let mut data = Vec::new();
            let result = input.write_all(&body);
            drop(input);
            if result.is_ok() && output.take(1_048_577).read_to_end(&mut data).is_ok() {
                let _ = tx.send(data);
            }
        })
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
                return Err(Failure::Provider);
            }
            let data = rx
                .recv_timeout(Duration::from_secs(2))
                .map_err(|_| Failure::Provider)?;
            return decode(&data);
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}

#[test]
fn local_routes_and_chat_content_are_isolated() {
    for p in [Provider::Ollama, Provider::LmStudio] {
        let (url, key) = p.endpoint();
        assert!(url.starts_with("http://127.0.0.1:") && key.is_none());
    }
    for p in [Provider::DeepSeek, Provider::OpenAI] {
        let (url, key) = p.endpoint();
        assert!(url.starts_with("https://") && key.is_some());
    }
    let v: Value = serde_json::from_slice(&payload("example", "中文\n\"").unwrap()).unwrap();
    assert_eq!(v["messages"][0]["content"], "中文\n\"");
    assert!(payload(" ", "test").is_err());
    assert_eq!(
        decode(br#"{"choices":[{"message":{"content":" answer "}}]}"#),
        Ok("answer".into())
    );
    assert!(decode(br#"{"error":{"message":"secret"}}"#).is_err());
    assert!(decode(br#"{"choices":[{"message":{"tool_calls":[{}]}}]}"#).is_err());
}

#[cfg(all(test, windows))]
#[test]
fn local_service_receives_json_on_stdin_and_returns_text() {
    use std::net::TcpListener;
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "http://{}/v1/chat/completions",
        server.local_addr().unwrap()
    );
    let worker = std::thread::spawn(move || {
        let (mut socket, _) = server.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut input = BufReader::new(socket.try_clone().unwrap());
        let mut size = 0;
        loop {
            let mut line = String::new();
            if input.read_line(&mut line).unwrap() == 0 || line.trim().is_empty() {
                break;
            }
            let h = line.to_lowercase();
            assert!(!h.starts_with("authorization:"));
            if let Some(s) = h.strip_prefix("content-length:") {
                size = s.trim().parse::<usize>().unwrap()
            }
        }
        let mut buf = vec![0; size];
        input.read_exact(&mut buf).unwrap();
        let msg: Value = serde_json::from_slice(&buf).unwrap();
        assert_eq!(msg["messages"][0]["content"], "解释 5 + 7");
        let answer = br#"{"choices":[{"message":{"content":"12"}}]}"#;
        write!(
            socket,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            answer.len()
        )
        .unwrap();
        socket.write_all(answer).unwrap();
    });
    assert_eq!(
        send(
            &payload("mock", "解释 5 + 7").unwrap(),
            &url,
            None,
            &AtomicBool::new(false)
        ),
        Ok("12".into())
    );
    worker.join().unwrap();
}
