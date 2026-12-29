// theme-lint: 0
//! The panel stays inside the document window. No embedded web content.
use super::*;
use crate::theme::{DARK, text, tokens, widgets};
use egui::{Align, Button, Frame, Label, Layout, RichText, ScrollArea, TextEdit, Ui};

impl Tab {
    pub(crate) fn codex_button(&mut self, ui: &mut Ui) {
        let state = &mut self.codex;
        let r = ui
            .add(Button::selectable(
                state.visible,
                text::header("Codex").color(DARK.observed),
            ))
            .on_hover_text(tr("Ask Codex about selected code"));
        state.toolbar = Some(r.rect);
        if r.clicked() {
            state.visible = !state.visible;
            state.focus = state.visible;
            if !state.visible {
                state.hide();
            }
            ui.ctx().request_repaint();
        }
    }

    pub(crate) fn codex_panel(
        &mut self,
        ui: &mut Ui,
        save_chat: bool,
        store: &str,
        tools: &mut Toolkit,
    ) {
        self.sync_policy(tools);
        self.codex.rect = None;
        if !self.codex.visible {
            return;
        }
        if let Some(id) = self.binary_id().map(str::to_owned) {
            self.codex.bind(&id, store, save_chat);
            if !self.codex.load_archive() {
                ui.spinner();
                ui.ctx().request_repaint_after(Duration::from_millis(60));
                return;
            }
        }
        let mut current = self.codex_source();
        if let Some(i) = self.codex.page
            && current.as_ref().is_none_or(|s| i > s.last_page)
        {
            self.codex.page = None;
            current = self.codex_source();
        }
        let source = current.as_ref();
        self.codex.poll(ui.ctx(), source);
        let editable = !self.details.annotation.open && !self.details.annotation.saving;
        let uid = self.uid;
        let mut insert = None;
        let max = (ui.available_width() * 0.48).clamp(300.0, 660.0);
        let dock = if ui.available_width() < 690. && tools.dock != studio::Dock::Detached {
            studio::Dock::Floating
        } else {
            tools.dock
        };
        let mut content = |ui: &mut Ui| {
            ui.push_id(("codex_chat", uid), |ui| {
                ui.set_min_height(ui.available_height());
                ui.spacing_mut().item_spacing.y = tokens::S3;
                if ui.available_height() < 640.
                    || (!self.codex.context.is_empty()
                        || self.codex.review
                        || self.codex.page.is_some())
                        && ui.available_height() < 750.
                {
                    egui::ScrollArea::vertical()
                        .id_salt("short_assistant")
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.set_max_height(
                                if self.codex.context.is_empty() && !self.codex.review {
                                    705.
                                } else {
                                    780.
                                },
                            );
                            self.codex.draw(ui, source, editable, &mut insert, tools);
                        });
                } else {
                    self.codex.draw(ui, source, editable, &mut insert, tools);
                }
            });
        };
        let mut redock = false;
        let rect = if dock == studio::Dock::Detached && !ui.ctx().embed_viewports() {
            ui.ctx().show_viewport_immediate(
                egui::ViewportId::from_hash_of(("cn.ai", uid)),
                egui::ViewportBuilder::default()
                    .with_title(tr("Code assistant"))
                    .with_inner_size([460., 780.])
                    .with_min_inner_size([320., 360.]),
                |ui, _| {
                    redock = ui.input(|i| i.viewport().close_requested());
                    egui::CentralPanel::default().show(ui, &mut content);
                },
            );
            None
        } else if matches!(dock, studio::Dock::Floating | studio::Dock::Detached) {
            egui::Window::new(tr("Code assistant"))
                .id(egui::Id::unique("cn.float.assistant"))
                .collapsible(false)
                .resizable(true)
                .default_size(egui::vec2(375., 635.))
                .min_size(egui::vec2(285., 290.))
                .show(ui.ctx(), &mut content)
                .map(|r| r.response.rect)
        } else {
            if matches!(dock, studio::Dock::Top | studio::Dock::Bottom) {
                let panel = if dock == studio::Dock::Top {
                    egui::Panel::top("cn.ai.top")
                } else {
                    egui::Panel::bottom("cn.ai.bottom")
                };
                Some(
                    panel
                        .resizable(true)
                        .min_size(125.)
                        .default_size(315.)
                        .max_size((ui.available_height() * 0.53).max(125.))
                        .show(ui, &mut content)
                        .response
                        .rect,
                )
            } else {
                let panel = if dock == studio::Dock::Left {
                    egui::Panel::left("zword-cn.codex.left")
                } else {
                    egui::Panel::right("zword-cn.codex")
                };
                Some(
                    panel
                        .resizable(true)
                        .min_size(300.0)
                        .max_size(max)
                        .default_size(378.0_f32.min(max))
                        .frame(Frame::NONE.fill(DARK.bg_panel).inner_margin(tokens::S5))
                        .show(ui, &mut content)
                        .response
                        .rect,
                )
            }
        };
        if redock {
            tools.dock = studio::Dock::Right;
        }
        self.codex.rect = rect;
        if self.codex.visible {
            self.workflow_window(ui.ctx(), source, &mut insert);
        }
        self.codex.archive.checkpoint(&self.codex.question);
        if let Some((src, name)) = self.codex.studio.rename.take()
            && editable
            && self.codex_source().as_ref() == Some(&src)
            && studio::identifier(&name)
        {
            let target = AnnotationTarget::Function(src.function);
            self.open_editor(target.clone(), EditorFields::Name, None);
            if self.details.annotation.target() == Some(&target) {
                self.details.annotation.suggest_name(name.trim());
                widgets::flash(ui.ctx(), tr("Review the function name before saving."));
            }
        }
        if let Some(address) = self.codex.studio.jump.take() {
            self.project_goto(address);
        }
        if let Some((source, answer)) = insert {
            if self.stage_codex_comment(&source, &answer) {
                widgets::flash(ui.ctx(), tr("Review the comment and choose Save."));
            } else {
                widgets::flash(ui.ctx(), tr("Selection changed or another editor is open."));
            }
        }
    }
}

