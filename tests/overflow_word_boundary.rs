//! Long compositions used to stop at a fixed 32-slot boundary and finish the
//! word. The transformation stack is dynamic now, so long runs stay in one
//! active composition with no forced commit and no lost keys.

use bamboo_core::{Config, Engine, InputMethod, Mode, OutputOptions};

const VN: Mode = Mode::Vietnamese;

fn is_break_key(key: char) -> bool {
    key == ' ' || key.is_ascii_punctuation() || key.is_ascii_digit()
}

struct HostSim {
    app: String,
    preedit: String,
    boundary_keys: Vec<usize>,
}

impl HostSim {
    fn new() -> Self {
        Self { app: String::new(), preedit: String::new(), boundary_keys: Vec::new() }
    }

    fn on_key(&mut self, engine: &mut Engine, key_index: usize, key: char) {
        let old_preedit = self.preedit.clone();
        let edit = engine.process_key_edit(key, VN);
        let (delete_chars, delete_bytes, insert) =
            (edit.delete_chars, edit.delete_bytes, edit.insert.to_string());

        if edit.committed {
            self.app.push_str(&old_preedit);
            self.preedit.clear();
            self.boundary_keys.push(key_index);
            assert_eq!(delete_chars, 0, "key {key_index}: signaled boundary must not delete");
            assert_eq!(delete_bytes, 0, "key {key_index}: signaled boundary must not delete");
            assert_eq!(
                insert,
                engine.output_str(),
                "key {key_index}: boundary insert must be the whole new preedit"
            );
        }

        let keep = self.preedit.chars().count().saturating_sub(delete_chars);
        let kept: String = self.preedit.chars().take(keep).collect();
        let deleted: String = self.preedit.chars().skip(keep).collect();
        assert_eq!(delete_bytes, deleted.len(), "key {key_index}: delete_bytes mismatch");
        self.preedit = kept;
        self.preedit.push_str(&insert);

        if is_break_key(key) {
            self.app.push_str(&old_preedit);
            self.app.push(key);
            self.preedit.clear();
        }

        assert_eq!(
            self.preedit,
            engine.output_str(),
            "key {key_index}: host preedit mirror out of sync"
        );
    }

    fn visible(&self) -> String {
        format!("{}{}", self.app, self.preedit)
    }
}

fn run(engine: &mut Engine, keys: &str) -> HostSim {
    let mut sim = HostSim::new();
    let mut typed = String::new();
    for (i, key) in keys.chars().enumerate() {
        let key_index = i + 1;
        sim.on_key(engine, key_index, key);
        typed.push(key);
        assert_eq!(
            sim.visible(),
            engine.get_processed_str(OutputOptions::FULL_TEXT),
            "key {key_index}: host lost text"
        );
        assert_eq!(
            engine.get_processed_str(OutputOptions::RAW | OutputOptions::FULL_TEXT),
            typed,
            "key {key_index}: a typed key was lost"
        );
    }
    sim
}

#[test]
fn long_letter_runs_stay_in_one_composition() {
    for keys in ["b".repeat(40), "o".repeat(40), "ậ".repeat(40)] {
        let mut engine = Engine::new(InputMethod::telex());
        let sim = run(&mut engine, &keys);
        assert!(sim.boundary_keys.is_empty(), "no forced boundary expected");
        assert_eq!(sim.visible(), keys);
        assert_eq!(engine.output_str(), keys);
    }
}

#[test]
fn slot_heavy_runs_stay_in_one_composition() {
    for keys in ["a".repeat(40), "aas".repeat(14)] {
        let mut engine = Engine::new(InputMethod::telex());
        let sim = run(&mut engine, &keys);
        assert!(sim.boundary_keys.is_empty(), "no forced boundary expected");
        assert_eq!(sim.visible(), engine.get_processed_str(OutputOptions::FULL_TEXT));
    }
}

#[test]
fn multi_slot_key_past_the_old_window_composes_in_place() {
    let config = Config { auto_correct: false, ..Default::default() };
    let mut engine = Engine::with_config(InputMethod::telex(), config);
    let keys = format!("{}luow", "b".repeat(28));
    let sim = run(&mut engine, &keys);
    assert!(sim.boundary_keys.is_empty(), "the word must not split");
    assert_eq!(engine.output_str(), format!("{}lươ", "b".repeat(28)));
    assert_eq!(engine.active_len(), 33);
    assert_eq!(sim.visible(), format!("{}lươ", "b".repeat(28)));
}

#[test]
fn backspace_can_cross_the_old_window() {
    let mut engine = Engine::new(InputMethod::telex());
    let sim = run(&mut engine, &"b".repeat(35));
    assert!(sim.boundary_keys.is_empty());
    for _ in 0..35 {
        engine.undo_last_key();
    }
    assert_eq!(engine.output_str(), "");
    assert_eq!(engine.get_processed_str(OutputOptions::FULL_TEXT), "");
}

#[test]
fn english_mode_long_run_has_no_boundary() {
    let mut engine = Engine::new(InputMethod::telex());
    let mut typed = String::new();
    for key in "b".repeat(80).chars() {
        let edit = engine.process_key_edit(key, Mode::English);
        typed.push(key);
        assert!(!edit.committed, "no forced boundary in English mode");
        assert_eq!(engine.get_processed_str(OutputOptions::FULL_TEXT), typed);
    }
}

#[test]
fn process_key_never_signals_a_boundary_for_length() {
    let mut engine = Engine::new(InputMethod::telex());
    for i in 0..80 {
        engine.process_key('b', VN);
        assert!(!engine.just_committed(), "key {}: no boundary", i + 1);
    }
    assert_eq!(engine.output_str(), "b".repeat(80));
}

#[test]
fn word_break_delta_contract_is_unchanged() {
    let mut engine = Engine::new(InputMethod::telex());
    let _ = engine.process_key_edit('b', VN);
    let _ = engine.process_key_edit('b', VN);
    let edit = engine.process_key_edit(' ', VN);
    assert!(!edit.committed, "word break keeps the legacy delta shape");
    assert_eq!(edit.delete_chars, 2);
    assert_eq!(edit.delete_bytes, 2);
    assert_eq!(edit.insert, "");
    assert_eq!(engine.output_str(), "");
    assert_eq!(engine.get_processed_str(OutputOptions::FULL_TEXT), "bb ");
}
