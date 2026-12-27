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
- **Editing**: undo keystrokes, remove output characters, rebuild from text, or reopen the last
  committed word
- **Integration**: Rust, C/C++ and optional WebAssembly bindings; optional parallel batch processing
- **Legacy charset conversion**: encode and decode Vietnamese text in 16 legacy encodings
- **Shared DFA cache**: clone an engine to preview input without copying its cache

## What's new in 0.7.1

`Engine::reopen_last_committed()` restores the most recently committed word from its original
transformations, so a host can edit it after backspacing across a word boundary. The C equivalent
is `bamboo_engine_reopen_last_committed`. Reopening requires an empty active composition and
does not restore keystroke undo history; `remove_last_output_char()` remains available.
The release also fixes Unicode custom-rule lookup and reduces work in parsing and output paths.

See [CHANGELOG.md](CHANGELOG.md) for the full release history.

## Installation

```toml
[dependencies]
bamboo-core = "0.7.1"
```

If your Rust `cdylib` should not export the `bamboo_*` C symbols, use this dependency declaration instead:

```toml
[dependencies]
bamboo-core = { version = "0.7.1", default-features = false }
```

Cargo merges dependency features: every dependent must disable the defaults, and none may explicitly enable `ffi`.

### Upgrading from 0.6.x

In 0.7, the `dfa_state_count`, `dfa_arena_len`, `dfa_flat_len`, `dfa_states_capacity`,
`dfa_arena_capacity`, and `dfa_flat_capacity` accessors are no longer `const fn`; call them
at runtime. The `ffi` feature is enabled by default, so existing default-feature builds keep
the C API. See [CHANGELOG.md](CHANGELOG.md) for details.

## Legacy Charset Conversion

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
use bamboo_core::{Engine, InputMethod, Mode};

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
use bamboo_core::{Engine, InputMethod, Mode};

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

Bamboo Core combines rule-based composition with a lazy DFA cache. The allocation regression
suite checks warmed typing, output polling, edit deltas and undo.

Measured `0.7.0` against the `0.7.1` engine code on x86_64 Linux (AMD Ryzen 7 H 255,
Rust 1.101.0), using release builds with fat LTO. Each result is the median and range of
nine samples, alternating versions; warm samples use 50,000 iterations and cold samples 5,000.
Warm scenarios reuse an engine and reset it each iteration; cold scenarios include creating an
engine. Both versions ran in the same benchmark executable with shared dependency resolution.

| Scenario | `0.7.0`, ns [range] | `0.7.1`, ns [range] | Median change |
|---|---:|---:|---:|
| Warm `tieengs` | 116.0 [114.9–117.0] | 110.7 [110.1–111.2] | −4.5% |
| Warm `nguwowif` | 131.2 [130.7–131.7] | 126.4 [126.1–126.6] | −3.6% |
| Warm `hocj rust tieengs vieetj` | 440.5 [439.4–441.4] | 394.7 [394.0–395.2] | −10.4% |
| Cold `tieengs` | 5,594 [5,560–5,598] | 5,354 [5,313–5,390] | −4.3% |
| Cold `nghieeng` | 5,429 [5,412–5,477] | 5,047 [5,040–5,084] | −7.0% |

These microbenchmarks measure complete input strings, not individual keystrokes or all
workloads. Differences below 5% are inconclusive; allocations and memory were not measured
in this comparison. Reopening adds a boxed 32-transformation stash per engine.

Benchmark binaries run a short smoke test under `cargo test --all-targets`; full suites run
under `cargo bench`.

## Architecture

The engine separates composition, input methods, orthography and output:

- **`engine` (`src/engine/`)**: Composition state, rule lookup, undo snapshots and word restoration.
- **`input_method` (`src/input_method/`)**: Input method definitions (Telex, VNI, VIQR, Microsoft layout) with zero-copy rule sharing across instances via `Arc<EngineRules>` and `Arc<InputMethod>`.
- **`orthography` (`src/orthography/`)**: Vietnamese orthography domain covering character phonetics, dense diacritic and tone tables, $O(1)$ bitmask syllable validation (`spelling`), and CVC syllable boundary extraction.
- **`dfa` (`src/dfa/`)**: JIT cache with flat arena storage (lazy arenas, 8192-state freeze cap), 128-bit bitset fast rejection, branchless popcount-rank transition lookup, 64 B single-cache-line states, and canvas flattener.
- **`encoder` (`src/encoder/`)**: Legacy encoding and decoding for 16 Vietnamese character sets (TCVN3, VNI-Windows, VIQR, VISCII, VPS, etc.); the typed `Cow` APIs borrow unchanged text.
- **`ffi` (`src/ffi.rs`) & `wasm` (`src/wasm.rs`)**: C-ABI bindings and WebAssembly wrappers.

## License

MIT License. See [LICENSE](LICENSE) for details.
