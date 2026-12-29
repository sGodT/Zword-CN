// theme-lint: 0
//! Community desktop translations. English msgids are also the fallback.
//! Only UI-owned text is passed here, never the text of a binary or a user's edits.
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum Language {
    #[default]
    System,
    English,
    Chinese,
}

thread_local! { static ZH: Cell<bool> = const { Cell::new(false) }; }
static SYSTEM_ZH: LazyLock<bool> = LazyLock::new(|| {
    if let Ok(locale) = std::env::var("ZWORD_CN_LANG") {
        return is_chinese_locale(&locale);
    }
    #[cfg(windows)]
    {
        let mut locale = [0u16; 85];
        // SAFETY: the API receives a writable buffer with its actual capacity in UTF-16 units.
        let n = unsafe {
            windows_sys::Win32::Globalization::GetUserDefaultLocaleName(
                locale.as_mut_ptr(),
                locale.len() as i32,
            )
        };
        if n > 1 {
            return is_chinese_locale(&String::from_utf16_lossy(&locale[..n as usize - 1]));
        }
    }
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|s| !s.is_empty()))
        .is_some_and(|s| is_chinese_locale(&s))
});

fn is_chinese_locale(s: &str) -> bool {
    s.split(['-', '_', '.'])
        .next()
        .is_some_and(|s| s.eq_ignore_ascii_case("zh"))
}

impl Language {
    pub fn activate(self) {
        let zh = match self {
            Self::System => !cfg!(test) && *SYSTEM_ZH,
            Self::English => false,
            Self::Chinese => true,
        };
        ZH.set(zh);
    }
    fn label(self) -> &'static str {
        match self {
            Self::System => tr("Follow system"),
            Self::English => "English",
            Self::Chinese => "简体中文",
        }
    }
    pub fn picker(self, ui: &mut egui::Ui) -> Self {
        let mut selected = self;
        egui::ComboBox::from_id_salt("zword-cn.language")
            .width(148.0)
            .selected_text(selected.label())
            .show_ui(ui, |ui| {
                for lang in [Self::System, Self::Chinese, Self::English] {
                    ui.selectable_value(&mut selected, lang, lang.label());
                }
            });
        selected
    }
}
pub fn chinese() -> bool {
    ZH.get()
}

const EN: &str = include_str!("../locales/en-US.json");
const CN: &str = include_str!("../locales/zh-CN.json");
type Strings = HashMap<String, String>;

static TRANSLATIONS: LazyLock<Strings> = LazyLock::new(|| {
    let english: Strings = serde_json::from_str(EN).expect("English messages");
    let mut chinese: Strings = serde_json::from_str(CN).expect("Chinese messages");
    english
        .into_iter()
        .filter_map(|(key, source)| {
            chinese
                .remove(&key)
                .filter(|s| !s.is_empty())
                .map(|translation| (source, translation))
        })
        .collect()
});

pub fn tr(source: &str) -> &str {
    if chinese() {
        TRANSLATIONS
            .get(source)
            .map(String::as_str)
            .unwrap_or(source)
    } else {
        source
    }
}

/// Substitute display values exactly once. Never interpret braces inside user input.
pub fn render(source: &str, args: &[(&str, String)]) -> String {
    let mut out = String::new();
    let mut rest = tr(source);
    while let Some((prefix, tail)) = rest.split_once('{') {
        let Some((name, next)) = tail.split_once('}') else {
            break;
        };
        out.push_str(prefix);
        if let Some((_, value)) = args.iter().find(|(key, _)| *key == name) {
            out.push_str(value);
        } else {
            out.push('{');
            out.push_str(name);
            out.push('}');
        }
        rest = next;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn placeholders(s: &str) -> Vec<&str> {
        let mut names: Vec<_> = s
            .split('{')
            .skip(1)
            .filter_map(|s| s.split_once('}').map(|p| p.0))
            .collect();
        names.sort_unstable();
        names
    }
    #[test]
    fn catalogs_and_placeholders_match() {
        let en: Strings = serde_json::from_str(EN).unwrap();
        let cn: Strings = serde_json::from_str(CN).unwrap();
        assert_eq!(en.len(), cn.len());
        assert_eq!(en.len(), TRANSLATIONS.len());
        for (k, v) in en {
            assert!(!cn[&k].trim().is_empty(), "{k}");
            assert_eq!(placeholders(&v), placeholders(&cn[&k]), "{k}");
        }
    }
    #[test]
    fn language_changes_do_not_reset_engines_or_reinterpret_text() {
        assert!(is_chinese_locale("zh_CN.UTF-8"));
        assert!(is_chinese_locale("zh-Hans-CN"));
        assert!(!is_chinese_locale("en-US"));
        let mut saved = crate::model::Settings::default();
        let mut next = saved.clone();
        next.language = Language::Chinese;
        assert!(saved.differs(&next));
        assert!(!saved.needs_restart(&next));
        saved.commit(&next);
        let restored: crate::model::Settings =
            serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        restored.language.activate();
        assert_eq!(tr("File"), "文件");
        assert_eq!(tr("unknown label"), "unknown label");
        assert_eq!(
            render(
                "Drop files here or press {shortcut}",
                &[("shortcut", "{value}".to_owned())]
            ),
            "将文件拖到此处，或按 {value}"
        );
        Language::English.activate();
        assert_eq!(tr("File"), "File");
    }
    #[test]
    fn chinese_font_covers_all_catalog_han_characters() {
        let face = include_bytes!("../assets/fonts/HanUICN-Regular.ttf");
        assert!(face.len() > 1_000_000);
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::theme::fonts::definitions());
        let mut output = ctx.run_ui(Default::default(), |ui| {
            ui.fonts_mut(|fonts| {
                for ch in CN
                    .chars()
                    .filter(|ch| ('\u{4e00}'..='\u{9fff}').contains(ch))
                {
                    assert!(fonts.has_glyph(&crate::theme::fonts::ui(), ch), "{ch}");
                }
            });
        });
        output.textures_delta.clear();
    }
}
