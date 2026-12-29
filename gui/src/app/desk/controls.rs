// theme-lint: 0
use super::*;

impl Desk {
    pub(super) fn files(
        &mut self,
        ui: &mut Ui,
        tabs: &[Tab],
        active: usize,
        action: &mut Option<Action>,
    ) {
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.name)
                    .hint_text(tr("Project name"))
                    .char_limit(42)
                    .desired_width(175.),
            );
            if ui.button(tr("Create project")).clicked() {
                if self.data.add(&self.name) {
                    self.name.clear();
                    self.switch();
                } else {
                    self.status = tr("Choose a unique project name").into();
                }
            }
            if ui
                .add_enabled(
                    !self.name.trim().is_empty(),
                    egui::Button::new(tr("Rename project")),
                )
                .clicked()
            {
                let name = self.name.trim();
                if !self
                    .data
                    .projects
                    .iter()
                    .any(|p| p.name.eq_ignore_ascii_case(name))
                {
                    self.data.projects[self.data.selected].name = name.into();
                    self.name.clear();
                    self.status.clear();
                } else {
                    self.status = tr("Choose a unique project name").into();
                }
            }
        });
        widgets::rule(ui);
        self.transfer(ui);
        let project = &mut self.data.projects[self.data.selected];
        ui.label(text::caption(tr(
            "Projects store file references only. Removing a reference keeps the file.",
        )));
        let current = tabs.get(active).and_then(Tab::path);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(current.is_some(), egui::Button::new(tr("Add current file")))
                .clicked()
                && let Some(path) = current
                && !project.files.iter().any(|p| p == path)
            {
                project.files.push(path.to_owned())
            }
            if ui.button(tr("Choose files…")).clicked()
                && let Some(files) = crate::file_dialog::new().pick_files()
            {
                for path in files {
                    if !project.files.contains(&path) {
                        project.files.push(path)
                    }
                }
            }
            if ui
                .add_enabled(
                    !project.files.is_empty(),
                    egui::Button::new(tr("Open project files")),
                )
                .clicked()
            {
                *action = Some(Action::Open(project.files.clone()));
            }
        });
        let mut remove = None;
        for (i, p) in project.files.iter().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(tr("Open")).clicked() {
                        *action = Some(Action::Open(vec![p.clone()]));
                    }
                    if ui.button(tr("Remove")).clicked() {
                        remove = Some(i);
                    }
                    ui.add(egui::Label::new(p.display().to_string()).truncate())
                        .on_hover_text(p.display().to_string());
                });
            });
        }
        if let Some(i) = remove {
            project.files.remove(i);
        }
    }

    pub(super) fn notes(&mut self, ui: &mut Ui, tab: Option<&Tab>, action: &mut Option<Action>) {
        let location = tab.and_then(Tab::project_location);
        let binary = tab.and_then(Tab::binary_id);
        ui.horizontal_wrapped(|ui| {
            for (title, cmd, enabled) in [
                (
                    "Bookmark Here",
                    Command::Bookmark,
                    location.is_some() && tab.is_some_and(|t| !t.writing()),
                ),
                ("Show Bookmarks", Command::ShowBookmarks, binary.is_some()),
                (
                    "Edit annotation",
                    Command::Annotate,
                    location.is_some() && tab.is_some_and(|t| !t.writing()),
                ),
                (
                    "Undo annotation",
                    Command::Undo,
                    tab.is_some_and(|t| !t.writing() && t.history_next(false).is_some()),
                ),
                (
                    "Redo annotation",
                    Command::Redo,
                    tab.is_some_and(|t| !t.writing() && t.history_next(true).is_some()),
                ),
            ] {
                if ui
                    .add_enabled(enabled, egui::Button::new(tr(title)))
                    .clicked()
                {
                    *action = Some(Action::Command(cmd));
                }
            }
        });
        widgets::rule(ui);
        let project = &mut self.data.projects[self.data.selected];
        ui.label(text::caption(tr(
            "Project notes are separate from engine annotations. Select a location to add a note.",
        )));
        if let (Some(tab), Some((address, label)), Some(binary)) = (tab, location, binary) {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    text::code_meta(format!("{}  ·  {address:#x}", tab.label()))
                        .color(DARK.observed),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut project.category)
                        .hint_text(tr("Category"))
                        .char_limit(32)
                        .desired_width(120.),
                );
                for (i, title) in ["General", "Verified", "Review", "Question"]
                    .into_iter()
                    .enumerate()
                {
                    let color = [DARK.observed, DARK.ok, DARK.warn, DARK.text_strong][i];
                    ui.selectable_value(&mut self.color, i, text::caption(tr(title)).color(color));
                }
                if let Some(body) = tab.project_comment()
                    && ui.button(tr("Append function comment")).clicked()
                {
                    if !project.draft.is_empty() {
                        project.draft.push('\n');
                    }
                    project.draft.extend(
                        body.chars()
                            .take(4000usize.saturating_sub(project.draft.chars().count())),
                    );
                }
            });
            ui.add(
                egui::TextEdit::multiline(&mut project.draft)
                    .desired_width(f32::INFINITY)
                    .char_limit(4000)
                    .desired_rows(2)
                    .hint_text(tr("Write a project note…")),
            );
            if ui
                .add_enabled(
                    !project.draft.trim().is_empty(),
                    egui::Button::new(tr("Save note")),
                )
                .clicked()
            {
                project.notes.insert(
                    0,
                    Note {
                        file: tab
                            .label()
                            .rsplit(['/', '\\'])
                            .next()
                            .unwrap_or_default()
                            .to_owned(),
                        binary: binary.into(),
                        address,
                        label,
                        category: project.category.trim().into(),
                        color: self.color,
                        body: std::mem::take(&mut project.draft),
                        previous: vec![],
                    },
                );
                self.edit = None;
                self.search.clear();
                if let Some((i, _)) = &mut self.removed {
                    *i += 1;
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text(tr("Search notes, labels, files or addresses"))
                    .desired_width(280.),
            );
            if self.removed.is_some()
                && ui.button(tr("Undo removal")).clicked()
                && let Some((index, note)) = self.removed.take()
            {
                project.notes.insert(index.min(project.notes.len()), note);
                self.edit = None;
            }
        });
        let mut remove = None;
        for (i, n) in project.notes.iter_mut().enumerate() {
            if !n.matches(&self.search) {
                continue;
            }
            ui.push_id(("note", i), |ui| {
                widgets::rule(ui);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        text::header(format!("{}   {:#x}", n.file, n.address)).color(DARK.observed),
                    );
                    let tone = n.color.min(3);
                    ui.label(
                        text::caption(format!(
                            "{}  {}",
                            tr(["General", "Verified", "Review", "Question"][tone]),
                            n.category
                        ))
                        .color([DARK.observed, DARK.ok, DARK.warn, DARK.text_strong][tone]),
                    );
                    if ui
                        .add_enabled(
                            binary == Some(n.binary.as_str()),
                            egui::Button::new(tr("Go to")),
                        )
                        .clicked()
                    {
                        *action = Some(Action::Go(n.binary.clone(), n.address));
                    }
                    if ui.selectable_label(n.color == 1, tr("Verified")).clicked() {
                        n.color = if n.color == 1 { 2 } else { 1 };
                    }
                    if ui.button(tr("Edit")).clicked() {
                        self.edit = Some((i, n.body.clone()));
                    }
                    if ui
                        .add_enabled(
                            !n.previous.is_empty(),
                            egui::Button::new(tr("Previous version")),
                        )
                        .clicked()
                        && let Some(old) = n.previous.pop()
                    {
                        n.body = old;
                        if n.color == 1 {
                            n.color = 2;
                        }
                        self.edit = None;
                    }
                    if ui.button(tr("Remove")).clicked() {
                        remove = Some(i);
                    }
                });
                if let Some((idx, body)) = &mut self.edit
                    && *idx == i
                {
                    ui.add(
                        egui::TextEdit::multiline(body)
                            .char_limit(4000)
                            .desired_width(f32::INFINITY),
                    );
                    if ui
                        .add_enabled(!body.trim().is_empty(), egui::Button::new(tr("Save")))
                        .clicked()
                    {
                        n.edit(body);
                        self.edit = None;
                    } else if ui.button(tr("Cancel")).clicked() {
                        self.edit = None;
                    }
                } else {
                    ui.label(&n.body);
                }
            });
        }
        if let Some(i) = remove {
            self.removed = Some((i, project.notes.remove(i)));
            self.edit = None;
        }
    }

    pub(super) fn diagnostics(
        &mut self,
        ui: &mut Ui,
        tab: Option<&Tab>,
        settings: &Settings,
        options: &LaunchOptions,
        action: &mut Option<Action>,
    ) {
        if ui.button(tr("MCP center")).clicked() {
            self.open(10);
            return;
        }
        ui.label(text::caption(tr(
            "Local checks only. No code is sent and no account is queried.",
        )));
        ui.horizontal_wrapped(|ui| {
            ui.label(text::code_meta(crate::paths::TITLE));
            ui.hyperlink_to(
                tr("Open release page"),
                "https://github.com/sGodT/Zword-CN/releases",
            );
        });
        ui.checkbox(&mut self.tools.offline, tr("Local models only"));
        self.updates.verify(ui);
        if !self.tools.offline {
            ui.checkbox(
                &mut self.workspace.automatic,
                tr("Check GitHub once at startup"),
            );
            self.updates.show(ui);
        }
        if ui.button(tr("Run checks")).clicked() || self.checks.is_empty() {
            self.checks.clear();
            let configured = options.server.as_deref().or_else(|| {
                (!settings.server_path.trim().is_empty())
                    .then(|| Path::new(settings.server_path.trim()))
            });
            let engine = locate::find_server(configured).map(|s| s.path().to_owned());
            let store = options
                .store
                .as_deref()
                .unwrap_or_else(|| Path::new(settings.store.trim()));
            for (label, path) in [
                ("Zword MCP", engine),
                ("Codex CLI", Tab::codex_executable()),
                (tr("Analysis store"), Some(store.to_owned())),
            ] {
                let good = path.as_ref().is_some_and(|p| {
                    if label == tr("Analysis store") {
                        p.is_dir()
                    } else {
                        p.is_file()
                    }
                });
                self.checks.push((
                    label.into(),
                    good,
                    path.map(|v| v.display().to_string())
                        .unwrap_or_else(|| tr("Not found").into()),
                ));
            }
            let connected = tab.and_then(Tab::engine);
            self.checks.push((
                tr("Active tab").into(),
                connected.is_some(),
                connected
                    .map(|v| v.version)
                    .unwrap_or_else(|| tr("Open a file to connect to the engine").into()),
            ));
        }
        for (label, good, detail) in &self.checks {
            ui.horizontal_wrapped(|ui| {
                ui.label(text::header(label));
                ui.label(
                    text::caption(if *good { tr("Available") } else { tr("Check") })
                        .color(if *good { DARK.ok } else { DARK.warn }),
                );
            });
            ui.add(egui::Label::new(detail.as_str()).wrap().selectable(true));
        }
        if ui.button(tr("Settings")).clicked() {
            *action = Some(Action::Settings);
        }
    }
}

#[test]
fn notes_and_projects_round_trip_without_changing_engine_data() {
    let mut lib = Library::default();
    lib.repair();
    assert!(lib.add("样例"));
    assert!(!lib.add(" 样例 "));
    let mut n = Note {
        file: "demo.o".into(),
        binary: "abc".into(),
        address: 35,
        label: "demo".into(),
        category: "记录".into(),
        body: "原文".into(),
        previous: vec![],
        color: 0,
    };
    n.edit("第二版");
    assert!(n.matches("0x23") && n.matches("DEMO") && n.matches("记录"));
    lib.projects[1].notes.push(n);
    let restored: Library = serde_json::from_slice(&serde_json::to_vec(&lib).unwrap()).unwrap();
    assert_eq!(restored.projects[1].notes[0].previous, ["原文"]);
    assert!(restored.projects[0].notes.is_empty());
}
