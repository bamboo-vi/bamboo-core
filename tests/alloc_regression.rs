//! Allocation regression tests.
//!
//! Asserts zero (or bounded) heap allocations on the keystroke hot path.
//! Uses a counting `GlobalAlloc` wrapper with a per-thread capture gate so
//! that only allocations on the measuring thread inside the measured block
//! are counted.
//!
//! Run in isolation to avoid cross-test timing noise:
//! ```sh
//! cargo test --test alloc_regression -- --test-threads=1
//! ```
//! (Tests are also `#[serial]` so they self-serialize under multi-thread runs.
//! `#[serial]` alone cannot silence background harness threads, which is why
//! the counters below are thread-local rather than global.)

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use bamboo_core::{Engine, InputMethod, InputMethodPreset, Mode, OutputOptions};
use serial_test::serial;
use std::borrow::Cow;
use std::hint::black_box;

/// Counting allocator wrapping the system allocator.
///
/// Counters are thread-local: a global flag would also count allocations
/// from other threads (e.g. libtest harness workers) running concurrently
/// with the measurement, making counts flaky under default `--test-threads`.
struct CountingAlloc;

thread_local! {
    static TL_CAPTURING: Cell<bool> = const { Cell::new(false) };
    static TL_ALLOC_COUNT: Cell<usize> = const { Cell::new(0) };
    static TL_ALLOC_BYTES: Cell<usize> = const { Cell::new(0) };
}

#[inline]
fn is_capturing() -> bool {
    // `unwrap_or(false)` covers two cases: TLS destroyed during thread
    // shutdown, and re-entrant access while TLS is being initialized
    // (that init itself can go through `GlobalAlloc`).
    TL_CAPTURING.try_with(|c| c.get()).unwrap_or(false)
}

#[inline]
fn count_alloc(size: usize) {
    if !is_capturing() {
        return;
    }
    // Ignore errors: thread is shutting down, nothing left to measure.
    let _ = TL_ALLOC_COUNT.try_with(|c| c.set(c.get().wrapping_add(1)));
    let _ = TL_ALLOC_BYTES.try_with(|c| c.set(c.get().wrapping_add(size)));
}

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_alloc(layout.size());
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count_alloc(new_size);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Returns `(alloc_count, alloc_bytes)` deltas while running `f`.
///
/// Only counts allocations made on the calling thread.
fn measure_allocs<F: FnOnce()>(f: F) -> (usize, usize) {
    // Force TLS initialization outside the capture window so the init itself
    // is neither counted nor recurses into the allocator mid-measurement.
    let _ = TL_CAPTURING.try_with(|_| {});
    let _ = TL_ALLOC_COUNT.try_with(|_| {});
    let _ = TL_ALLOC_BYTES.try_with(|_| {});

    TL_ALLOC_COUNT.try_with(|c| c.set(0)).ok();
    TL_ALLOC_BYTES.try_with(|c| c.set(0)).ok();
    TL_CAPTURING.try_with(|c| c.set(true)).ok();
    // Guarantees the gate is closed on panic (unwind) as well as on success.
    // Under `panic = "abort"` (release profile) this is best-effort only.
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            let _ = TL_CAPTURING.try_with(|c| c.set(false));
        }
    }
    let _guard = Guard;
    f();
    let _ = TL_CAPTURING.try_with(|c| c.set(false));
    let n = TL_ALLOC_COUNT.try_with(|c| c.get()).unwrap_or(0);
    let b = TL_ALLOC_BYTES.try_with(|c| c.get()).unwrap_or(0);
    (n, b)
}

#[test]
#[serial]
fn preset_engine_allocation_budget() {
    let make = || Engine::from_preset(InputMethodPreset::Telex);
    drop(make()); // Exclude one-time preset initialization.
    let (n, _) = measure_allocs(|| {
        black_box(make());
    });
    // The reopen stash box is allocated here so the stash itself never allocates on commit.
    assert!(n <= 8, "preset engine construction used {n} allocations");
    let mut engine = make();
    let first = measure_allocs(|| {
        black_box(engine.process_key_edit('a', Mode::English));
    });
    assert_eq!(first, (0, 0), "first ASCII delta should not need scratch allocation");
}

#[test]
#[serial]
fn reopen_stash_allocates_nothing_on_the_key_path() {
    drop(Engine::from_preset(InputMethodPreset::Telex)); // Exclude preset init.
    let mut e = Engine::from_preset(InputMethodPreset::Telex);
    // Warm the DFA JIT without committing, so measured commits isolate the stash.
    for word in ["ddaay", "tieengs"] {
        e.process_str(word, Mode::Vietnamese);
        e.reset();
    }
    // Tracking off isolates the stash from committed-history appends.
    e.set_full_text_tracking(false);

    let first = measure_allocs(|| {
        e.process_str("ddaay ", Mode::Vietnamese);
    });
    assert_eq!(first, (0, 0), "first committing space must not allocate, got {first:?}");

    let second = measure_allocs(|| {
        e.process_str("tieengs ", Mode::Vietnamese);
    });
    assert_eq!(second, (0, 0), "later commits must not allocate, got {second:?}");

    e.reset();
    let after_reset = measure_allocs(|| {
        e.process_str("ddaay ", Mode::Vietnamese);
    });
    assert_eq!(after_reset, (0, 0), "commit after reset must not allocate, got {after_reset:?}");
}

