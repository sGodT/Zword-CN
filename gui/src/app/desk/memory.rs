// theme-lint: 0
use super::*;
use std::io::Read;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Document {
    name: String,
    body: String,
}
fn pdf_text(bytes: Vec<u8>) -> Option<Vec<u8>> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    if bytes.len() > 16777216 || !bytes.starts_with(b"%PDF-") {
        return None;
    }
    let exe = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join("zword-cn/support-v5/Scripts/python.exe");
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .args([
            "-I",
            "-c",
            r#"import sys,io
from pypdf import PdfReader
r=PdfReader(io.BytesIO(sys.stdin.buffer.read(16777217)))
if r.is_encrypted or len(r.pages)>100:sys.exit(1)
out=bytearray()
for page in r.pages:
    out.extend((page.extract_text()+'\n').encode('utf-8'))
    if len(out)>262144:sys.exit(1)
sys.stdout.buffer.write(out)"#,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut input = child.stdin.take()?;
    let mut output = child.stdout.take()?;
    std::thread::spawn(move || {
        let _ = input.write_all(&bytes);
    });
    let reader = std::thread::spawn(move || {
        let mut b = vec![];
        output.read_to_end(&mut b).ok()?;
        Some(b)
    });
    let start = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait().ok()? {
            return if status.success() {
                reader.join().ok()?
            } else {
                None
            };
        }
        if start.elapsed().as_secs() > 20 {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
}
#[test]
fn document_formats_are_bounded() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("doc.json");
    std::fs::write(&file, br#"{"count":1}"#).unwrap();
    assert!(Document::read(&file).unwrap().body.contains(" 1"));
    std::fs::write(&file, b"{bad").unwrap();
    assert!(Document::read(&file).is_none());
    assert!(pdf_text(vec![0]).is_none());
}
#[test]
#[ignore = "requires the optional PDF environment"]
fn pdf_local_sample() {
    let b = std::fs::read(std::env::var_os("ZCN_PDF_SAMPLE").unwrap()).unwrap();
    assert!(
        String::from_utf8(pdf_text(b).unwrap())
            .unwrap()
            .contains("Local sample")
    );
}
impl Document {
    fn from_bytes(name: String, bytes: Vec<u8>) -> Option<Self> {
        if bytes.len() > 262144 || bytes.contains(&0) {
            return None;
        }
        let body = String::from_utf8(bytes)
            .ok()?
            .trim_start_matches('\u{feff}')
            .trim()
            .to_string();
        (!body.is_empty()).then_some(Self { name, body })
    }
    fn read(path: &std::path::Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?.to_lowercase();
        if !matches!(ext.as_str(), "md" | "txt" | "rst" | "json" | "pdf") {
            return None;
        }
        let mut bytes = vec![];
        std::fs::File::open(path)
            .ok()?
            .take(if ext == "pdf" { 16777217 } else { 262145 })
            .read_to_end(&mut bytes)
            .ok()?;
        if ext == "pdf" {
            bytes = pdf_text(bytes)?;
        }
        if ext == "json" {
            let v: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
            bytes = serde_json::to_vec_pretty(&v).ok()?;
        }
        Self::from_bytes(path.file_name()?.to_string_lossy().into_owned(), bytes)
    }
}

#[derive(Default)]
pub(super) struct Search {
    importing: Option<std::sync::mpsc::Receiver<Option<Document>>>,
    previous: Option<std::sync::Arc<crate::tab::KnowledgeIndex>>,
    jump: Option<(usize, usize)>,
    pending: Option<std::sync::mpsc::Receiver<crate::tab::KnowledgeIndex>>,
    last: Option<String>,
    results: Vec<Vec<String>>,
}
impl Desk {
    pub(super) fn refresh_search(&mut self, ctx: &egui::Context) {
        let p = &mut self.data.projects[self.data.selected];
        if let Some(rx) = &self.library.importing {
            match rx.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(150));
                }
                Ok(Some(doc)) if p.docs.len() < 16 => {
                    if let Some(old) = p.docs.iter_mut().find(|d| d.name == doc.name) {
                        *old = doc;
                    } else {
                        p.docs.push(doc);
                    }
                    self.library = Search {
                        previous: self.tools.index.take(),
                        ..Default::default()
                    };
                    self.status.clear();
                    self.tools.attachment.clear();
                }
                _ => {
                    self.library.importing = None;
                    self.status =
                        tr("Cannot import document. Check format, size and PDF support.").into();
                }
            }
        }
        let docs = &p.docs;
        if docs.is_empty() || self.tools.index.is_some() {
            return;
        }
        if let Some(rx) = &self.library.pending {
            match rx.try_recv() {
                Ok(index) => {
                    self.tools.index = Some(std::sync::Arc::new(index));
                    self.library.pending = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.library.pending = None;
                    self.status = tr("Index unavailable").into();
                }
                Err(_) => {}
            }
        } else if self.page == 6 && self.visible {
            let old = self.library.previous.take();
            let model = p.model.clone();
            let data = docs
                .iter()
                .map(|d| (d.name.clone(), d.body.clone()))
                .collect();
            let (tx, rx) = std::sync::mpsc::channel();
            let repaint = ctx.clone();
            self.library.pending = Some(rx);
            let _ = std::thread::Builder::new()
                .name("cn-docs".into())
                .spawn(move || {
                    let _ = tx.send(crate::tab::KnowledgeIndex::refresh(data, model, old));
                    repaint.request_repaint();
                });
        }
    }
}
impl Project {
    pub(super) fn verified(&self) -> Self {
        Self {
            name: self.name.clone(),
            files: self.files.clone(),
            notes: self
                .notes
                .iter()
                .filter(|n| n.color == 1)
                .cloned()
                .collect(),
            ..Default::default()
        }
    }
    pub(super) fn context(&self) -> String {
        let mut content = self.background.clone();
        for n in self.notes.iter().filter(|n| n.color == 1) {
            content.push_str(&format!(
                "\n[{} {:#x} {}] {}",
                n.file, n.address, n.label, n.body
            ));
            if content.len() > 16000 {
                break;
            }
        }
        content.trim().chars().take(4000).collect()
    }
}
impl Desk {
    pub(super) fn memory(&mut self, ui: &mut Ui) {
        self.refresh_search(ui.ctx());
        let project = &mut self.data.projects[self.data.selected];
        ui.label(text::header(tr("Project background")));
        ui.label(tr(
            "Only approved excerpts are attached. Windows encrypts the project locally.",
        ));
        ui.add(
            egui::TextEdit::multiline(&mut project.background)
                .desired_width(f32::INFINITY)
                .desired_rows(3)
                .char_limit(2000),
        );
        if ui
            .button(tr("Prepare background and verified notes"))
            .clicked()
        {
            self.tools.attachment = project.context();
        }
        widgets::rule(ui);
        ui.horizontal_wrapped(|ui| {
            ui.label(text::header(tr("Local library")));
            if ui.add_enabled(self.library.importing.is_none(),egui::Button::new(tr("Import or refresh"))).on_hover_text(tr("Matching names replace the indexed copy. Up to 16 documents, 256 KiB of text each.")).clicked()
                && let Some(path)=crate::file_dialog::new().add_filter("Text / PDF",&["txt","md","rst","json","pdf"]).pick_file(){
                let(tx,rx)=std::sync::mpsc::channel();self.library.importing=Some(rx);
                let ctx=ui.ctx().clone();std::thread::spawn(move||{let _=tx.send(Document::read(&path));ctx.request_repaint();});
            }
            if self.library.importing.is_some(){ui.spinner();}
            if ui.button(tr("Load vectors")).clicked()&&let Some(path)=crate::file_dialog::new().add_filter("Word2Vec",&["vec"]).pick_file(){
                let mut buf=vec![];
                if std::fs::File::open(&path).and_then(|f|f.take(2097153).read_to_end(&mut buf)).is_ok()
                &&let Some(m)=crate::tab::LocalModel::parse(path.file_name().unwrap_or_default().to_string_lossy().into(),&buf){
                    project.model=m;self.library=Default::default();self.tools.index=None;
                }else{self.status=tr("Invalid vector file").into();}
            }
            if project.model.name.is_empty(){ui.label("Hash · 256");}else{
                ui.label(&project.model.name);
                if ui.small_button(tr("Reset model")).clicked(){project.model=Default::default();self.library=Default::default();self.tools.index=None;}
            }
            if let Some(index)=&self.tools.index{let (n,m)=index.counts();ui.label(format!("{n} · {m} {}",tr("chunks reused")));}
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.query)
                .hint_text(tr("Search all documents"))
                .char_limit(150)
                .desired_width(f32::INFINITY),
        );
        let q = self.query.trim().to_lowercase();
        if let Some(index) = &self.tools.index {
            if self.library.last.as_ref() != Some(&q) {
                self.library.results = index.search(&q);
                self.library.last = Some(q);
            }
        } else if !project.docs.is_empty() {
            ui.spinner();
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        let mut remove = None;
        for (i, doc) in project.docs.iter().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(text::header(&doc.name));
                    if ui.small_button(tr("Remove")).clicked() {
                        remove = Some(i);
                    }
                });
                for line in self.library.results.get(i).into_iter().flatten() {
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button(tr("Go to line")).clicked()
                            && let Some(n) = line
                                .split_once("] ")
                                .and_then(|v| v.0.rsplit_once(" L"))
                                .and_then(|v| v.1.parse::<usize>().ok())
                        {
                            self.library.jump = Some((i, n));
                        }
                        if ui.small_button(tr("Add excerpt")).clicked() {
                            let a = &mut self.tools.attachment;
                            *a = format!("{}\n{}", a, line)
                                .trim()
                                .chars()
                                .take(4000)
                                .collect();
                        }
                        ui.add(egui::Label::new(line).wrap().selectable(true));
                    });
                }
            });
        }
        if let Some((i, n)) = self.library.jump
            && let Some(doc) = project.docs.get(i)
        {
            ui.label(text::header(format!("{} · L{n}", doc.name)));
            for (j, l) in doc
                .body
                .lines()
                .enumerate()
                .skip(n.saturating_sub(3))
                .take(5)
            {
                ui.label(
                    text::ui(format!(
                        "{}   {}",
                        j + 1,
                        l.chars().take(620).collect::<String>()
                    ))
                    .color(if j + 1 == n {
                        DARK.observed
                    } else {
                        DARK.text_strong
                    }),
                );
            }
        }
        if let Some(i) = remove {
            project.docs.remove(i);
            self.library = Search {
                previous: self.tools.index.take(),
                ..Default::default()
            };
            self.tools.attachment.clear();
        }
        widgets::rule(ui);
        ui.label(text::header(format!(
            "{} · {}/4000",
            tr("Excerpt preview"),
            self.tools.attachment.chars().count()
        )));
        ui.add(
            egui::TextEdit::multiline(&mut self.tools.attachment)
                .desired_width(f32::INFINITY)
                .char_limit(4000)
                .desired_rows(4),
        );
        if ui.small_button(tr("Clear excerpt")).clicked() {
            self.tools.attachment.clear();
        }
    }
}
#[test]
fn library_validates_and_cites_source_lines() {
    let doc =
        Document::from_bytes("doc.md".into(), "\u{feff}data\n规格 API".as_bytes().into()).unwrap();
    assert_eq!(
        crate::tab::KnowledgeIndex::build(vec![(doc.name, doc.body)]).search("api 规格")[0][0],
        "[doc.md L2] 规格 API"
    );
    assert!(Document::from_bytes("x".into(), vec![0]).is_none());
    assert!(Document::from_bytes("x".into(), vec![42; 262145]).is_none());
}
#[test]
fn approvals_expire_after_edit() {
    let mut d = Desk::default();
    d.add_reply("a".into(), "id".into(), 1, "entry".into(), "draft".into());
    let p = &mut d.data.projects[0];
    assert!(p.verified().notes.is_empty());
    assert!(p.context().is_empty());
    p.notes[0].color = 1;
    assert!(p.context().contains("draft"));
    p.notes[0].edit("corrected");
    assert!(p.verified().notes.is_empty());
}
