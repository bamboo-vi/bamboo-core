//! `Engine::reopen_last_committed`: Backspace ngược qua một từ vừa commit
//! khôi phục nguyên transformations theo phím gốc, không phải dựng lại từ chữ
//! như `rebuild_from_text`. Kỳ vọng so với engine gõ thẳng cùng chuỗi phím.

use bamboo_core::{Engine, InputMethod, Mode, OutputOptions};

fn typed(im: InputMethod, keys: &str) -> String {
    let mut e = Engine::new(im);
    e.process_str(keys, Mode::Vietnamese);
    e.output().into_owned()
}

/// Gõ `word_keys`, bấm `end_key` commit, reopen, Backspace một grapheme (như
/// host khi người dùng xoá ngược qua từ đã commit), rồi gõ tiếp `more`.
/// Kết quả phải bằng engine gõ thẳng: cùng phím, cùng Backspace, cùng phím tiếp.
fn reopened_then(im: InputMethod, word_keys: &str, end_key: char, more: &str) -> String {
    let mut e = Engine::new(im.clone());
    e.process_str(word_keys, Mode::Vietnamese);
    let shown = e.output().into_owned();
    e.process_key(end_key, Mode::Vietnamese);
    assert_eq!(e.output(), "", "end key commits the word");
    assert!(e.reopen_last_committed(), "reopen after commit");
    assert_eq!(e.output().into_owned(), shown, "reopened composition = typed one");

    e.remove_last_output_char();
    e.process_str(more, Mode::Vietnamese);
    e.output().into_owned()
}

fn typed_shortened_then(im: InputMethod, word_keys: &str, more: &str) -> String {
    let mut e = Engine::new(im);
    e.process_str(word_keys, Mode::Vietnamese);
    e.remove_last_output_char();
    e.process_str(more, Mode::Vietnamese);
    e.output().into_owned()
}

#[test]
fn reopened_word_types_on_like_the_typed_one() {
    // Trường hợp mẫu của ngosen: `đây` dựng lại từ chữ thì phím tiếp theo dễ
    // thành `days`; từ phím gốc thì gõ tiếp như chưa từng commit.
    for (im, keys, more) in [
        (InputMethod::telex(), "ddaay", "s"),
        (InputMethod::telex(), "tieengs", "f"),
        (InputMethod::vni(), "tie61ng", "2"),
    ] {
        assert_eq!(
            reopened_then(im.clone(), keys, ' ', more),
            typed_shortened_then(im, keys, more),
            "{keys:?} then {more:?}"
        );
    }
    // Và case không qua Backspace: reopen xong gõ phím dấu ngay.
    let mut e = Engine::new(InputMethod::telex());
    e.process_str("ddaay ", Mode::Vietnamese);
    assert!(e.reopen_last_committed());
    e.process_key('s', Mode::Vietnamese);
    assert_eq!(e.output().into_owned(), typed(InputMethod::telex(), "ddaays"));
}

#[test]
fn reopen_truncates_raw_and_text_history_at_the_word_start() {
    // RAW | FULL_TEXT covers committed words with their original keys.
    let mut e = Engine::new(InputMethod::telex());
    e.process_str("xin ddaay ", Mode::Vietnamese);
    assert_eq!(e.get_processed_str(OutputOptions::RAW | OutputOptions::FULL_TEXT), "xin ddaay ");
    assert!(e.reopen_last_committed());
    assert_eq!(e.output(), "đây");
    assert_eq!(e.get_processed_str(OutputOptions::RAW | OutputOptions::FULL_TEXT), "xin ddaay");
    assert_eq!(e.get_processed_str(OutputOptions::FULL_TEXT), "xin đây");
}

#[test]
fn reopen_after_multiple_separators() {
    let mut e = Engine::new(InputMethod::telex());
    e.process_str("a. ddaay . ", Mode::Vietnamese);
    assert_eq!(e.get_processed_str(OutputOptions::FULL_TEXT), "a. đây . ");
    assert!(e.reopen_last_committed());
    assert_eq!(e.output(), "đây");
    assert_eq!(e.get_processed_str(OutputOptions::FULL_TEXT), "a. đây");
}

#[test]
fn reopen_removes_the_word_from_full_text() {
    let mut e = Engine::new(InputMethod::telex());
    e.process_str("xin ddaay ", Mode::Vietnamese);
    assert_eq!(e.get_processed_str(OutputOptions::FULL_TEXT), "xin đây ");
    assert!(e.reopen_last_committed());
    assert_eq!(e.output(), "đây");
    assert_eq!(e.get_processed_str(OutputOptions::FULL_TEXT), "xin đây");
}

#[test]
fn warm_up_invalidates_the_stash() {
    // warm_up replaces the DFA, so the stashed state id would name a foreign
    // state in the new DFA.
    let mut e = Engine::new(InputMethod::telex());
    e.process_str("ddaay ", Mode::Vietnamese);
    #[allow(deprecated)]
    e.warm_up();
    assert!(!e.reopen_last_committed(), "stash state id belongs to the old DFA");
    assert_eq!(
        e.get_processed_str(OutputOptions::FULL_TEXT),
        "đây ",
        "committed text is untouched"
    );
}

#[test]
fn toggling_full_text_tracking_invalidates_the_stash() {
    // Turning tracking off clears the committed history the stash offsets
    // point into; the offsets must not cut into the new history.
    let mut e = Engine::new(InputMethod::telex());
    e.process_str("a ddaay ", Mode::Vietnamese);
    e.set_full_text_tracking(false);
    e.set_full_text_tracking(true);
    for _ in 0..7 {
        e.process_key(' ', Mode::Vietnamese);
    }
    assert!(!e.reopen_last_committed(), "stash offsets belong to the cleared history");
    assert_eq!(e.get_processed_str(OutputOptions::FULL_TEXT), " ".repeat(7));
}

#[test]
fn enabling_tracking_invalidates_a_word_committed_while_off() {
    let mut e = Engine::new(InputMethod::telex());
    e.set_full_text_tracking(false);
    e.process_str("ddaay ", Mode::Vietnamese);
    assert_eq!(e.output(), "");
    e.set_full_text_tracking(true);
    assert!(!e.reopen_last_committed(), "word was committed before the last tracking change");
    assert_eq!(e.get_processed_str(OutputOptions::FULL_TEXT), "");
}

#[test]
fn reopen_is_one_shot_and_needs_an_empty_composition() {
    let mut e = Engine::new(InputMethod::telex());
    assert!(!e.reopen_last_committed(), "nothing committed");

    e.process_str("ddaay", Mode::Vietnamese);
    assert!(!e.reopen_last_committed(), "active composition not empty");
    assert_eq!(e.output(), "đây");

    e.commit();
    assert!(e.reopen_last_committed());
    assert!(!e.reopen_last_committed(), "one-shot");

    e.reset();
    assert!(!e.reopen_last_committed(), "reset clears the stash");

    e.process_str("ddaay ", Mode::Vietnamese);
    e.rebuild_from_text("đây");
    assert!(!e.reopen_last_committed(), "rebuilt text has no original keys");
}
