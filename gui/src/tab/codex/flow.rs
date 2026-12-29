// theme-lint: 0
//! Explicit, bounded queues. No queued request writes to the analysis database.
use super::*;
use std::collections::VecDeque;

const MAX_PARTS: usize = 24;

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Flow {
    #[serde(skip)]
    pub paused: bool,
    #[serde(skip)]
    pub open: bool,
    pub synthesize: bool,
    #[serde(skip)]
    pub plan: Vec<Source>,
    pub comments: bool,
    todo: VecDeque<Request>,
    total: usize,
    combine: Option<(Request, usize)>,
    notes: Vec<String>,
    #[serde(skip)]
    pub drafts: Vec<(Source, String, bool)>,
    pub status: String,
}
impl Flow {
    pub fn active(&self) -> bool {
        !self.todo.is_empty() || self.combine.is_some() || self.total > 0
    }
    pub fn cancel(&mut self) {
        self.paused = false;
        self.todo.clear();
        self.combine = None;
        self.notes.clear();
        self.total = 0;
    }
    pub fn matches(&self, binary: &str) -> bool {
        self.total <= MAX_PARTS + 1
            && self.todo.len() <= MAX_PARTS
            && self.notes.len() <= MAX_PARTS
            && self
                .todo
                .iter()
                .chain(self.combine.iter().map(|(r, _)| r))
                .all(|r| r.source.binary == binary && r.source.code.len() <= CODE_LIMIT)
    }
    pub fn snapshot(&self) -> Option<Self> {
        if self.todo.is_empty() {
            return None;
        }
        Some(Self {
            todo: self.todo.clone(),
            total: self.total,
            combine: self.combine.clone(),
            notes: self.notes.clone(),
            paused: true,
            ..Default::default()
        })
    }
    pub fn compare(&mut self, request: Request) {
        self.combine = Some((
            Request {
                mode: Mode::Cross,
                question: tr("Review both answers").into(),
                ..request
            },
            2,
        ));
        self.notes.clear();
        self.total = 3;
    }
    fn start(&mut self, provider: Provider, model: String, context: String) {
        self.cancel();
        self.status.clear();
        if self.plan.is_empty() || self.plan.len() > MAX_PARTS {
            return;
        }
        let mode = if self.comments {
            Mode::Comment
        } else {
            Mode::Summary
        };
        for s in &self.plan {
            self.todo.push_back(Request {
                source: s.clone(),
                provider,
                model: model.clone(),
                mode,
                context: context.clone(),
                favorite: false,
                question: tr(if self.comments {
                    "Generate comment"
                } else {
                    "Summarize part"
                })
                .into(),
            });
        }
        self.total = self.todo.len();
        if !self.comments && self.total > 1 {
            let mut r = self.todo[0].clone();
            r.mode = Mode::Combine;
            r.question = tr("Combine part summaries").into();
            r.source.location = format!("{} · {}", tr("All parts"), self.total);
            r.source.code.clear();
            r.source.target = None;
            self.combine = Some((r, self.total));
            self.total += 1;
        }
    }
    pub fn complete(&mut self, r: &Request, result: &Result<String, Failure>) {
        if !self.active() {
            return;
        }
        let Ok(a) = result else {
            if self
                .combine
                .as_ref()
                .is_some_and(|(n, _)| n.mode == Mode::Cross)
            {
                self.cancel();
            } else {
                self.todo.push_front(r.clone());
                self.paused = true;
            }
            self.status = tr("Batch stopped after an error").into();
            return;
        };
        if let Some((next, count)) = &self.combine {
            let limit = if next.mode == Mode::Cross {
                3000
            } else {
                (12000 / (*count).max(1)).min(3000)
            };
            self.notes.push(format!(
                "[{} {} {}] {}",
                r.provider.label(),
                r.model,
                r.source.title(),
                a.chars().take(limit).collect::<String>()
            ));
            if self.notes.len() == *count {
                let (mut last, _) = self.combine.take().unwrap();
                last.context = format!("{}\n{}", last.context, self.notes.join("\n"));
                self.todo.push_back(last);
            }
        } else if r.mode == Mode::Comment {
            self.drafts.push((r.source.clone(), a.clone(), true));
            if self.drafts.len() > 64 {
                self.drafts.remove(0);
            }
        }
        if self.todo.is_empty() && self.combine.is_none() {
            self.cancel();
            self.status = tr("Queue complete").into();
        }
    }
}

