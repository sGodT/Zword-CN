//! Colour tokens of the classic look (dark).
//!
//! Every colour the GUI paints comes from [`DARK`]. Evidence colours keep
//! observed bytes and metadata apart from inferred results; `warn` is a
//! distinct hue from `inferred`, so a provenance colour never reads as a
//! warning.

use egui::Color32;

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Scheme {
    #[default]
    Classic,
    Midnight,
    Paper,
}
thread_local! {static ACTIVE: std::cell::Cell<Scheme> = const {std::cell::Cell::new(Scheme::Classic)};}
pub fn active() -> Scheme {
    ACTIVE.get()
}
pub(super) fn activate(s: Scheme) {
    ACTIVE.set(s)
}
impl Scheme {
    pub fn colors(self) -> &'static Palette {
        match self {
            Self::Classic => &DARK,
            Self::Midnight => &MIDNIGHT,
            Self::Paper => &PAPER,
        }
    }
}
pub fn picker(ui: &mut egui::Ui, scheme: &mut Scheme) {
    ui.horizontal_wrapped(|ui| {
        ui.label(crate::i18n::tr("Color theme"));
        for (s, name) in [
            (Scheme::Classic, "Graphite"),
            (Scheme::Midnight, "Midnight"),
            (Scheme::Paper, "Paper"),
        ] {
            ui.selectable_value(scheme, s, crate::i18n::tr(name));
        }
    });
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// One full set of colour tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    // Surfaces
    /// Code and listing surfaces, flush with the pane edges.
    pub bg_code: Color32,
    pub bg_panel: Color32,
    pub bg_window: Color32,
    /// Gutters and header bands.
    pub bg_faint: Color32,
    pub hover: Color32,
    pub select: Color32,
    /// Synced rows and token occurrences.
    pub highlight: Color32,
    /// The active tab's fill: lighter than the strip.
    pub active_fill: Color32,

    // Lines
    pub line: Color32,
    pub line_strong: Color32,
    /// Keyboard focus: a 1px outline inside the widget.
    pub focus: Color32,

    // Text
    pub text_strong: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    /// At least 4.5:1 on the panel and code surfaces.
    pub text_weak: Color32,
    pub text_disabled: Color32,

    // Evidence
    pub observed: Color32,
    pub observed_bytes: Color32,
    /// Provenance only, never a warning.
    pub inferred: Color32,
    pub inferred_type: Color32,
    pub code_text: Color32,
    /// Keywords and mnemonics (with the bold code face).
    pub keyword: Color32,
    pub literal: Color32,
    pub comment: Color32,
    pub assumption: Color32,

    // States
    pub ok: Color32,
    /// Always shown with [`super::text::WARN_GLYPH`].
    pub warn: Color32,
    pub bad: Color32,

    // Graph
    pub edge_true: Color32,
    pub edge_false: Color32,
    pub edge_jump: Color32,
    pub edge_back: Color32,
    pub grid: Color32,

    // Navigation
    /// The toolbar's Back and Forward arrows (IDA's and Ghidra's green).
    pub nav_arrow: Color32,
    pub nav_arrow_hover: Color32,
    pub nav_arrow_pressed: Color32,
    /// A disabled arrow: the disabled grey, never green.
    pub nav_arrow_disabled: Color32,

    /// Tag colours in [`Tag`] order; each is at least 4.5:1 as text on the
    /// panel.
    pub tags: [Color32; 8],
}

/// The eight tag colours, in palette order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    Red,
    Orange,
    Yellow,
    Green,
    Teal,
    Blue,
    Purple,
    Grey,
}

impl Palette {
    pub const fn tag(&self, tag: Tag) -> Color32 {
        self.tags[tag as usize]
    }

