// theme-lint: 0
//! On-demand, bounded comparison of the function indexes already in memory.
use super::*;
use crate::views::inspection::DetailPanel;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Comparison {
    query: String,
    differences: bool,
    result: Option<Snapshot>,
}
struct Snapshot {
    keys: Vec<(u64, u64, u64, usize)>,
    titles: Vec<String>,
    ids: Vec<String>,
    entries: Vec<Entry>,
    total: usize,
    limited: bool,
}
#[derive(Clone)]
struct Cell {
    address: u64,
    size: Option<u64>,
}
struct Entry {
    name: String,
    cells: Vec<Option<Cell>>,
    ambiguous: bool,
}
impl Entry {
    fn differs(&self) -> bool {
        self.ambiguous
            || self.cells.iter().any(Option::is_none)
            || self
                .cells
                .windows(2)
                .any(|pair| match (&pair[0], &pair[1]) {
                    (Some(a), Some(b)) => a.address != b.address || a.size != b.size,
                    _ => true,
                })
    }
}

fn keys(tabs: &[Tab]) -> Vec<(u64, u64, u64, usize)> {
    tabs.iter()
        .filter_map(|t| {
            t.state
                .binary
                .as_ref()
                .map(|b| (t.uid, b.generation, b.revision(), b.functions.len()))
        })
        .collect()
}
fn identity(shown: &str, address: u64) -> String {
    if shown.is_empty() {
        format!("@{address:#x}")
    } else {
        shown.to_owned()
    }
}

#[test]
fn long_symbol_suffixes_are_significant() {
    let prefix = "ns".repeat(120);
    assert_ne!(
        identity(&(prefix.clone() + "A"), 1),
        identity(&(prefix + "B"), 1)
    );
    assert_ne!(identity("", 1), identity("", 2));
}

fn snapshot(tabs: &[Tab], query: &str, only_diff: bool) -> Snapshot {
    let columns: Vec<_> = tabs
        .iter()
        .filter(|t| t.binary_id().is_some() && t.state.binary.is_some())
        .collect();
    let mut s = Snapshot {
        keys: keys(tabs),
        titles: vec![],
        ids: vec![],
        entries: vec![],
        total: 0,
        limited: columns.len() > 8,
    };
    let count = columns.len().min(8);
    let query = query.trim().to_lowercase();
    let mut rows = BTreeMap::new();
    for (i, t) in columns.into_iter().take(count).enumerate() {
        let Some(b) = t.state.binary.as_ref() else {
            continue;
        };
        s.titles.push(t.label());
        s.ids.push(t.binary_id().unwrap_or_default().to_owned());
        s.limited |= b.functions.len() > 25000
            || b.loading
            || b.total.is_some_and(|n| n > b.functions.len())
            || !b.partial_reasons.is_empty();
        for (index, r) in b.functions.iter().take(25000).enumerate() {
            let shown = b.shown_name(index);
            let label = identity(shown, r.address);
            if !query.is_empty()
                && !label.to_lowercase().contains(&query)
                && !format!("{:#x}", r.address).contains(&query)
            {
                continue;
            }
            let row = rows.entry(label.clone()).or_insert_with(|| Entry {
                name: label,
                cells: vec![None; count],
                ambiguous: false,
            });
            if row.cells[i].is_some() {
                row.ambiguous = true;
                continue;
            }
            row.cells[i] = Some(Cell {
                address: r.address,
                size: r.size,
            });
        }
    }
    for entry in rows.into_values().filter(|r| !only_diff || r.differs()) {
        s.total += 1;
        if s.entries.len() < 1000 {
            s.entries.push(entry)
        }
    }
    s
}

