//! Private live desks and named Reactor views carried by the launch mailbox and display prefaces.

#[allow(non_camel_case_types)]
pub struct profile([i64; 4]);

fn rectangle(word: i64) -> bool {
    let x = word & 1023;
    let y = (word >> 10) & 1023;
    let width = (word >> 20) & 1023;
    let height = (word >> 30) & 1023;
    x >= 8 && y >= 56 && width >= 235 && height >= 230 && x + width <= 1016 && y + height <= 712
}

fn desk(left: i64, right: i64) -> bool {
    if left >> 58 != 0 || right >> 40 != 0 || !rectangle(left) || !rectangle(right) {
        return false;
    }
    let first = (left >> 40) & 3;
    let second = (left >> 42) & 3;
    if first == second {
        return false;
    }
    // Home retains the stage edge. A free desk has no held stage.
    let home = left & (1 << 46) != 0;
    let edge = left >> 48;
    match (left >> 44) & 3 {
        0 => !home && edge == 0,
        1 => (267..=757).contains(&edge),
        2 => (314..=462).contains(&edge),
        _ => edge == 0,
    }
}

impl profile {
    pub fn new(words: [i64; 4]) -> Option<Self> {
        (desk(words[0], words[1]) && desk(words[2], words[3])).then_some(Self(words))
    }

    pub fn seed(bytes: &[u8; 36]) -> [i64; 4] {
        if bytes[..4] != *b"UDK1" {
            return [0; 4];
        }
        let mut words = [0; 4];
        for (word, bytes) in words.iter_mut().zip(bytes[4..].chunks_exact(8)) {
            *word = i64::from_le_bytes(bytes.try_into().unwrap());
        }
        Self::new(words).map_or([0; 4], |record| record.0)
    }

    pub fn patch(self) -> [u8; 76] {
        let mut bytes = [0; 76];
        bytes[0..2].copy_from_slice(&40_u16.to_le_bytes());
        bytes[2..4].copy_from_slice(&4_u16.to_le_bytes());
        bytes[32..36].copy_from_slice(&36_u32.to_le_bytes());
        bytes[40..44].copy_from_slice(b"UDK1");
        for (bytes, word) in bytes[44..].chunks_exact_mut(8).zip(self.0) {
            bytes.copy_from_slice(&word.to_le_bytes());
        }
        bytes
    }
}

/// The kernel has already validated the complete library, including names
/// and their uniqueness. The launch copy is immutable for this session.
pub fn views_seed(bytes: &[u8; 196]) -> [i64; 24] {
    let mut words = [0; 24];
    if bytes[..4] == *b"UVW1" {
        for (word, chunk) in words.iter_mut().zip(bytes[4..].chunks_exact(8)) {
            *word = i64::from_le_bytes(chunk.try_into().unwrap());
        }
    }
    words
}

#[allow(non_camel_case_types)]
pub struct view_edit {
    slot: u32,
    words: [i64; 4],
}

impl view_edit {
    pub fn new(slot: i64, words: [i64; 4]) -> Option<Self> {
        let [left, right, name0, name1] = words;
        if !(0..6).contains(&slot)
            || (words != [0; 4]
                && (!desk(left, right) || name0 == 0 || name0 >> 60 != 0 || name1 >> 60 != 0))
        {
            return None;
        }
        Some(Self {
            slot: slot as u32,
            words,
        })
    }

