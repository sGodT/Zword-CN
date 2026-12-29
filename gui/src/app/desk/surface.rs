// theme-lint: 0
use super::*;
#[derive(Default)]
pub(super) struct Pins {
    list: Vec<(u64, u64, String)>,
    zoom: f32,
}

impl Desk {
    pub(in crate::app) fn launch_cards(&mut self, ui: &mut Ui) {
        self.data.repair();
        let p = &self.data.projects[self.data.selected];
        let cards = [
            (0, "Projects", p.name.clone()),
            (
                6,
                "Project memory",
                format!("{}  {}", p.docs.len(), tr("Files")),
            ),
            (
                8,
                "Dashboard",
                format!("{}  {}", p.notes.len(), tr("Notes")),
            ),
            (7, "Workspace layout", tr("Settings").to_string()),
        ];
        let width = ui.available_width().min(650.);
        ui.allocate_ui_with_layout(
            egui::vec2(width, 86.),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 10.;
                for (i, (page, title, hint)) in cards.into_iter().enumerate() {
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2((width - 30.) / 4., 82.),
                        egui::Sense::click(),
                    );
                    let ink = if response.hovered() || response.has_focus() {
                        DARK.observed
                    } else {
                        DARK.text_strong
                    };
                    ui.painter().rect_filled(
                        rect,
                        7.,
                        if response.hovered() {
                            DARK.active_fill
                        } else {
                            DARK.bg_panel
                        },
                    );
                    let at = rect.left_top() + egui::vec2(14., 12.);
                    ui.painter().text(
                        at,
                        egui::Align2::LEFT_TOP,
                        format!("0{}  /", i + 1),
                        crate::theme::fonts::mono(11.),
                        DARK.observed,
                    );
                    ui.painter().text(
                        at + egui::vec2(0., 20.),
                        egui::Align2::LEFT_TOP,
                        tr(title),
                        crate::theme::fonts::sans_semibold(14.),
                        ink,
                    );
                    ui.painter().text(
                        at + egui::vec2(0., 43.),
                        egui::Align2::LEFT_TOP,
                        hint.chars().take(9).collect::<String>(),
                        crate::theme::fonts::sans(12.),
                        DARK.text_muted,
                    );
                    if response.on_hover_text(tr(title)).clicked() {
                        self.open(page);
                    }
                }
            },
        );
    }
    pub(super) fn graph(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        let p = &self.data.projects[self.data.selected];
        let notes: Vec<_> = p.notes.iter().filter(|n| n.color == 1).take(36).collect();
        if notes.is_empty() {
            ui.label(tr("Verify a note to see it here."));
            return;
        }
        let z = &mut self.pins.zoom;
        if *z == 0. {
            *z = 1.;
        }
        ui.add(egui::Slider::new(z, 0.7..=1.8).text(tr("Zoom")));
        let width = ui.available_width().max(410.);
        egui::ScrollArea::horizontal()
            .id_salt("graph-scroll")
            .show(ui, |ui| {
                let w = width * *z;
                let h = (notes.len() as f32 * 38. + 24.) * *z;
                let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
                let mut files = Vec::<String>::new();
                for n in &notes {
                    if !files.contains(&n.binary) {
                        files.push(n.binary.clone());
                    }
                }
                let origin = rect.left_top();
                let root = origin + egui::vec2(w * 0.12, h * 0.5);
                let mut nodes = vec![(root, p.name.clone(), None)];
                for (idx, id) in files.iter().enumerate() {
                    let pt =
                        origin + egui::vec2(w * 0.42, h * (idx as f32 + 0.5) / files.len() as f32);
                    ui.painter()
                        .line_segment([root, pt], egui::Stroke::new(1., DARK.text_muted));
                    let mut title = String::new();
                    for (i, n) in notes.iter().enumerate().filter(|(_, n)| &n.binary == id) {
                        let pos = origin
                            + egui::vec2(w * 0.81, h * (i as f32 + 0.5) / notes.len() as f32);
                        title.clone_from(&n.file);
                        ui.painter()
                            .line_segment([pt, pos], egui::Stroke::new(1., DARK.observed));
                        nodes.push((pos, format!("{:#x}  {}", n.address, n.label), Some(*n)));
                    }
                    nodes.push((pt, title, None));
                }
                for (pos, title, note) in nodes {
                    let r = egui::Rect::from_center_size(
                        pos,
                        egui::vec2(w * if note.is_some() { 0.33 } else { 0.22 }, 28. * *z),
                    );
                    let response = ui.put(
                        r,
                        egui::Button::new(text::ui(title))
                            .fill(DARK.active_fill)
                            .truncate(),
                    );
                    if let Some(n) = note
                        && response.on_hover_text(&n.body).clicked()
                    {
                        *action = Some(Action::Go(n.binary.clone(), n.address));
                    }
                }
            });
    }
}
impl ZwordApp {
    pub(in crate::app) fn function_tabs(&mut self, ui: &mut Ui) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        if self.settings.private_session {
            self.desk.pins.list.clear();
            return;
        }
        let uid = tab.uid;
        let loc = tab.project_location();
        let pins = &mut self.desk.pins.list;
        pins.retain(|(id, _, _)| self.tabs.iter().any(|t| t.uid == *id));
        if pins.is_empty() && loc.is_none() {
            return;
        }
        let mut goto = None;
        let mut remove = None;
        let mut swap = None;
        egui::Panel::top("cn.function.tabs").show(ui, |ui| {
            egui::ScrollArea::horizontal()
                .id_salt("cn.pins")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if let Some((addr, title)) = &loc
                            && ui.small_button(tr("+ Pin function")).clicked()
                            && !pins.iter().any(|p| p.0 == uid && p.1 == *addr)
                        {
                            if pins.len() >= 32 {
                                pins.remove(0);
                            }
                            pins.push((uid, *addr, title.clone()));
                        }
                        for (i, (id, address, title)) in pins.iter().enumerate() {
                            ui.push_id(i, |ui| {
                                let r = ui.selectable_label(
                                    *id == uid && loc.as_ref().is_some_and(|l| l.0 == *address),
                                    format!(
                                        "{} · {address:#x}",
                                        title.chars().take(22).collect::<String>()
                                    ),
                                );
                                if r.clicked() {
                                    goto = Some((*id, *address));
                                }
                                r.context_menu(|ui| {
                                    if i > 0 && ui.button(tr("Move left")).clicked() {
                                        swap = Some((i - 1, i));
                                        ui.close();
                                    }
                                    if i + 1 < pins.len() && ui.button(tr("Move right")).clicked() {
                                        swap = Some((i, i + 1));
                                        ui.close();
                                    }
                                });
                                if ui.small_button("×").clicked() {
                                    remove = Some(i);
                                }
                            });
                        }
                    });
                });
        });
        if let Some(i) = remove {
            pins.remove(i);
        } else if let Some((i, j)) = swap {
            pins.swap(i, j);
        }
        if let Some((id, address)) = goto
            && let Some(i) = self.tabs.iter().position(|t| t.uid == id)
        {
            self.activate(i);
            self.tabs[i].project_goto(address);
        }
    }
}
