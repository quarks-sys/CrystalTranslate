//! Terms the user wants translated in a fixed way. They are put into the text before it is
//! translated: services keep a name that is already in the target language, while looking for the
//! original word in the translation finds nothing.

use crate::storage::GlossaryItem;

pub fn applies(term: &GlossaryItem, target_code: &str) -> bool {
    !term.source_term.trim().is_empty()
        && !term.target_term.trim().is_empty()
        && (term.target_lang == "all"
            || term.target_lang == target_code
            || (matches!(term.target_lang.as_str(), "zh-Hant" | "zh-TW") && is_traditional(target_code)))
}

fn is_traditional(code: &str) -> bool {
    matches!(code, "zh-TW" | "zh-HK" | "zh-Hant")
}

/// Whether `text` starts with `term`, ignoring the case of ASCII letters. Returns the length in `text`.
fn starts_with_term(text: &str, term: &str) -> Option<usize> {
    let head = text.get(..term.len())?;
    head.eq_ignore_ascii_case(term).then_some(term.len())
}

/// Latin words must match as a whole: "AI" is not part of "MAIN"
fn is_word(c: char) -> bool {
    c.is_alphanumeric() && (c as u32) < 0x2E80
}

/// Replace every term in one pass, longer terms first, so replaced text is never replaced again.
pub fn apply(text: &str, target_code: &str, glossary: &[GlossaryItem]) -> String {
    let mut terms: Vec<&GlossaryItem> = glossary.iter().filter(|t| applies(t, target_code)).collect();
    if terms.is_empty() {
        return text.to_string();
    }
    terms.sort_by_key(|t| std::cmp::Reverse(t.source_term.trim().len()));

    let mut out = String::with_capacity(text.len());
    let mut before: Option<char> = None;
    let mut rest = text;
    'text: while let Some(c) = rest.chars().next() {
        for term in &terms {
            let source = term.source_term.trim();
            let Some(len) = starts_with_term(rest, source) else { continue };
            let after = rest[len..].chars().next();
            let (first, last) = (source.chars().next(), source.chars().next_back());
            let cut_before = first.is_some_and(is_word) && before.is_some_and(is_word);
            let cut_after = last.is_some_and(is_word) && after.is_some_and(is_word);
            if cut_before || cut_after {
                continue;
            }
            out.push_str(term.target_term.trim());
            before = last;
            rest = &rest[len..];
            continue 'text;
        }
        out.push(c);
        before = Some(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn term(source: &str, target: &str, lang: &str) -> GlossaryItem {
        GlossaryItem {
            id: source.into(),
            source_term: source.into(),
            target_term: target.into(),
            target_lang: lang.into(),
            note: String::new(),
            created_at: 0,
        }
    }

    #[test]
    fn replaces_terms_before_translation() {
        let terms = [term("液态玻璃", "Liquid Glass", "all"), term("玻璃", "glass", "en")];
        assert_eq!(apply("液态玻璃和玻璃", "en", &terms), "Liquid Glass和glass");
        assert_eq!(apply("玻璃", "ja", &terms), "玻璃", "only for English");
    }

    #[test]
    fn latin_terms_match_whole_words_only() {
        let terms = [term("AI", "人工智能", "all"), term("main", "主要", "all")];
        assert_eq!(apply("MAIN ai, AI工具 maintain", "zh-Hans", &terms), "主要 人工智能, 人工智能工具 maintain");
    }

    #[test]
    fn replaced_text_is_not_replaced_again() {
        let terms = [term("苹果", "Apple 梨", "all"), term("梨", "pear", "all")];
        assert_eq!(apply("苹果梨", "en", &terms), "Apple 梨pear");
        assert_eq!(apply("😀é苹果", "en", &terms), "😀éApple 梨");
    }

    #[test]
    fn taiwan_terms_cover_all_traditional_targets() {
        assert!(applies(&term("a", "b", "zh-TW"), "zh-HK"));
        assert!(!applies(&term("a", "b", "zh-TW"), "zh-Hans"));
        assert!(!applies(&term(" ", "b", "all"), "en"));
    }
}
