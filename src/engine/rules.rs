use crate::input_method::{InputMethod, Rule};
use crate::phonetics::lower;
use std::sync::Arc;

/// Precomputed, partitioned rules and lookup tables for fast key evaluation.
#[derive(Clone, Debug)]
pub struct EngineRules {
    pub(crate) all_rules: Arc<[Rule]>,
    pub(crate) ascii_rule_indices: [(usize, usize); 128],
    pub(crate) non_ascii_rule_indices: Arc<[(char, (usize, usize))]>,
    pub(crate) ascii_effect_keys: [bool; 128],
    pub(crate) non_ascii_effect_keys: Arc<[char]>,
    pub(crate) ascii_tone_keys: [bool; 128],
    pub(crate) non_ascii_tone_keys: Arc<[char]>,
}

impl EngineRules {
    /// Constructs partitioned engine rules from an [`InputMethod`].
    pub fn from_input_method(im: &InputMethod) -> Self {
        let mut ascii_counts = [0usize; 128];

        for rule in &im.rules {
            let key = lower(rule.key);
            if (key as u32) < 128 {
                ascii_counts[key as usize] += 1;
            }
        }

        let mut all_rules = vec![Rule::default(); im.rules.len()];
        let mut ascii_rule_indices = [(0usize, 0usize); 128];

        let mut offset = 0usize;

        for (ascii_char, &count) in ascii_counts.iter().enumerate() {
            if count > 0 {
                ascii_rule_indices[ascii_char] = (offset, offset);
                offset += count;
            }
        }

        let mut non_ascii_pos = offset;

        for rule in &im.rules {
            let key = lower(rule.key);
            if (key as u32) < 128 {
                let end = &mut ascii_rule_indices[key as usize].1;
                all_rules[*end] = *rule;
                *end += 1;
            } else {
                all_rules[non_ascii_pos] = *rule;
                non_ascii_pos += 1;
            }
        }

        // Binary search needs sorted keys; stable sorting preserves rule priority within a key.
        let tail = &mut all_rules[offset..];
        tail.sort_by_key(|rule| lower(rule.key));
        let mut non_ascii_indices = Vec::new();
        for group in tail.chunk_by(|a, b| lower(a.key) == lower(b.key)) {
            let end = offset + group.len();
            non_ascii_indices.push((lower(group[0].key), (offset, end)));
            offset = end;
        }

        let mut ascii_effect_keys = [false; 128];
        let mut non_ascii_effect_keys: Vec<char> = Vec::new();
        for key in &im.keys {
            if key.is_ascii() {
                ascii_effect_keys[*key as usize] = true;
            } else {
                non_ascii_effect_keys.push(*key);
            }
        }
        non_ascii_effect_keys.sort_unstable();
        non_ascii_effect_keys.dedup();

        let mut ascii_tone_keys = [false; 128];
        let mut non_ascii_tone_keys: Vec<char> = Vec::new();
        for key in &im.tone_keys {
            let key = lower(*key);
            if key.is_ascii() {
                ascii_tone_keys[key as usize] = true;
            } else {
                non_ascii_tone_keys.push(key);
            }
        }
        non_ascii_tone_keys.sort_unstable();
        non_ascii_tone_keys.dedup();

        Self {
            all_rules: all_rules.into(),
            ascii_rule_indices,
            non_ascii_rule_indices: non_ascii_indices.into(),
            ascii_effect_keys,
            non_ascii_effect_keys: non_ascii_effect_keys.into(),
            ascii_tone_keys,
            non_ascii_tone_keys: non_ascii_tone_keys.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_ascii_key_lists_exclude_ascii() {
        let im = InputMethod {
            keys: vec!['s', 'ơ', 'İ'],
            tone_keys: vec!['S', 'Ơ', 'İ'],
            ..InputMethod::default()
        };
        let rules = EngineRules::from_input_method(&im);

        assert_eq!(&*rules.non_ascii_effect_keys, &['İ', 'ơ']);
        assert_eq!(&*rules.non_ascii_tone_keys, &['ơ']);
        assert!(rules.ascii_effect_keys['s' as usize]);
        assert!(rules.ascii_tone_keys['s' as usize]);
        assert!(rules.ascii_tone_keys['i' as usize]);
    }

    #[test]
    fn unicode_ranges_are_searchable_and_preserve_rule_priority() {
        let mut im = InputMethod::default();
        for (key, effect) in [('ơ', 1), ('a', 2), ('đ', 3), ('Ơ', 4)] {
            im.rules.push(Rule { key, effect, ..Rule::default() });
        }
        let rules = EngineRules::from_input_method(&im);
        for (key, effects) in [('đ', &[3][..]), ('ơ', &[1, 4][..])] {
            let idx =
                rules.non_ascii_rule_indices.binary_search_by_key(&key, |entry| entry.0).unwrap();
            let (start, end) = rules.non_ascii_rule_indices[idx].1;
            assert!(
                rules.all_rules[start..end].iter().map(|r| r.effect).eq(effects.iter().copied())
            );
        }
    }

    #[test]
    fn rule_indices_support_more_than_u16_rules() {
        let rule = Rule { key: 'a', ..Rule::default() };
        let input_method =
            InputMethod { rules: vec![rule; usize::from(u16::MAX) + 1], ..InputMethod::default() };

        let rules = EngineRules::from_input_method(&input_method);

        assert_eq!(rules.ascii_rule_indices[usize::from(b'a')], (0, usize::from(u16::MAX) + 1));
        assert_eq!(rules.all_rules.len(), usize::from(u16::MAX) + 1);
    }
}
