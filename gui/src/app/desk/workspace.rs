// theme-lint: 0
use super::*;
use crate::views::inspection::DetailPanel;
use egui::{Key, Modifiers, Panel};

pub(super) const BUTTONS: [&str; 10] = [
    "Notes",
    "Compare files",
    "Call map",
    "Control flow",
    "Search",
    "Project memory",
    "Task center",
    "Dashboard",
    "Code assistant",
    "Export report",
];
const KEYS: [Key; 8] = [
    Key::F1,
    Key::F2,
    Key::F3,
    Key::F4,
    Key::F5,
    Key::F6,
    Key::F7,
    Key::F8,
];
const ACTIONS: [&str; 5] = [
    "Project workspace",
    "Project memory",
    "Code assistant",
    "Task center",
    "Workspace layout",
];
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub(super) struct Workspace {
    rail: bool,
    nav_float: bool,
    merged: bool,
    show_jobs: bool,
    compact: bool,
    pub(super) automatic: bool,
    rails: [u8; 2],
    pub(super) enabled: [bool; 10],
    pub(super) order: [usize; 10],
    task_side: u8,
    right: bool,
    pub(super) tasks: bool,
    floating: bool,
    keys: [usize; 5],
}
impl Default for Workspace {
    fn default() -> Self {
        Self {
            rail: true,
            nav_float: false,
            merged: false,
            show_jobs: false,
            compact: false,
            automatic: false,
            rails: [0, 1],
            task_side: 0,
            enabled: [true; 10],
            order: [7, 0, 1, 2, 3, 4, 9, 5, 8, 6],
            right: false,
            tasks: false,
            floating: false,
            keys: [0, 1, 2, 3, 4],
        }
    }
}
impl Workspace {
    fn assign(&mut self, i: usize, k: usize) {
        if let Some(other) = self.keys.iter().position(|x| *x == k) {
            self.keys.swap(i, other);
        } else {
            self.keys[i] = k;
        }
    }
}
#[cfg(windows)]
fn working_set() -> Option<usize> {
    #[repr(C)]
    #[derive(Default)]
    struct Counters {
        size: u32,
        faults: u32,
        peak: usize,
        current: usize,
        other: [usize; 6],
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn K32GetProcessMemoryInfo(
            process: *mut std::ffi::c_void,
            out: *mut Counters,
            size: u32,
        ) -> i32;
    }
    let mut counters = Counters {
        size: std::mem::size_of::<Counters>() as u32,
        ..Default::default()
    };
    // SAFETY: the current-process pseudo handle needs no cleanup. The buffer matches
    // PROCESS_MEMORY_COUNTERS and remains writable for the duration of the call.
    let ok = unsafe {
        K32GetProcessMemoryInfo(
            windows_sys::Win32::System::Threading::GetCurrentProcess(),
            &mut counters,
            counters.size,
        )
    };
    (ok != 0).then_some(counters.current / 1048576)
}
#[cfg(not(windows))]
fn working_set() -> Option<usize> {
    None
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LayoutFile {
    version: u8,
    panels: Workspace,
    assistant: crate::tab::AssistantDock,
}
impl LayoutFile {
    fn parse(b: &[u8]) -> Option<Self> {
        if b.len() > 16384 {
            return None;
        }
        let file: Self = serde_json::from_slice(b).ok()?;
        let w = &file.panels;
        let mut order = w.order;
        order.sort();
        if file.version != 1
            || order != std::array::from_fn(|i| i)
            || w.keys.iter().any(|k| *k >= KEYS.len())
            || w.rails.iter().any(|d| *d > 4)
            || w.task_side > 3
        {
            return None;
        }
        if w.keys
            .iter()
            .enumerate()
            .any(|(i, k)| w.keys[..i].contains(k))
        {
            return None;
        }
        Some(file)
    }
}
fn drag_handle(ui: &mut Ui, title: &str) -> Option<u8> {
    let grip = ui
        .add(
            egui::Label::new(text::header(format!("≡  {title}")).color(DARK.observed))
                .sense(egui::Sense::drag()),
        )
        .on_hover_text(tr("Drag to an edge to dock or to the center to float."));
    if grip.drag_stopped() {
        return crate::pane_layout::drop_edge(ui.ctx());
    }
    None
}
impl Desk {
    pub(super) fn layout_controls(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        let w = &mut self.workspace;
        ui.label(text::header(tr("Project navigation")));
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut w.rail, tr("Show navigation on wide screens"));
            ui.checkbox(&mut w.right, tr("Dock right"));
            ui.checkbox(&mut w.tasks, tr("Task center"));
            ui.checkbox(&mut w.floating, tr("Float tasks"));
        });
        ui.checkbox(&mut w.nav_float, tr("Float navigation"));
        ui.checkbox(&mut w.merged, tr("Group navigation and tasks"));
        ui.checkbox(&mut w.compact, tr("Compact activity bar"));
        ui.horizontal_wrapped(|ui| {
            let mut scale = ui.ctx().zoom_factor();
            ui.label(tr("Interface scale"));
            if ui
                .add(egui::Slider::new(&mut scale, 0.75..=2.).step_by(0.05))
                .changed()
            {
                ui.ctx().set_zoom_factor(scale);
            }
        });
        for (i, title) in ["Functions", "Inspector"].into_iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr(title));
                for (edge, label) in [
                    "Dock left",
                    "Dock right",
                    "Float panel",
                    "Dock top",
                    "Dock bottom",
                ]
                .into_iter()
                .enumerate()
                {
                    ui.selectable_value(&mut w.rails[i], edge as u8, tr(label));
                }
            });
        }
        ui.label(text::header(tr("Assistant layout")));
        self.tools.dock_buttons(ui);
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Export layout")).clicked()
                && let Some(path) = crate::file_dialog::new()
                    .set_file_name("workspace.json")
                    .save_file()
            {
                let file = LayoutFile {
                    version: 1,
                    panels: w.clone(),
                    assistant: self.tools.dock,
                };
                let ok =
                    serde_json::to_vec_pretty(&file).is_ok_and(|b| std::fs::write(path, b).is_ok());
                self.status = tr(if ok {
                    "Layout saved"
                } else {
                    "Layout file error"
                })
                .into();
            }
            if ui.button(tr("Import layout")).clicked()
                && let Some(path) = crate::file_dialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
            {
                use std::io::Read;
                let mut b = vec![];
                if std::fs::File::open(path)
                    .and_then(|f| f.take(16385).read_to_end(&mut b))
                    .is_ok()
                    && let Some(file) = LayoutFile::parse(&b)
                {
                    let keep = w.automatic;
                    *w = file.panels;
                    w.automatic = keep;
                    self.tools.dock = file.assistant;
                    self.status = tr("Layout loaded").into();
                } else {
                    self.status = tr("Layout file error").into();
                }
            }
        });
        ui.collapsing(tr("Customize toolbar"), |ui| {
            for (i, k) in w.order.into_iter().enumerate() {
                if k >= BUTTONS.len() {
                    continue;
                }
                ui.push_id(i, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(i > 0, egui::Button::new("↑")).clicked() {
                            w.order.swap(i, i - 1);
                        }
                        if ui
                            .add_enabled(i + 1 < BUTTONS.len(), egui::Button::new("↓"))
                            .clicked()
                        {
                            w.order.swap(i, i + 1);
                        }
                        ui.checkbox(&mut w.enabled[k], tr(BUTTONS[k]));
                    });
                });
            }
        });
        ui.checkbox(&mut self.tools.offline, tr("Local models only"));
        widgets::rule(ui);
        ui.label(text::header(tr("Separate windows")));
        ui.horizontal_wrapped(|ui| {
            for (name, cmd) in [
                ("Graph", Command::GraphWindow),
                ("Log", Command::LogWindow),
                ("Agents", Command::AgentsWindow),
            ] {
                if ui.button(tr(name)).clicked() {
                    *action = Some(Action::Window(cmd));
                }
            }
        });
        widgets::rule(ui);
        ui.label(text::header(tr("Keyboard shortcuts")));
        ui.label(tr("Select an occupied key to swap assignments."));
        for (i, name) in ACTIONS.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr(name));
                ui.label("Ctrl + Alt +");
                for k in 0..KEYS.len() {
                    if ui
                        .selectable_label(w.keys[i] == k, format!("F{}", k + 1))
                        .clicked()
                    {
                        w.assign(i, k);
                    }
                }
            });
        }
        if ui.button(tr("Reset workspace layout")).clicked() {
            *w = Workspace::default();
            self.tools.dock = Default::default();
        }
    }
}
impl ZwordApp {
    pub(in crate::app) fn workspace_keys(&mut self, ctx: &egui::Context) {
        crate::pane_layout::bind_edges(ctx, &mut self.desk.workspace.rails);
        if self.desk.visible || self.show_settings || self.show_log || ctx.text_edit_focused() {
            return;
        }
        for (i, k) in self.desk.workspace.keys.into_iter().enumerate() {
            if let Some(key) = KEYS.get(k)
                && ctx.input_mut(|s| s.consume_key(Modifiers::CTRL | Modifiers::ALT, *key))
            {
                match i {
                    0 => self.desk.open(0),
                    1 => self.desk.open(6),
                    2 => {
                        if let Some(tab) = self.tabs.get_mut(self.active) {
                            tab.toggle_assistant()
                        }
                    }
                    3 => self.desk.workspace.tasks = !self.desk.workspace.tasks,
                    _ => self.desk.open(7),
                }
            }
        }
    }
    pub(in crate::app) fn workspace_panels(&mut self, ui: &mut Ui) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        let state = tab.assistant_state();
        let w = self.desk.workspace.clone();
        let mut pause = None;
        let mut cancel = None;
        let mut clear = false;
        let mut cmd = None;
        let mut page = None;
        let mut toggle = false;
        let mut select = None;
        let project = &self.desk.data.projects[self.desk.data.selected];
        if w.compact || (w.merged && w.tasks) {
            Panel::left("cn.activity")
                .resizable(false)
                .exact_size(46.)
                .show(ui, |ui| {
                    ui.add_space(8.);
                    for (label, hint, id) in [
                        ("01", "Projects", 0),
                        ("02", "Notes", 1),
                        ("03", "Project memory", 6),
                        ("04", "Knowledge graph", 9),
                        ("05", "Workspace layout", 7),
                    ] {
                        if ui
                            .add_sized(
                                [36., 32.],
                                egui::Button::new(text::code_meta(label).color(DARK.observed)),
                            )
                            .on_hover_text(tr(hint))
                            .clicked()
                        {
                            page = Some(id);
                        }
                    }
                    widgets::rule(ui);
                    if ui.selectable_label(state.0, "AI").clicked() {
                        toggle = true;
                    }
                    if w.merged
                        && ui
                            .selectable_label(w.show_jobs, "Q")
                            .on_hover_text(tr("Task center"))
                            .clicked()
                    {
                        self.desk.workspace.show_jobs = !w.show_jobs;
                        self.desk.workspace.tasks = true;
                    }
                });
        }
        if w.tasks && (!w.merged || w.show_jobs) {
            let mut tasks = |ui: &mut Ui| {
                ui.horizontal_wrapped(|ui| {
                    if let Some(edge) = drag_handle(ui, tr("Task center")) {
                        self.desk.workspace.floating = edge == 2;
                        self.desk.workspace.task_side = match edge {
                            0 => 1,
                            1 => 2,
                            3 => 3,
                            _ => 0,
                        };
                    }
                    if let Some(mb) = working_set() {
                        ui.label(text::code_meta(format!("GUI  {mb} MiB")).color(DARK.observed));
                    }
                    if ui.small_button(tr("Clear search cache")).clicked() {
                        clear = true;
                    }
                    if ui.small_button(tr("Log")).clicked() {
                        cmd = Some(Command::ShowLog);
                    }
                    for (n, label) in [
                        (4, "Compare files"),
                        (3, "Export report"),
                        (2, "Connection check"),
                    ] {
                        if ui.small_button(tr(label)).clicked() {
                            page = Some(n);
                        }
                    }
                    if ui.small_button("×").clicked() {
                        self.desk.workspace.tasks = false;
                    }
                });
                egui::ScrollArea::vertical()
                    .id_salt("cn.jobs")
                    .show(ui, |ui| {
                        for (i, t) in self.tabs.iter().enumerate() {
                            let (_, pending, provider, count) = t.assistant_state();
                            ui.horizontal_wrapped(|ui| {
                                if pending || t.busy() {
                                    ui.spinner();
                                }
                                if ui.selectable_label(i == self.active, t.label()).clicked() {
                                    select = Some(i);
                                }
                                ui.label(text::caption(if t.engine().is_some() {
                                    tr("MCP connected")
                                } else {
                                    tr("Check MCP")
                                }));
                                if t.binary_id().is_some() {
                                    ui.label(text::caption(t.analysis_summary().0));
                                }
                                ui.label(
                                    text::caption(format!(
                                        "{} · {}  {}",
                                        provider,
                                        tr("Replies"),
                                        count
                                    ))
                                    .color(DARK.observed),
                                );
                                if let Some(paused) = t.queue_paused()
                                    && ui
                                        .small_button(tr(if paused {
                                            "Resume / retry"
                                        } else {
                                            "Pause queue"
                                        }))
                                        .clicked()
                                {
                                    pause = Some(i);
                                }
                                if pending {
                                    ui.label(tr("Waiting for model"));
                                    if ui.small_button(tr("Stop")).clicked() {
                                        cancel = Some((i, 0));
                                    }
                                }
                                if t.loading()
                                    && let Some(b) = t.state.binary.as_ref()
                                {
                                    ui.label(text::caption(format!(
                                        "{} / {} {}",
                                        b.functions.len(),
                                        b.total.map_or_else(|| "…".into(), |x| x.to_string()),
                                        tr("Functions")
                                    )));
                                }
                                if t.loading() || t.analyzing() {
                                    ui.label(tr(if t.loading() {
                                        "Loading file"
                                    } else {
                                        "Analyzing"
                                    }));
                                    if ui.small_button(tr("Cancel")).clicked() {
                                        cancel = Some((i, if t.loading() { 1 } else { 2 }));
                                    }
                                }
                            });
                        }
                    });
            };
            if w.merged {
                Panel::left("cn.group")
                    .resizable(true)
                    .default_size(215.)
                    .show(ui, &mut tasks);
            } else if w.floating || ui.available_height() < 400. {
                egui::Window::new(tr("Task center"))
                    .id(egui::Id::unique("cn.task.float"))
                    .default_size(egui::vec2(590., 160.))
                    .show(ui.ctx(), &mut tasks);
            } else if matches!(w.task_side, 1 | 2) && ui.available_width() > 1050. {
                let dock = if w.task_side == 1 {
                    Panel::left("cn.task.left")
                } else {
                    Panel::right("cn.task.right")
                };
                dock.resizable(true)
                    .min_size(200.)
                    .default_size(290.)
                    .max_size(430.)
                    .show(ui, &mut tasks);
            } else {
                let dock = if w.task_side == 3 {
                    Panel::top("cn.task.top")
                } else {
                    Panel::bottom("cn.task.dock")
                };
                dock.resizable(true)
                    .min_size(72.)
                    .default_size(116.)
                    .max_size(ui.available_height() * 0.4)
                    .show(ui, &mut tasks);
            }
        }
        if (w.merged && (!w.tasks || !w.show_jobs))
            || (!w.merged
                && !w.compact
                && w.rail
                && (w.nav_float
                    || (ui.available_width() >= if state.0 { 1460. } else { 1200. }
                        && !self.layout.files)))
        {
            let mut navigation = |ui: &mut Ui| {
                ui.add_space(6.);
                if let Some(edge) = drag_handle(ui, tr("Project navigation")) {
                    self.desk.workspace.nav_float = !matches!(edge, 0 | 1);
                    self.desk.workspace.right = edge == 1;
                }
                egui::ScrollArea::vertical()
                    .id_salt("cn.project.tree")
                    .show(ui, |ui| {
                        if ui.selectable_label(false, tr("Dashboard")).clicked() {
                            page = Some(8);
                        }
                        ui.add(
                            egui::Label::new(text::header(&project.name).color(DARK.observed))
                                .truncate(),
                        );
                        ui.label(text::caption(format!(
                            "{} {}    {} {}",
                            project.files.len(),
                            tr("Files"),
                            project.notes.len(),
                            tr("Notes")
                        )));
                        widgets::rule(ui);
                        for (n, label) in [
                            (0, "Projects"),
                            (1, "Notes"),
                            (6, "Project memory"),
                            (5, "Extensions"),
                        ] {
                            if ui.selectable_label(false, tr(label)).clicked() {
                                page = Some(n);
                            }
                        }
                        widgets::rule(ui);
                        for (p, label) in [
                            (DetailPanel::Overview, "Overview"),
                            (DetailPanel::References, "References"),
                            (DetailPanel::Strings, "Strings"),
                            (DetailPanel::Bookmarks, "Bookmarks"),
                            (DetailPanel::Graph, "Graph"),
                        ] {
                            if ui.selectable_label(false, tr(label)).clicked() {
                                cmd = Some(Command::Panel(p));
                            }
                        }
                        widgets::rule(ui);
                        if ui.selectable_label(state.0, tr("Code assistant")).clicked() {
                            toggle = true;
                        }
                        ui.label(text::caption(format!("{} · {}", state.2, state.3)));
                        if self.desk.tools.offline {
                            ui.label(text::caption(tr("Local models only")).color(DARK.ok));
                        }
                        if ui.selectable_label(false, tr("Workspace layout")).clicked() {
                            page = Some(7);
                        }
                    });
            };
            if w.merged {
                Panel::left("cn.group")
                    .resizable(true)
                    .default_size(215.)
                    .show(ui, &mut navigation);
            } else if w.nav_float {
                egui::Window::new(tr("Project navigation"))
                    .id(egui::Id::unique("cn.nav.float"))
                    .default_size(egui::vec2(205., 470.))
                    .show(ui.ctx(), &mut navigation);
            } else {
                let panel = if w.right {
                    Panel::right("cn.nav.r")
                } else {
                    Panel::left("cn.nav.l")
                };
                panel
                    .default_size(174.)
                    .min_size(148.)
                    .max_size(310.)
                    .resizable(true)
                    .show(ui, &mut navigation);
            }
        }
        if clear {
            self.desk.clear_cache();
            widgets::flash(ui.ctx(), tr("Search cache cleared"));
        }
        if let Some(i) = pause {
            self.tabs[i].pause_queue();
        }
        if let Some((i, kind)) = cancel {
            if kind == 0 {
                self.tabs[i].cancel_model();
            } else if kind == 1 {
                self.close(i);
            } else {
                self.tabs[i].run_command(ui.ctx(), Command::CancelAnalysis);
            }
            return;
        }
        if let Some(n) = page {
            self.desk.open(n);
        }
        if let Some(i) = select {
            self.activate(i);
        }
        if toggle {
            self.tabs[self.active].toggle_assistant();
        }
        if let Some(cmd) = cmd {
            self.dispatch(ui.ctx(), cmd);
        }
    }
}
#[test]
fn reject_invalid_or_overprivileged_layout() {
    let mut f = LayoutFile {
        version: 1,
        panels: Workspace::default(),
        assistant: Default::default(),
    };
    assert!(LayoutFile::parse(&serde_json::to_vec(&f).unwrap()).is_some());
    f.panels.order[0] = 50;
    assert!(LayoutFile::parse(&serde_json::to_vec(&f).unwrap()).is_none());
    assert!(
        LayoutFile::parse(br#"{"version":1,"assistant":"Left","panels":{},"command":"run"}"#)
            .is_none()
    );
}
#[test]
fn shortcuts_swap_and_restore() {
    let mut w = Workspace::default();
    w.assign(0, 3);
    w.assign(2, 7);
    let w: Workspace = serde_json::from_str(&serde_json::to_string(&w).unwrap()).unwrap();
    assert_eq!(w.keys, [3, 1, 7, 0, 4]);
}
