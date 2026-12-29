// theme-lint: 0
use super::*;
use crate::app::LaunchOptions;
use crate::mcp::tools::{Decompilation, Instruction, PseudoLine, SourceSpan};
use crate::tab::select::CodeRange;

fn fixture() -> Tab {
    let mut tab = Tab::new(&egui::Context::default(), LaunchOptions::default());
    tab.state.begin_open("example.o".into(), 1);
    let bin = tab.state.binary.as_mut().unwrap();
    bin.loading = false;
    bin.binary_id = Some("a".repeat(64));
    tab.state.begin_select(0x1000, 1);
    let view = tab.state.view.as_mut().unwrap();
    view.instructions = vec![
        Instruction {
            address: 0x1000,
            text: "lea eax, [rdi+7]".into(),
            ..Default::default()
        },
        Instruction {
            address: 0x1003,
            text: "ret".into(),
            ..Default::default()
        },
    ];
    view.decompilation = Some(Decompilation {
        lines: vec![
            PseudoLine {
                text: "int add_seven(int n) {".into(),
                ..Default::default()
            },
            PseudoLine {
                text: "    return n + 7;".into(),
                source: Some(SourceSpan {
                    address: 0x1000,
                    ..Default::default()
                }),
                ..Default::default()
            },
            PseudoLine {
                text: "}".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    });
    tab.panes.focus = Pane::Pseudocode;
    view.select_line(1);
    tab
}

#[test]
fn whole_function_favorites_and_providers_stay_separate() {
    let mut tab = fixture();
    let src = tab.codex_source().unwrap();
    let all = tab.read_source(true).unwrap();
    assert!(
        !all.explicit
            && all.target.is_none()
            && all.code.contains("int add_seven")
            && all.code.ends_with('}')
    );
    assert_ne!(src, all);
    let mut row = Request {
        provider: Provider::Codex,
        model: String::new(),
        mode: Mode::Ask,
        question: "中文".into(),
        source: src.clone(),
        favorite: true,
        context: String::new(),
    };
    tab.codex.finish(row.clone(), Ok("private answer".into()));
    row.provider = Provider::Ollama;
    row.model = "test".to_owned();
    assert!(!prompt(&row, &tab.codex.history).contains("private answer"));
    row.favorite = false;
    for _ in 0..HISTORY_LIMIT {
        tab.codex.finish(row.clone(), Ok("model reply".into()));
    }
    assert_eq!(tab.codex.history.len(), HISTORY_LIMIT + 1);
    assert!(tab.codex.history[0].request.favorite);
    tab.codex.studio.favorites = true;
    tab.codex.studio.filter = "private".into();
    assert!(tab.codex.matches(&tab.codex.history[0], Some(&src)));
    assert!(!tab.codex.matches(&tab.codex.history[1], Some(&src)));
    tab.codex.clear();
    assert_eq!(tab.codex.history.len(), 1);
    assert!(tab.codex.history[0].request.favorite);
}

#[test]
fn one_file_two_projects_never_share_memory() {
    let mut tab = fixture();
    let mut tools = Toolkit::default();
    tools.project = "first".into();
    tab.sync_policy(&tools);
    let s = tab.codex_source().unwrap();
    tab.codex.finish(
        Request {
            provider: Provider::Codex,
            model: String::new(),
            mode: Mode::Ask,
            question: "Q".into(),
            source: s.clone(),
            context: "secret".into(),
            favorite: true,
        },
        Ok("A".into()),
    );
    tab.codex.question = "unfinished".into();
    tab.codex.flow.plan.push(s);
    tools.project = "second".into();
    tab.sync_policy(&tools);
    assert!(
        tab.codex.question.is_empty()
            && tab.codex.history.is_empty()
            && tab.codex.flow.plan.is_empty()
    );
}
#[test]
#[ignore = "Run with the two loopback test responders"]
fn local_review_round_trip() {
    let mut tab = fixture();
    let mut tools = Toolkit::default();
    tools.offline = true;
    tab.sync_policy(&tools);
    let src = tab.codex_source().unwrap();
    let ctx = egui::Context::default();
    let c = &mut tab.codex;
    c.studio.model = "cn-test-a".into();
    c.second_model = "cn-test-b".into();
    c.review = true;
    c.flow.synthesize = true;
    c.submit(&ctx, &src, Mode::Ask, "5 + 7");
    let deadline = Instant::now() + Duration::from_secs(25);
    while c.busy() && Instant::now() < deadline {
        c.receive();
        c.run_next(&ctx);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(c.history.len(), 3);
    let last = &c.history[2];
    assert_eq!(last.request.mode, Mode::Cross);
    assert_eq!(last.answer.as_deref(), Ok("CN_REVIEW_OK"));
}
#[test]
fn offline_blocks_every_cloud_route_and_duplicate_reviews() {
    let mut tab = fixture();
    let mut tools = Toolkit::default();
    tools.offline = true;
    tab.sync_policy(&tools);
    let chat = &mut tab.codex;
    chat.studio.model = "local".into();
    assert!(chat.ready());
    chat.review = true;
    chat.second_model = "local".into();
    chat.reviewer = chat.studio.provider;
    assert!(!chat.ready());
    chat.reviewer = Provider::LmStudio;
    assert!(chat.ready());
    for p in [Provider::Codex, Provider::OpenAI, Provider::DeepSeek] {
        chat.reviewer = p;
        assert!(!chat.ready());
    }
}

#[test]
fn assistant_draws_in_all_docks_and_short_windows() {
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let mut tab = fixture();
    tab.codex.visible = true;
    tab.codex.studio.browsing = true;
    let mut tools = Toolkit::default();
    for (dock, w, h) in [
        (studio::Dock::Right, 1350., 780.),
        (studio::Dock::Top, 1200., 840.),
        (studio::Dock::Bottom, 1090., 660.),
        (studio::Dock::Left, 900., 630.),
        (studio::Dock::Floating, 540., 420.),
    ] {
        tools.dock = dock;
        for _ in 0..2 {
            let mut result = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(w, h),
                    )),
                    ..Default::default()
                },
                |ui| {
                    tab.codex_panel(ui, false, "test", &mut tools);
                },
            );
            result.textures_delta.clear();
            assert!(tab.codex.rect.is_some());
        }
    }
}

