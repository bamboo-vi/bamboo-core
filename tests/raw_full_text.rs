//! `FULL_TEXT` combined with other output options covers committed words too,
//! like Go bamboo-core's `GetProcessedString(EnglishMode | FullText)`.

use bamboo_core::{Engine, InputMethod, LastWordForm, Mode, OutputOptions};
use std::borrow::Cow;

const RAW_FULL: OutputOptions = OutputOptions::RAW.union(OutputOptions::FULL_TEXT);

fn typed(keys: &str) -> Engine {
    let mut e = Engine::new(InputMethod::telex());
    e.process_str(keys, Mode::Vietnamese);
    e
}

#[test]
fn raw_full_text_returns_keys_of_committed_words() {
    let e = typed("tooi oo HIEEUR");
    assert_eq!(e.get_processed_str(OutputOptions::FULL_TEXT), "tôi ô HIỂU");
    assert_eq!(e.get_processed_str(RAW_FULL), "tooi oo HIEEUR");
    // Without FULL_TEXT, RAW still covers only the active word.
    assert_eq!(e.get_processed_str(OutputOptions::RAW), "HIEEUR");
}

#[test]
fn full_text_applies_case_and_mark_options_to_committed_words() {
    let e = typed("Ddaays laf HIEEUR");
    let full = OutputOptions::FULL_TEXT;
    assert_eq!(e.get_processed_str(full), "Đấy là HIỂU");
    assert_eq!(e.get_processed_str(full | OutputOptions::TONE_LESS), "Đây la HIÊU");
    assert_eq!(e.get_processed_str(full | OutputOptions::MARK_LESS), "Day la HIEU");
    assert_eq!(e.get_processed_str(full | OutputOptions::LOWER_CASE), "đấy là hiểu");
    assert_eq!(e.get_processed_str(RAW_FULL | OutputOptions::LOWER_CASE), "ddaays laf hieeur");
}

#[test]
fn full_text_ignores_punctuation_mode_like_go() {
    let e = typed("tooi, HIEEUR");
    assert_eq!(
        e.get_processed_str(OutputOptions::FULL_TEXT | OutputOptions::PUNCTUATION_MODE),
        e.get_processed_str(OutputOptions::FULL_TEXT)
    );
}

#[test]
fn raw_full_text_with_empty_active_borrows() {
    let mut e = typed("tooi ");
    assert!(matches!(e.get_processed_str_cow(RAW_FULL), Cow::Borrowed("tooi ")));
    assert!(matches!(e.get_processed_str_cow(OutputOptions::FULL_TEXT), Cow::Borrowed("tôi ")));
    e.reset();
    assert_eq!(e.get_processed_str(RAW_FULL), "");
}

#[test]
fn full_text_without_history_borrows_cached_output() {
    // No committed history yet: FULL_TEXT is just the active word, borrowed.
    let e = typed("tieengs");
    assert!(matches!(e.get_processed_str_cow(OutputOptions::FULL_TEXT), Cow::Borrowed("tiếng")));
    assert!(matches!(
        e.get_processed_str_cow(OutputOptions::FULL_TEXT | OutputOptions::PUNCTUATION_MODE),
        Cow::Borrowed("tiếng")
    ));
    // The owned convenience API still returns the full string.
    assert_eq!(e.get_processed_str(OutputOptions::FULL_TEXT), "tiếng");

    let mut untracked = Engine::new(InputMethod::telex());
    untracked.set_full_text_tracking(false);
    untracked.process_str("tieengs", Mode::Vietnamese);
    assert!(matches!(
        untracked.get_processed_str_cow(OutputOptions::FULL_TEXT),
        Cow::Borrowed("tiếng")
    ));
}

#[test]
fn full_text_without_history_still_transforms_for_other_options() {
    let e = typed("tieengs");
    // RAW and transforming options keep their existing owned path.
    assert!(matches!(e.get_processed_str_cow(RAW_FULL), Cow::Owned(_)));
    assert_eq!(e.get_processed_str(RAW_FULL), "tieengs");
    let toneless = OutputOptions::FULL_TEXT | OutputOptions::TONE_LESS;
    assert!(matches!(e.get_processed_str_cow(toneless), Cow::Owned(_)));
    assert_eq!(e.get_processed_str(toneless), "tiêng");
}