#[test]
#[serial]
fn underscore_definition_allocation_budget() {
    // Leading `_` skips lowercasing the whole definition line.
    drop(InputMethod::from_definition("Custom", [("q", "__ƯƠXYZ")]));
    let (n, _) = measure_allocs(|| {
        black_box(InputMethod::from_definition("Custom", [("q", "__ƯƠXYZ")]));
    });
    assert!(n <= 4, "underscore definition should allocate boundedly, got {n}");
}

#[test]
#[serial]
fn custom_tone_definition_allocation_budget() {
    let (n, _) = measure_allocs(|| {
        black_box(bamboo_core::InputMethod::from_definition(
            "Custom",
            [("s", "DauSac"), ("f", "DauHuyen"), ("r", "DauHoi"), ("x", "DauNga")],
        ));
    });
    assert!(n <= 3, "four tone rules should need only the three output vectors, got {n}");
}

fn warm_telex() -> Engine {
    let mut e = Engine::from_preset(InputMethodPreset::Telex);
    // Pre-warm DFA / strings so later measurements isolate the steady-state hot path.
    e.process_str("tieengs vieetj nguwowif", Mode::Vietnamese);
    e.commit();
    e
}

#[test]
#[serial]
fn zero_alloc_output_str() {
    let e = warm_telex();
    let (n, _) = measure_allocs(|| {
        for _ in 0..100 {
            black_box(e.output_str());
        }
    });
    assert_eq!(n, 0, "output_str must be zero-alloc, got {n} allocs");
}

#[test]
#[serial]
fn viqr_encoding_allocates_at_most_once_for_long_input() {
    let input = "tiếng Việt ".repeat(128);
    let encoded = bamboo_core::encode_charset(bamboo_core::Charset::Viqr, &input);
    assert_eq!(encoded, "tie^'ng Vie^.t ".repeat(128));

    let measured = measure_allocs(|| {
        black_box(bamboo_core::encode_charset(bamboo_core::Charset::Viqr, &input));
    });

    assert!(measured.0 <= 1, "VIQR encoding should need at most one allocation: {measured:?}");
}

#[test]
#[serial]
fn zero_alloc_viqr_without_codes() {
    let input = "x. a) hello, world";
    // The first call builds the VIQR code set.
    black_box(bamboo_core::encode_charset(bamboo_core::Charset::Viqr, input));
    let (n, _) = measure_allocs(|| {
        for _ in 0..100 {
            let cow = bamboo_core::encode_charset(bamboo_core::Charset::Viqr, black_box(input));
            assert!(matches!(cow, Cow::Borrowed(_)));
            black_box(cow);
        }
    });
    assert_eq!(n, 0, "VIQR encoding with nothing to change must be zero-alloc, got {n} allocs");
}

#[test]
#[serial]
fn zero_alloc_output_cow_borrowed() {
    let e = warm_telex();
    let (n, _) = measure_allocs(|| {
        for _ in 0..100 {
            let cow = e.output();
            black_box(cow);
        }
    });
    assert_eq!(n, 0, "output() must be zero-alloc when uncommitted, got {n} allocs");
}

#[test]
#[serial]
fn zero_alloc_process_key_dfa_hit() {
    let mut e = warm_telex();
    // Warm the specific word so subsequent keystrokes hit the DFA cache.
    e.process_str("vieejt", Mode::Vietnamese);
    e.commit();

    let (n, _) = measure_allocs(|| {
        for _ in 0..50 {
            e.reset();
            e.process_str("vieejt", Mode::Vietnamese);
            black_box(e.output_str());
        }
    });
    assert_eq!(n, 0, "warmed process_key DFA hits must be zero-alloc, got {n}");
}

#[test]
#[serial]
fn zero_alloc_process_key_stream_no_commit() {
    let mut e = warm_telex();
    // Warm DFA with the target word first.
    e.process_str("tieengs", Mode::Vietnamese);
    e.commit();

    let (n, _) = measure_allocs(|| {
        for _ in 0..50 {
            e.reset();
            for ch in "tieengs".chars() {
                e.process_key(ch, Mode::Vietnamese);
            }
            black_box(e.output_str());
        }
    });
    assert_eq!(n, 0, "warm DFA keystroke stream must be zero-alloc, got {n}");
}

#[test]
#[serial]
fn zero_alloc_undo_last_key() {
    let mut e = warm_telex();
    e.process_str("tieengs", Mode::Vietnamese);

    let (n, _) = measure_allocs(|| {
        for _ in 0..20 {
            e.reset();
            e.process_str("tieengs", Mode::Vietnamese);
            e.undo_last_key();
            black_box(e.output_str());
        }
    });
    assert_eq!(n, 0, "undo_last_key on a warmed word must be zero-alloc, got {n}");
}