impl Chat {
    fn draw(
        &mut self,
        ui: &mut Ui,
        source: Option<&Source>,
        editable: bool,
        insert: &mut Option<(Source, String)>,
        tools: &mut Toolkit,
    ) {
        ui.horizontal(|ui| {
            let grip = ui
                .add(
                    Label::new(text::title(self.studio.provider.label()))
                        .sense(egui::Sense::drag()),
                )
                .on_hover_text(tr("Drag to an edge to dock or to the center to float."));
            if grip.drag_stopped() && ui.ctx().pointer_latest_pos().is_some() {
                tools.dock = match crate::pane_layout::drop_edge(ui.ctx()) {
                    Some(0) => studio::Dock::Left,
                    Some(1) => studio::Dock::Right,
                    Some(3) => studio::Dock::Top,
                    Some(4) => studio::Dock::Bottom,
                    _ => studio::Dock::Floating,
                };
            }
            ui.menu_button(tr("Model"), |ui| {
                ui.set_max_width(285.);
                ui.add_enabled_ui(!self.busy(), |ui| {
                    for p in Provider::ALL {
                        if !self.allowed(p) {
                            continue;
                        }
                        if ui
                            .selectable_value(&mut self.studio.provider, p, p.label())
                            .changed()
                        {
                            self.studio.model.clear();
                            self.context.clear();
                            self.connection.clear();
                            self.diagnostic = None;
                            self.auto = false;
                            self.due = None;
                        }
                    }
                    if self.studio.provider != Provider::Codex {
                        ui.label(tr("Model ID"));
                        ui.add(
                            TextEdit::singleline(&mut self.studio.model)
                                .char_limit(120)
                                .desired_width(175.),
                        )
                        .changed()
                        .then(|| {
                            self.connection.clear();
                            self.diagnostic = None;
                            self.context.clear();
                        });
                        let (url, key) = self.studio.provider.endpoint();
                        ui.add(Label::new(text::code_meta(url)).wrap());
                        if let Some(name) = key {
                            ui.label(name);
                        }
                    }
                });
                widgets::rule(ui);
                tools.models(ui, self);
                self.review_controls(ui);
                tools.dock_buttons(ui);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(widgets::action("×"))
                    .on_hover_text(tr("Close chat"))
                    .clicked()
                {
                    self.visible = false;
                    self.hide();
                    ui.ctx().request_repaint();
                }
                if ui
                    .add_enabled(
                        !self.history.is_empty() || self.busy() || !self.question.is_empty(),
                        widgets::small_action(tr("Clear chat")),
                    )
                    .clicked()
                {
                    self.confirm_clear = true;
                }
            });
        });
        if self.confirm_clear {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Clear regular history and keep favorites?"));
                if ui.button(tr("Clear chat")).clicked() {
                    self.clear();
                }
                if ui.button(tr("Cancel")).clicked() {
                    self.confirm_clear = false;
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.only_current, tr("This selection only"));
            let status = if self.archive.failed {
                "History not saved"
            } else if self.archive.enabled {
                if cfg!(windows) {
                    "Encrypted history"
                } else {
                    "Local history"
                }
            } else {
                "Memory only"
            };
            ui.label(text::caption(tr(status)).color(if self.archive.failed {
                DARK.bad
            } else {
                DARK.text_weak
            }));
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .selectable_label(self.studio.whole, tr("Whole function"))
                .clicked()
            {
                self.studio.whole = !self.studio.whole;
                self.page = None;
                self.auto = false;
                self.due = None;
                ui.ctx().request_repaint();
            }
            tools.templates(ui, &mut self.question, &mut self.focus, source);
            self.workflow_button(ui);
            ui.toggle_value(&mut self.studio.browsing, tr("Chat tools"));
        });
        if self.studio.browsing {
            if let Some((secs, a, b)) = self.stats {
                let cost = (a as f32 * tools.rates[0] + b as f32 * tools.rates[1]) / 1e6;
                ui.label(text::caption(format!(
                    "{secs:.1}s   ~{a} + {b} tokens · {} {cost:.5}",
                    tr("Estimated cost")
                )));
            }
            self.filters(ui, source);
            self.legacy_button(ui);
        }
        let ready = self.ready();
        if self.offline {
            ui.label(text::caption(tr("Local models only")).color(DARK.ok));
        }
        if self.review {
            ui.label(
                text::caption(format!(
                    "{} · {} {} ",
                    tr("Second opinion"),
                    self.reviewer.label(),
                    self.second_model
                ))
                .color(DARK.observed),
            );
            if self.flow.synthesize {
                ui.label(tr("Review both answers"));
            }
            if !ready {
                ui.label(tr("Select two distinct models."));
            }
        }
        if !tools.private
            && self.context.is_empty()
            && !tools.brief.is_empty()
            && let Some(s) = source
            && ui.small_button(tr("Preview project context")).clicked()
        {
            let cites = tools
                .index
                .as_ref()
                .map(|i| i.retrieve(&self.question, &s.code))
                .unwrap_or_default();
            self.context = format!("{}\n{}", tools.brief, cites)
                .chars()
                .take(4000)
                .collect();
            self.auto = false;
            self.due = None;
        }
        if !tools.private
            && let (Some(index), Some(s)) = (&tools.index, source)
            && self.context.is_empty()
            && ui.small_button(tr("Retrieve local references")).clicked()
        {
            self.context = index.retrieve(&self.question, &s.code);
            self.auto = false;
            self.due = None;
            if self.context.is_empty() {
                widgets::flash(ui.ctx(), tr("No local references found"));
            }
        }
        if !tools.attachment.is_empty()
            && self.context.is_empty()
            && ui.small_button(tr("Attach project excerpt once")).clicked()
        {
            self.context.clone_from(&tools.attachment);
            self.auto = false;
            self.due = None;
        }
        if !self.context.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Included in the next request"));
                if ui.small_button(tr("Remove")).clicked() {
                    self.context.clear();
                }
            });
            ScrollArea::vertical()
                .id_salt("context_preview")
                .max_height(75.)
                .show(ui, |ui| {
                    ui.add(Label::new(&self.context).wrap());
                });
        }
        if let Some(i) = self.page {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(i > 0, Button::new(tr("Previous part")))
                    .clicked()
                {
                    self.page = i.checked_sub(1);
                }
                if ui
                    .add_enabled(
                        source.is_some_and(|s| i < s.last_page),
                        Button::new(tr("Next part")),
                    )
                    .clicked()
                {
                    self.page = Some(i + 1);
                }
                if ui.small_button(tr("Exit parts")).clicked() {
                    self.page = None;
                }
            });
        }
        if self.studio.provider != Provider::Codex {
            ui.add(
                Label::new(
                    text::caption(if ready {
                        &self.studio.model
                    } else {
                        tr("Enter a model ID under Model.")
                    })
                    .color(if ready { DARK.observed } else { DARK.warn }),
                )
                .truncate(),
            );
        }
        if tools.budget > 0
            && let Some(s) = source
        {
            let est = flow::estimate(&s.code)
                + flow::estimate(&self.question)
                + flow::estimate(&self.context);
            ui.add(
                egui::ProgressBar::new((est as f32 / tools.budget as f32).min(1.))
                    .text(format!("~{est} / {} tokens", tools.budget)),
            );
        }
        let can_send = ready
            && source.is_some_and(|s| !s.clipped && !s.code.trim().is_empty())
            && !self.busy();
        Frame::NONE
            .fill(DARK.bg_code)
            .inner_margin(tokens::S4)
            .corner_radius(tokens::S2)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if let Some(s) = source {
                    ui.horizontal(|ui| {
                        ui.label(text::caption(if s.explicit {
                            tr("Selected code")
                        } else {
                            tr("Open function")
                        }));
                        ui.add(
                            Label::new(text::code_meta(s.title()).color(DARK.observed)).truncate(),
                        );
                    });
                    ScrollArea::vertical()
                        .id_salt("source_preview")
                        .max_height(69.0)
                        .show(ui, |ui| {
                            ui.add(
                                Label::new(text::code_meta(&s.code).color(DARK.code_text))
                                    .wrap()
                                    .selectable(true),
                            );
                        });
                    if s.clipped {
                        if ui.button(tr("Read in parts")).clicked() {
                            self.page = Some(0);
                            self.auto = false;
                            self.due = None;
                        }
                        ui.label(
                            text::caption(tr(
                                "Too much code. Select fewer lines (6,000 bytes max).",
                            ))
                            .color(DARK.warn),
                        );
                    }
                } else {
                    ui.label(text::header(tr("Select some code")));
                    ui.label(text::ui(tr(
                        "Click or drag over lines in the main pseudocode or disassembly view.",
                    )));
                }
            });
        ui.horizontal_wrapped(|ui|{
            for (mode,label) in [(if self.studio.whole && self.page.is_none(){Mode::Summary}else{Mode::Explain},if self.studio.whole && self.page.is_none(){tr("Summarize function")}else{tr("Explain selection")}),(Mode::Comment,tr("Generate comment")),(Mode::Rename,tr("Suggest name")),(Mode::Evidence,tr("Evidence review")),(Mode::Report,tr("Draft report"))] {
                if ui.add_enabled(can_send,Button::new(text::ui(label))).clicked() && let Some(s)=source {
                    let q=if mode==Mode::Evidence&&!self.question.trim().is_empty(){self.question.clone()}else{label.to_string()};
                    self.submit(ui.ctx(),s,mode,&q);
                }
            }
            if self.page.is_none() && self.context.is_empty() && !self.review && !self.studio.whole && self.studio.provider==Provider::Codex && ui.checkbox(&mut self.auto,text::ui(tr("Auto-explain"))).on_hover_text(tr("After one second on a selection, send it to Codex. Closing the panel stops this.")).changed(){
                self.observed=None;
                self.due=None;
                ui.ctx().request_repaint();
            }
        });
        ui.add(
            Label::new(
                text::caption(if self.studio.provider != Provider::Codex {
                    tr("Sends the preview and question to the selected model.")
                } else if self.auto {
                    tr("Auto-explain is on. Selected lines are sent to Codex after a pause.")
                } else {
                    tr("Requests send the displayed code and your question to Codex.")
                })
                .color(if self.auto { DARK.warn } else { DARK.text_weak }),
            )
            .wrap(),
        );
        ui.add(egui::Separator::default().horizontal());
        let mut retry = None;
        let available = ui.available_height();
        let h = (available - 111.0).max(48.0);
        let jump = std::mem::take(&mut self.scroll);
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), h),
            Layout::top_down(Align::Min),
            |ui| {
                ScrollArea::vertical()
                    .id_salt("discussion")
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .max_height(h)
                    .show(ui, |ui| {
                        self.discussion(ui, source, editable, insert, &mut retry);
                        if jump {
                            ui.scroll_to_cursor(Some(Align::BOTTOM));
                        }
                    });
            },
        );
        if let Some(r) = retry {
            self.submit(ui.ctx(), &r.source, r.mode, &r.question);
        }
        ui.add(egui::Separator::default().horizontal());
        let question_id = ui.scope_id().with("question");
        let focused = ui.ctx().memory(|m| m.has_focus(question_id));
        let ctrl_enter =
            focused && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
        let input = ScrollArea::vertical()
            .id_salt("compose_scroll")
            .max_height(54.0)
            .min_scrolled_height(48.0)
            .show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(&mut self.question)
                        .id(question_id)
                        .desired_width(f32::INFINITY)
                        .desired_rows(3)
                        .char_limit(1600)
                        .hint_text(tr("Ask about this code…")),
                )
            })
            .inner;
        if self.focus {
            input.request_focus();
            self.focus = false;
        }
        ui.horizontal(|ui| {
            ui.label(text::caption(tr("Ctrl + Enter to send")).color(DARK.text_weak));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.busy() {
                    if ui.button(tr("Stop")).clicked() {
                        self.stop();
                        self.save_queue();
                    }
                } else {
                    let enabled = can_send && !self.question.trim().is_empty();
                    let button =
                        Button::new(RichText::new(tr("Send")).color(DARK.bg_code).strong())
                            .fill(DARK.observed)
                            .min_size(egui::vec2(68.0, 24.0));
                    if (ui.add_enabled(enabled, button).clicked() || ctrl_enter)
                        && enabled
                        && let Some(s) = source
                    {
                        let q = std::mem::take(&mut self.question);
                        self.submit(ui.ctx(), s, Mode::Ask, &q);
                        self.focus = true;
                        ui.ctx().request_repaint();
                    }
                }
            });
        });
    }
    fn review_controls(&mut self, ui: &mut Ui) {
        let p = self.studio.provider;
        if self.diagnostic.is_some() {
            ui.spinner();
            if ui.button(tr("Cancel")).clicked() {
                self.diagnostic = None;
            }
        } else if ui
            .add_enabled(
                self.allowed(p) && (p == Provider::Codex || !self.studio.model.trim().is_empty()),
                Button::new(tr("Test model without code")),
            )
            .clicked()
        {
            self.connection.clear();
            match Task::start(
                ui.ctx().clone(),
                "Connectivity test. Reply exactly ZWORD_READY.".into(),
                p,
                self.studio.model.trim().into(),
            ) {
                Ok(t) => self.diagnostic = Some(t),
                Err(e) => self.connection = failure_text(e).into(),
            }
        }
        if !self.connection.is_empty() {
            ui.add(Label::new(&self.connection).wrap());
        }
        widgets::rule(ui);
        if ui
            .checkbox(&mut self.review, tr("Second opinion"))
            .changed()
        {
            self.auto = false;
            self.due = None;
            self.context.clear();
        }
        if self.review {
            ui.checkbox(
                &mut self.flow.synthesize,
                tr("Third request to primary model with both answers"),
            );
            ui.add(
                Label::new(tr(
                    "Send the same excerpt to both models without previous turns.",
                ))
                .wrap(),
            );
            ui.horizontal_wrapped(|ui| {
                for p in Provider::ALL {
                    if self.allowed(p)
                        && ui
                            .selectable_value(&mut self.reviewer, p, p.label())
                            .changed()
                    {
                        self.second_model.clear();
                        self.context.clear();
                    }
                }
            });
            if self.reviewer != Provider::Codex
                && ui
                    .add(
                        TextEdit::singleline(&mut self.second_model)
                            .hint_text(tr("Model ID"))
                            .char_limit(120),
                    )
                    .changed()
            {
                self.context.clear();
            }
        }
        widgets::rule(ui);
    }
    fn discussion(
        &mut self,
        ui: &mut Ui,
        source: Option<&Source>,
        editable: bool,
        insert: &mut Option<(Source, String)>,
        retry: &mut Option<Request>,
    ) {
        ui.set_width(ui.available_width());
        if self.history.is_empty() && !self.busy() {
            ui.add_space(tokens::S5);
            ui.label(text::header(tr("Read code with Codex")));
            ui.add(Label::new(text::ui(tr("Ask what a line does or generate an editable comment. Only you can save it.")).color(DARK.text_weak)).wrap());
            ui.add_space(tokens::S3);
            for hint in [
                tr("What does this code return?"),
                tr("Explain the inputs and side effects."),
            ] {
                if ui
                    .add(Button::new(text::ui(hint)).wrap_mode(egui::TextWrapMode::Wrap))
                    .clicked()
                {
                    self.question = hint.to_owned();
                    self.focus = true;
                }
            }
        }
        let mut favorite = None;
        let mut skip = self
            .history
            .iter()
            .filter(|t| self.matches(t, source))
            .count()
            .saturating_sub(12 + self.older);
        if skip > 0
            && ui
                .button(format!("{} ({skip})", tr("Load older replies")))
                .clicked()
        {
            self.older += 12;
        }
        for (index, turn) in self.history.iter().enumerate() {
            if !self.matches(turn, source) {
                continue;
            }
            if skip > 0 {
                skip -= 1;
                continue;
            }
            let same = Some(&turn.request.source) == source;
            bubble(ui, &turn.request);
            ui.horizontal(|ui| {
                ui.label(text::header(turn.request.provider.label()).color(DARK.observed));
                if !same {
                    ui.label(text::caption(tr("Earlier selection")).color(DARK.text_muted));
                }
                if let Ok(answer) = &turn.answer {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(widgets::small_action(tr("Copy reply"))).clicked() {
                            ui.ctx().copy_text(answer.to_owned());
                            widgets::flash(ui.ctx(), tr("Copied"));
                        }
                    });
                }
            });
            match &turn.answer {
                Ok(answer) => {
                    ui.push_id(("evidence", index), |ui| {
                        ui.collapsing(tr("Source and context"), |ui| {
                            let r = &turn.request;
                            ui.label(format!("{} · {}", r.provider.label(), r.model));
                            ui.add(
                                Label::new(text::code_meta(&r.source.code))
                                    .wrap()
                                    .selectable(true),
                            );
                            if !r.context.is_empty() {
                                ui.add(Label::new(&r.context).wrap());
                            }
                            if ui.button(tr("Jump to source")).clicked() {
                                self.studio.jump =
                                    Some(r.source.target.unwrap_or(r.source.function));
                            }
                        });
                    });
                    studio::render(ui, answer, &mut self.studio.jump);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .selectable_label(turn.request.favorite, tr("Favorite"))
                            .clicked()
                        {
                            favorite = Some(index);
                        }
                        if ui
                            .small_button(tr("Send to notes"))
                            .on_hover_text(tr("Project notes are stored as plain text."))
                            .clicked()
                        {
                            self.studio.note = Some((turn.request.source.clone(), answer.clone()));
                        }
                        if turn.request.mode == Mode::Rename
                            && ui
                                .add_enabled(
                                    same && editable && studio::identifier(answer),
                                    Button::new(tr("Review name")),
                                )
                                .clicked()
                        {
                            self.studio.rename =
                                Some((turn.request.source.clone(), answer.clone()));
                        }
                    });
                    if turn.request.mode == Mode::Comment {
                        let src = &turn.request.source;
                        let title = if let Some(address) = src.target {
                            format!("{} {address:#x}", tr("Address comment"))
                        } else {
                            format!("{} {:#x}", tr("Function comment"), src.function)
                        };
                        ui.label(text::caption(title).color(DARK.text_weak));
                        if ui
                            .add_enabled(
                                same && editable,
                                Button::new(text::ui(tr("Insert in editor"))),
                            )
                            .on_disabled_hover_text(tr(
                                "Selection changed or another editor is open.",
                            ))
                            .clicked()
                        {
                            *insert = Some((src.clone(), answer.clone()));
                        }
                    }
                }
                Err(error) => {
                    ui.add(Label::new(text::ui(failure_text(*error)).color(DARK.warn)).wrap());
                    if ui
                        .add_enabled(
                            same && !self.busy()
                                && !self.review
                                && self.context.is_empty()
                                && turn.request.context.is_empty()
                                && self.studio.provider == turn.request.provider
                                && self.studio.model.trim() == turn.request.model,
                            Button::new(text::ui(tr("Retry"))),
                        )
                        .clicked()
                    {
                        *retry = Some(turn.request.clone());
                    }
                }
            }
            ui.add_space(tokens::S5);
        }
        if let Some(i) = favorite {
            if !self.history[i].request.favorite
                && self.history.iter().filter(|t| t.request.favorite).count() >= HISTORY_LIMIT
            {
                widgets::flash(ui.ctx(), tr("Favorites full. Unpin one first."));
            } else {
                self.history[i].request.favorite = !self.history[i].request.favorite;
                self.trim_regular();
            }
            self.archive.save(&self.history);
        }
        for p in self.pending.iter().chain(&self.peer) {
            bubble(ui, &p.request);
            let preview = p.task.preview();
            if !preview.is_empty() {
                ui.add(Label::new(text::ui(&preview)).wrap().selectable(true));
            }
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(text::caption(format!(
                    "{}  {} s",
                    p.request.provider.label(),
                    p.start.elapsed().as_secs()
                )));
            });
        }
    }
}

