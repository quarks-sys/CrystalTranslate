use super::glossary::applies;
use crate::storage::GlossaryItem;
use zhconv::{zhconv, Variant};

/// Curated high-frequency Mainland <-> Taiwan tech/daily phrasing pairs
/// complementing MediaWiki/OpenCC tables when regional_idioms is enabled.
const TW_IDIOM_PAIRS: &[(&str, &str)] = &[
    ("記憶體", "内存"),
    ("伺服器", "服务器"),
    ("資料庫", "数据库"),
    ("程式碼", "代码"),
    ("預設", "默认"),
    ("硬碟", "硬盘"),
    ("視窗", "窗口"),
    ("影片", "视频"),
    ("音訊", "音频"),
    ("演算法", "算法"),
    ("專案", "项目"),
    ("套件", "插件"),
    ("剪貼簿", "剪贴板"),
];

pub const LABEL: &str = "本机简繁转换";

/// Pure Rust offline Simplified <-> Traditional conversion (< 1ms)
pub fn convert_chinese(
    text: &str,
    target_code: &str,
    regional_idioms: bool,
    glossary: &[GlossaryItem],
) -> String {
    let variant = match (target_code, regional_idioms) {
        ("zh-TW", true) => Variant::ZhTW,
        ("zh-HK", true) => Variant::ZhHK,
        ("zh-TW" | "zh-HK" | "zh-Hant", _) => Variant::ZhHant,
        ("zh-Hans", true) => Variant::ZhCN,
        _ => Variant::ZhHans,
    };

    let mut prepared = text.to_string();
    if regional_idioms {
        if target_code == "zh-TW" {
            for &(tw, cn) in TW_IDIOM_PAIRS {
                if prepared.contains(cn) {
                    prepared = prepared.replace(cn, tw);
                }
            }
        } else if target_code == "zh-Hans" {
            for &(tw, cn) in TW_IDIOM_PAIRS {
                if prepared.contains(tw) {
                    prepared = prepared.replace(tw, cn);
                }
            }
        }
    }

    let mut converted = zhconv(&prepared, variant);

    // Terms win over the conversion, in whichever script they came out
    for term in glossary.iter().filter(|t| applies(t, target_code) && text.contains(&t.source_term)) {
        converted = converted.replace(&zhconv(&term.source_term, variant), &term.target_term);
        converted = converted.replace(&term.source_term, &term.target_term);
    }

    converted
}

/// Give a Traditional Chinese translation the words of the region. Terms are already in the text
/// and must come out exactly as the user wrote them.
pub fn localize(text: &str, target_code: &str, regional_idioms: bool, glossary: &[GlossaryItem]) -> String {
    let mut out = convert_chinese(text, target_code, regional_idioms, &[]);
    for term in glossary.iter().filter(|t| applies(t, target_code) && text.contains(t.target_term.trim())) {
        let wanted = term.target_term.trim();
        let changed = convert_chinese(wanted, target_code, regional_idioms, &[]);
        out = out.replace(&changed, wanted);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terms_survive_the_regional_conversion() {
        let term = GlossaryItem {
            id: "1".into(),
            source_term: "Kernel".into(),
            target_term: "内存核心".into(),
            target_lang: "all".into(),
            note: String::new(),
            created_at: 0,
        };
        assert_eq!(localize("内存核心和内存", "zh-TW", true, &[term]), "内存核心和記憶體");
    }

    #[test]
    fn converts_simplified_to_taiwan_idioms() {
        let out = convert_chinese("我用鼠标操作软件并升级内存", "zh-TW", true, &[]);
        assert!(out.contains("滑鼠"), "expected 滑鼠 in {out}");
        assert!(out.contains("軟體"), "expected 軟體 in {out}");
        assert!(out.contains("記憶體"), "expected 記憶體 in {out}");
    }

    #[test]
    fn converts_taiwan_to_mainland_simplified() {
        let out = convert_chinese("我用滑鼠操作軟體並升級記憶體", "zh-Hans", true, &[]);
        assert!(out.contains("鼠标"), "expected 鼠标 in {out}");
        assert!(out.contains("软件"), "expected 软件 in {out}");
        assert!(out.contains("内存"), "expected 内存 in {out}");
    }
}
