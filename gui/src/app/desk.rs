// theme-lint: 0
//! Projects reference files and keep local notes separate from engine annotations.
use super::*;
use crate::i18n::tr;
use crate::theme::{DARK, text, widgets};
mod compare;
mod controls;
mod dashboard;
mod hub;
mod memory;
mod report;
mod surface;
mod updates;
mod vault;
mod workspace;

const KEY: &str = "zword-cn.projects.v1";
#[derive(Default, Clone, Serialize, Deserialize)]
struct Library {
    selected: usize,
    projects: Vec<Project>,
}

#[derive(Default, Clone, Serialize, Deserialize)]
struct Project {
    #[serde(default)]
    uuid: String,
    #[serde(default)]
    legacy_slot: Option<usize>,
    #[serde(default)]
    archived: bool,
    #[serde(default)]
    report_layout: String,
    #[serde(default)]
    model: crate::tab::LocalModel,
    name: String,
    files: Vec<PathBuf>,
    notes: Vec<Note>,
    #[serde(default)]
    background: String,
    #[serde(default)]
    docs: Vec<memory::Document>,
    #[serde(default)]
    draft: String,
    #[serde(default)]
    category: String,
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
    #[serde(default)]
    color: usize,
}
impl Note {
    fn edit(&mut self, new: &str) {
        if new.trim().is_empty() || self.body == new {
            return;
        }
        if self.color == 1 {
            self.color = 2;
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
        for (i, p) in self.projects.iter_mut().enumerate() {
            if p.uuid.is_empty() {
                p.uuid = vault::identity();
                p.legacy_slot = Some(i);
            }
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
            uuid: vault::identity(),
            ..Default::default()
        });
        true
    }
}

#[derive(Default)]
pub(super) struct Desk {
    hub: hub::Hub,
    pub(super) visible: bool,
    pins: surface::Pins,
    data: Library,
    locked: bool,
    show_archived: bool,
    pub(super) tools: crate::tab::Toolkit,
    comparison: compare::Comparison,
    updates: updates::Check,
    color: usize,
    page: usize,
    name: String,
    search: String,
    query: String,
    workspace: workspace::Workspace,
    verified_only: bool,
    chinese_report: bool,
    trail: dashboard::Trail,
    library: memory::Search,
    edit: Option<(usize, String)>,
    removed: Option<(usize, Note)>,
    status: String,
    checks: Vec<(String, bool, String)>,
}

impl Desk {
    pub(super) fn restore(&mut self, storage: &dyn eframe::Storage) {
        self.workspace = eframe::get_value(storage, "cn.layout.v3").unwrap_or_default();
        self.load_projects(storage);
        self.tools = eframe::get_value(storage, "cn.tools.v2").unwrap_or_default();
        self.data.repair();
    }
    pub(super) fn save(&self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "cn.layout.v3", &self.workspace);
        eframe::set_value(storage, "cn.tools.v2", &self.tools);
        self.save_projects(storage)
    }
    pub(super) fn open(&mut self, page: usize) {
        self.visible = true;
        self.page = page;
        self.status.clear();
        self.checks.clear();
    }
    pub(super) fn add_reply(
        &mut self,
        file: String,
        binary: String,
        address: u64,
        label: String,
        body: String,
    ) {
        self.data.repair();
        let file = file
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_owned();
        self.data.projects[self.data.selected].notes.insert(
            0,
            Note {
                file,
                binary,
                address,
                label,
                body,
                category: tr("AI reply").to_owned(),
                previous: vec![],
                color: 2,
            },
        );
        self.open(1);
        self.edit = None;
        self.search.clear();
        self.status = tr("Reply added to project notes.").to_owned();
    }
    fn clear_cache(&mut self) {
        self.library = Default::default();
        self.tools.index = None;
        self.comparison = Default::default();
    }
    fn switch(&mut self) {
        self.pins = Default::default();
        self.tools.attachment.clear();
        self.query.clear();
        self.removed = None;
        self.edit = None;
        self.search.clear();
        self.clear_cache();
        self.status.clear();
    }
}

