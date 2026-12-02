//! Case and accent insensitive comparison keys.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// The comparison key of a name: lowercase, accents removed, punctuation turned into single spaces.
///
/// `"Türkiye"`, `"TURKIYE"` and `"turkiye"` share one key, and so do `"İstanbul"`, `"Istanbul"` and `"istanbul"`.
/// Letters that do not decompose (`ß`, `ø`, `ł`, `æ`) are folded by a small table.
///
/// ```
/// assert_eq!(laravel_world::fold("  Çanakkale-Merkez "), "canakkale merkez");
/// assert_eq!(laravel_world::fold("Straße"), "strasse");
/// ```
#[must_use]
pub fn fold(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut pending_space = false;

    for ch in value.nfd() {
        if is_combining_mark(ch) {
            continue;
        }

        for lower in ch.to_lowercase() {
            if is_combining_mark(lower) {
                continue;
            }

            let replacement = match lower {
                'ß' => Some("ss"),
                'ø' => Some("o"),
                'ł' => Some("l"),
                'đ' | 'ð' => Some("d"),
                'æ' => Some("ae"),
                'œ' => Some("oe"),
                'þ' => Some("th"),
                'ı' => Some("i"),
                _ => None,
            };

            if let Some(text) = replacement {
                push_word(&mut out, &mut pending_space, text);
            } else if lower.is_alphanumeric() {
                push_word(&mut out, &mut pending_space, lower.encode_utf8(&mut [0; 4]));
            } else {
                pending_space = true;
            }
        }
    }

    out
}

fn push_word(out: &mut String, pending_space: &mut bool, text: &str) {
    if *pending_space && !out.is_empty() {
        out.push(' ');
    }

    *pending_space = false;
    out.push_str(text);
}

#[cfg(test)]
mod tests {
    use super::fold;

    #[test]
    fn folds_accents_case_and_punctuation() {
        assert_eq!(fold("Türkiye"), "turkiye");
        assert_eq!(fold("İstanbul"), "istanbul");
        assert_eq!(fold("ISPARTA"), "isparta");
        assert_eq!(fold("Kırıkkale"), "kirikkale");
        assert_eq!(fold("Côte d'Ivoire"), "cote d ivoire");
        assert_eq!(fold("Łódź"), "lodz");
        assert_eq!(fold("København"), "kobenhavn");
        assert_eq!(fold(""), "");
        assert_eq!(fold("---"), "");
    }

    #[test]
    fn keeps_non_latin_scripts() {
        assert_eq!(fold("Россия"), "россия");
        assert_eq!(fold("日本"), "日本");
    }
}
