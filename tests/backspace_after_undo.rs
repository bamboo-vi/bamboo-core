use bamboo_core::{Config, Engine, InputMethod, Mode};

fn typed(keys: &str) -> String {
    let config = Config::builder().auto_correct(false).build();
    let mut engine = Engine::with_config(InputMethod::telex(), config);
    for key in keys.chars() {
        if key == '<' {
            engine.remove_last_output_char();
        } else {
            engine.process_key(key, Mode::Vietnamese);
        }
    }
    engine.output().into_owned()
}

#[test]
fn deleting_back_to_a_valid_word_types_vietnamese_again() {
    assert_eq!(typed("eete<"), "et");
    assert_eq!(typed("eete<e"), "êt");
    assert_eq!(typed("teete<e"), "têt");
}

#[test]
fn invalid_word_stays_raw_after_delete() {
    assert_eq!(typed("eetex<e"), "etee");
}

fn undone(keys: &str, undos: usize) -> String {
    let config = Config::builder().auto_correct(false).build();
    let mut engine = Engine::with_config(InputMethod::telex(), config);
    engine.process_str(keys, Mode::Vietnamese);
    for _ in 0..undos {
        engine.undo_last_key();
    }
    engine.output().into_owned()
}

#[test]
fn undo_uppercase_restores_each_prefix() {
    // Snapshot masks must restore case bits exactly at every undo step.
    for (done, rest) in [("HIEEUR", 1usize), ("HIEEUR", 2), ("HIEEUR", 3), ("Tieengs", 2)] {
        let prefix = &done[..done.len() - rest];
        assert_eq!(undone(done, rest), typed(prefix), "{done:?} undo x{rest}");
    }
}

#[test]
fn unprocessable_keys_append_and_undo() {
    assert_eq!(typed("tieengs\u{2603}"), "tiếng\u{2603}");
    assert_eq!(undone("tieengs\u{2603}\u{2603}", 1), "tiếng\u{2603}");
}
