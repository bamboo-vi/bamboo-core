# Bamboo Core (Rust)

[![Crates.io](https://img.shields.io/crates/v/bamboo-core.svg)](https://crates.io/crates/bamboo-core)
[![Documentation](https://docs.rs/bamboo-core/badge.svg)](https://docs.rs/bamboo-core)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)

A high-performance Vietnamese input method engine (IME) core written in Rust, ported from [bamboo-core](https://github.com/BambooEngine/bamboo-core) (Go).

## Features

- **Telex, VNI, VIQR** input methods with custom input method support
- **Extended phonetic onsets**: accepts `f`, `j`, and `w` as initial consonants alongside `z`,
  switchable per app via `Config::extended_onsets` (on by default)
- **Extended finals** (opt-in): `g`, `k`, `nk`, `h` checked as `ng`, `c`, `nh`, `nh` via
  `Config::extended_finals`
- **Forced word boundary signal**: `EditDelta::committed` / `just_committed()` tell the host when
  the transformation buffer fills mid-word, so no text is lost

## What's new in 0.7.0

`Engine` now implements `Clone`. To preview a candidate keystroke, clone the current engine and type on the copy. The original keeps its composition:

```rust
use bamboo_core::{Engine, InputMethod, Mode};

let mut engine = Engine::new(InputMethod::telex());
engine.process_key('a', Mode::Vietnamese);
let mut preview = engine.clone();
preview.process_key('s', Mode::Vietnamese);
assert_eq!(preview.output(), "á");
assert_eq!(engine.output(), "a");
```

Clones share the DFA cache instead of copying it. They can read cached transitions but never add new ones. While a clone is alive, the original also handles cache misses without storing them; it can cache again from the next word after all clones are dropped. Cloning still copies committed text when full-text tracking is enabled (the default).

Two integration changes when upgrading from 0.6.1:

- The C API is now an optional Cargo feature, `ffi`, enabled by default. Existing C builds need no change; Rust-only builds can opt out as shown below.
- The cache accessors `dfa_state_count`, `dfa_arena_len`, `dfa_flat_len`, `dfa_states_capacity`, `dfa_arena_capacity`, and `dfa_flat_capacity` are no longer `const fn`. Call them at runtime rather than in a const context.

## What's new in 0.6.1

Two orthography fixes for the `ươ`/`uơ` rimes:

- Telex `uow` (VNI `uo7`) after `c`, `k` or with no onset now shows `ươ` at once (`cuow` →
  `cươ`, `uow` → `ươ`, `uowr` → `ưở`) instead of `uơ` that the next key changes. After
  `h kh qu th` it stays `uơ` (`thuow` → `thuơ`, `thuowr` → `thuở`).
- Telex `o` after a two-horn `ươ` now swaps it for `uô` (`ruowifo` → `ruồi`, `muownso` →
  `muốn`, `chuowngo` → `chuông`) instead of falling back to raw keys. The same holds after a
  `uw`-typed `ư` (`xuwoongs` → `xuống`).

See [CHANGELOG.md](CHANGELOG.md) for the full list.

## What's new in 0.6.0 (compared to 0.5.x)

### The `f`, `j`, `w` onsets can be turned off (`Config::extended_onsets`)

0.5.x always accepts the extended phonetic onsets; 0.6.0 keeps that as the default and adds a
switch. With `extended_onsets = false` the keys stay literal, so words such as `just` and
`ferry` survive auto-correct. `z` is accepted either way.

| Method | Keys | 0.5.x · 0.6.0 default | `extended_onsets = false` |
|---|---|---|---|
| Telex | `jaayj` | `jậy` | `jaayj` |
| Telex | `just` | `jút` | `just` |
| VNI | `ja65` | `jậ` | `ja65` |
| VIQR | `ja^.` | `jậ` | `ja^.` |

C API: flag bit `0x80` (`BAMBOO_CONFIG_NO_EXTENDED_ONSETS`) turns the onsets off; flags saved
before 0.6.0 lack the bit and keep the 0.5.x behavior.

### Extended finals (`Config::extended_finals`, opt-in)

New in 0.6.0 and off by default: `g`, `k`, `nk`, `h` stand in for the finals `ng`, `c`, `nh`,
`nh`, so a tone lands the same whether it is typed before or after the final:

| Method | Keys | 0.5.x · 0.6.0 default | `extended_finals = true` |
|---|---|---|---|
| Telex | `nhuwgx` or `nhuwxg` | kept as typed | `nhữg` |
| Telex | `khoks` or `khosk` | kept as typed | `khók` |
| Telex | `minkf` or `mifnk` | kept as typed | `mìnk` |
| VNI | `nhu7g4` or `nhu74g` | kept as typed | `nhữg` |
| VNI | `khok1` or `kho1k` | kept as typed | `khók` |
| VNI | `mink2` or `mi2nk` | kept as typed | `mìnk` |
| VIQR | `nhu+g~` or `nhu+~g` | kept as typed | `nhữg` |
| VIQR | `khok'` or `kho'k` | kept as typed | `khók` |

The finals are checked as the standard ones, not added to the spelling: `trigj` stays `trigj`
(`ing` is not a rime). English words ending in these finals may change, e.g. `book` -> `bôk`.
C API: flag bit `0x100` (`BAMBOO_CONFIG_EXTENDED_FINALS`) turns it on.

### Changing the config mid-word (`set_config`)

0.5.x kept hint and bypass state from the old config mid-word. 0.6.0 re-types the keys of the
active word under the new config on the next edit, as if a new engine with the new config had
typed them (VNI: `ja6`, turn `extended_onsets` off, `5` gives `ja65`):

| Scenario (Telex) | 0.5.x | 0.6.0 |
|---|---|---|
| auto-correct off: `fac`, turn `extended_onsets` off, `s` | `facs` | `fác` |
| `jaa`, turn `extended_onsets` on, `restore_last_word_as(Vietnamese)`, `s` | `jâs` | `jấ` |
| `undo_last_key()` right after the change | nothing | undoes the last key |

Compositions that cannot be re-typed faithfully (rebuilt text, English-mode keys, a re-type
that would commit mid-word, or a next key that ends the word) are kept as they are; see the
`set_config` documentation.

### Buffer overflow is a signaled word boundary (issue #41)

0.5.x silently reset the composition when the 32-slot transformation buffer filled mid-word;
delta-based hosts rendered that as deleting dozens of already-committed characters. 0.6.0
finished the composition as a word and told the host through `EditDelta::committed` /
`Engine::just_committed()`. The transformation stack is dynamically sized now: ordinary words
stay in the inline 32-slot fast path, and longer compositions spill to the heap instead of
splitting the word. The boundary signal API remains for hosts that still query it.

### Also fixed in 0.6.0

- `process_key_edit` after `commit`, `undo_last_key`, `remove_last_output_char`,
  `restore_last_word_as` or `rebuild_from_text` now diffs against the current preedit (0.5.x
  hosts deleted text they should keep).
- **Hybrid engine**: Rule-based transformations + Lazy JIT DFA caching
- **SWAR / Vectorized matching**: Branchless 8-byte word lookups for transition routing
- **Parallel batch processing**: Rayon-powered work-stealing for bulk text processing (`parallel` feature)
- **Zero heap allocation** for ordinary words (inline transformation buffers; longer words spill dynamically)
- **O(1) backspace** via compact 8-byte snapshot stack
- **O(N) single-pass** spelling validation
- **FFI** for C/C++ integration and **WASM** bindings
- **Legacy charset conversion** to and from Unicode for 16 Vietnamese encodings

## Installation

```toml
[dependencies]
bamboo-core = "0.7.0"
```

If your Rust `cdylib` should not export the `bamboo_*` C symbols, use this dependency declaration instead:

```toml
[dependencies]
bamboo-core = { version = "0.7.0", default-features = false }
```

Cargo merges dependency features: every dependent must disable the defaults, and none may explicitly enable `ffi`.

### Legacy Charset Conversion (0.5.1)

`encode_charset` converts Unicode to a legacy Vietnamese encoding, while
`decode_charset` converts supported legacy text back to Unicode. Decoding uses the longest
matching sequence and leaves ambiguous codes unchanged rather than guessing.

```rust
use bamboo_core::{Charset, decode_charset, encode_charset};

let viqr = encode_charset(Charset::Viqr, "mưa.");
assert_eq!(viqr, "mu+a\\.");
assert_eq!(decode_charset(Charset::Viqr, &viqr), "mưa.");

assert_eq!(
    decode_charset(Charset::VniWindows, "tieáng Vieät"),
    "tiếng Việt"
);
```

VIQR punctuation that would otherwise extend the preceding letter is escaped with `\\`, so
encoding and decoding preserve ordinary prose such as sentence-ending full stops and questions.

### Migration Notes from 0.5.0

Version 0.5.0 introduces named APIs for operations whose boolean arguments were easy to
misread. The old APIs remain source-compatible, emit deprecation warnings, and are planned
for removal in 1.0.0.

| Deprecated API | Replacement |
|---|---|
| `remove_last_char(true)` | `undo_last_key()` or `undo_last_key_with(ToneRefresh::Recompute)` |
| `remove_last_char(false)` | `undo_last_key_with(ToneRefresh::PreserveSnapshot)` |
| `restore_last_word(true)` | `restore_last_word_as(LastWordForm::Vietnamese)` |
| `restore_last_word(false)` | `restore_last_word_as(LastWordForm::RawKeystrokes)` |
| `is_valid(true)` | `is_valid_word()` |
| `is_valid(false)` | `is_valid_prefix()` |
| `std_tone_style(true)` | `tone_style(ToneStyle::Modern)` |
| `std_tone_style(false)` | `tone_style(ToneStyle::Traditional)` |
| `process_key_delta(...)` | `process_key_edit(...)`, returning named `EditDelta` fields |
| `process_key_delta_into(...)` | `process_key_edit_into(...)` |

Boolean configuration switches such as `auto_correct(bool)` and `free_tone_marking(bool)`
remain unchanged because they express ordinary enabled/disabled state.

### Migration Notes from 0.5.x (0.6.0 is breaking)

`Config` and `EditDelta` gained public fields, so struct literals listing every field no longer
compile. Add `..Default::default()`, use `Config::builder()`, or fill the new fields:

- `Config::extended_onsets` (default `true`) — set it to `false` to keep `f`, `j`, `w` literal.
- `Config::extended_finals` (default `false`).
- `EditDelta::committed` — see "Delta Updates for Text Editors" above.

Mid-word `set_config` re-types the active word under the new config on the next edit (see
"What's new in 0.6.0" above); `EditDelta` hosts should also read "Delta Updates for Text
Editors" below.

## C and C++ integration

The default `ffi` feature exposes the C API declared in `include/bamboo_core.h`. On Linux the crate builds both `libbamboo_core.a` and
`libbamboo_core.so`. Use a `BambooEngine` per input context; it owns only composition state.
The host application remains responsible for preedit presentation, committing text, key-event
routing, dictionaries, macros, and platform integration.

```c
#include <bamboo_core.h>

BambooEngine *engine = bamboo_engine_new(BAMBOO_METHOD_TELEX);
char *preedit = bamboo_engine_process_key_mode(
    engine, 'a', BAMBOO_MODE_VIETNAMESE);
/* Use preedit, then release it with the allocator from this library. */
bamboo_free_string(preedit);
bamboo_engine_free(engine);
```

For a normal keystroke loop, prefer `bamboo_engine_process_key_buf`: it returns the insert text
and deletion counts in caller-owned storage without allocating. Provide at least
`BAMBOO_MAX_EDIT_BYTES` bytes; a smaller buffer returns `1` without consuming the key, so the
caller can retry safely with a larger buffer. Committed text is retained for `FULL_TEXT` output by
default; call `bamboo_engine_set_full_text_tracking(engine, 0)` to release that history when it is
not needed. The process-wide `bamboo_*`
entrypoints and `bamboo_engine_process` are deprecated; compilers that support deprecation
attributes warn when the C header is used.

## Quick Start — IME Integration

Feed keystrokes one at a time with `process_key`:

```rust
use bamboo_core::{Engine, Mode, InputMethod};

let mut engine = Engine::new(InputMethod::telex());

engine.process_key('t', Mode::Vietnamese);
engine.process_key('i', Mode::Vietnamese);
engine.process_key('e', Mode::Vietnamese);
engine.process_key('e', Mode::Vietnamese);
engine.process_key('n', Mode::Vietnamese);
engine.process_key('g', Mode::Vietnamese);
engine.process_key('s', Mode::Vietnamese);
assert_eq!(engine.output(), "tiếng");
```

### Batch & Testing Convenience

> ⚠️ **Note:** `Engine::process` is a convenience wrapper intended for **testing and batch validation only** (not for real-time production IME integration). For production applications, use `process_key` or `process_key_edit`.

```rust
use bamboo_core::{Engine, Mode, InputMethod};

let mut engine = Engine::new(InputMethod::telex());

// Testing convenience wrapper
let word = engine.process("tieengs", Mode::Vietnamese);
assert_eq!(word, "tiếng");

engine.reset();
let word2 = engine.process("vieetj", Mode::Vietnamese);
assert_eq!(word2, "việt");
```

## Tone Key Semantics

In Telex, a new tone key always replaces the previous tone on the same vowel —
the last tone key wins, even when tone keys are interleaved with letters or
other tone keys:

```rust
use bamboo_core::{Engine, Mode, InputMethod};

let mut engine = Engine::new(InputMethod::telex());
assert_eq!(engine.process("looixfsx", Mode::Vietnamese), "lỗi");
```

Typing the same tone key twice in a row is an intentional undo: the tone is
removed and the key is typed as a literal letter.

```rust
let mut engine = Engine::new(InputMethod::telex());
assert_eq!(engine.process("ass", Mode::Vietnamese), "as");
```

## Delta Updates for Text Editors

For efficient text editor integration, use `process_key_edit` to get a named suffix edit:

```rust
use bamboo_core::{Engine, Mode, InputMethod};

let mut engine = Engine::new(InputMethod::telex());

let edit = engine.process_key_edit('a', Mode::Vietnamese);
assert_eq!(edit.delete_chars, 0);
assert_eq!(edit.insert, "a");

// previous = "a", new = "á"
let edit = engine.process_key_edit('s', Mode::Vietnamese);
assert_eq!(edit.delete_chars, 1); // delete 1 char ("a")
assert_eq!(edit.insert, "á");    // insert "á"
// result: "" + "á" = "á"
```

Contract:
```text
previous = [common_prefix] + [delete_chars chars to delete]
new      = [common_prefix] + [insert]
```
Frontend does not need to compute LCP — the engine does it.

When `edit.committed` is `true`, the engine finished the previous preedit as a
word during this key (forced word boundary: the key did not fit the
transformation buffer). The **whole previous preedit** left the preedit (into
the committed stream, or discarded when full-text tracking is off); the
frontend must flush its preedit mirror to the application before applying the
edit, which is then relative to an empty preedit: `delete_chars` is `0` and
`insert` is the whole new preedit. Hosts using `process_key`/`output()` get the
same signal from `Engine::just_committed()`. Word-break keys (space,
punctuation) keep their legacy deltas and do not set the flag.

## Backspace

```rust
use bamboo_core::{Engine, Mode, InputMethod};

let mut engine = Engine::new(InputMethod::telex());
engine.process_str("chuyeenr", Mode::Vietnamese);
assert_eq!(engine.output(), "chuyển");

engine.undo_last_key();
assert_eq!(engine.output(), "chuyên");
```

Two backspace modes are available:

- `undo_last_key()` — undo the **last keystroke** (O(1) via snapshot stack).
  `tiếng` + DEL -> `tiêng`.
- `remove_last_output_char()` — delete the **entire character before the caret**,
  keeping mark/tone transformations on earlier characters. `tiếng` + DEL -> `tiến`:

```rust
let mut engine = Engine::new(InputMethod::telex());
engine.process_str("tieesng", Mode::Vietnamese);
assert_eq!(engine.output(), "tiếng");

engine.remove_last_output_char();
assert_eq!(engine.output(), "tiến");
```

## Output Customization

```rust
use bamboo_core::{Engine, Mode, InputMethod, OutputOptions};

let mut engine = Engine::new(InputMethod::telex());
engine.process_str("Trangws", Mode::Vietnamese);

// Toneless
assert_eq!(engine.get_processed_str(OutputOptions::TONE_LESS), "Trăng");

// Full text (committed + active)
assert_eq!(engine.get_processed_str(OutputOptions::FULL_TEXT), "Trăng");
```

## Performance & Benchmarks

Bamboo Core is architected for zero heap allocations on the ordinary interactive typing path, sub-microsecond keystroke latency, and high CPU cache efficiency via L1 cache line packing and SWAR vector matching. The transformation stack keeps a 32-slot inline fast path and spills to dynamic storage only for longer compositions; the active buffer, snapshots, and DFA arenas are lazily grown. The hot-first field layout and 64 B single-cache-line DFA states keep the working set cache-friendly.

`0.7.0` compared with `0.6.1` on x86_64 Linux, using the same
`benches/criterion_bench.rs` scenarios and Fat LTO bench profile. The table reports Criterion
medians from 100 samples per version; change is calculated from the displayed medians, and a
negative value means faster in `0.7.0`. The versions were measured in separate runs, not
interleaved.

| Scenario | `0.6.1` | `0.7.0` | Change |
|---|---:|---:|---:|
| Warm typing `tieengs` (7 keys, DFA hit) | 96.6 ns | 98.6 ns | +2% |
| Warm typing `vieetj` (6 keys, DFA hit) | 81.5 ns | 84.4 ns | +4% |
| Warm typing `nguwowif` (8 keys, DFA hit) | 106.6 ns | 118.5 ns | +11% |
| Warm typing `dduwowngf` (9 keys, DFA hit) | 127.9 ns | 153.2 ns | +20% |
| Warm typing `khuyeens` (8 keys, DFA hit) | 130.9 ns | 118.5 ns | **−9%** |
| Cold word `nghieeng` (8 keys, rule path + JIT) | 7.45 µs | 6.42 µs | **−14%** |
| Delta API `vieetj` (6 keys, `process_key_edit`) | 167.1 ns | 159.4 ns | **−5%** |
| Type `tieengs` + one `undo_last_key` | 140.6 ns | 138.6 ns | −1% |
| English passthrough `getUserNameByIdentifier` | 114.0 ns | 106.8 ns | **−6%** |
| Sentence (27 chars) | 710 ns | 623 ns | **−12%** |
| Sentence (62 chars) | 1.642 µs | 1.617 µs | −2% |
| Output `output_str` | 5.37 ns | 5.34 ns | −1% |
| Charset encode VIQR | 814 ns | 808 ns | −1% |
| Charset decode VIQR | 786 ns | 904 ns | +15% |
| Charset decode VNI | 848 ns | 795 ns | −6% |

*Both tags were benchmarked on the same AMD Ryzen 7 H 255 machine with Rust 1.98.0 and
`--warm-up-time 1 --measurement-time 3`. Each Criterion run used 100 samples. Several results
showed high outlier counts; small differences should be treated as noise. Overall, `0.7.0`
improves cold-word processing, delta handling, English passthrough, and sentence processing, but
regresses some DFA-hit words and charset decoding. `output_cow`, backspace x3, commit, sentence
(62 chars), and other cases not marked statistically significant showed no clear change at the
configured significance threshold.*

> **Note for developers:** bench binaries run a fast smoke under `cargo test --all-targets`; the full suites (including multi-minute EXTREME memory profiles) run only under `cargo bench`. Per-keystroke polling loops should prefer `get_processed_str_cow` over `get_processed_str` to borrow cached output instead of allocating.

## Architecture

The codebase follows a modular domain-driven architecture designed for zero allocations and extreme CPU cache locality:

- **`engine` (`src/engine/`)**: Core state machine managing active syllable compositions (`TransformationStack`), Counting Sort pre-partitioned rule index tables (`EngineRules`), $O(1)$ keystroke rollback snapshots (8-byte `Snapshot`), and word restoration.
- **`input_method` (`src/input_method/`)**: Input method definitions (Telex, VNI, VIQR, Microsoft layout) with zero-copy rule sharing across instances via `Arc<EngineRules>` and `Arc<InputMethod>`.
- **`orthography` (`src/orthography/`)**: Vietnamese orthography domain covering character phonetics, dense diacritic and tone tables, $O(1)$ bitmask syllable validation (`spelling`), and CVC syllable boundary extraction.
- **`dfa` (`src/dfa/`)**: JIT cache with flat arena storage (lazy arenas, 8192-state freeze cap), 128-bit bitset fast rejection, branchless popcount-rank transition lookup, 64 B single-cache-line states, and canvas flattener.
- **`encoder` (`src/encoder/`)**: Legacy encoding and decoding for 16 Vietnamese character sets (TCVN3, VNI-Windows, VIQR, VISCII, VPS, etc.); the typed `Cow` APIs borrow unchanged text.
- **`ffi` (`src/ffi.rs`) & `wasm` (`src/wasm.rs`)**: Safe C-ABI bindings with `#![deny(unsafe_op_in_unsafe_fn)]` and WebAssembly wrappers.

## License

MIT License. See [LICENSE](LICENSE) for details.
