// theme-lint: 0
use super::*;
use crate::tab::protect;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::io::{Read, Write};
const PREFIX: &str = "ZCN5:";
const LIMIT: usize = 32 * 1024 * 1024;

pub(super) fn identity() -> String {
    use std::hash::{BuildHasher, RandomState};
    let rng = RandomState::new();
    let seed = (std::time::SystemTime::now(), std::process::id());
    let mut b =
        ((rng.hash_one((seed, 1)) as u128) << 64 | rng.hash_one((seed, 2)) as u128).to_be_bytes();
    b[6] = (b[6] & 15) | 64;
    b[8] = (b[8] & 63) | 128;
    let s = format!("{:032x}", u128::from_be_bytes(b));
    format!(
        "{}-{}-{}-{}-{}",
        &s[..8],
        &s[8..12],
        &s[12..16],
        &s[16..20],
        &s[20..]
    )
}
fn unpack<T: serde::de::DeserializeOwned>(buf: &[u8]) -> Option<T> {
    if !buf.starts_with(b"ZCN2\0") {
        return None;
    }
    serde_json::from_slice(&protect::open(buf).ok()?).ok()
}
impl Desk {
    pub(super) fn load_projects(&mut self, storage: &dyn eframe::Storage) {
        let Some(s) = storage.get_string(KEY) else {
            return;
        };
        let data = if let Some(s) = s.strip_prefix(PREFIX) {
            STANDARD.decode(s).ok().and_then(|b| unpack(&b))
        } else {
            eframe::get_value(storage, KEY)
        };
        self.locked = data.is_none();
        if let Some(d) = data {
            self.data = d;
        }
    }
    pub(super) fn save_projects(&self, storage: &mut dyn eframe::Storage) {
        if self.locked {
            return;
        }
        #[cfg(windows)]
        if let Ok(bytes) = serde_json::to_vec(&self.data)
            && let Ok(buf) = protect::seal(&bytes)
        {
            storage.set_string(KEY, format!("{PREFIX}{}", STANDARD.encode(buf)));
        }
        #[cfg(not(windows))]
        eframe::set_value(storage, KEY, &self.data);
    }
    fn insert_copy(&mut self, mut p: Project) {
        p.uuid = identity();
        p.legacy_slot = None;
        p.archived = false;
        let base = p.name.clone();
        for n in 2.. {
            if !self
                .data
                .projects
                .iter()
                .any(|d| d.name.eq_ignore_ascii_case(&p.name))
            {
                break;
            }
            p.name = format!("{base} ({n})");
        }
        self.data.selected = self.data.projects.len();
        self.data.projects.push(p);
        self.switch();
    }
    pub(super) fn transfer(&mut self, ui: &mut Ui) {
        let i = self.data.selected;
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Duplicate project")).clicked() {
                self.insert_copy(self.data.projects[i].clone());
                return;
            }
            if ui
                .button(tr(if self.data.projects[i].archived {
                    "Restore project"
                } else {
                    "Archive project"
                }))
                .clicked()
            {
                self.data.projects[i].archived ^= true;
                if self.data.projects[i].archived
                    && let Some(j) = self.data.projects.iter().position(|p| !p.archived)
                {
                    self.data.selected = j;
                    self.switch();
                }
                return;
            }
            ui.checkbox(&mut self.show_archived, tr("Archived"));
            if ui
                .add_enabled(cfg!(windows), egui::Button::new(tr("Encrypted export")))
                .on_hover_text(tr(
                    "Same Windows account. File links and chats are excluded.",
                ))
                .clicked()
                && let Some(path) = crate::file_dialog::new()
                    .set_file_name("project.zcn")
                    .save_file()
            {
                let mut p = self.data.projects[i].clone();
                p.files.clear();
                p.legacy_slot = None;
                let ok = serde_json::to_vec(&p)
                    .ok()
                    .and_then(|b| protect::seal(&b).ok())
                    .filter(|b| b.len() <= LIMIT)
                    .is_some_and(|b| {
                        std::fs::File::create_new(path)
                            .and_then(|mut f| {
                                f.write_all(&b)?;
                                f.sync_all()
                            })
                            .is_ok()
                    });
                self.status = tr(if ok {
                    "Project exported"
                } else {
                    "Export failed. Use a new file name."
                })
                .into();
            }
            if ui
                .add_enabled(cfg!(windows), egui::Button::new(tr("Import backup")))
                .clicked()
                && let Some(path) = crate::file_dialog::new()
                    .add_filter("Zword-CN", &["zcn"])
                    .pick_file()
            {
                let mut b = vec![];
                if std::fs::File::open(path)
                    .and_then(|f| f.take(LIMIT as u64 + 1).read_to_end(&mut b))
                    .is_ok()
                    && b.len() <= LIMIT
                    && let Some(mut p) = unpack::<Project>(&b)
                    && p.docs.len() <= 16
                    && p.notes.iter().all(|n| n.color <= 3)
                {
                    p.files.clear();
                    self.insert_copy(p);
                } else {
                    self.status = tr("Cannot read this backup").into();
                }
            }
        });
        ui.label(text::code_meta(
            &self.data.projects[self.data.selected].uuid,
        ));
    }
}
#[test]
fn migration_and_copy_are_isolated() {
    let mut d = Desk::default();
    d.data.projects.push(Project::default());
    d.data.repair();
    let id = d.data.projects[0].uuid.clone();
    d.insert_copy(d.data.projects[0].clone());
    d.data.repair();
    assert_eq!(d.data.projects[0].uuid, id);
    assert_ne!(id, d.data.projects[1].uuid);
    assert_eq!(d.data.projects[0].legacy_slot, Some(0));
    assert_eq!(d.data.projects[1].legacy_slot, None);
    #[cfg(windows)]
    {
        let mut b = protect::seal(&serde_json::to_vec(&d.data).unwrap()).unwrap();
        assert_eq!(unpack::<Library>(&b).unwrap().projects[0].uuid, id);
        b.pop();
        assert!(unpack::<Library>(&b).is_none());
    }
}
