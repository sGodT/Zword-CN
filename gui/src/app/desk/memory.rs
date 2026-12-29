// theme-lint: 0
use super::*;
use std::io::Read;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Document {
    name: String,
    body: String,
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
        if !matches!(ext.as_str(), "md" | "txt" | "rst") {
            return None;
        }
        let mut bytes = vec![];
        std::fs::File::open(path)
            .ok()?
            .take(262145)
            .read_to_end(&mut bytes)
            .ok()?;
        Self::from_bytes(path.file_name()?.to_string_lossy().into_owned(), bytes)
    }
}

#[derive(Default)]
pub(super) struct Search {
    pending: Option<std::sync::mpsc::Receiver<crate::tab::KnowledgeIndex>>,
    last: Option<String>,
    results: Vec<Vec<String>>,
}
impl Desk {
    pub(super) fn refresh_search(&mut self, ctx: &egui::Context) {
        let docs = &self.data.projects[self.data.selected].docs;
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
                    let _ = tx.send(crate::tab::KnowledgeIndex::build(data));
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
    fn context(&self) -> String {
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
            "Stored as local plain text. Only a manually attached excerpt goes to the model.",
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
            if ui.button(tr("Import text")).clicked()
                && let Some(path) = crate::file_dialog::new()
                    .add_filter("UTF-8", &["txt", "md", "rst"])
                    .pick_file()
            {
                if let Some(doc) = Document::read(&path)
                    && project.docs.len() < 16
                    && !project.docs.iter().any(|d| d.name == doc.name)
                {
                    project.docs.push(doc);
                    self.library = Default::default();
                    self.tools.index = None;
                    self.status.clear();
                } else {
                    self.status =
                        tr("Use a unique UTF-8 file up to 256 KiB, 16 per project.").into();
                }
            }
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
        if let Some(i) = remove {
            project.docs.remove(i);
            self.library = Default::default();
            self.tools.index = None;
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
