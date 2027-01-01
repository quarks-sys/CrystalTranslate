//! Looks for a newer version, only when the user asks. It never downloads anything by itself.

use crate::config::EnginesConfig;
use crate::engines::{explain::request_error, online::build_http_client};
use serde::Serialize;
use serde_json::Value;

const RELEASES: &str = "https://api.github.com/repos/quarks-sys/CrystalTranslate/releases?per_page=20";
pub const DOWNLOAD_PAGE: &str = "https://github.com/quarks-sys/CrystalTranslate/releases";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current: String,
    /// None if this is the newest version
    pub newer: Option<String>,
    /// The newer version is still being tested
    pub prerelease: bool,
}

/// "v1.2.3" as numbers, so that 1.10 is newer than 1.9
fn parse_version(text: &str) -> Option<[u32; 3]> {
    let core = text.trim().trim_start_matches(['v', 'V']).split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|p| p.parse().ok());
    let version = [parts.next()??, parts.next().unwrap_or(Some(0))?, parts.next().unwrap_or(Some(0))?];
    parts.next().is_none().then_some(version)
}

/// The newest finished version if there is one, else the newest test version
fn find_newer(current: &str, releases: &Value) -> Option<(String, bool)> {
    let current = parse_version(current)?;
    let mut newer: Vec<(bool, [u32; 3], String)> = releases
        .as_array()?
        .iter()
        .filter(|r| r["draft"] != true)
        .filter_map(|r| {
            let tag = r["tag_name"].as_str()?;
            let version = parse_version(tag).filter(|v| *v > current)?;
            Some((r["prerelease"] != true, version, tag.trim_start_matches('v').to_string()))
        })
        .collect();
    newer.sort();
    newer.pop().map(|(finished, _, name)| (name, !finished))
}

pub async fn check(cfg: &EnginesConfig, current: &str) -> Result<UpdateInfo, String> {
    let failed = |e: String| {
        eprintln!("[update] {e}");
        "连不上 GitHub，请检查网络或代理后再试".to_string()
    };
    let response = build_http_client(cfg, 10)?
        .get(RELEASES)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "CrystalTranslate")
        .send()
        .await
        .map_err(|e| failed(request_error("检查更新", e)))?;
    if !response.status().is_success() {
        return Err(failed(format!("检查更新返回 {}", response.status())));
    }
    let releases: Value = response.json().await.map_err(|e| failed(request_error("检查更新", e)))?;
    let newer = find_newer(current, &releases);
    Ok(UpdateInfo {
        current: current.to_string(),
        prerelease: newer.as_ref().is_some_and(|n| n.1),
        newer: newer.map(|n| n.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_as_numbers() {
        assert!(parse_version("v1.10.0") > parse_version("1.9.9"));
        assert_eq!(parse_version("1.2"), Some([1, 2, 0]));
        assert_eq!(parse_version("v1.2.3-beta"), Some([1, 2, 3]));
        for bad in ["", "abc", "1.x", "1.2.3.4"] {
            assert_eq!(parse_version(bad), None, "{bad}");
        }
    }

    #[test]
    fn prefers_finished_versions() {
        let releases = serde_json::json!([
            { "tag_name": "v1.3.0", "prerelease": true, "draft": false },
            { "tag_name": "v9.0.0", "prerelease": false, "draft": true },
            { "tag_name": "v1.2.0", "prerelease": false, "draft": false },
            { "tag_name": "v1.1.2", "prerelease": true, "draft": false },
        ]);
        assert_eq!(find_newer("1.1.2", &releases), Some(("1.2.0".into(), false)));
        assert_eq!(find_newer("1.2.0", &releases), Some(("1.3.0".into(), true)));
        assert_eq!(find_newer("1.3.0", &releases), None);
    }
}
