// theme-lint: 0
//! Local, data-only prompt extensions and per-document assistant state.
use super::*;
use crate::theme::{DARK, text, widgets};
use egui::{Label, TextEdit, Ui};
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub(crate) struct Toolkit {
    pub(crate) dock: Dock,
    pub(crate) offline: bool,
    #[serde(skip)]
    pub(crate) private: bool,
    #[serde(skip)]
    pub(crate) project: String,
    #[serde(skip)]
    pub(crate) legacy_slot: Option<usize>,
    #[serde(skip)]
    pub(crate) attachment: String,
    #[serde(skip)]
    pub(crate) index: Option<std::sync::Arc<Index>>,
    prompts: Vec<Template>,
    roles: [Option<(Provider, String)>; 4],
    pub(super) rates: [f32; 2],
    pub(super) budget: usize,
    #[serde(skip)]
    pub(crate) brief: String,
    profiles: Vec<(Provider, String)>,
    #[serde(skip)]
    title: String,
    #[serde(skip)]
    query: String,
    #[serde(skip)]
    content: String,
    #[serde(skip)]
    error: bool,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Dock {
    Left,
    #[default]
    Right,
    Floating,
    Detached,
    Top,
    Bottom,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Template {
    name: String,
    prompt: String,
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    location: bool,
    #[serde(default)]
    excerpt: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pack {
    version: u32,
    templates: Vec<Template>,
}
impl Toolkit {
    fn import(&mut self, input: &[u8]) -> Result<(), ()> {
        if input.len() > 131072 {
            return Err(());
        }
        let mut templates: Vec<Template> = match serde_json::from_slice::<Pack>(input) {
            Ok(pack) if pack.version == 1 => pack.templates,
            Ok(_) => return Err(()),
            Err(_) => serde_json::from_slice(input).map_err(|_| ())?,
        };
        if templates.is_empty() || self.prompts.len() + templates.len() > 32 {
            return Err(());
        }
        let mut names: std::collections::HashSet<_> =
            self.prompts.iter().map(|p| p.name.to_lowercase()).collect();
        for item in &mut templates {
            item.name = item.name.trim().to_string();
            if item.name.is_empty()
                || item.name.chars().count() > 36
                || item.name.chars().any(char::is_control)
                || item.prompt.trim().is_empty()
                || item.prompt.chars().count() > 1600
                || !names.insert(item.name.to_lowercase())
            {
                return Err(());
            }
            item.enabled = false;
            item.location = false;
            item.excerpt = false;
        }
        self.prompts.extend(templates);
        Ok(())
    }
    pub(crate) fn manage(&mut self, ui: &mut Ui) {
        ui.label(text::header(tr("Assistant layout")));
        self.dock_buttons(ui);
        widgets::rule(ui);
        ui.label(text::header(tr("Prompt extensions")));
        ui.label(tr("Permissions apply only when inserting a template. Imports reset access. No scripts or automatic sends."));
        ui.add(
            egui::Label::new(tr(
                "JSON templates only. Imported prompts start disabled and never run automatically.",
            ))
            .wrap(),
        );
        ui.add(
            egui::Label::new(text::caption(tr(
                "Templates stored in the profile are plain text.",
            )))
            .wrap(),
        );
        ui.add(
            TextEdit::singleline(&mut self.title)
                .hint_text(tr("Template name"))
                .char_limit(36),
        );
        ui.add(
            TextEdit::multiline(&mut self.content)
                .hint_text(tr("Draft question"))
                .char_limit(1600)
                .desired_width(f32::INFINITY)
                .desired_rows(3),
        );
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Add template")).clicked() {
                let row = Template {
                    name: self.title.clone(),
                    prompt: self.content.clone(),
                    enabled: true,
                    location: false,
                    excerpt: false,
                };
                self.error = self
                    .import(&serde_json::to_vec(&[row]).unwrap_or_default())
                    .is_err();
                if !self.error {
                    if let Some(t) = self.prompts.last_mut() {
                        t.enabled = true
                    }
                    self.title.clear();
                    self.content.clear();
                }
            }
            if ui.button(tr("Import JSON")).clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
            {
                use std::io::Read;
                let mut data = vec![];
                self.error = std::fs::File::open(path)
                    .and_then(|f| f.take(131073).read_to_end(&mut data))
                    .is_err()
                    || self.import(&data).is_err();
            }
            if ui
                .add_enabled(
                    !self.prompts.is_empty(),
                    egui::Button::new(tr("Export JSON")),
                )
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_file_name("prompts.json")
                    .save_file()
            {
                self.error = std::fs::write(
                    path,
                    serde_json::to_vec_pretty(&Pack {
                        version: 1,
                        templates: self.prompts.clone(),
                    })
                    .unwrap_or_default(),
                )
                .is_err();
            }
        });
        if self.error {
            ui.label(
                text::caption(tr(
                    "Check the file or use unique, nonempty names and prompts (32 maximum).",
                ))
                .color(DARK.warn),
            );
        }
        let mut remove = None;
        let mut up = None;
        ui.horizontal_wrapped(|ui| {
            ui.add(TextEdit::singleline(&mut self.query).hint_text(tr("Find extensions")));
            if ui.button(tr("Disable all")).clicked() {
                for p in &mut self.prompts {
                    p.enabled = false;
                }
            }
        });
        for (i, p) in self.prompts.iter_mut().enumerate() {
            if !format!("{} {}", p.name, p.prompt)
                .to_lowercase()
                .contains(&self.query.to_lowercase())
            {
                continue;
            }
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut p.enabled, &p.name);
                ui.checkbox(&mut p.location, tr("Insert location"));
                ui.checkbox(&mut p.excerpt, tr("Insert prepared excerpt"));
                if i > 0 && ui.small_button(tr("Move up")).clicked() {
                    up = Some(i);
                }
                if ui.small_button(tr("Copy template")).clicked() {
                    self.title.clone_from(&p.name);
                    self.content.clone_from(&p.prompt);
                }
                if ui.small_button(tr("Remove template")).clicked() {
                    remove = Some(i)
                }
            });
            ui.collapsing(format!("{} · {}", tr("Edit"), p.name), |ui| {
                ui.add(
                    TextEdit::multiline(&mut p.prompt)
                        .desired_width(f32::INFINITY)
                        .char_limit(1600),
                );
                if p.prompt.trim().is_empty() {
                    p.enabled = false;
                }
            });
        }
        if let Some(i) = remove {
            self.prompts.remove(i);
        } else if let Some(i) = up {
            self.prompts.swap(i, i - 1);
        }
    }
    pub(super) fn models(&mut self, ui: &mut Ui, chat: &mut Chat) {
        ui.add_enabled_ui(!chat.busy(), |ui| {
            ui.collapsing(tr("Model roles and estimates"), |ui| {
                for (i, title) in [
                    "Primary model",
                    "Reviewer",
                    "Local summary",
                    "Report writer",
                ]
                .iter()
                .enumerate()
                {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(tr(title));
                        let p = chat.studio.provider;
                        if (i != 2 || matches!(p, Provider::Ollama | Provider::LmStudio))
                            && (p == Provider::Codex || !chat.studio.model.trim().is_empty())
                            && ui.small_button(tr("Assign current")).clicked()
                        {
                            self.roles[i] = Some((p, chat.studio.model.clone()));
                        }
                        if let Some((p, m)) = &self.roles[i]
                            && chat.allowed(*p)
                            && ui.small_button(format!("{} {m}", p.label())).clicked()
                        {
                            if i == 1 {
                                chat.review = true;
                                chat.reviewer = *p;
                                chat.second_model = m.clone();
                            } else {
                                chat.studio.provider = *p;
                                chat.studio.model = m.clone();
                                chat.review = false;
                                chat.auto = false;
                                chat.studio.whole = i == 2;
                            }
                            chat.context.clear();
                            chat.connection.clear();
                            ui.close();
                        }
                    });
                }
                ui.label(tr("Input / output per million tokens"));
                ui.horizontal(|ui| {
                    for price in &mut self.rates {
                        ui.add(egui::DragValue::new(price).range(0.0..=100000.0).speed(0.1));
                    }
                });
                ui.label(tr("Context budget (estimate)"));
                ui.add(
                    egui::DragValue::new(&mut self.budget)
                        .range(0..=2000000)
                        .speed(100.),
                );
            });
            let pair = (chat.studio.provider, chat.studio.model.trim().to_owned());
            if pair.0 != Provider::Codex
                && !pair.1.is_empty()
                && self.profiles.len() < 16
                && !self.profiles.contains(&pair)
                && ui.button(tr("Save model preset")).clicked()
            {
                self.profiles.push(pair);
            }
            let mut remove = None;
            for (i, (p, m)) in self.profiles.iter().enumerate() {
                if !chat.allowed(*p) {
                    continue;
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button(format!("{} · {}", p.label(), m)).clicked() {
                        chat.stop();
                        chat.studio.provider = *p;
                        chat.studio.model.clone_from(m);
                        chat.context.clear();
                        chat.connection.clear();
                    }
                    if chat.review && ui.small_button(tr("Use as reviewer")).clicked() {
                        chat.reviewer = *p;
                        chat.second_model.clone_from(m);
                        chat.context.clear();
                    }
                    if ui.small_button("×").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                self.profiles.remove(i);
            }
        });
    }
    pub(crate) fn dock_buttons(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for (d, name) in [
                (Dock::Left, "Dock left"),
                (Dock::Right, "Dock right"),
                (Dock::Floating, "Float panel"),
                (Dock::Detached, "Separate assistant window"),
                (Dock::Top, "Dock top"),
                (Dock::Bottom, "Dock bottom"),
            ] {
                ui.selectable_value(&mut self.dock, d, tr(name));
            }
        });
    }
    pub(super) fn templates(
        &self,
        ui: &mut Ui,
        question: &mut String,
        focus: &mut bool,
        source: Option<&Source>,
    ) {
        ui.menu_button(tr("Templates"), |ui| {
            ui.set_max_width(290.);
            for (title, prompt) in [
                (
                    tr("Inputs and output"),
                    tr("Summarize the parameters, return value and side effects."),
                ),
                (
                    tr("Explain by example"),
                    tr("Use a small example and explain each step."),
                ),
                (
                    tr("Evidence"),
                    tr("Separate what is visible in the code from your inferences."),
                ),
            ]
            .into_iter()
            {
                if ui
                    .add(egui::Button::new(title).wrap_mode(egui::TextWrapMode::Wrap))
                    .on_hover_text(prompt)
                    .clicked()
                {
                    question.clear();
                    question.push_str(prompt);
                    *focus = true;
                    ui.close()
                }
            }
            for p in self
                .prompts
                .iter()
                .filter(|p| p.enabled && !p.prompt.trim().is_empty())
            {
                let mut body = p.prompt.clone();
                if p.location
                    && let Some(s) = source
                {
                    body.push('\n');
                    body.push_str(&s.title());
                }
                if p.excerpt && !self.private && !self.attachment.is_empty() {
                    body.push('\n');
                    body.push_str(&self.attachment);
                }
                if ui
                    .add_enabled(body.chars().count() <= 1600, egui::Button::new(&p.name))
                    .on_hover_text(&body)
                    .on_disabled_hover_text(tr("Shorten the template or excerpt."))
                    .clicked()
                {
                    *question = body;
                    *focus = true;
                    ui.close();
                }
            }
        });
    }
}