#[test]
#[serial]
fn zero_alloc_english_passthrough() {
    let mut e = warm_telex();
    let (n, _) = measure_allocs(|| {
        for _ in 0..50 {
            e.reset();
            for ch in "getUserName".chars() {
                e.process_key(ch, Mode::English);
            }
            black_box(e.output_str());
        }
    });
    assert_eq!(n, 0, "English passthrough must be zero-alloc, got {n}");
}

#[test]
#[serial]
fn zero_alloc_lowercase_poll_borrowed() {
    let mut e = warm_telex();
    // Warm the polled word so its lowercase flatten is cached in the DFA.
    e.process_str("tieengs", Mode::Vietnamese);
    let (n, _) = measure_allocs(|| {
        for _ in 0..100 {
            let cow = e.get_processed_str_cow(OutputOptions::LOWER_CASE);
            assert!(matches!(cow, Cow::Borrowed(_)));
            black_box(cow);
        }
    });
    assert_eq!(n, 0, "LOWER_CASE poll on a warm word must borrow with zero alloc, got {n}");
}

#[test]
#[serial]
fn zero_alloc_full_text_without_history() {
    // First word still composing: nothing committed, so FULL_TEXT borrows.
    let mut e = warm_telex();
    e.reset();
    e.process_str("tieengs", Mode::Vietnamese);
    let (n, _) = measure_allocs(|| {
        for _ in 0..100 {
            let cow = e.get_processed_str_cow(OutputOptions::FULL_TEXT);
            assert!(matches!(cow, Cow::Borrowed(_)));
            black_box(cow);
        }
    });
    assert_eq!(n, 0, "FULL_TEXT with no history must borrow with zero alloc, got {n}");
}

#[test]
#[serial]
fn zero_alloc_full_lower_without_history() {
    let mut e = warm_telex();
    e.reset();
    e.process_str("HIEEUR", Mode::Vietnamese);
    e.reset();
    e.process_str("HIEEUR", Mode::Vietnamese);
    let full_lower = OutputOptions::FULL_TEXT | OutputOptions::LOWER_CASE;
    let (n, _) = measure_allocs(|| {
        for _ in 0..100 {
            let cow = e.get_processed_str_cow(full_lower);
            assert!(matches!(cow, Cow::Borrowed(_)));
            black_box(cow);
        }
    });
    assert_eq!(n, 0, "FULL_TEXT|LOWER_CASE with no history must borrow, got {n}");
}

#[test]
#[serial]
fn raw_full_text_allocates_the_result_once() {
    // Committed history plus an active word whose raw keys are longer than
    // its transformed output: sizing the result by the transformed length
    // forced a second allocation when the raw keys were appended.
    let mut e = warm_telex();
    e.reset();
    e.process_str("xin tieengs", Mode::Vietnamese);
    let raw_full = OutputOptions::RAW | OutputOptions::FULL_TEXT;
    let (n, _) = measure_allocs(|| {
        black_box(e.get_processed_str_cow(raw_full));
    });
    assert_eq!(n, 1, "RAW|FULL_TEXT should allocate only the result string, got {n}");
    assert_eq!(e.get_processed_str(raw_full), "xin tieengs");
}

#[test]
#[serial]
fn transformed_full_text_allocates_the_result_once() {
    // History plus an active word: sizing by the transformed output let
    // append_flatten_slice's per-transformation reserve force a second alloc.
    let mut e = warm_telex();
    e.reset();
    e.process_str("xin tieengs", Mode::Vietnamese);
    let full_lower = OutputOptions::FULL_TEXT | OutputOptions::LOWER_CASE;
    let (n, _) = measure_allocs(|| {
        black_box(e.get_processed_str_cow(full_lower));
    });
    assert_eq!(n, 1, "FULL_TEXT|LOWER_CASE should allocate only the result, got {n}");
    assert_eq!(e.get_processed_str(full_lower), "xin tiếng");
}

#[test]
#[serial]
fn bounded_alloc_jit_new_state() {
    let mut e = warm_telex();
    // A word the DFA has never seen forces add_state (arena + flat growth
    // written directly, without a temporary String).
    let (n, _) = measure_allocs(|| {
        e.process_str("dduwowngf", Mode::Vietnamese);
        black_box(e.output_str());
    });
    assert_eq!(e.output(), "đường");
    // Measured 2 on warmed arenas; a per-state temporary String (the old
    // flat-cache path) would cost ~1 extra alloc per keystroke and trip this.
    assert!(n <= 8, "one cold word should allocate boundedly, got {n} allocs");
}

#[test]
#[serial]
fn zero_alloc_process_key_edit() {
    let mut e = warm_telex();
    e.process_str("vieetj", Mode::Vietnamese);
    e.commit();

    let (n, _) = measure_allocs(|| {
        for _ in 0..50 {
            e.reset();
            for ch in "vieetj".chars() {
                let d = e.process_key_edit(ch, Mode::Vietnamese);
                black_box(d);
            }
        }
    });
    assert_eq!(n, 0, "process_key_edit on a warmed word must be zero-alloc, got {n}");
}
