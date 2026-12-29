// theme-lint: 0
//! One encrypted manifest per project, store and artifact. Unchanged answers
//! keep their sealed objects. Only the small manifest is replaced on draft edits.
use super::*;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
};

type Row = (Request, String);
type Hash = [u8; 32];
fn hash(data: &[u8]) -> Hash {
    Sha256::digest(data).into()
}
fn id(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn scope(project: &str, store: &str, binary: &str) -> String {
    id(format!("v4\0{project}\0{store}\0{binary}").as_bytes())
}
fn read(path: &Path, max: u64) -> Result<Option<Vec<u8>>, ()> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Ok(m) if m.is_file() && m.len() <= max => fs::read(path).map(Some).map_err(|_| ()),
        _ => Err(()),
    }
}
fn atomic(path: &Path, data: &[u8]) -> Result<(), ()> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or(())?).map_err(|_| ())?;
    tmp.write_all(data)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|_| ())?;
    tmp.persist(path).map_err(|_| ())?;
    Ok(())
}
fn valid(rows: &[Row], binary: &str) -> bool {
    let stars = rows.iter().filter(|(r, _)| r.favorite).count();
    stars <= HISTORY_LIMIT
        && rows.len() - stars <= HISTORY_LIMIT
        && rows
            .iter()
            .all(|(r, _)| r.source.binary == binary && r.source.code.len() <= CODE_LIMIT)
}
fn unseal(data: &[u8]) -> Result<Vec<u8>, ()> {
    #[cfg(windows)]
    if !data.starts_with(b"ZCN2\0") {
        return Err(());
    }
    protect::open(data)
}
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Index {
    key: String,
    #[serde(default)]
    resume: Option<flow::Flow>,
    blobs: Vec<String>,
    draft: String,
}
struct Disk {
    root: PathBuf,
    revision: Option<Hash>,
    index: Index,
    cache: HashMap<Hash, String>,
}
impl Disk {
    fn open(root: PathBuf, key: String, binary: &str) -> Result<(Self, Vec<Row>), ()> {
        let old = read(&root.join("index"), 4194304)?;
        let index: Index = if let Some(data) = &old {
            serde_json::from_slice(&unseal(data)?).map_err(|_| ())?
        } else {
            Index {
                key: key.clone(),
                ..Default::default()
            }
        };
        if index.key != key || index.blobs.len() > 2 * HISTORY_LIMIT || index.draft.len() > 16000 {
            return Err(());
        }
        let mut rows = vec![];
        let mut cache = HashMap::new();
        let mut total = 0;
        for name in &index.blobs {
            if name.len() != 64 || !name.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Err(());
            }
            let buf = read(&root.join(name), 2097152)?.ok_or(())?;
            total += buf.len();
            if total > 48 * 1024 * 1024 || id(&buf) != *name {
                return Err(());
            }
            let raw = unseal(&buf)?;
            cache.insert(hash(&raw), name.clone());
            rows.push(serde_json::from_slice(&raw).map_err(|_| ())?);
        }
        if !valid(&rows, binary) {
            return Err(());
        }
        Ok((
            Self {
                root,
                index,
                cache,
                revision: old.as_deref().map(hash),
            },
            rows,
        ))
    }
    fn commit(&mut self, rows: Option<Vec<Row>>, draft: Option<String>) -> Result<(), ()> {
        let root = &self.root;
        crate::paths::ensure_private_dir(root).map_err(|_| ())?;
        let path = root.join("index");
        let lock = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(root.join("lock"))
            .map_err(|_| ())?;
        lock.try_lock().map_err(|_| ())?;
        if read(&path, 4194304)?.as_deref().map(hash) != self.revision {
            return Err(());
        }
        let mut garbage = vec![];
        if let Some(rows) = rows {
            let mut next = HashMap::new();
            let mut names = vec![];
            let mut total = 0;
            for row in rows {
                let raw = serde_json::to_vec(&row).map_err(|_| ())?;
                let h = hash(&raw);
                let name = if let Some(name) = self.cache.get(&h).or_else(|| next.get(&h)) {
                    name.clone()
                } else {
                    let buf = protect::seal(&raw)?;
                    if buf.len() > 2097152 {
                        return Err(());
                    }
                    let name = id(&buf);
                    atomic(&root.join(&name), &buf)?;
                    name
                };
                total += fs::metadata(root.join(&name)).map_err(|_| ())?.len();
                if total > 48 * 1024 * 1024 {
                    return Err(());
                }
                next.insert(h, name.clone());
                names.push(name);
            }
            garbage = std::mem::replace(&mut self.index.blobs, names);
            self.cache = next;
        }
        if let Some(s) = draft {
            self.index.draft = s;
        }
        let bytes = protect::seal(&serde_json::to_vec(&self.index).map_err(|_| ())?)?;
        if bytes.len() > 4194304 {
            return Err(());
        }
        atomic(&path, &bytes)?;
        self.revision = Some(hash(&bytes));
        for name in garbage {
            if !self.index.blobs.contains(&name) {
                let _ = fs::remove_file(root.join(name));
            }
        }
        Ok(())
    }
}
enum Change {
    Queue(Option<Box<flow::Flow>>),
    Rows(Vec<Row>),
    Draft(String),
}
struct Writer {
    tx: Option<mpsc::Sender<Change>>,
    thread: Option<thread::JoinHandle<()>>,
}
impl Drop for Writer {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
type Loaded = Result<(Disk, Vec<Row>, Option<(PathBuf, String)>), ()>;
#[derive(Default)]
pub(super) struct Archive {
    loading: Option<mpsc::Receiver<Loaded>>,
    key: String,
    writer: Option<Writer>,
    legacy: Option<(PathBuf, String)>,
    draft: String,
    pub(super) enabled: bool,
    pub(super) failed: bool,
}
impl Archive {
    fn start(&mut self, mut disk: Disk) -> Result<(), ()> {
        let (tx, rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("cn-history".into())
            .spawn(move || {
                while let Ok(first) = rx.recv() {
                    let mut rows = None;
                    let mut draft = None;
                    for change in std::iter::once(first).chain(rx.try_iter()) {
                        match change {
                            Change::Queue(q) => disk.index.resume = q.map(|v| *v),
                            Change::Rows(r) => rows = Some(r),
                            Change::Draft(d) => draft = Some(d),
                        }
                    }
                    if disk.commit(rows, draft).is_err() {
                        break;
                    }
                }
            })
            .map_err(|_| ())?;
        self.writer = Some(Writer {
            tx: Some(tx),
            thread: Some(thread),
        });
        Ok(())
    }
    fn send(&mut self, msg: Change) {
        if self.enabled
            && !self.failed
            && self
                .writer
                .as_ref()
                .and_then(|w| w.tx.as_ref())
                .is_none_or(|s| s.send(msg).is_err())
        {
            self.failed = true;
        }
    }
    pub(super) fn queue(&mut self, flow: Option<flow::Flow>) {
        self.send(Change::Queue(flow.map(Box::new)));
    }
    pub(super) fn save(&mut self, history: &[Exchange]) {
        if self.enabled {
            self.send(Change::Rows(
                history
                    .iter()
                    .filter_map(|e| Some((e.request.clone(), e.answer.as_ref().ok()?.clone())))
                    .collect(),
            ));
        }
    }
    pub(super) fn checkpoint(&mut self, q: &str) {
        if self
            .writer
            .as_ref()
            .and_then(|w| w.thread.as_ref())
            .is_some_and(|t| t.is_finished())
        {
            self.failed = true;
        }
        if self.enabled && self.draft != q {
            self.draft = q.to_owned();
            self.send(Change::Draft(self.draft.clone()));
        }
    }
}
impl Chat {
    pub(super) fn bind(&mut self, binary: &str, store: &str, enabled: bool) {
        let key = scope(&self.project, store, binary);
        if self.archive.key == key && self.archive.enabled == enabled {
            return;
        }
        if !self.archive.key.is_empty() {
            self.stop();
            self.flow = Default::default();
            self.history.clear();
            self.context.clear();
            self.page = None;
            self.question.clear();
            self.confirm_clear = false;
            self.review = false;
            self.observed = None;
        }
        self.archive = Archive {
            key: key.clone(),
            enabled,
            ..Default::default()
        };
        if !enabled {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.archive.loading = Some(rx);
        let slot = self.legacy_slot;
        let binary = binary.to_owned();
        let store = store.to_owned();
        let _ = thread::Builder::new()
            .name("cn-history-load".into())
            .spawn(move || {
                let binary = binary.as_str();
                let load: Loaded = (|| {
                    let base = crate::paths::profile_override()
                        .map(PathBuf::from)
                        .or_else(|| eframe::storage_dir(crate::paths::APP_ID))
                        .ok_or(())?;
                    let path = base.join("chat-v1").join(format!(
                        "{}.json",
                        id(format!("{store}\0{binary}").as_bytes())
                    ));
                    let dir = base.join("chat-v4");
                    let (mut disk, mut rows) = Disk::open(dir.join(&key), key, binary)?;
                    if disk.revision.is_none()
                        && let Some(n) = slot
                    {
                        let old = scope(&n.to_string(), &store, binary);
                        let (prior, items) = Disk::open(dir.join(&old), old, binary)?;
                        if prior.revision.is_some() {
                            rows = items;
                            disk.commit(Some(rows.clone()), Some(prior.index.draft))?;
                        }
                    }
                    let legacy = (disk.revision.is_none() && path.is_file())
                        .then(|| (path, binary.to_owned()));
                    if disk
                        .index
                        .resume
                        .as_ref()
                        .is_some_and(|q| !q.matches(binary))
                    {
                        return Err(());
                    }
                    Ok((disk, rows, legacy))
                })();
                let _ = tx.send(load);
            });
    }
    pub(super) fn load_archive(&mut self) -> bool {
        let Some(rx) = &self.archive.loading else {
            return true;
        };
        let res = match rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(_) => Err(()),
        };
        self.archive.loading = None;
        let load = (|| {
            let (disk, rows, legacy) = res?;
            self.archive.legacy = legacy;
            if let Some(mut q) = disk.index.resume.clone().filter(|q| q.active()) {
                q.paused = true;
                q.status = tr("Recovered queue. Review before resuming.").into();
                self.flow = q;
            }
            self.question.clone_from(&disk.index.draft);
            self.archive.draft.clone_from(&self.question);
            self.history = rows
                .into_iter()
                .map(|(request, s)| Exchange {
                    request,
                    answer: Ok(s),
                })
                .collect();
            self.archive.start(disk)
        })();
        self.archive.failed = load.is_err();
        true
    }
    pub(super) fn legacy_button(&mut self, ui: &mut egui::Ui) {
        if self.history.is_empty()
            && self.archive.legacy.is_some()
            && ui
                .button(tr("Copy shared v3 history into this project"))
                .clicked()
            && let Some((path, binary)) = self.archive.legacy.take()
        {
            let data = read(&path, 48 * 1024 * 1024)
                .ok()
                .flatten()
                .and_then(|b| protect::open(&b).ok())
                .and_then(|b| serde_json::from_slice::<Vec<Row>>(&b).ok())
                .filter(|r| valid(r, &binary));
            if let Some(rows) = data {
                self.history = rows
                    .into_iter()
                    .map(|(request, s)| Exchange {
                        request,
                        answer: Ok(s),
                    })
                    .collect();
                self.archive.save(&self.history);
            } else {
                crate::theme::widgets::flash(ui.ctx(), tr("Cannot read legacy history"));
            }
        }
    }
}

#[test]
fn archive_is_opt_in_and_detects_stale_writes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("data");
    let open = || Disk::open(root.clone(), "test".into(), "a").unwrap().0;
    let mut other = open();
    let mut archive = Archive::default();
    archive.save(&[]);
    assert!(!root.exists());
    archive.enabled = true;
    archive.start(open()).unwrap();
    archive.checkpoint("中文草稿");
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
            model: String::new(),
            provider: Provider::Codex,
            context: String::new(),
            favorite: false,
            mode: Mode::Ask,
            question: "返回值？".into(),
        },
        answer: Ok("七".into()),
    };
    archive.save(&[entry]);
    drop(archive);
    let mut disk = open();
    assert_eq!(disk.index.draft, "中文草稿");
    let blobs = disk.index.blobs.clone();
    assert_eq!(blobs.len(), 1);
    disk.commit(None, Some("草稿2".into())).unwrap();
    assert_eq!(blobs, open().index.blobs);
    assert!(other.commit(None, None).is_err());
    assert!(Disk::open(root.clone(), "test".into(), "different").is_err());
    assert!(Disk::open(root.clone(), "other".into(), "a").is_err());
    assert_ne!(scope("1", "store", "a"), scope("2", "store", "a"));
    disk.commit(Some(vec![]), None).unwrap();
    assert!(!root.join(&blobs[0]).exists());
}
