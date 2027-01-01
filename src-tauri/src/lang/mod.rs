pub mod router;
pub mod table;

use serde::{Deserialize, Serialize};
use zhconv::{zhconv, Variant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DetectedLang {
    #[serde(rename = "zh-Hans")]
    ZhHans,
    #[serde(rename = "zh-Hant")]
    ZhHant,
    #[serde(rename = "zh-Neutral")]
    ZhNeutral,
    #[serde(rename = "en")]
    En,
    #[serde(rename = "other")]
    Other,
}

impl DetectedLang {
    pub fn as_code(self) -> &'static str {
        match self {
            DetectedLang::ZhHans => "zh-Hans",
            DetectedLang::ZhHant => "zh-Hant",
            DetectedLang::ZhNeutral => "zh-Neutral",
            DetectedLang::En => "en",
            DetectedLang::Other => "other",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            DetectedLang::ZhHans => "简体中文",
            DetectedLang::ZhHant => "繁体中文",
            DetectedLang::ZhNeutral => "中文",
            DetectedLang::En => "英文",
            DetectedLang::Other => "外语",
        }
    }

    pub fn is_chinese(self) -> bool {
        matches!(
            self,
            DetectedLang::ZhHans | DetectedLang::ZhHant | DetectedLang::ZhNeutral
        )
    }
}

fn is_cjk(c: char) -> bool {
    matches!(
        c as u32,
        0x4E00..=0x9FFF
            | 0x3400..=0x4DBF
            | 0x20000..=0x2A6DF
            | 0xF900..=0xFAFF
    )
}

fn is_kana_or_hangul(c: char) -> bool {
    matches!(
        c as u32,
        0x3040..=0x309F | 0x30A0..=0x30FF | 0xAC00..=0xD7AF | 0x1100..=0x11FF
    )
}

/// Microsecond-level pure Rust language & Chinese script detector.
/// Uses Unicode script counts + zhconv differential fingerprinting to
/// accurately distinguish Simplified Chinese vs Traditional Chinese vs English.
pub fn detect_language(text: &str) -> DetectedLang {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return DetectedLang::Other;
    }

    let mut cjk_count = 0usize;
    let mut latin_count = 0usize;
    let mut kana_hangul_count = 0usize;
    let mut other_alpha_count = 0usize;
    let mut cjk_chars = String::new();

    for ch in trimmed.chars() {
        if is_cjk(ch) {
            cjk_count += 1;
            cjk_chars.push(ch);
        } else if is_kana_or_hangul(ch) {
            kana_hangul_count += 1;
        } else if ch.is_ascii_alphabetic() {
            latin_count += 1;
        } else if ch.is_alphabetic() {
            other_alpha_count += 1;
        }
    }

    // Japanese or Korean presence takes precedence over Kanji
    if kana_hangul_count > 0 && kana_hangul_count * 4 >= cjk_count.max(1) {
        return DetectedLang::Other;
    }

    // Predominantly Chinese (including mixed Chinese-English technical sentences)
    if cjk_count > 0 && (cjk_count * 3 >= latin_count || cjk_count >= 2) {
        let to_hans = zhconv(&cjk_chars, Variant::ZhHans);
        let to_hant = zhconv(&cjk_chars, Variant::ZhHant);

        let mut hant_markers = 0usize;
        let mut hans_markers = 0usize;

        for (orig, hans) in cjk_chars.chars().zip(to_hans.chars()) {
            if orig != hans {
                hant_markers += 1;
            }
        }
        for (orig, hant) in cjk_chars.chars().zip(to_hant.chars()) {
            if orig != hant {
                hans_markers += 1;
            }
        }

        if hant_markers > hans_markers {
            return DetectedLang::ZhHant;
        } else if hans_markers > hant_markers {
            return DetectedLang::ZhHans;
        } else {
            return DetectedLang::ZhNeutral;
        }
    }

    // English has hardly any accents. French, German, Vietnamese and so on have many.
    if latin_count > 0 && other_alpha_count * 25 < latin_count {
        return DetectedLang::En;
    }

    DetectedLang::Other
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_simplified_chinese() {
        assert_eq!(detect_language("简体中文与人工智能翻译"), DetectedLang::ZhHans);
        assert_eq!(detect_language("使用鼠标选取文字后自动翻译"), DetectedLang::ZhHans);
    }

    #[test]
    fn detects_traditional_chinese() {
        assert_eq!(detect_language("繁體中文與人工智慧翻譯"), DetectedLang::ZhHant);
        assert_eq!(detect_language("使用滑鼠選取文字後自動翻譯"), DetectedLang::ZhHant);
    }

    #[test]
    fn detects_neutral_chinese() {
        assert_eq!(detect_language("今日平安"), DetectedLang::ZhNeutral);
        assert_eq!(detect_language("人工智能"), DetectedLang::ZhNeutral);
    }

    #[test]
    fn detects_english() {
        assert_eq!(detect_language("Crystal Liquid Glass architecture"), DetectedLang::En);
        assert_eq!(detect_language("translate"), DetectedLang::En);
    }

    #[test]
    fn accents_mean_another_language() {
        assert_eq!(detect_language("We met at the café near the old station yesterday"), DetectedLang::En);
        assert_eq!(detect_language("Où est la bibliothèque, s'il vous plaît ?"), DetectedLang::Other);
        assert_eq!(detect_language("Tôi không hiểu câu này"), DetectedLang::Other);
    }

    #[test]
    fn detects_japanese_as_other() {
        assert_eq!(detect_language("こんにちは世界"), DetectedLang::Other);
    }
}