#[derive(Default)]
pub(super) struct Studio {
    pub(super) provider: Provider,
    pub(super) model: String,
    pub(super) whole: bool,
    pub(super) filter: String,
    pub(super) favorites: bool,
    pub(super) rename: Option<(Source, String)>,
    pub(super) jump: Option<u64>,
    pub(super) note: Option<(Source, String)>,
    pub(super) browsing: bool,
}

pub(super) fn identifier(s: &str) -> bool {
    let s = s.trim();
    s != "unknown"
        && s.len() <= 64
        && s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn addresses(body: &str) -> Vec<u64> {
    let mut found = vec![];
    for word in body
        .split(|c: char| c.is_ascii() && !c.is_ascii_alphanumeric() && c != '_' || !c.is_ascii())
    {
        if let Some(s) = word.strip_prefix("0x").or_else(|| word.strip_prefix("0X"))
            && s.len() <= 16
            && let Ok(addr) = u64::from_str_radix(s, 16)
            && !found.contains(&addr)
        {
            found.push(addr);
            if found.len() >= 8 {
                break;
            }
        }
    }
    found
}

pub(crate) fn render(ui: &mut Ui, body: &str, jump: &mut Option<u64>) {
    // Only a small, inert Markdown subset. No HTML, image loads or live URLs.
    let mut code = false;
    for line in body.lines().take(500) {
        if line.trim_start().starts_with("```") {
            code = !code;
            continue;
        }
        if code {
            let mut job = egui::text::LayoutJob::default();
            for word in line.split_inclusive(|c: char| !c.is_alphanumeric() && c != '_') {
                let token = word.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '_');
                let color = match token {
                    "if" | "else" | "for" | "while" | "return" | "fn" | "let" | "int" | "void"
                    | "const" | "break" | "bool" | "struct" => DARK.observed,
                    _ if token.starts_with(|c: char| c.is_ascii_digit()) => DARK.ok,
                    _ => DARK.code_text,
                };
                job.append(
                    word,
                    0.,
                    egui::TextFormat {
                        font_id: crate::theme::fonts::mono(13.),
                        color,
                        ..Default::default()
                    },
                );
            }
            ui.add(Label::new(job).wrap().selectable(true));
        } else if line.starts_with('#') || line.starts_with("**") && line.ends_with("**") {
            ui.add(
                Label::new(text::header(line.trim_matches(['#', '*', ' '])))
                    .wrap()
                    .selectable(true),
            );
        } else if !line.trim().is_empty() {
            ui.add(
                Label::new(text::ui(
                    line.trim_start()
                        .strip_prefix("- ")
                        .map_or_else(|| line.to_owned(), |t| format!("•  {t}")),
                ))
                .wrap()
                .selectable(true),
            );
        }
    }
    if body.lines().nth(500).is_some() {
        ui.label(tr("Preview limited. Copy for full text."));
    }
    let links = addresses(body);
    if !links.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(text::caption(tr("Jump to address")));
            for addr in links {
                if ui.link(format!("{addr:#x}")).clicked() {
                    *jump = Some(addr);
                }
            }
        });
    }
}

