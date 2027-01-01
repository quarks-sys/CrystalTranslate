//! Every language we can translate into, and what each service calls it.

pub struct Language {
    pub code: &'static str,
    pub label: &'static str,
    pub google: &'static str,
    pub bing: &'static str,
    pub deepl: &'static str,
    pub mymemory: &'static str,
    /// For AI models
    pub prompt: &'static str,
}

const fn language(
    code: &'static str,
    label: &'static str,
    services: [&'static str; 4],
    prompt: &'static str,
) -> Language {
    let [google, bing, deepl, mymemory] = services;
    Language { code, label, google, bing, deepl, mymemory, prompt }
}

/// The first entry is used for codes we do not know
pub const LANGUAGES: [Language; 15] = [
    language("zh-Hans", "简体中文", ["zh-CN", "zh-Hans", "ZH-HANS", "zh-CN"], "Simplified Chinese (简体中文)"),
    language("zh-TW", "繁体中文（台湾）", ["zh-TW", "zh-Hant", "ZH-HANT", "zh-TW"],
        "Traditional Chinese with Taiwan natural idioms (台灣正體中文，符合台灣慣用語)"),
    language("zh-HK", "繁体中文（香港）", ["zh-TW", "zh-Hant", "ZH-HANT", "zh-TW"],
        "Traditional Chinese with Hong Kong natural idioms (香港繁體中文)"),
    language("zh-Hant", "繁体中文", ["zh-TW", "zh-Hant", "ZH-HANT", "zh-TW"], "Traditional Chinese (繁體中文)"),
    language("en", "英文", ["en", "en", "EN-US", "en"], "English"),
    language("ja", "日文", ["ja", "ja", "JA", "ja"], "Japanese"),
    language("ko", "韩文", ["ko", "ko", "KO", "ko"], "Korean"),
    language("fr", "法文", ["fr", "fr", "FR", "fr"], "French"),
    language("de", "德文", ["de", "de", "DE", "de"], "German"),
    language("es", "西班牙文", ["es", "es", "ES", "es"], "Spanish"),
    language("pt", "葡萄牙文", ["pt", "pt", "PT-BR", "pt"], "Portuguese"),
    language("it", "意大利文", ["it", "it", "IT", "it"], "Italian"),
    language("ru", "俄文", ["ru", "ru", "RU", "ru"], "Russian"),
    language("vi", "越南文", ["vi", "vi", "VI", "vi"], "Vietnamese"),
    language("th", "泰文", ["th", "th", "TH", "th"], "Thai"),
];

pub fn find(code: &str) -> &'static Language {
    LANGUAGES.iter().find(|l| l.code == code).unwrap_or(&LANGUAGES[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_unique_and_unknown_ones_are_chinese() {
        for (i, l) in LANGUAGES.iter().enumerate() {
            assert!(LANGUAGES[i + 1..].iter().all(|other| other.code != l.code && other.label != l.label));
        }
        assert_eq!(find("ja").google, "ja");
        assert_eq!(find("xx").code, "zh-Hans");
    }
}
