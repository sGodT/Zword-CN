// theme-lint: 0
// Modified for Zword-CN: localize the desktop UI (Apache-2.0).
//! Command labels shown on buttons, in one place, so a command reads the
//! same in the toolbar, the heading, panels and the menus. Title Case;
//! "…" marks a command that asks for more before it runs.
//!
//! Labels of menu commands are aliases of [`Command::label`], the one
//! source; the rest name actions that only panels offer.

use crate::menu::Command;

pub const BACK: &str = Command::Back.source_label();
pub const FORWARD: &str = Command::Forward.source_label();
pub const GO_TO: &str = Command::GoToAddress.source_label();
pub const QUICK_OPEN: &str = Command::QuickOpen.source_label();
pub const ANALYZE: &str = Command::Analyze.source_label();
pub const RESUME_ANALYSIS: &str = "Resume Analysis";
pub const RETRY_ANALYSIS: &str = "Retry Analysis";
pub const CANCEL_ANALYSIS: &str = Command::CancelAnalysis.source_label();
pub const DETAILS: &str = "Details";
pub const ANNOTATE: &str = Command::Annotate.source_label();
pub const ASK_AGENT: &str = Command::AskAgent.source_label();
pub const RESTORE_PREVIOUS: &str = "Restore Previous";
pub const VIEW_BYTES: &str = "View Bytes";
pub const HIDE_BYTES: &str = "Hide Bytes";
pub const SHOW_LOG: &str = Command::ShowLog.source_label();
pub const CLOSE_TAB: &str = Command::CloseTab.source_label();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_title_case_with_real_ellipses() {
        for label in [
            BACK,
            FORWARD,
            GO_TO,
            QUICK_OPEN,
            ANALYZE,
            RESUME_ANALYSIS,
            RETRY_ANALYSIS,
            CANCEL_ANALYSIS,
            DETAILS,
            ANNOTATE,
            ASK_AGENT,
            RESTORE_PREVIOUS,
            VIEW_BYTES,
            HIDE_BYTES,
            SHOW_LOG,
            CLOSE_TAB,
        ] {
            assert!(!label.contains("..."), "{label}");
            for word in label.split_whitespace() {
                // Short joining words stay lower case ("Go to Address…").
                if matches!(word, "to" | "in" | "of") {
                    continue;
                }
                assert!(
                    word.chars().next().is_some_and(char::is_uppercase),
                    "{label}"
                );
            }
        }
    }
}
