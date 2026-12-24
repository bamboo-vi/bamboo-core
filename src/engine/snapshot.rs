use super::state::Transformation;

/// Flag bit: snapshot was taken while `english_bypass` was active.
pub(crate) const FLAG_ENGLISH_BYPASS: u8 = 1;
/// Flag bit: snapshot's composition is stored in its own buffer
/// (not recoverable from the DFA arena).
pub(crate) const FLAG_NEEDS_BUFFER: u8 = 2;

/// Snapshot of engine state before a keystroke, used for backspace.
///
/// The active composition itself is not stored when it is recoverable from
/// the DFA arena (`state_id != 0`). Otherwise the caller keeps a copy in
/// `buffer`. Uppercase flags fit a `u128` for short compositions; longer
/// compositions use `upper_large`.
#[derive(Clone, Debug, Default)]
pub(crate) struct Snapshot {
    /// Bitmask of uppercase flags for compositions up to 128 slots.
    pub(crate) upper_mask: u128,
    /// Per-transformation uppercase flags for longer compositions.
    pub(crate) upper_large: Vec<bool>,
    /// DFA state id at snapshot time (0 = empty / not in DFA).
    pub(crate) state_id: u16,
    /// Length of `active_buffer` at snapshot time.
    pub(crate) active_len: usize,
    /// Combination of [`FLAG_ENGLISH_BYPASS`] and [`FLAG_NEEDS_BUFFER`].
    pub(crate) flags: u8,
    /// Full composition copy used when [`FLAG_NEEDS_BUFFER`] is set.
    pub(crate) buffer: Vec<Transformation>,
}

impl Snapshot {
    pub(crate) fn upper_at(&self, i: usize) -> bool {
        if self.upper_large.is_empty() {
            i < 128 && (self.upper_mask >> i) & 1 != 0
        } else {
            self.upper_large.get(i).copied().unwrap_or(false)
        }
    }
}