    /// The text tokens that must stay readable, with their names. Each is
    /// at least 4.5:1 on `bg_panel`, `bg_code` and `select`, except
    /// `text_weak` (panel and code only) and `text_disabled` (exempt).
    pub fn text_tokens(&self) -> [(&'static str, Color32); 16] {
        [
            ("text_strong", self.text_strong),
            ("text", self.text),
            ("text_muted", self.text_muted),
            ("text_weak", self.text_weak),
            ("observed", self.observed),
            ("observed_bytes", self.observed_bytes),
            ("inferred", self.inferred),
            ("inferred_type", self.inferred_type),
            ("code_text", self.code_text),
            ("keyword", self.keyword),
            ("literal", self.literal),
            ("comment", self.comment),
            ("assumption", self.assumption),
            ("ok", self.ok),
            ("warn", self.warn),
            ("bad", self.bad),
        ]
    }
}

/// The dark palette.
///
/// `text_muted`, `observed_bytes`, `keyword` and `comment` keep a contrast
/// ratio of at least 4.5:1 on selected rows and panels.
pub const DARK: Palette = Palette {
    bg_code: rgb(24, 26, 30),
    bg_panel: rgb(29, 32, 37),
    bg_window: rgb(36, 39, 45),
    bg_faint: rgb(32, 35, 41),
    hover: rgb(41, 47, 56),
    select: rgb(48, 65, 84),
    highlight: rgb(40, 52, 64),
    active_fill: rgb(43, 47, 55),

    line: rgb(54, 59, 68),
    line_strong: rgb(74, 80, 91),
    focus: rgb(154, 189, 225),

    text_strong: rgb(232, 236, 242),
    text: rgb(208, 213, 220),
    text_muted: rgb(164, 174, 187),
    text_weak: rgb(128, 136, 148),
    text_disabled: rgb(104, 111, 121),

    observed: rgb(158, 184, 207),
    observed_bytes: rgb(155, 173, 192),
    inferred: rgb(212, 181, 141),
    inferred_type: rgb(198, 185, 221),
    code_text: rgb(219, 221, 226),
    keyword: rgb(130, 170, 250),
    literal: rgb(175, 199, 158),
    comment: rgb(158, 177, 165),
    assumption: rgb(187, 167, 145),

    ok: rgb(155, 191, 163),
    warn: rgb(236, 160, 80),
    bad: rgb(234, 149, 148),

    edge_true: rgb(120, 186, 130),
    edge_false: rgb(214, 120, 120),
    edge_jump: rgb(110, 160, 220),
    edge_back: rgb(190, 150, 230),
    grid: rgb(44, 48, 55),

    nav_arrow: rgb(86, 182, 98),
    nav_arrow_hover: rgb(122, 210, 132),
    nav_arrow_pressed: rgb(62, 146, 74),
    nav_arrow_disabled: rgb(104, 111, 121),

    tags: [
        rgb(228, 112, 112), // red
        rgb(214, 132, 64),  // orange
        rgb(190, 160, 40),  // yellow
        rgb(92, 160, 96),   // green
        rgb(56, 156, 160),  // teal
        rgb(96, 136, 214),  // blue
        rgb(176, 130, 220), // purple
        rgb(140, 146, 156), // grey
    ],
};

const MIDNIGHT: Palette = Palette {
    bg_panel: rgb(19, 30, 49),
    bg_window: rgb(25, 39, 62),
    bg_code: rgb(14, 23, 39),
    bg_faint: rgb(22, 34, 55),
    hover: rgb(32, 49, 72),
    active_fill: rgb(35, 53, 81),
    select: rgb(31, 58, 84),
    highlight: rgb(28, 47, 65),
    focus: rgb(92, 228, 192),
    observed: rgb(130, 218, 211),
    text_weak: rgb(150, 168, 192),
    text_strong: rgb(242, 248, 255),
    line: rgb(46, 65, 90),
    line_strong: rgb(72, 96, 121),
    ..DARK
};
const PAPER: Palette = Palette {
    bg_panel: rgb(247, 249, 252),
    bg_code: rgb(255, 255, 255),
    bg_window: rgb(252, 253, 255),
    bg_faint: rgb(239, 244, 249),
    hover: rgb(227, 235, 245),
    active_fill: rgb(224, 237, 252),
    select: rgb(203, 225, 250),
    highlight: rgb(215, 237, 240),
    line: rgb(198, 209, 221),
    line_strong: rgb(129, 147, 165),
    focus: rgb(14, 86, 161),
    text_strong: rgb(13, 29, 50),
    text: rgb(27, 41, 62),
    text_muted: rgb(55, 74, 98),
    text_weak: rgb(78, 97, 121),
    text_disabled: rgb(120, 133, 149),
    observed: rgb(18, 75, 128),
    observed_bytes: rgb(40, 71, 98),
    inferred: rgb(115, 68, 28),
    inferred_type: rgb(91, 61, 131),
    code_text: rgb(23, 37, 55),
    keyword: rgb(35, 63, 160),
    literal: rgb(32, 88, 47),
    comment: rgb(52, 82, 76),
    assumption: rgb(94, 68, 47),
    ok: rgb(11, 91, 65),
    warn: rgb(137, 57, 0),
    bad: rgb(158, 35, 52),
    edge_true: rgb(15, 116, 86),
    edge_false: rgb(171, 56, 70),
    edge_jump: rgb(36, 98, 174),
    edge_back: rgb(123, 74, 175),
    grid: rgb(211, 218, 227),
    nav_arrow: rgb(15, 111, 75),
    nav_arrow_hover: rgb(10, 79, 50),
    nav_arrow_pressed: rgb(13, 60, 43),
    nav_arrow_disabled: rgb(146, 151, 164),
    tags: [
        rgb(151, 38, 54),
        rgb(139, 67, 11),
        rgb(111, 86, 0),
        rgb(22, 100, 48),
        rgb(0, 95, 99),
        rgb(37, 70, 153),
        rgb(105, 55, 150),
        rgb(65, 78, 96),
    ],
};

/// WCAG 2 relative luminance.
pub fn luminance(color: Color32) -> f32 {
    fn channel(c: u8) -> f32 {
        let c = f32::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}

/// WCAG 2 contrast ratio between two opaque colours (1.0 to 21.0).
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alternate_theme_contrast() {
        for p in [MIDNIGHT, PAPER] {
            for (name, c) in p.text_tokens() {
                for bg in [p.bg_panel, p.bg_code, p.select] {
                    assert!(contrast(c, bg) >= 4.5, "{name} on {bg:?}");
                }
            }
            for tag in p.tags {
                assert!(contrast(tag, p.bg_panel) >= 4.5);
            }
        }
    }

    #[test]
    fn text_tokens_reach_aa_on_panels_code_and_selection() {
        let p = DARK;
        for (name, color) in p.text_tokens() {
            for (surface, bg) in [("bg_panel", p.bg_panel), ("bg_code", p.bg_code)] {
                let ratio = contrast(color, bg);
                assert!(ratio >= 4.5, "{name} on {surface}: {ratio:.2}");
            }
            if name != "text_weak" {
                let ratio = contrast(color, p.select);
                assert!(ratio >= 4.5, "{name} on select: {ratio:.2}");
            }
        }
    }

    #[test]
    fn tags_read_as_text_and_warn_is_not_inferred() {
        let p = DARK;
        for tag in p.tags {
            assert!(contrast(tag, p.bg_panel) >= 4.5, "{tag:?}");
        }
        // A distinct hue: warn is orange, inferred a pale tan.
        let (w, i) = (p.warn, p.inferred);
        let distance = (i32::from(w.r()) - i32::from(i.r())).abs()
            + (i32::from(w.g()) - i32::from(i.g())).abs()
            + (i32::from(w.b()) - i32::from(i.b())).abs();
        assert!(distance >= 60, "{distance}");
        // Body text is brighter than muted, muted than weak.
        assert!(luminance(p.text) > luminance(p.text_muted));
        assert!(luminance(p.text_muted) > luminance(p.text_weak));
        assert!(luminance(p.text_weak) > luminance(p.text_disabled));
    }

    #[test]
    fn nav_arrows_read_on_the_toolbar_and_disabled_is_grey() {
        let p = DARK;
        // Non-text UI: at least 3:1 on the toolbar (panel) and windows.
        for color in [p.nav_arrow, p.nav_arrow_hover, p.nav_arrow_pressed] {
            for bg in [p.bg_panel, p.bg_window, p.hover] {
                let ratio = contrast(color, bg);
                assert!(ratio >= 3.0, "{color:?} on {bg:?}: {ratio:.2}");
            }
            assert!(color.g() > color.r() && color.g() > color.b(), "green");
        }
        assert!(luminance(p.nav_arrow_hover) > luminance(p.nav_arrow));
        assert!(luminance(p.nav_arrow) > luminance(p.nav_arrow_pressed));
        assert_eq!(p.nav_arrow_disabled, p.text_disabled);
    }

    #[test]
    fn contrast_matches_known_values() {
        assert!((contrast(Color32::WHITE, Color32::BLACK) - 21.0).abs() < 0.01);
        assert!((contrast(Color32::WHITE, Color32::WHITE) - 1.0).abs() < 0.01);
    }
}
