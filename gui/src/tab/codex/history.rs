// theme-lint: 0
//! Optional per-store, per-artifact archive. No credentials, stderr or incomplete turns.
use super::*;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Archive {
    key: Option<String>,
    path: Option<PathBuf>,
    pub(super) enabled: bool,
    pub(super) failed: bool,
    revision: Option<[u8; 32]>,
}

impl Chat {
    pub(super) fn bind(&mut self, binary: &str, store: &str, enabled: bool) {
        let key = format!("{:x}", Sha256::digest(format!("{store}\0{binary}")));
        if self.archive.key.as_ref() == Some(&key) && self.archive.enabled == enabled {
            return;
        }
        if self.archive.key.is_some() {
            let changed_file = self.archive.key.as_ref() != Some(&key);
            self.stop();
            self.history.clear();
            self.context.clear();
            self.page = None;
            self.review = false;
            self.observed = None;
            if changed_file {
                self.question.clear();
            }
            self.confirm_clear = false;
        }
        let path = crate::paths::profile_override()
            .map(PathBuf::from)
            .or_else(|| eframe::storage_dir(crate::paths::APP_ID))
            .map(|root| root.join("chat-v1").join(format!("{key}.json")));
        self.archive = Archive {
            key: Some(key),
            path,
            enabled,
            ..Default::default()
        };
        if enabled && self.archive.load(binary, &mut self.history).is_err() {
            self.archive.failed = true
        }
    }
}

impl Archive {
    fn read(&self) -> Result<Option<Vec<u8>>, ()> {
        let path = self.path.as_ref().ok_or(())?;
        match std::fs::metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Ok(meta) if meta.len() <= 48 * 1024 * 1024 => {
                std::fs::read(path).map(Some).map_err(|_| ())
            }
            _ => Err(()),
        }
    }
    fn load(&mut self, binary: &str, history: &mut Vec<Exchange>) -> Result<(), ()> {
        if let Some(bytes) = self.read()? {
            let rows: Vec<(Request, String)> =
                serde_json::from_slice(&protect::open(&bytes)?).map_err(|_| ())?;
            if rows.len() > HISTORY_LIMIT * 2
                || rows.iter().filter(|(r, _)| r.favorite).count() > HISTORY_LIMIT
                || rows
                    .iter()
                    .any(|(r, _)| r.source.binary != binary || r.source.code.len() > CODE_LIMIT)
            {
                return Err(());
            }
            self.revision = Some(Sha256::digest(&bytes).into());
            history.extend(rows.into_iter().map(|(request, body)| Exchange {
                request,
                answer: Ok(body),
            }));
            // A successfully loaded legacy JSON archive is migrated atomically.
            // A rejected, stale or unreadable archive is never overwritten.
            #[cfg(windows)]
            if bytes.first() == Some(&b'[') && self.enabled {
                self.write(history)?;
            }
        }
        Ok(())
    }
    pub(super) fn save(&mut self, history: &[Exchange]) {
        if self.enabled && !self.failed && self.write(history).is_err() {
            self.failed = true;
        }
    }
    fn write(&mut self, history: &[Exchange]) -> Result<(), ()> {
        let path = self.path.as_ref().ok_or(())?;
        let root = path.parent().ok_or(())?;
        crate::paths::ensure_private_dir(root).map_err(|_| ())?;
        let rows = history
            .iter()
            .filter_map(|e| e.answer.as_ref().ok().map(|v| (&e.request, v)))
            .collect::<Vec<_>>();
        let bytes = protect::seal(&serde_json::to_vec(&rows).map_err(|_| ())?)?;
        if bytes.len() > 48 * 1024 * 1024 {
            return Err(());
        }
        let mut tmp = tempfile::NamedTempFile::new_in(root).map_err(|_| ())?;
        std::io::Write::write_all(&mut tmp, &bytes).map_err(|_| ())?;
        tmp.as_file().sync_all().map_err(|_| ())?;
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path.with_extension("lock"))
            .map_err(|_| ())?;
        lock.try_lock().map_err(|_| ())?;
        let prev = self.read()?.map(|b| <[u8; 32]>::from(Sha256::digest(b)));
        if prev != self.revision {
            return Err(());
        }
        tmp.persist(path).map_err(|_| ())?;
        self.revision = Some(Sha256::digest(bytes).into());
        Ok(())
    }
}

#[test]
fn archive_is_opt_in_and_detects_stale_writes() {
    let dir = tempfile::tempdir().unwrap();
    // Match the application: create and verify the owner-only child folder.
    let path = dir.path().join("chat-v1").join("chat.json");
    let mut archive = Archive {
        path: Some(path.clone()),
        ..Default::default()
    };
    archive.save(&[]);
    assert!(!path.exists());
    archive.enabled = true;
    archive.save(&[]);
    assert!(!archive.failed);
    assert_eq!(
        protect::open(&std::fs::read(&path).unwrap()).unwrap(),
        b"[]"
    );
    let entry = Exchange {
        request: Request {
            source: Source {
                binary: "a".into(),
                function: 7,
                target: None,
                location: "L1".into(),
                code: "return 7;".into(),
                clipped: false,
                explicit: true,
                last_page: 0,
            },
            provider: Provider::Codex,
            model: String::new(),
            favorite: false,
            context: String::new(),
            mode: Mode::Ask,
            question: "返回值？".into(),
        },
        answer: Ok("七".into()),
    };
    archive.save(&[entry]);
    let mut recovered = Vec::new();
    assert!(archive.load("different", &mut recovered).is_err());
    archive.load("a", &mut recovered).unwrap();
    assert_eq!(recovered[0].answer.as_deref(), Ok("七"));
    #[cfg(windows)]
    {
        let legacy = serde_json::to_vec(&[(&recovered[0].request, "七")]).unwrap();
        std::fs::write(&path, &legacy).unwrap();
        let mut migrated = Vec::new();
        archive.load("a", &mut migrated).unwrap();
        assert_eq!(migrated[0].answer.as_deref(), Ok("七"));
        assert_ne!(std::fs::read(&path).unwrap(), legacy);
    }
    std::fs::write(&path, "external").unwrap();
    archive.save(&[]);
    assert!(archive.failed);
    assert_eq!(std::fs::read(&path).unwrap(), b"external");
}
