use crate::config::RoutingConfig;
use crate::lang::DetectedLang;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetSpec {
    pub code: String,
    pub label: String,
}

impl TargetSpec {
    pub fn from_code(code: &str, trad_variant: &str) -> Self {
        let resolved = if code == "zh-Hant-auto" || code == "zh-Hant" {
            trad_variant
        } else {
            code
        };
        let label = match resolved {
            "en" => "英文",
            "zh-Hans" => "简体中文",
            "zh-TW" => "繁体中文 (台湾)",
            "zh-HK" => "繁体中文 (香港)",
            "zh-Hant" => "繁体中文",
            other => other,
        };
        Self {
            code: resolved.to_string(),
            label: label.to_string(),
        }
    }

    pub fn is_chinese(&self) -> bool {
        self.code.starts_with("zh")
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
            _ => vec![TargetSpec::from_code("en", trad)],
        },
        DetectedLang::En => vec![TargetSpec::from_code(&routing.english_target, trad)],
        DetectedLang::ZhHant => vec![TargetSpec::from_code(&routing.traditional_target, trad)],
        DetectedLang::Other => vec![TargetSpec::from_code(&routing.other_target, trad)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
