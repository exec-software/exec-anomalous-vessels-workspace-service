//! Private Canvas profile preface for the next Uniscreen frame.

#[allow(non_camel_case_types)]
pub struct profile(u32);

impl profile {
    pub fn new(value: i64) -> Option<Self> {
        let word = u32::try_from(value).ok()?;
        let source = (word >> 12) & 3;
        let palette = (word >> 10) & 3;
        if word >> 16 != 0x4341 || word & 1 != 0 || source == 3 || palette == 3 {
            return None;
        }
        Some(Self(word))
    }

    pub fn patch(self) -> [u8; 49] {
        // The display channel requires whole RGB triples. The ninth byte stays zero.
        let mut bytes = [0; 49];
        bytes[0..2].copy_from_slice(&40_u16.to_le_bytes());
        bytes[2..4].copy_from_slice(&3_u16.to_le_bytes());
        bytes[32..36].copy_from_slice(&9_u32.to_le_bytes());
        bytes[40..44].copy_from_slice(b"UCAP");
        bytes[44..48].copy_from_slice(&self.0.to_le_bytes());
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::profile;

    #[test]
    fn canvas_profile_rejects_truncation_and_wrong_tags() {
        for value in [0, -1, -0xbcbe_0000, 0x1_4341_0000, 0x4340_0000, 0x4342_0000] {
            assert!(profile::new(value).is_none());
        }
    }

    #[test]
    fn canvas_profile_accepts_only_canonical_fields() {
        for fields in 0..=0xffff {
            let valid = fields & 1 == 0 && fields & 0x3000 != 0x3000 && fields & 0xc00 != 0xc00;
            assert_eq!(profile::new(0x4341_0000 | fields).is_some(), valid);
        }
    }

    #[test]
    fn canvas_profile_preface_is_exactly_one_private_patch() {
        let bytes = profile::new(0x4341_ebfe).unwrap().patch();
        let mut expected = [0; 49];
        expected[0] = 40;
        expected[2] = 3;
        expected[32] = 9;
        expected[40..48].copy_from_slice(b"UCAP\xfe\xebAC");
        assert_eq!(bytes, expected);
    }
}