fn bubble(ui: &mut Ui, req: &Request) {
    ui.label(
        text::caption(format!("{}  ·  {}", tr("You"), req.source.title())).color(DARK.text_weak),
    );
    Frame::NONE
        .fill(DARK.active_fill)
        .corner_radius(tokens::S2)
        .inner_margin(tokens::S4)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(Label::new(text::ui(&req.question)).wrap().selectable(true));
        });
}

pub(super) fn failure_text(error: Failure) -> &'static str {
    tr(match error {
        Failure::ApiKey => "Set the provider API key in your environment and restart.",
        Failure::Model => "Enter a model ID under Model.",
        Failure::Provider => "Request failed. Check the selected model, service and system curl.",
        Failure::Missing => {
            "Codex CLI not found. Install Codex or set ZWORD_CODEX_PATH to the full path of its executable."
        }
        Failure::Launch => "Could not start Codex. Check the executable path and permissions.",
        Failure::Login => "Sign in to Codex or run codex login, then retry.",
        Failure::Quota => "Codex usage limit reached. Check your plan or try later.",
        Failure::Version => "This version of Codex CLI is incompatible. Update Codex and retry.",
        Failure::Timeout => "No reply after 150 seconds. Please retry.",
        Failure::Empty => "Codex returned no text. Please retry.",
        Failure::Io => "Could not read or write temporary request data.",
        Failure::Failed => {
            "Request failed. Check the Codex login, service and connection, then retry."
        }
    })
}