enum Action {
    Attach(String),
    Diagnostics,
    Open(Vec<PathBuf>),
    Go(String, u64),
    Command(Command),
    Window(Command),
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
        for page in 0..11 {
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
        if !self.settings.private_session
            && !self.desk.tools.offline
            && self.options.screenshot.is_none()
        {
            if self.desk.workspace.automatic {
                self.desk.updates.once(ui.ctx());
            }
            self.desk.updates.tick(ui.ctx());
        }
        if self.desk.locked {
            ui.label(tr("Project storage locked. Changes cannot be saved."));
        }
        if self.tabs.is_empty() {
            return;
        }
        self.desk.data.repair();
        let d = &mut self.desk;
        if !self.settings.private_session
            && let Some(tab) = self.tabs.get(self.active)
        {
            d.trail.visit(d.data.selected, tab);
        }
        d.refresh_search(ui.ctx());
        let project = &d.data.projects[d.data.selected];
        d.tools.project.clone_from(&project.uuid);
        d.tools.legacy_slot = project.legacy_slot;
        d.tools.private = self.settings.private_session;
        d.tools.brief.clear();
        if !d.tools.private
            && let Some(t) = self.tabs.get(self.active)
            && t.assistant_state().0
            && let Some((addr, label)) = t.project_location()
        {
            let refs = project
                .notes
                .iter()
                .filter(|n| {
                    n.color == 1 && Some(n.binary.as_str()) == t.binary_id() && n.address == addr
                })
                .take(3)
                .map(|n| n.body.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            d.tools.brief = format!("[{addr:#x} {label}] {}\n{}", refs, project.context())
                .chars()
                .take(2300)
                .collect();
        }
        if self.settings.private_session {
            d.tools.attachment.clear();
        }
        for tab in &mut self.tabs {
            tab.sync_policy(&d.tools);
            tab.collect_assistant(ui.ctx());
        }
        let title = project.name.clone();
        let count = project.notes.len();
        let mut action = None;
        let mut calls = false;
        let mut assistant = false;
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
                ui.spacing_mut().button_padding = egui::vec2(9., 5.);
                ui.spacing_mut().item_spacing = egui::vec2(5., 4.);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(
                            egui::Button::new(text::header(tr("Projects")).color(DARK.bg_code))
                                .fill(DARK.observed)
                                .corner_radius(4.),
                        )
                        .clicked()
                    {
                        d.open(0);
                    }
                    ui.add(
                        egui::Label::new(text::ui(if title.chars().count() > 16 {
                            format!("{}…", title.chars().take(15).collect::<String>())
                        } else {
                            title.clone()
                        }))
                        .truncate(),
                    )
                    .on_hover_text(&title);
                    widgets::vrule(ui);
                    for i in d.workspace.order {
                        if !d.workspace.enabled.get(i).copied().unwrap_or(false) {
                            continue;
                        }
                        let caption = tr(workspace::BUTTONS[i]);
                        let selected = match i {
                            6 => d.workspace.tasks,
                            8 => self
                                .tabs
                                .get(self.active)
                                .is_some_and(|t| t.assistant_state().0),
                            _ => false,
                        };
                        let label = if i == 0 {
                            format!("{caption}  {count}")
                        } else {
                            caption.to_string()
                        };
                        if ui
                            .selectable_label(
                                selected,
                                text::ui(label).color(if selected {
                                    DARK.observed
                                } else {
                                    DARK.text_strong
                                }),
                            )
                            .clicked()
                        {
                            match i {
                                0 => d.open(1),
                                1 => d.open(4),
                                2 => calls = true,
                                3 => action = Some(Command::GraphInMainView),
                                4 => action = Some(Command::Search),
                                5 => d.open(6),
                                6 => d.workspace.tasks = !d.workspace.tasks,
                                7 => d.open(8),
                                8 => assistant = true,
                                _ => d.open(3),
                            }
                        }
                    }
                    widgets::vrule(ui);
                    if ui.button(tr("Workspace layout")).clicked() {
                        d.open(7);
                    }
                    widgets::vrule(ui);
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
                        d.open(10);
                    }
                });
            });
        if let Some(tab) = self.tabs.get_mut(self.active) {
            if assistant {
                tab.toggle_assistant();
            }
            if calls {
                tab.show_call_map(ui.ctx())
            }
            if let Some(cmd) = action {
                tab.run_command(ui.ctx(), cmd);
            }
        }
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
                ui.set_width((ctx.content_rect().width() - 64.).clamp(210., 790.));
                ui.spacing_mut().item_spacing = egui::vec2(8., 8.);
                ui.spacing_mut().interact_size.y = 26.;
                ui.spacing_mut().button_padding = egui::vec2(9., 4.);
                ui.horizontal(|ui| {
                    ui.label(text::title(tr("Project workspace")));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = ui.button(tr("Close")).clicked();
                    });
                });
                egui::ScrollArea::horizontal()
                    .id_salt("cn.workspace.pages")
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for (i, name) in [
                                "Projects",
                                "Notes",
                                "Connection check",
                                "Export report",
                                "Compare files",
                                "Extensions",
                                "Project memory",
                                "Workspace layout",
                                "Dashboard",
                                "Knowledge graph",
                                "MCP center",
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                if ui.selectable_value(&mut d.page, i, tr(name)).changed() {
                                    d.status.clear();
                                }
                            }
                        })
                    });
                widgets::rule(ui);
                egui::ScrollArea::vertical()
                    .id_salt(("desk", d.page))
                    .max_height((ctx.content_rect().height() - 195.).clamp(110., 475.))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if !matches!(d.page, 2 | 4 | 5 | 7 | 10) {
                            let old = d.data.selected;
                            ui.horizontal_wrapped(|ui| {
                                for (idx, project) in d.data.projects.iter().enumerate() {
                                    if project.archived && !d.show_archived && idx != old {
                                        continue;
                                    }
                                    ui.selectable_value(&mut d.data.selected, idx, &project.name);
                                }
                            });
                            if old != d.data.selected {
                                d.switch();
                            }
                        }
                        match d.page {
                            10 => d.hub.show(
                                ui,
                                tab,
                                &self.settings,
                                &self.options,
                                &self.sessions,
                                &mut action,
                            ),
                            0 => d.files(ui, &self.tabs, self.active, &mut action),
                            1 => d.notes(ui, tab, &mut action),
                            2 => d.diagnostics(ui, tab, &self.settings, &self.options, &mut action),
                            4 => d.comparison.show(ui, &self.tabs, self.active, &mut action),
                            5 => d.tools.manage(ui),
                            6 => d.memory(ui),
                            7 => d.layout_controls(ui, &mut action),
                            9 => d.graph(ui, &mut action),
                            8 => d.dashboard(ui, &self.tabs, &mut action),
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
            Some(Action::Attach(id)) => self.attach(id),
            Some(Action::Diagnostics) => self.desk.open(2),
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
            Some(Action::Window(cmd)) => self.dispatch(ctx, cmd),
            Some(Action::Settings) => self.show_settings = true,
            None => {}
        }
    }
}
