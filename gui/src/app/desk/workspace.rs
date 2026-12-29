// theme-lint: 0
use super::*;
use crate::views::inspection::DetailPanel;
use egui::{Key, Modifiers, Panel};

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
    right: bool,
    pub(super) tasks: bool,
    floating: bool,
    keys: [usize; 5],
}
impl Default for Workspace {
    fn default() -> Self {
        Self {
            rail: true,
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
        self.tools.dock_buttons(ui);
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
        let mut cmd = None;
        let mut page = None;
        let mut toggle = false;
        let mut select = None;
        let project = &self.desk.data.projects[self.desk.data.selected];
        if w.tasks {
            let mut tasks = |ui: &mut Ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(text::header(tr("Task center")));
                    if let Some(mb) = working_set() {
                        ui.label(text::code_meta(format!("GUI  {mb} MiB")).color(DARK.observed));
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
                                if pending {
                                    ui.label(tr("Waiting for model"));
                                }
                            });
                        }
                    });
            };
            if w.floating || ui.available_height() < 400. {
                egui::Window::new(tr("Task center"))
                    .id(egui::Id::unique("cn.task.float"))
                    .default_size(egui::vec2(590., 160.))
                    .show(ui.ctx(), &mut tasks);
            } else {
                Panel::bottom("cn.task.dock")
                    .resizable(true)
                    .min_size(72.)
                    .default_size(116.)
                    .max_size(ui.available_height() * 0.4)
                    .show(ui, &mut tasks);
            }
        }
        if w.rail
            && ui.available_width() >= if state.0 { 1460. } else { 1200. }
            && !self.layout.files
        {
            let panel = if w.right {
                Panel::right("cn.nav.r")
            } else {
                Panel::left("cn.nav.l")
            };
            panel
                .default_size(170.)
                .min_size(144.)
                .max_size(310.)
                .resizable(true)
                .show(ui, |ui| {
                    ui.add_space(8.);
                    egui::ScrollArea::vertical().show(ui, |ui| {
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
                });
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
fn shortcuts_swap_and_restore() {
    let mut w = Workspace::default();
    w.assign(0, 3);
    w.assign(2, 7);
    let w: Workspace = serde_json::from_str(&serde_json::to_string(&w).unwrap()).unwrap();
    assert_eq!(w.keys, [3, 1, 7, 0, 4]);
}