    pub fn patch(self) -> [u8; 82] {
        let mut bytes = [0; 82];
        bytes[0..2].copy_from_slice(&40_u16.to_le_bytes());
        bytes[2..4].copy_from_slice(&5_u16.to_le_bytes());
        // The display rite admits whole triples. Leave two trailing zeros.
        bytes[32..40].copy_from_slice(&42_u64.to_le_bytes());
        bytes[40..44].copy_from_slice(b"UVS1");
        bytes[44..48].copy_from_slice(&self.slot.to_le_bytes());
        for (chunk, word) in bytes[48..80].chunks_exact_mut(8).zip(self.words) {
            chunk.copy_from_slice(&word.to_le_bytes());
        }
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::{profile, view_edit, views_seed};

    const fn card(x: i64, y: i64, w: i64, h: i64) -> i64 {
        x | (y << 10) | (w << 20) | (h << 30)
    }

    const WORDS: [i64; 4] = [
        card(8, 56, 1008, 656) | (1 << 42),
        card(781, 482, 235, 230),
        card(62, 195, 430, 398) | (2 << 40) | (3 << 42) | (1 << 47),
        card(532, 195, 430, 398),
    ];

    #[test]
    fn views_seed_requires_its_own_tag_and_preserves_slot_order() {
        let mut seed = [0; 196];
        let mut expected = [0; 24];
        for (slot, words) in expected.chunks_exact_mut(4).enumerate() {
            let i = if slot < 4 {
                slot / 2 * 2
            } else {
                (slot - 4) * 2
            };
            words.copy_from_slice(&[WORDS[i], WORDS[i + 1], slot as i64 + 1, 0]);
        }
        for (word, bytes) in expected.iter().zip(seed[4..].chunks_exact_mut(8)) {
            bytes.copy_from_slice(&word.to_le_bytes());
        }
        for tag in [b"UDK1", b"UVS1", b"UVW2"] {
            seed[..4].copy_from_slice(tag);
            assert_eq!(views_seed(&seed), [0; 24]);
        }
        seed[..4].copy_from_slice(b"UVW1");
        assert_eq!(views_seed(&seed), expected);
    }

    #[test]
    fn views_preface_selects_exactly_one_slot_or_clears_it() {
        let full = (1_i64 << 60) / 63;
        for slot in 0..6 {
            for words in [[WORDS[0], WORDS[1], full, full * 38], [0; 4]] {
                let bytes = view_edit::new(slot, words).unwrap().patch();
                let mut expected = [0; 82];
                expected[0] = 40;
                expected[2] = 5;
                expected[32] = 42;
                expected[40..44].copy_from_slice(b"UVS1");
                expected[44] = slot as u8;
                for (i, word) in words.iter().enumerate() {
                    expected[48 + 8 * i..56 + 8 * i].copy_from_slice(&word.to_le_bytes());
                }
                assert_eq!((bytes.len() - 40) % 3, 0);
                assert_eq!(bytes, expected);
            }
        }
    }

    #[test]
    fn views_reject_invalid_slots_partial_erasure_and_overwide_fields() {
        for slot in [-1, 6, 1 << 32, i64::MAX, i64::MIN] {
            assert!(view_edit::new(slot, [0; 4]).is_none());
        }
        for words in [
            [WORDS[0], WORDS[1], 0, 0],
            [0, 0, 1, 0],
            [WORDS[0], WORDS[1] | 1 << 40, 1, 0],
            [WORDS[0] | 1 << 58, WORDS[1], 1, 0],
            [WORDS[0], WORDS[1], 1 << 60, 0],
            [WORDS[0], WORDS[1], 1, -1],
        ] {
            assert!(view_edit::new(0, words).is_none());
        }
    }

    #[test]
    fn desks_preface_is_a_launch_seed_with_an_exact_header() {
        let bytes = profile::new(WORDS).unwrap().patch();
        let mut expected = [0; 76];
        expected[0] = 40;
        expected[2] = 4;
        expected[32] = 36;
        expected[40..44].copy_from_slice(b"UDK1");
        for (index, word) in WORDS.iter().enumerate() {
            expected[44 + index * 8..52 + index * 8].copy_from_slice(&word.to_le_bytes());
        }
        assert_eq!(bytes, expected);
        let mut seed: [u8; 36] = bytes[40..].try_into().unwrap();
        assert_eq!(profile::seed(&seed), WORDS);
        assert_eq!(profile::seed(&[0; 36]), [0; 4]);
        for i in 0..4 {
            seed[i] ^= 1;
            assert_eq!(profile::seed(&seed), [0; 4]);
            seed[i] ^= 1;
        }
        // A bad second desk must not allow a partial restore of the first.
        seed[35] |= 0x80;
        assert_eq!(profile::seed(&seed), [0; 4]);
    }

    #[test]
    fn desks_reject_invalid_bounds_and_reserved_bits_in_every_slot() {
        for index in 0..4 {
            for invalid in [
                card(7, 56, 235, 230),
                card(8, 55, 235, 230),
                card(8, 56, 234, 230),
                card(8, 56, 235, 229),
                card(782, 482, 235, 230),
                card(781, 483, 235, 230),
            ] {
                let mut words = WORDS;
                words[index] = (words[index] & !((1 << 40) - 1)) | invalid;
                assert!(profile::new(words).is_none());
            }
            for bit in (if index % 2 == 0 { 58 } else { 40 })..64 {
                let mut words = WORDS;
                words[index] |= 1 << bit;
                assert!(profile::new(words).is_none());
            }
        }
    }

    #[test]
    fn desks_validate_kinds_and_the_held_stage_for_each_desk() {
        for index in [0, 2] {
            for first in 0..4 {
                for second in 0..4 {
                    let mut words = WORDS;
                    words[index] = (words[index] & !(15 << 40)) | (first << 40) | (second << 42);
                    assert_eq!(profile::new(words).is_some(), first != second);
                }
            }
            for layout in 0..4 {
                for home in 0..2 {
                    for edge in 0..1024 {
                        let mut words = WORDS;
                        words[index] |= (layout << 44) | (home << 46) | (edge << 48);
                        let expected = match layout {
                            0 => edge == 0 && home == 0,
                            1 => edge >= 235 + 32 && 1024 - edge >= 235 + 32,
                            2 => edge - 64 >= 230 + 20 && 712 - edge >= 230 + 20,
                            _ => edge == 0,
                        };
                        assert_eq!(profile::new(words).is_some(), expected);
                    }
                }
            }
        }
    }
}
