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
                state.stop();
            }
            ui.ctx().request_repaint();
        }
    }

    pub(crate) fn codex_panel(&mut self, ui: &mut Ui, save_chat: bool, store: &str) {
        self.codex.rect = None;
        if !self.codex.visible {
            return;
        }
        if let Some(id) = self.binary_id().map(str::to_owned) {
            self.codex.bind(&id, store, save_chat);
        }
        let current = self.codex_source();
        let source = current.as_ref();
        self.codex.poll(ui.ctx(), source);
        let editable = !self.details.annotation.open && !self.details.annotation.saving;
        let uid = self.uid;
        let mut insert = None;
        let max = (ui.available_width() * 0.46).clamp(280.0, 600.0);
        let response = egui::Panel::right("zword-cn.codex")
            .resizable(true)
            .min_size(280.0)
            .max_size(max)
            .default_size(366.0_f32.min(max))
            .frame(Frame::NONE.fill(DARK.bg_panel).inner_margin(tokens::S5))
            .show(ui, |ui| {
                ui.push_id(("codex_chat", uid), |ui| {
                    ui.set_min_height(ui.available_height());
                    ui.spacing_mut().item_spacing.y = tokens::S3;
                    self.codex.draw(ui, source, editable, &mut insert);
                });
            });
        self.codex.rect = Some(response.response.rect);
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
    ) {
        ui.horizontal(|ui| {
            ui.label(text::title("Codex"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(widgets::action("×"))
                    .on_hover_text(tr("Close chat"))
                    .clicked()
                {
                    self.visible = false;
                    self.stop();
                    ui.ctx().request_repaint();
                }
                if ui
                    .add_enabled(
                        !self.history.is_empty()
                            || self.pending.is_some()
                            || !self.question.is_empty(),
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
                ui.label(tr("Clear this chat including saved history?"));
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
                "Local history"
            } else {
                "Memory only"
            };
            ui.label(text::caption(tr(status)).color(if self.archive.failed {
                DARK.bad
            } else {
                DARK.text_weak
            }));
        });
        let can_send = source.is_some_and(|s| !s.clipped) && self.pending.is_none();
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
            for (mode,label) in [(Mode::Explain,tr("Explain selection")),(Mode::Comment,tr("Generate comment"))] {
                if ui.add_enabled(can_send,Button::new(text::ui(label))).clicked() && let Some(s)=source {
                    self.submit(ui.ctx(),s,mode,label);
                }
            }
            if ui.checkbox(&mut self.auto,text::ui(tr("Auto-explain"))).on_hover_text(tr("After one second on a selection, send it to Codex. Closing the panel stops this.")).changed(){
                self.observed=None;
                self.due=None;
                ui.ctx().request_repaint();
            }
        });
        ui.add(
            Label::new(
                text::caption(if self.auto {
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
                if self.pending.is_some() {
                    if ui.button(tr("Stop")).clicked() {
                        self.stop();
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
    fn discussion(
        &mut self,
        ui: &mut Ui,
        source: Option<&Source>,
        editable: bool,
        insert: &mut Option<(Source, String)>,
        retry: &mut Option<Request>,
    ) {
        ui.set_width(ui.available_width());
        if self.history.is_empty() && self.pending.is_none() {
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
        for turn in &self.history {
            if self.only_current && source != Some(&turn.request.source) {
                continue;
            }
            let same = Some(&turn.request.source) == source;
            bubble(ui, &turn.request);
            ui.horizontal(|ui| {
                ui.label(text::header("Codex").color(DARK.observed));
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
                    ui.add(Label::new(text::ui(answer)).wrap().selectable(true));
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
                            same && self.pending.is_none(),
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
        if let Some(p) = &self.pending {
            bubble(ui, &p.request);
            let preview = p.task.preview();
            if !preview.is_empty() {
                ui.add(Label::new(text::ui(&preview)).wrap().selectable(true));
            }
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(text::caption(format!(
                    "{}  {} s",
                    tr("Waiting for Codex"),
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

fn failure_text(error: Failure) -> &'static str {
    tr(match error {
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