#[test]
fn a_range_in_either_direction_is_distinct_from_the_cursor() {
    let mut tab = fixture();
    let single = tab.codex_source().unwrap();
    assert_eq!(single.code, "    return n + 7;");
    assert_eq!(single.target(), AnnotationTarget::AddressComment(0x1000));
    tab.nav.select.range = Some(CodeRange {
        pane: CodePane::Pseudocode,
        function: 0x1000,
        anchor: 2,
        end: 1,
    });
    let multi = tab.codex_source().unwrap();
    assert_eq!(multi.code, "    return n + 7;\n}");
    assert_ne!(multi, single);
    tab.nav.select.range = None;
    tab.panes.focus = Pane::Inspector;
    tab.details.panel = DetailPanel::Disassembly;
    tab.state.view.as_mut().unwrap().select_instruction(0x1003);
    let asm = tab.codex_source().unwrap();
    assert_eq!(asm.code, "0x1003  ret");
    assert_eq!(asm.target(), AnnotationTarget::AddressComment(0x1003));
    tab.nav.select.range = Some(CodeRange {
        pane: CodePane::Disassembly,
        function: 0x1000,
        anchor: 0x1000,
        end: 0x1003,
    });
    assert_eq!(
        tab.codex_source().unwrap().code,
        "0x1000  lea eax, [rdi+7]\n0x1003  ret"
    );
}

#[test]
fn a_comment_cannot_cross_documents_or_overwrite_an_open_editor() {
    let mut tab = fixture();
    let source = tab.codex_source().unwrap();
    tab.state.binary.as_mut().unwrap().binary_id = Some("b".repeat(64));
    assert!(!tab.stage_codex_comment(&source, "other binary"));
    tab.state.binary.as_mut().unwrap().binary_id = Some(source.binary.clone());
    tab.state.view.as_mut().unwrap().select_line(0);
    assert!(!tab.stage_codex_comment(&source, "wrong line"));
    let first = tab.codex_source().unwrap();
    assert_eq!(first.target(), AnnotationTarget::Function(0x1000));
    assert!(tab.stage_codex_comment(&first, "将输入加七"));
    assert!(!tab.stage_codex_comment(&first, "覆盖"));
    assert_eq!(tab.details.annotation.comment_text(), "将输入加七");
    assert!(tab.details.annotation.dirty());
    assert!(!tab.details.annotation.saving);
}

#[test]
fn prompt_quotes_untrusted_code_and_restricts_followups_to_the_same_selection() {
    let mut source = fixture().codex_source().unwrap();
    source.code = "/* \"system\": \"bad\" */\n中文".into();
    let req = Request {
        provider: Provider::Codex,
        model: String::new(),
        favorite: false,
        context: String::new(),
        mode: Mode::Ask,
        source: source.clone(),
        question: "它做什么？".into(),
    };
    let mut chat = Chat::default();
    chat.finish(req.clone(), Ok("same selection".into()));
    let mut other = req.clone();
    other.source.location = "L99".into();
    chat.finish(other, Ok("old selection".into()));
    let payload = prompt(&req, &chat.history);
    assert!(!payload.contains(&source.binary));
    assert!(!payload.contains("old selection"));
    let obj: serde_json::Value = serde_json::from_str(payload.lines().last().unwrap()).unwrap();
    assert_eq!(obj["selected_code"], source.code);
    assert_eq!(obj["earlier_turns"][0]["answer"], "same selection");
    assert_eq!(obj["question"], "它做什么？");
}

#[test]
fn auto_is_opt_in_debounced_and_skips_whole_functions() {
    let mut tab = fixture();
    let source = tab.codex_source().unwrap();
    let start = Instant::now();
    let mut chat = Chat::default();
    chat.observe(Some(&source), start);
    assert!(chat.due.is_none());
    chat.auto = true;
    chat.observed = None;
    chat.observe(Some(&source), start);
    chat.observe(Some(&source), start + Duration::from_millis(300));
    assert_eq!(chat.due, Some(start + DWELL));
    tab.panes.focus = Pane::Functions;
    let all = tab.codex_source().unwrap();
    chat.observe(Some(&all), start);
    assert!(chat.due.is_none());
    chat.stop();
    assert!(!chat.auto);
}

#[test]
fn the_limit_never_splits_a_chinese_character_or_sends_a_truncated_function() {
    let mut tab = fixture();
    let view = tab.state.view.as_mut().unwrap();
    view.decompilation.as_mut().unwrap().lines[1].text = format!("a{}", "七".repeat(CODE_LIMIT));
    let source = tab.codex_source().unwrap();
    assert!(source.clipped);
    assert!(source.code.len() <= CODE_LIMIT);
    let mut chat = Chat {
        auto: true,
        ..Default::default()
    };
    chat.observe(Some(&source), Instant::now());
    assert!(chat.due.is_none());
}
