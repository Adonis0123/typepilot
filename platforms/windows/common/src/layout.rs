//! A keyboard layout's low word is a language, not a unique input source.
//! Never choose an arbitrary profile when reading a background window.
pub const IME_CMODE_NATIVE: isize = 0x0001;
pub const IME_CMODE_SYMBOL: isize = 0x0400;
const MICROSOFT_PINYIN: &str =
    "tsf:0804:{81D4E9C9-1D3B-41BC-9E6C-4B40BF79E35E}:{FA550B04-5AD7-411F-A5AC-CA038EC515D7}";

pub fn is_microsoft_pinyin(id: &str) -> bool {
    id.eq_ignore_ascii_case(MICROSOFT_PINYIN)
}

// Microsoft Pinyin accepts 0x400 momentarily, then restores 0x401.
// Its Latin mode clears the symbol bit too. Preserve unrelated preferences.
pub fn conversion_mode(source: &str, current: isize, native: bool) -> isize {
    let mask = if is_microsoft_pinyin(source) {
        IME_CMODE_NATIVE | IME_CMODE_SYMBOL
    } else {
        IME_CMODE_NATIVE
    };
    if native {
        current | mask
    } else {
        current & !mask
    }
}

#[derive(Clone, Debug)]
pub struct EnabledTip {
    pub id: String,
    pub langid: u16,
    pub hkl_sub: isize,
    #[cfg_attr(not(windows), allow(dead_code))]
    pub desc: String,
}

pub fn source_for(hkl: isize, tips: &[EnabledTip], layouts: &[(u32, u16)]) -> Option<String> {
    let lang = hkl as u16;
    let mut matching = tips.iter().filter(|t| t.langid == lang);
    let mut exact = matching.clone().filter(|t| t.hkl_sub == hkl && hkl != 0);
    if let Some(tip) = exact.next() {
        return exact.next().is_none().then(|| tip.id.clone());
    }
    let key = hkl as u32;
    let layout = || format!("hkl:{key:08X}");
    if layouts.iter().any(|(k, _)| *k == key) {
        return Some(layout());
    }
    let Some(candidate) = matching.next() else {
        return Some(layout());
    };
    if matching.next().is_none() && candidate.hkl_sub == 0 {
        Some(candidate.id.clone())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinyin_requires_a_stable_pair_of_flags_without_touching_other_profiles() {
        assert_eq!(conversion_mode(MICROSOFT_PINYIN, 0x401, false), 0);
        assert_eq!(conversion_mode(MICROSOFT_PINYIN, 0, true), 0x401);
        assert_eq!(
            conversion_mode(&MICROSOFT_PINYIN.to_lowercase(), 0x409, false),
            8
        );
        assert_eq!(conversion_mode("other", 0x401, false), 0x400);
        assert_eq!(conversion_mode("other", 8, true), 9);
    }
    fn tip(id: &str, hkl: isize) -> EnabledTip {
        EnabledTip {
            id: id.into(),
            langid: 0x804,
            hkl_sub: hkl,
            desc: id.into(),
        }
    }

    #[test]
    fn ambiguous_departures_are_not_attributed_to_the_first_tip() {
        let hkl = 0x08040804;
        let tips = [tip("pinyin", 0), tip("other", 0)];
        assert_eq!(source_for(hkl, &tips, &[]), None);
        assert_eq!(source_for(hkl, &tips[..1], &[]).as_deref(), Some("pinyin"));
        let mapped = [tip("pinyin", 0), tip("other", hkl)];
        assert_eq!(source_for(hkl, &mapped, &[]).as_deref(), Some("other"));
        let same = [tip("pinyin", hkl), tip("other", hkl)];
        assert_eq!(source_for(hkl, &same, &[]), None);
    }

    #[test]
    fn physical_keyboards_keep_the_full_layout_identifier() {
        let tips = [tip("tip", 0)];
        assert_eq!(
            source_for(0x04090409, &tips, &[]).as_deref(),
            Some("hkl:04090409")
        );
        assert_eq!(
            source_for(0x08040804, &tips, &[(0x08040804, 0x804)]).as_deref(),
            Some("hkl:08040804")
        );
    }
}
