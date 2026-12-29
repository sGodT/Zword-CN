// theme-lint: 0
//! Projects reference files and keep local notes separate from engine annotations.
use super::*;
use crate::i18n::tr;
use crate::theme::{DARK, text, widgets};
mod controls;
mod report;

const KEY: &str = "zword-cn.projects.v1";
#[derive(Default, Clone, Serialize, Deserialize)]
struct Library {
    selected: usize,
    projects: Vec<Project>,
}

#[derive(Default, Clone, Serialize, Deserialize)]
struct Project {
    name: String,
    files: Vec<PathBuf>,
    notes: Vec<Note>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Note {
    file: String,
    binary: String,
    address: u64,
    label: String,
    category: String,
    body: String,
    previous: Vec<String>,
}
impl Note {
    fn edit(&mut self, new: &str) {
        if new.trim().is_empty() || self.body == new {
            return;
        }
        if self.previous.len() >= 10 {
            self.previous.remove(0);
        }
        self.previous
            .push(std::mem::replace(&mut self.body, new.to_owned()));
    }
    fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        [
            &self.file,
            &self.category,
            &self.label,
            &self.body,
            &format!("{:#x}", self.address),
        ]
        .iter()
        .any(|s| s.to_lowercase().contains(&query))
    }
}

impl Library {
    fn repair(&mut self) {
        if self.projects.is_empty() {
            self.projects.push(Project {
                name: tr("My project").into(),
                ..Default::default()
            });
        }
        self.selected = self.selected.min(self.projects.len() - 1);
    }
    fn add(&mut self, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty()
            || self
                .projects
                .iter()
                .any(|p| p.name.eq_ignore_ascii_case(name))
        {
            return false;
        }
        self.selected = self.projects.len();
        self.projects.push(Project {
            name: name.into(),
            ..Default::default()
        });
        true
    }
}

#[derive(Default)]
pub(super) struct Desk {
    pub(super) visible: bool,
    data: Library,
    page: usize,
    name: String,
    search: String,
    category: String,
    draft: String,
    edit: Option<(usize, String)>,
    removed: Option<(usize, Note)>,
    status: String,
    checks: Vec<(String, bool, String)>,
}

impl Desk {
    pub(super) fn restore(&mut self, storage: &dyn eframe::Storage) {
        self.data = eframe::get_value(storage, KEY).unwrap_or_default();
        self.data.repair();
    }
    pub(super) fn save(&self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, KEY, &self.data)
    }
    pub(super) fn open(&mut self, page: usize) {
        self.visible = true;
        self.page = page;
        self.status.clear();
        self.checks.clear();
    }
    fn switch(&mut self) {
        self.removed = None;
        self.edit = None;
        self.search.clear();
        self.draft.clear();
        self.category.clear();
        self.status.clear();
    }
}

enum Action {
    Open(Vec<PathBuf>),
    Go(String, u64),
    Command(Command),
    Settings,
}

#[test]
fn workspace_renders_in_all_schemes_at_narrow_widths() {
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let mut app = ZwordApp::with_context(&ctx, Settings::default(), Default::default());
    crate::i18n::Language::Chinese.activate();
    for scheme in [
        crate::theme::Scheme::Midnight,
        crate::theme::Scheme::Paper,
        crate::theme::Scheme::Classic,
    ] {
        crate::theme::set_scheme(&ctx, scheme);
        assert_eq!(crate::theme::palette(), scheme.colors());
        assert_eq!(
            text::title("Title").color_override(),
            Some(scheme.colors().text_strong)
        );
        assert_eq!(
            text::caption("Caption").color_override(),
            Some(scheme.colors().text_muted)
        );
        for page in 0..4 {
            app.desk.open(page);
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(610., 450.),
                    )),
                    ..Default::default()
                },
                |ui| {
                    app.desk_window(ui.ctx());
                },
            );
            output.textures_delta.clear();
            assert!(app.desk.visible);
        }
    }
    crate::i18n::Language::English.activate();
}