#[test]
fn full_lower_without_history_borrows_dfa_lowercase() {
    // Warm the DFA entry for the word, then type it again with no history.
    let mut e = Engine::new(InputMethod::telex());
    e.process_str("HIEEUR", Mode::Vietnamese);
    e.reset();
    e.process_str("HIEEUR", Mode::Vietnamese);
    let full_lower = OutputOptions::FULL_TEXT | OutputOptions::LOWER_CASE;
    assert!(matches!(e.get_processed_str_cow(full_lower), Cow::Borrowed("hiểu")));
    assert_eq!(e.get_processed_str(full_lower), "hiểu");

    // Tracking off still has no history: same borrow.
    let mut untracked = Engine::new(InputMethod::telex());
    untracked.set_full_text_tracking(false);
    untracked.process_str("HIEEUR", Mode::Vietnamese);
    untracked.reset();
    untracked.process_str("HIEEUR", Mode::Vietnamese);
    assert!(matches!(untracked.get_processed_str_cow(full_lower), Cow::Borrowed("hiểu")));
}

#[test]
fn full_lower_without_dfa_cache_still_owned_and_correct() {
    // English-mode text has no DFA lowercase cache (state 0): owned path.
    let mut e = Engine::new(InputMethod::telex());
    e.process_str("Hello", Mode::English);
    let full_lower = OutputOptions::FULL_TEXT | OutputOptions::LOWER_CASE;
    assert!(matches!(e.get_processed_str_cow(full_lower), Cow::Owned(_)));
    assert_eq!(e.get_processed_str(full_lower), "hello");
}

#[test]
fn raw_full_text_keeps_transform_keys_and_case() {
    let mut vni = Engine::new(InputMethod::vni());
    vni.process_str("xin tie61ng", Mode::Vietnamese);
    assert_eq!(vni.get_processed_str(OutputOptions::FULL_TEXT), "xin tiếng");
    assert_eq!(vni.get_processed_str(RAW_FULL), "xin tie61ng");

    let upper = typed("Ddaays HIEEUR");
    assert_eq!(upper.get_processed_str(RAW_FULL), "Ddaays HIEEUR");
}

#[test]
fn transformed_full_text_with_active_word() {
    let e = typed("xin tieengs");
    let full = OutputOptions::FULL_TEXT;
    assert_eq!(e.get_processed_str(full | OutputOptions::LOWER_CASE), "xin tiếng");
    assert_eq!(e.get_processed_str(full | OutputOptions::TONE_LESS), "xin tiêng");
    assert_eq!(e.get_processed_str(full | OutputOptions::MARK_LESS), "xin tieng");
    assert_eq!(e.get_processed_str(RAW_FULL | OutputOptions::LOWER_CASE), "xin tieengs");
}

#[test]
fn explicit_commit_and_english_mode_keep_raw_text() {
    let mut e = typed("vieetj");
    e.commit();
    e.process_str("hello ", Mode::English);
    e.process_str("nam", Mode::Vietnamese);
    assert_eq!(e.get_processed_str(OutputOptions::FULL_TEXT), "việthello nam");
    assert_eq!(e.get_processed_str(RAW_FULL), "vieetjhello nam");
}

#[test]
fn edits_to_the_active_word_keep_raw_text_consistent() {
    let mut e = typed("tooi HIEEUR");
    e.remove_last_output_char();
    assert_eq!(e.get_processed_str(OutputOptions::FULL_TEXT), "tôi HIỂ");
    assert_eq!(e.get_processed_str(RAW_FULL), "tooi HIEER");

    e.restore_last_word_as(LastWordForm::RawKeystrokes);
    assert_eq!(e.get_processed_str(RAW_FULL), "tooi HIEER");

    e.undo_last_key();
    assert_eq!(
        e.get_processed_str(RAW_FULL),
        format!("tooi {}", e.get_processed_str(OutputOptions::RAW))
    );
}

#[test]
fn backspace_on_empty_active_leaves_committed_raw_text() {
    let mut e = typed("tooi ");
    e.remove_last_output_char();
    e.undo_last_key();
    assert_eq!(e.get_processed_str(OutputOptions::FULL_TEXT), "tôi ");
    assert_eq!(e.get_processed_str(RAW_FULL), "tooi ");
}
