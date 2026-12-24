#![allow(deprecated)]

use crate::input_method::{EffectType, Rule, Tone};

/// Whether undoing a key recomputes the target of an existing tone mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToneRefresh {
    /// Recompute the tone target when the remaining syllable is valid.
    #[default]
    Recompute,
    /// Preserve the exact tone target stored in the previous snapshot.
    PreserveSnapshot,
}

/// Legacy option for refreshing tone targets when removing characters.
#[deprecated(since = "0.5.0", note = "use ToneRefresh instead; planned removal in 1.0.0")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RestoreMark {
    /// Refresh the last tone target to maintain valid tone placement.
    #[default]
    Yes,
    /// Do not refresh the last tone target.
    No,
}

#[allow(deprecated)]
impl From<RestoreMark> for ToneRefresh {
    fn from(value: RestoreMark) -> Self {
        match value {
            RestoreMark::Yes => Self::Recompute,
            RestoreMark::No => Self::PreserveSnapshot,
        }
    }
}

impl From<bool> for RestoreMark {
    fn from(v: bool) -> Self {
        if v { Self::Yes } else { Self::No }
    }
}

impl From<RestoreMark> for bool {
    fn from(r: RestoreMark) -> Self {
        matches!(r, RestoreMark::Yes)
    }
}

/// Legacy fixed window size still used by the DFA cache and syllable locals.
pub const MAX_ACTIVE_TRANS: usize = 32;

/// Sentinel value representing `None` for a transformation target index.
pub const TARGET_NONE: u16 = u16::MAX;

/// Represents a single keypress or a transformation derived from it (e.g., adding a mark or tone).
///
/// Compacted to exactly 16 bytes (128-bit aligned) for optimal CPU cache utilization and zero heap waste.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Transformation {
    /// The key that triggered this transformation (or `\0` if synthetic/virtual).
    pub key: char,
    /// The character that this transformation targets / replaces.
    pub effect_on: char,
    /// The resulting character after transformation.
    pub result: char,
    /// The index of the targeted transformation in the composition (`0xFF` = None).
    pub(crate) target_idx: u16,
    /// Transformation effect value (Tone or Mark enum value).
    pub effect: u8,
    /// Type of transformation (Appending, Mark, Tone, Replacing).
    pub effect_type: EffectType,
    /// Whether the resulting character should be rendered uppercase.
    pub is_upper_case: bool,
}

const _: () = assert!(std::mem::size_of::<Transformation>() <= 24);

impl Default for Transformation {
    #[inline]
    fn default() -> Self {
        Self {
            key: '\0',
            effect_on: '\0',
            result: '\0',
            target_idx: TARGET_NONE,
            effect: 0,
            effect_type: EffectType::Appending,
            is_upper_case: false,
        }
    }
}

impl Transformation {
    /// Creates a new transformation from explicit fields.
    #[inline]
    pub const fn new(
        key: char,
        effect_on: char,
        result: char,
        target: Option<u16>,
        effect: u8,
        effect_type: EffectType,
        is_upper_case: bool,
    ) -> Self {
        let target_idx = match target {
            Some(idx) => idx,
            None => TARGET_NONE,
        };
        Self { key, effect_on, result, target_idx, effect, effect_type, is_upper_case }
    }

    /// Creates a new transformation from a [`Rule`].
    #[inline]
    pub const fn from_rule(rule: Rule, target: Option<u16>, is_upper_case: bool) -> Self {
        Self::new(
            rule.key,
            rule.effect_on,
            rule.result,
            target,
            rule.effect,
            rule.effect_type,
            is_upper_case,
        )
    }

    /// Returns the target transformation index, if any.
    #[inline]
    pub const fn target(&self) -> Option<u16> {
        if self.target_idx == TARGET_NONE { None } else { Some(self.target_idx) }
    }

    /// Returns the raw target index (`0xFF` for None).
    #[inline]
    pub const fn target_raw(&self) -> u16 {
        self.target_idx
    }

    /// Sets or clears the target transformation index.
    #[inline]
    pub fn set_target(&mut self, target: Option<u16>) {
        self.target_idx = target.unwrap_or(TARGET_NONE);
    }