impl ZwordApp {
    pub(super) fn desk_strip(&mut self, ui: &mut Ui) {
        if self.tabs.is_empty() {
            return;
        }
        self.desk.data.repair();
        let d = &mut self.desk;
        let project = &d.data.projects[d.data.selected];
        let title = project.name.clone();
        let count = project.notes.len();
        let connected = self
            .tabs
            .get(self.active)
            .is_some_and(|tab| tab.engine().is_some());
        egui::Panel::top("cn.desk.strip")
            .frame(
                egui::Frame::NONE
                    .fill(DARK.bg_faint)
                    .inner_margin(egui::Margin::symmetric(9, 4)),
            )
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(text::header(tr("Projects")).color(DARK.observed))
                        .clicked()
                    {
                        d.open(0);
                    }
                    ui.add(egui::Label::new(text::ui(&title)).truncate())
                        .on_hover_text(&title);
                    widgets::vrule(ui);
                    if ui.button(format!("{}  {count}", tr("Notes"))).clicked() {
                        d.open(1);
                    }
                    if ui.button(tr("Export report")).clicked() {
                        d.open(3);
                    }
                    if ui
                        .button(
                            text::ui(if connected {
                                tr("MCP connected")
                            } else {
                                tr("Check MCP")
                            })
                            .color(if connected {
                                DARK.ok
                            } else {
                                DARK.text_muted
                            }),
                        )
                        .clicked()
                    {
                        d.open(2);
                    }
                });
            });
    }
    pub(super) fn desk_window(&mut self, ctx: &egui::Context) {
        if !self.desk.visible {
            return;
        }
        self.desk.data.repair();
        let mut action = None;
        let mut close = false;
        let d = &mut self.desk;
        let tab = self.tabs.get(self.active);
        let modal = egui::Modal::new(egui::Id::unique("cn.workspace"))
            .frame(
                egui::Frame::window(&ctx.global_style())
                    .inner_margin(16)
                    .corner_radius(8.),
            )
            .show(ctx, |ui| {
                ui.set_width((ctx.content_rect().width() - 72.).clamp(220., 696.));
                ui.spacing_mut().item_spacing = egui::vec2(8., 8.);
                ui.spacing_mut().interact_size.y = 26.;
                ui.spacing_mut().button_padding = egui::vec2(9., 4.);
                ui.horizontal(|ui| {
                    ui.label(text::title(tr("Project workspace")));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = ui.button(tr("Close")).clicked();
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    for (i, name) in ["Projects", "Notes", "Connection check", "Export report"]
                        .into_iter()
                        .enumerate()
                    {
                        if ui.selectable_value(&mut d.page, i, tr(name)).changed() {
                            d.status.clear();
                        }
                    }
                });
                widgets::rule(ui);
                egui::ScrollArea::vertical()
                    .id_salt(("desk", d.page))
                    .max_height((ctx.content_rect().height() - 195.).clamp(110., 475.))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if d.page != 2 {
                            let old = d.data.selected;
                            ui.horizontal_wrapped(|ui| {
                                for (idx, project) in d.data.projects.iter().enumerate() {
                                    ui.selectable_value(&mut d.data.selected, idx, &project.name);
                                }
                            });
                            if old != d.data.selected {
                                d.switch();
                            }
                        }
                        match d.page {
                            0 => d.files(ui, &self.tabs, self.active, &mut action),
                            1 => d.notes(ui, tab, &mut action),
                            2 => d.diagnostics(ui, tab, &self.settings, &self.options, &mut action),
                            _ => d.report(ui),
                        }
                    });
                if !d.status.is_empty() {
                    ui.label(&d.status);
                }
            });
        if modal.should_close() || close || action.is_some() {
            d.visible = false;
        }
        match action {
            Some(Action::Open(files)) => self.open_many(files),
            Some(Action::Go(id, addr)) => {
                if let Some(i) = self.tabs.iter().position(|t| t.binary_id() == Some(&id)) {
                    self.activate(i);
                    self.tabs[i].project_goto(addr);
                }
            }
            Some(Action::Command(cmd)) => {
                if let Some(t) = self.tabs.get_mut(self.active) {
                    t.run_command(ctx, cmd);
                }
            }
            Some(Action::Settings) => self.show_settings = true,
            None => {}
        }
    }
}