impl Comparison {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        tabs: &[Tab],
        active: usize,
        action: &mut Option<Action>,
    ) {
        ui.add(egui::Label::new(tr("Compares visible names, addresses and sizes, not function behavior. Up to 8 tabs and 25,000 rows per tab.")).wrap());
        ui.horizontal_wrapped(|ui| {
            let query = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .desired_width(185.)
                    .hint_text(tr("Function or address"))
                    .char_limit(120),
            );
            if query.changed()
                || ui
                    .checkbox(&mut self.differences, tr("Differences only"))
                    .changed()
            {
                self.result = None;
            }
            if ui.button(tr("Search open files")).clicked()
                || query.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
            {
                self.result = Some(snapshot(tabs, &self.query, self.differences));
            }
            if ui
                .add_enabled(
                    tabs.len() >= 2 && active < tabs.len(),
                    egui::Button::new(tr("Detailed pair diff")),
                )
                .clicked()
            {
                *action = Some(Action::Command(Command::Panel(DetailPanel::Diff)));
            }
        });
        let Some(s) = self.result.as_ref() else {
            ui.label(text::caption(tr(
                "Open files in tabs, then search. Leave the query empty to compare their indexes.",
            )));
            return;
        };
        if s.keys != keys(tabs) {
            ui.label(text::header(tr("Index changed. Refresh the comparison.")).color(DARK.warn));
            return;
        }
        ui.label(text::caption(format!(
            "{} / {}  ·  {}",
            s.entries.len(),
            s.total,
            tr("Rows shown / matches")
        )));
        if !s.entries.is_empty() {
            let mut counts = [0usize; 4];
            for row in &s.entries {
                counts[if row.ambiguous {
                    3
                } else if row.cells.iter().any(Option::is_none) {
                    2
                } else if row.differs() {
                    1
                } else {
                    0
                }] += 1;
            }
            ui.label(text::caption(tr("Visible index rows")));
            let width = ui.available_width();
            let (r, _) = ui.allocate_exact_size(egui::vec2(width, 9.), egui::Sense::hover());
            let mut x = r.left();
            let colors = [DARK.ok, DARK.observed, DARK.warn, DARK.text_muted];
            for (i, n) in counts.iter().enumerate() {
                let w = width * (*n as f32) / s.entries.len() as f32;
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(egui::pos2(x, r.top()), egui::vec2(w, r.height())),
                    0.,
                    colors[i],
                );
                x += w;
            }
            ui.horizontal_wrapped(|ui| {
                for (i, label) in [
                    "Same metadata",
                    "Moved or resized",
                    "Missing in index",
                    "Multiple",
                ]
                .iter()
                .enumerate()
                {
                    ui.label(
                        text::caption(format!("{}  {}", tr(label), counts[i])).color(colors[i]),
                    );
                }
            });
        }
        if s.limited {
            ui.label(
                text::caption(tr("Partial index. A blank cell does not prove absence."))
                    .color(DARK.warn),
            );
        }
        egui::ScrollArea::both()
            .id_salt("matrix")
            .max_height(300.)
            .show_rows(ui, 26., s.entries.len() + 1, |ui, range| {
                for row in range {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.;
                        let entry = row.checked_sub(1).and_then(|i| s.entries.get(i));
                        let label = entry.map_or_else(
                            || tr("Function").to_owned(),
                            |e| {
                                if e.ambiguous {
                                    format!("{} · {}", e.name, tr("Multiple"))
                                } else {
                                    e.name.clone()
                                }
                            },
                        );
                        let color = if entry.is_some_and(Entry::differs) {
                            DARK.warn
                        } else {
                            DARK.text_strong
                        };
                        ui.add_sized(
                            [165., 24.],
                            egui::Label::new(text::header(&label).color(color)).truncate(),
                        )
                        .on_hover_text(&label);
                        for (i, title) in s.titles.iter().enumerate() {
                            if let Some(entry) = entry {
                                if let Some(cell) = &entry.cells[i] {
                                    let label = format!(
                                        "{:#x}  ·  {} B",
                                        cell.address,
                                        cell.size.map_or_else(|| "?".into(), |n| n.to_string())
                                    );
                                    if ui
                                        .add_sized(
                                            [148., 24.],
                                            egui::Button::new(text::code_meta(label)).truncate(),
                                        )
                                        .on_hover_text(title)
                                        .clicked()
                                    {
                                        *action = Some(Action::Go(s.ids[i].clone(), cell.address));
                                    }
                                } else {
                                    ui.add_sized([148., 24.], egui::Label::new("—"));
                                }
                            } else {
                                ui.add_sized(
                                    [148., 24.],
                                    egui::Label::new(text::header(title).color(DARK.observed))
                                        .truncate(),
                                )
                                .on_hover_text(title);
                            }
                        }
                    });
                }
            });
    }
}

#[test]
fn comparison_handles_partial_duplicate_and_moved_rows() {
    let cell = Cell {
        address: 0,
        size: Some(7),
    };
    let mut entry = Entry {
        name: "example".into(),
        cells: vec![Some(cell.clone()), Some(cell)],
        ambiguous: false,
    };
    assert!(!entry.differs());
    entry.ambiguous = true;
    assert!(entry.differs());
    entry.ambiguous = false;
    entry.cells[1].as_mut().unwrap().address = 12;
    assert!(entry.differs());
    entry.cells[1] = None;
    assert!(entry.differs());
}
