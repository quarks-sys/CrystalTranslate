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

/// Tier 0: Pure Rust offline Simplified <-> Traditional conversion (< 1ms)
pub fn convert_chinese(
    text: &str,
    target_code: &str,
    regional_idioms: bool,
    glossary: &[GlossaryItem],
) -> (String, &'static str) {
    let (variant, label) = match (target_code, regional_idioms) {
        ("zh-TW", true) => (Variant::ZhTW, "OpenCC 离线 · 台湾正体"),
        ("zh-HK", true) => (Variant::ZhHK, "OpenCC 离线 · 香港繁体"),
        ("zh-TW", false) | ("zh-HK", false) | ("zh-Hant", _) => {
            (Variant::ZhHant, "OpenCC 离线 · 通用繁体")
        }
        ("zh-Hans", true) => (Variant::ZhCN, "OpenCC 离线 · 大陆简体"),
        _ => (Variant::ZhHans, "OpenCC 离线 · 通用简体"),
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

    // Apply matching user glossary overrides
    for term in glossary {
        if term.source_term.is_empty() || term.target_term.is_empty() {
            continue;
        }
        let lang_ok = term.target_lang == "all"
            || term.target_lang == target_code
            || (term.target_lang == "zh-Hant" && target_code.starts_with("zh-"));
        if lang_ok && text.contains(&term.source_term) {
            let converted_src = zhconv(&term.source_term, variant);
            converted = converted.replace(&converted_src, &term.target_term);
            converted = converted.replace(&term.source_term, &term.target_term);
        }
    }

    (converted, label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_simplified_to_taiwan_idioms() {
        let (out, _) = convert_chinese("我用鼠标操作软件并升级内存", "zh-TW", true, &[]);
        assert!(out.contains("滑鼠"), "expected 滑鼠 in {out}");
        assert!(out.contains("軟體"), "expected 軟體 in {out}");
        assert!(out.contains("記憶體"), "expected 記憶體 in {out}");
    }

    #[test]
    fn converts_taiwan_to_mainland_simplified() {
        let (out, _) = convert_chinese("我用滑鼠操作軟體並升級記憶體", "zh-Hans", true, &[]);
        assert!(out.contains("鼠标"), "expected 鼠标 in {out}");
        assert!(out.contains("软件"), "expected 软件 in {out}");
        assert!(out.contains("内存"), "expected 内存 in {out}");
    }
}