pub(super) fn estimate(text: &str) -> usize {
    let latin = text.bytes().filter(u8::is_ascii).count();
    latin.div_ceil(4) + text.chars().count() - latin
}
impl Chat {
    pub(super) fn run_next(&mut self, ctx: &egui::Context) {
        if self.flow.paused || self.pending.is_some() || self.peer.is_some() {
            return;
        }
        if let Some(r) = self.flow.todo.pop_front() {
            if !self.allowed(r.provider) {
                self.flow.todo.push_front(r);
                self.flow.paused = true;
                return;
            }
            let body = prompt(&r, &[]);
            let input = estimate(&body);
            match Task::start(ctx.clone(), body, r.provider, r.model.clone()) {
                Ok(task) => {
                    self.pending = Some(Pending {
                        request: r,
                        task,
                        start: Instant::now(),
                        input,
                    })
                }
                Err(e) => self.finish(r, Err(e)),
            }
        }
    }
    pub(super) fn save_queue(&mut self) {
        if self.archive.enabled {
            self.archive.queue(self.flow.snapshot());
        }
    }
    pub(super) fn workflow_button(&mut self, ui: &mut egui::Ui) {
        if ui
            .selectable_label(self.flow.open, tr("Context and batches"))
            .clicked()
        {
            self.flow.open = !self.flow.open;
            self.auto = false;
            self.due = None;
        }
        if self.flow.active() {
            if ui
                .small_button(tr(if self.flow.paused {
                    "Resume / retry"
                } else {
                    "Pause queue"
                }))
                .clicked()
            {
                self.flow.paused = !self.flow.paused;
                self.flow.status.clear();
            }
            ui.label(format!(
                "{} · {} / {}",
                tr("Requests"),
                self.flow.total.saturating_sub(
                    self.flow.todo.len() + usize::from(self.flow.combine.is_some())
                ),
                self.flow.total
            ));
        }
    }
}
impl Tab {
    fn prepare_parts(&self) -> Vec<Source> {
        let mut pages = reading::Pages {
            collect: true,
            ..Default::default()
        };
        let Some(first) = self.scan_source(self.codex.studio.whole, Some(0), &mut pages) else {
            return vec![];
        };
        if first.last_page >= MAX_PARTS {
            return vec![];
        }
        let title = first
            .location
            .rsplit_once("  [")
            .map_or(first.location.as_str(), |v| v.0);
        pages
            .parts
            .into_iter()
            .enumerate()
            .filter(|(_, p)| !p.0.trim().is_empty())
            .map(|(i, (code, target))| Source {
                code,
                target,
                location: format!("{}  [{}/{}]", title, i + 1, first.last_page + 1),
                ..first.clone()
            })
            .collect()
    }
    fn prepare_lines(&self) -> Vec<Source> {
        let Some(mut base) = self.codex_source() else {
            return vec![];
        };
        if base.clipped || self.codex.page.is_some() || !base.location.starts_with('L') {
            return vec![];
        }
        let Some(v) = self.state.view.as_ref() else {
            return vec![];
        };
        let Some(first) = base
            .location
            .trim_start_matches('L')
            .split('–')
            .next()
            .and_then(|n| n.parse::<usize>().ok())
        else {
            return vec![];
        };
        let count = base.code.lines().count();
        if count > MAX_PARTS {
            return vec![];
        }
        let mut rows = vec![];
        for (n, row) in v.lines().iter().enumerate().skip(first - 1).take(count) {
            if row.text.trim().is_empty() {
                continue;
            }
            base.target = row.source.as_ref().map(|s| s.address);
            base.location = format!("L{}", n + 1);
            base.code.clone_from(&row.text);
            base.explicit = true;
            rows.push(base.clone());
        }
        rows
    }
    pub(super) fn workflow_window(
        &mut self,
        ctx: &egui::Context,
        source: Option<&Source>,
        insert: &mut Option<(Source, String)>,
    ) {
        if !self.codex.flow.open {
            return;
        }
        let mut show = true;
        let mut prepare = None;
        let mut stage = None;
        let c = &mut self.codex;
        egui::Window::new(tr("Context and batches"))
            .id(egui::Id::unique("cn.batch"))
            .open(&mut show)
            .default_size(egui::vec2(516., 500.))
            .resizable(true)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.heading(format!("{}  {}", c.studio.provider.label(), c.studio.model));
                    if let Some(s) = source {
                        let r = Request {
                            provider: c.studio.provider,
                            model: c.studio.model.trim().into(),
                            mode: Mode::Ask,
                            source: s.clone(),
                            favorite: false,
                            context: c.context.clone(),
                            question: c.question.trim().into(),
                        };
                        let full = prompt(&r, if c.review { &[] } else { &c.history });
                        ui.label(format!(
                            "{}   ~{} tokens   ·   {} B",
                            tr("Question preview"),
                            estimate(&full),
                            full.len()
                        ));
                        ui.collapsing(tr("Inspect outgoing prompt"), |ui| {
                            ui.add(egui::Label::new(&full).selectable(true).wrap());
                        });
                    }
                    if !c.context.is_empty() {
                        ui.add(
                            egui::TextEdit::multiline(&mut c.context)
                                .desired_rows(3)
                                .char_limit(4000)
                                .desired_width(f32::INFINITY),
                        );
                    }
                    crate::theme::widgets::rule(ui);
                    if c.review {
                        ui.label(tr("Turn off second opinion for batch work."));
                    } else if !c.busy() {
                        ui.label(tr(
                            "Prepare up to 24 parts. Review all text before sending.",
                        ));
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(tr("Plan summary")).clicked() {
                                prepare = Some(0);
                            }
                            if ui.button(tr("Comment by part")).clicked() {
                                prepare = Some(1);
                            }
                            if ui.button(tr("Comment by line")).clicked() {
                                prepare = Some(2);
                            }
                        });
                        if !c.flow.plan.is_empty() {
                            let total = c.flow.plan.len()
                                + usize::from(!c.flow.comments && c.flow.plan.len() > 1);
                            ui.label(format!(
                                "{} · {} {}",
                                tr(if c.flow.comments {
                                    "Comment drafts"
                                } else {
                                    "Combine part summaries"
                                }),
                                total,
                                tr("Requests")
                            ));
                            let mut remove = None;
                            for (i, s) in c.flow.plan.iter().enumerate() {
                                ui.push_id(i, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        if ui.small_button(tr("Remove")).clicked() {
                                            remove = Some(i);
                                        }
                                        ui.collapsing(s.title(), |ui| {
                                            ui.add(
                                                egui::Label::new(&s.code).wrap().selectable(true),
                                            );
                                        });
                                    });
                                });
                            }
                            if let Some(i) = remove {
                                c.flow.plan.remove(i);
                            } else if ui
                                .add_enabled(
                                    c.ready(),
                                    egui::Button::new(tr("Send reviewed batch")),
                                )
                                .clicked()
                            {
                                c.auto = false;
                                c.flow.start(
                                    c.studio.provider,
                                    c.studio.model.trim().into(),
                                    std::mem::take(&mut c.context),
                                );
                                c.flow.plan.clear();
                                c.save_queue();
                                ctx.request_repaint();
                            }
                        }
                    }
                    if c.busy() && ui.button(tr("Stop")).clicked() {
                        c.stop();
                        c.save_queue();
                    }
                    if !c.flow.status.is_empty() {
                        ui.label(&c.flow.status);
                    }
                    if !c.flow.drafts.is_empty() {
                        ui.heading(tr("Comment drafts"));
                    }
                    for (i, (s, body, enabled)) in c.flow.drafts.iter_mut().enumerate() {
                        ui.push_id(("draft", i), |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(s.title());
                                if ui
                                    .small_button(tr(if *enabled {
                                        "Discard draft"
                                    } else {
                                        "Restore draft"
                                    }))
                                    .clicked()
                                {
                                    *enabled = !*enabled;
                                }
                            });
                            if *enabled {
                                ui.add(egui::Label::new(&s.code).wrap());
                                ui.add(
                                    egui::TextEdit::multiline(body)
                                        .desired_rows(2)
                                        .desired_width(f32::INFINITY),
                                );
                                if ui.button(tr("Review in editor")).clicked() {
                                    stage = Some((s.clone(), body.clone()));
                                }
                            }
                        });
                    }
                });
            });
        self.codex.flow.open = show;
        if let Some(kind) = prepare {
            let plan = if kind == 2 {
                self.prepare_lines()
            } else {
                self.prepare_parts()
            };
            let f = &mut self.codex.flow;
            f.status = if plan.is_empty() {
                tr("Select 1 to 24 parts or pseudocode lines.").into()
            } else {
                String::new()
            };
            f.plan = plan;
            f.comments = kind != 0;
        }
        if let Some((s, body)) = stage {
            // Do not stage if the user moved to different code since preparation.
            if self.codex_source().as_ref() == Some(&s) {
                *insert = Some((s, body));
                self.codex.flow.open = false;
            } else if self.prepare_lines().contains(&s) || self.prepare_parts().contains(&s) {
                if self.put_draft(&s, &body) {
                    self.codex.flow.open = false;
                }
            } else {
                crate::theme::widgets::flash(
                    ctx,
                    tr("Selection changed or another editor is open."),
                );
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn part(n: usize) -> Source {
        Source {
            binary: "sample".into(),
            function: 1,
            target: None,
            location: n.to_string(),
            code: "return 7;".into(),
            explicit: false,
            clipped: false,
            last_page: 1,
        }
    }
    #[test]
    fn failed_part_is_retained_without_skipping_or_duplicating() {
        let mut f = Flow {
            plan: vec![part(1), part(2)],
            ..Default::default()
        };
        f.start(Provider::Codex, String::new(), String::new());
        let r = f.todo.pop_front().unwrap();
        f.complete(&r, &Err(Failure::Timeout));
        let q = f.snapshot().unwrap();
        assert!(f.paused && q.matches("sample") && !q.matches("other"));
        assert_eq!(q.todo[0].source.location, "1");
        assert_eq!(q.todo.len(), 2);
        f.cancel();
        assert!(f.snapshot().is_none());
    }
    #[test]
    fn batch_collects_before_synthesis_and_aborts_cleanly() {
        let mut f = Flow {
            plan: vec![part(0), part(1)],
            ..Default::default()
        };
        f.start(Provider::Codex, String::new(), String::new());
        for i in 0..2 {
            let r = f.todo.pop_front().unwrap();
            f.complete(&r, &Ok(format!("part{i}")));
        }
        let r = f.todo.pop_front().unwrap();
        assert!(r.context.contains("part0") && r.context.contains("part1"));
        assert_eq!(r.mode, Mode::Combine);
        f.complete(&r, &Ok("done".into()));
        assert!(!f.active());
        f.compare(r.clone());
        f.complete(&r, &Ok("first".into()));
        f.complete(&r, &Ok("second".into()));
        assert_eq!(f.todo.front().unwrap().mode, Mode::Cross);
        f.cancel();
        assert!(f.todo.is_empty());
    }
}
