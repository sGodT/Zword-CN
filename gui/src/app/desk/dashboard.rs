// theme-lint: 0
use super::*;

#[derive(Default)]
pub(super) struct Trail {
    by_project: std::collections::HashMap<usize, Vec<Visit>>,
}
struct Visit {
    binary: String,
    file: String,
    address: u64,
    label: String,
    at: std::time::Instant,
}
impl Trail {
    pub(super) fn visit(&mut self, slot: usize, tab: &Tab) {
        let Some(id) = tab.binary_id() else {
            return;
        };
        let Some((address, label)) = tab.project_location() else {
            return;
        };
        let entries = self.by_project.entry(slot).or_default();
        if entries
            .last()
            .is_some_and(|last| last.binary == id && last.address == address)
        {
            return;
        }
        entries.push(Visit {
            binary: id.into(),
            file: tab.label(),
            address,
            label,
            at: std::time::Instant::now(),
        });
        if entries.len() > 150 {
            entries.remove(0);
        }
    }
}
impl Desk {
    pub(super) fn dashboard(&mut self, ui: &mut Ui, tabs: &[Tab], action: &mut Option<Action>) {
        let slot = self.data.selected;
        let p = &self.data.projects[slot];
        let verified = p.notes.iter().filter(|n| n.color == 1).count();
        let mut next = None;
        let cols = if ui.available_width() < 420. { 2 } else { 4 };
        let cells = [
            ("Files", p.files.len(), 0),
            ("Verified", verified, 1),
            ("Review", p.notes.len() - verified, 1),
            ("Local library", p.docs.len(), 6),
        ];
        for row in cells.chunks(cols) {
            ui.columns(cols, |columns| {
                for (u, (label, value, page)) in columns.iter_mut().zip(row) {
                    let title = format!("{}\n{}", value, tr(label));
                    if u.add_sized(
                        [u.available_width(), 60.],
                        egui::Button::new(text::header(title).color(DARK.observed))
                            .fill(DARK.active_fill),
                    )
                    .clicked()
                    {
                        next = Some(*page);
                    }
                }
            });
        }
        if !p.notes.is_empty() {
            let pct = verified as f32 / p.notes.len() as f32;
            ui.add(egui::ProgressBar::new(pct).text(format!(
                "{}  {verified}/{}",
                tr("Verified"),
                p.notes.len()
            )));
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Knowledge graph")).clicked() {
                next = Some(9);
            }
            if ui.button(tr("Chinese reading report")).clicked() {
                self.chinese_report = true;
                self.verified_only = true;
                next = Some(3);
            }
            if ui.button(tr("Compare files")).clicked() {
                next = Some(4);
            }
            if ui.button(tr("Extensions")).clicked() {
                next = Some(5);
            }
            if ui.button(tr("Workspace layout")).clicked() {
                next = Some(7);
            }
        });
        if !p.background.trim().is_empty() {
            ui.label(text::caption(&p.background));
        }
        widgets::rule(ui);
        let entries = self.trail.by_project.entry(slot).or_default();
        ui.horizontal_wrapped(|ui| {
            ui.label(text::header(tr("Reading timeline")));
            ui.label(text::caption(tr("Memory only")));
            if ui.small_button(tr("Clear timeline")).clicked() {
                entries.clear();
            }
        });
        if entries.is_empty() {
            ui.label(tr("Open a file and select a function to record a visit."));
        }
        for visit in entries.iter().rev() {
            let available = tabs.iter().any(|t| t.binary_id() == Some(&visit.binary));
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    text::code_meta(format!("{} s", visit.at.elapsed().as_secs()))
                        .color(DARK.text_muted),
                );
                if ui
                    .add_enabled(
                        available,
                        egui::Button::new(format!("{}   {:#x}", visit.file, visit.address)),
                    )
                    .clicked()
                {
                    *action = Some(Action::Go(visit.binary.clone(), visit.address));
                }
                ui.label(&visit.label);
            });
        }
        if let Some(page) = next {
            self.open(page);
        }
    }
}
pub(super) fn chinese(p: &Project) -> String {
    use std::fmt::Write;
    let verified = p.notes.iter().filter(|n| n.color == 1).count();
    let mut text = format!(
        "{} · 项目阅读报告\n\n一、范围\n引用文件 {} 份，已核实笔记 {} 条，未核实 {} 条。\n本报告只汇总人工核实的笔记。\n",
        p.name,
        p.files.len(),
        verified,
        p.notes.len() - verified
    );
    for file in &p.files {
        if let Some(name) = file.file_name() {
            let _ = writeln!(text, "• {}", name.to_string_lossy());
        }
    }
    text.push_str("\n二、已核实结论与出处\n");
    if verified == 0 {
        text.push_str("暂无已核实结论。\n");
    }
    for (i, n) in p.notes.iter().filter(|n| n.color == 1).enumerate() {
        let _ = writeln!(
            text,
            "\n{}. {}  ·  {}  {:#x}\n{}\n{}",
            i + 1,
            n.label,
            n.file,
            n.address,
            n.category,
            n.body
        );
    }
    text.push_str("\n三、复核清单\n逐条对照文件版本、代码位置及笔记原文。模型解释仅供参考。\n");
    text
}
#[test]
fn chinese_report_excludes_unapproved_content_and_private_background() {
    let mut d = Desk::default();
    d.add_reply(
        "demo.o".into(),
        "id".into(),
        7,
        "entry".into(),
        "unverified".into(),
    );
    let p = &mut d.data.projects[0];
    p.background = "exclude".into();
    let report = chinese(p);
    assert!(!report.contains("unverified") && !report.contains("exclude"));
    p.notes[0].color = 1;
    assert!(chinese(p).contains("0x7"));
}