impl Chat {
    pub(super) fn filters(&mut self, ui: &mut Ui, source: Option<&Source>) {
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.studio.filter)
                    .hint_text(tr("Search chats"))
                    .desired_width(124.)
                    .char_limit(120),
            );
            ui.checkbox(&mut self.studio.favorites, tr("Favorites"));
            if ui
                .small_button(tr("Export chats"))
                .on_hover_text(tr("Plain text, includes visible questions and answers."))
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_file_name("zword-chat.txt")
                    .save_file()
            {
                let mut out = String::new();
                for turn in &self.history {
                    if self.matches(turn, source)
                        && let Ok(answer) = &turn.answer
                    {
                        out.push_str(&format!(
                            "{}   {} \n{}\n\n{}\n\n",
                            turn.request.source.title(),
                            turn.request.provider.label(),
                            turn.request.question,
                            answer
                        ));
                    }
                }
                widgets::flash(
                    ui.ctx(),
                    if std::fs::write(path, out).is_ok() {
                        tr("Exported")
                    } else {
                        tr("Export failed")
                    },
                );
            }
        });
    }
    pub(super) fn matches(&self, t: &Exchange, source: Option<&Source>) -> bool {
        if self.only_current && source != Some(&t.request.source)
            || self.studio.favorites && !t.request.favorite
        {
            return false;
        }
        let q = self.studio.filter.trim().to_lowercase();
        q.is_empty()
            || t.request.question.to_lowercase().contains(&q)
            || t.answer
                .as_ref()
                .is_ok_and(|s| s.to_lowercase().contains(&q))
            || t.request.source.title().to_lowercase().contains(&q)
    }
}