    /// Returns true if this transformation has a target.
    #[inline]
    pub const fn has_target(&self) -> bool {
        self.target_idx != TARGET_NONE
    }

    /// Retrieves the effect value as a [`Tone`].
    #[inline]
    pub const fn tone(&self) -> Tone {
        match self.effect {
            1 => Tone::Grave,
            2 => Tone::Acute,
            3 => Tone::Hook,
            4 => Tone::Tilde,
            5 => Tone::Dot,
            _ => Tone::None,
        }
    }
}

/// A stack of transformations with a fixed inline fast path and dynamic spill.
#[derive(Clone)]
pub struct TransformationStack {
    inline: [Transformation; MAX_ACTIVE_TRANS],
    len: usize,
    heap: Option<Vec<Transformation>>,
}

impl TransformationStack {
    /// Creates a new, empty transformation stack.
    pub fn new() -> Self {
        Self { inline: [Transformation::default(); MAX_ACTIVE_TRANS], len: 0, heap: None }
    }

    /// Pushes a new transformation onto the stack.
    pub fn push(&mut self, t: Transformation) {
        if let Some(heap) = &mut self.heap {
            heap.push(t);
            self.len = heap.len();
        } else if self.len < MAX_ACTIVE_TRANS {
            self.inline[self.len] = t;
            self.len += 1;
        } else {
            let mut heap = Vec::with_capacity(MAX_ACTIVE_TRANS * 2);
            heap.extend_from_slice(&self.inline[..self.len]);
            heap.push(t);
            self.len = heap.len();
            self.heap = Some(heap);
        }
    }

    /// Clears all transformations from the stack.
    pub fn clear(&mut self) {
        self.len = 0;
        if let Some(heap) = &mut self.heap {
            heap.clear();
        }
    }

    /// Returns the number of transformations currently in the stack.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Returns true if the stack contains no transformations.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns a slice containing all transformations in the stack.
    pub fn as_slice(&self) -> &[Transformation] {
        match &self.heap {
            Some(heap) => &heap[..self.len],
            None => &self.inline[..self.len],
        }
    }

    /// Returns a mutable slice containing all transformations in the stack.
    pub fn as_mut_slice(&mut self) -> &mut [Transformation] {
        match &mut self.heap {
            Some(heap) => &mut heap[..self.len],
            None => &mut self.inline[..self.len],
        }
    }

    /// Appends a slice of transformations to the stack.
    pub fn extend_from_slice(&mut self, other: &[Transformation]) {
        if other.is_empty() {
            return;
        }
        if self.heap.is_none() && self.len + other.len() <= MAX_ACTIVE_TRANS {
            self.inline[self.len..self.len + other.len()].copy_from_slice(other);
            self.len += other.len();
            return;
        }
        if self.heap.is_none() {
            let mut heap = Vec::with_capacity((self.len + other.len()).max(MAX_ACTIVE_TRANS * 2));
            heap.extend_from_slice(&self.inline[..self.len]);
            self.heap = Some(heap);
        }
        if let Some(heap) = &mut self.heap {
            heap.extend_from_slice(other);
            self.len = heap.len();
        }
    }

    /// Shortens the stack to `new_len`.
    pub fn truncate(&mut self, new_len: usize) {
        if new_len < self.len {
            self.len = new_len;
            if let Some(heap) = &mut self.heap {
                heap.truncate(new_len);
            }
        }
    }

    /// Drains transformations from a starting index into another stack.
    pub fn drain_to(&mut self, start: usize, target: &mut TransformationStack) {
        target.clear();
        if start < self.len {
            target.extend_from_slice(&self.as_slice()[start..]);
            self.truncate(start);
        }
    }
}

impl Default for TransformationStack {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for TransformationStack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TransformationStack")
            .field("data", &self.as_slice())
            .field("len", &self.len)
            .finish()
    }
}

impl PartialEq for TransformationStack {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl Eq for TransformationStack {}

impl std::hash::Hash for TransformationStack {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.as_slice().hash(state);
    }
}
