use crate::config::RoutingConfig;
use crate::lang::{table, DetectedLang};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetSpec {
    pub code: String,
    pub label: String,
}

impl TargetSpec {
    pub fn from_code(code: &str, trad_variant: &str) -> Self {
        let resolved = if code == "zh-Hant" {
            trad_variant
        } else {
            code
        };
        Self {
            code: resolved.to_string(),
            label: table::find(resolved).label.to_string(),
        }
    }
}

/// Resolve one or two target languages based on detected source language,
/// user routing settings, and optional explicit override (e.g. popup toggle or secondary trigger key).
pub fn resolve_targets(
    detected: DetectedLang,
    routing: &RoutingConfig,
    target_override: Option<&str>,
) -> Vec<TargetSpec> {
    let trad = routing.traditional_variant.as_str();

    if let Some(ov) = target_override {
        if !ov.is_empty() && ov != "auto" {
            if ov == "both" {
                return vec![
                    TargetSpec::from_code("en", trad),
                    TargetSpec::from_code(trad, trad),
                ];
            }
            return vec![TargetSpec::from_code(ov, trad)];
        }
    }

    match detected {
        DetectedLang::ZhHans | DetectedLang::ZhNeutral => match routing.simplified_target.as_str() {
            "both" => vec![
                TargetSpec::from_code("en", trad),
                TargetSpec::from_code(trad, trad),
            ],
            "zh-Hant" | "zh-TW" | "zh-HK" => vec![TargetSpec::from_code(trad, trad)],
            "" => vec![TargetSpec::from_code("en", trad)],
            code => vec![TargetSpec::from_code(code, trad)],
        },
        DetectedLang::En | DetectedLang::Other => {
            vec![TargetSpec::from_code(&routing.english_target, trad)]
        }
        DetectedLang::ZhHant => vec![TargetSpec::from_code(&routing.traditional_target, trad)],
    }
}

/// Single target for in-place replacement: Chinese becomes the language chosen for it, and every
/// other language becomes Chinese, so the same key also leads back.
pub fn direct_target(detected: DetectedLang, routing: &RoutingConfig) -> String {
    let chosen = routing.simplified_target.as_str();
    match detected {
        DetectedLang::En | DetectedLang::Other => routing.english_target.clone(),
        DetectedLang::ZhHans | DetectedLang::ZhNeutral if chosen.starts_with("zh") => {
            routing.traditional_variant.clone()
        }
        _ if chosen.is_empty() || chosen == "both" || chosen.starts_with("zh") => "en".into(),
        _ => chosen.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_replacement_has_one_target() {
        let mut r = RoutingConfig::default();
        for lang in [DetectedLang::ZhHans, DetectedLang::ZhNeutral, DetectedLang::ZhHant] {
            assert_eq!(direct_target(lang, &r), "en");
        }
        for lang in [DetectedLang::En, DetectedLang::Other] {
            assert_eq!(direct_target(lang, &r), "zh-Hans");
        }
        r.simplified_target = "ja".into();
        for lang in [DetectedLang::ZhHans, DetectedLang::ZhHant] {
            assert_eq!(direct_target(lang, &r), "ja");
        }
        assert_eq!(resolve_targets(DetectedLang::ZhHans, &r, None)[0].label, "日文");
        r.simplified_target = "both".into();
        assert_eq!(direct_target(DetectedLang::ZhHans, &r), "en");
        r.simplified_target = "zh-Hant".into();
        assert_eq!(direct_target(DetectedLang::ZhHans, &r), "zh-TW");
    }

    #[test]
    fn routes_bidirectional_defaults() {
        let cfg = RoutingConfig::default();
        assert_eq!(
            resolve_targets(DetectedLang::ZhHans, &cfg, None)[0].code,
            "en"
        );
        assert_eq!(
            resolve_targets(DetectedLang::En, &cfg, None)[0].code,
            "zh-Hans"
        );
        assert_eq!(
            resolve_targets(DetectedLang::ZhHant, &cfg, None)[0].code,
            "zh-Hans"
        );
    }

    #[test]
    fn routes_dual_bilingual_mode() {
        let mut cfg = RoutingConfig::default();
        cfg.simplified_target = "both".into();
        cfg.traditional_variant = "zh-TW".into();
        let targets = resolve_targets(DetectedLang::ZhHans, &cfg, None);
        assert_eq!(targets.len(), 2);
        assert_eq!(targets[0].code, "en");
        assert_eq!(targets[1].code, "zh-TW");
    }
}