#[test]
fn templates_are_bounded_disabled_and_atomic() {
    let mut tools = Toolkit::default();
    assert!(
        tools
            .import(br#"[{"name":"Read","prompt":"What is this?","enabled":true}]"#)
            .is_ok()
    );
    assert!(!tools.prompts[0].enabled);
    assert!(
        tools
            .import(br#"[{"name":"New","prompt":"a"},{"name":"Read","prompt":"b"}]"#)
            .is_err()
    );
    assert!(
        tools
            .import(br#"[{"name":"Bad","prompt":"x","command":"no"}]"#)
            .is_err()
    );
    assert_eq!(tools.prompts.len(), 1);
    assert!(
        tools
            .import(br#"{"version":1,"templates":[{"name":"doc","prompt":"test","enabled":true}]}"#)
            .is_ok()
    );
    assert!(!tools.prompts[1].enabled);
    assert!(
        tools
            .import(br#"{"version":2,"templates":[{"name":"x","prompt":"test"}]}"#)
            .is_err()
    );
}
#[test]
fn only_literal_addresses_and_identifiers_are_actions() {
    assert_eq!(
        addresses("地址0x123, 0x123 0xFE - 0xwrong abc0x5"),
        vec![0x123, 254]
    );
    assert!(identifier("sum_values"));
    for s in ["", "unknown", "123", "two words", "foo();", "a\nb"] {
        assert!(!identifier(s))
    }
}
