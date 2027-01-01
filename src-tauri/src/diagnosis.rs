//! "I press the key and nothing happens": checks everything that can cause it and says in plain
//! words what to do. The report holds no translated text, so it can be passed on.

use crate::engines::{run_translation, Request};
use crate::{hook, system, AppState};
use serde::Serialize;
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub title: String,
    /// "ok", "warn" or "bad"
    pub status: &'static str,
    pub message: String,
}

fn check(title: &str, status: &'static str, message: impl Into<String>) -> Check {
    Check { title: title.into(), status, message: message.into() }
}

fn about_elevated(apps: &[system::RunningApp], we_are_elevated: bool) -> Check {
    const TITLE: &str = "管理员权限的软件";
    let names: Vec<&str> =
        apps.iter().filter(|a| a.elevated).map(|a| a.process_name.as_str()).take(6).collect();
    if we_are_elevated || names.is_empty() {
        return check(TITLE, "ok", "正在运行的软件里没有会挡住快捷键的");
    }
    check(
        TITLE,
        "warn",
        format!("这些软件用了管理员权限，Windows 不让我们在里面收到按键，按了不会有反应：{}", names.join("、")),
    )
}

fn about_exceptions(ignored: &[String], apps: &[system::RunningApp]) -> Check {
    const TITLE: &str = "不触发的软件";
    let running: Vec<&str> = apps
        .iter()
        .map(|a| a.process_name.as_str())
        .filter(|name| ignored.iter().any(|i| is_same_program(i, name)))
        .collect();
    if running.is_empty() {
        check(TITLE, "ok", "正在运行的软件都没有被排除")
    } else {
        check(TITLE, "warn", format!("你设置了在这些软件里不翻译：{}", running.join("、")))
    }
}

pub fn is_same_program(listed: &str, process_name: &str) -> bool {
    let (listed, name) = (listed.trim().to_lowercase(), process_name.to_lowercase());
    !listed.is_empty() && (listed == name || format!("{listed}.exe") == name)
}

pub async fn run(app: &AppHandle) -> Vec<Check> {
    let state = app.state::<AppState>();
    let cfg = state.config.read().clone();
    let mut checks = Vec::new();

    checks.push(if cfg.trigger.enabled {
        check("总开关", "ok", "已开启")
    } else {
        check("总开关", "bad", "划词翻译现在是暂停的，请到首页打开")
    });

    checks.push(if !hook::is_listening() {
        check("按键监听", "bad", "暂时收不到按键，半分钟内会自动恢复。如果一直这样，请退出后重新打开")
    } else if hook::recoveries() > 0 {
        check("按键监听", "ok", format!("正常（Windows 停掉过 {} 次，已自动恢复）", hook::recoveries()))
    } else {
        check("按键监听", "ok", "正常")
    });

    let taken = state.shortcut_problems.read().clone();
    checks.push(if taken.is_empty() {
        check("快捷键", "ok", "没有和其他软件冲突")
    } else {
        check("快捷键", "bad", format!("{} 被其他软件占用，请到「划词与语言」换一个", taken.join("、")))
    });

    let apps = tokio::task::spawn_blocking(system::running_apps).await.unwrap_or_default();
    checks.push(about_elevated(&apps, system::is_elevated()));
    checks.push(about_exceptions(&cfg.trigger.blacklist_processes, &apps));

    let request = Request {
        id: None,
        text: "你好",
        target: Some(if cfg.engines.primary_engine == "opencc" { "zh-TW" } else { "en" }),
        engine: None,
        source_app: "",
        record_history: false,
        compare: false,
        use_cache: false,
    };
    let answer = run_translation(app, &cfg, &state.storage, request).await;
    checks.push(match answer.results.first() {
        Some(r) if r.error.is_none() && r.latency_ms > 3000 => {
            check("翻译服务", "warn", format!("能用，但很慢，用了 {:.1} 秒", r.latency_ms as f64 / 1000.0))
        }
        Some(r) if r.error.is_none() => {
            check("翻译服务", "ok", format!("正常，用了 {:.1} 秒", r.latency_ms as f64 / 1000.0))
        }
        Some(r) => check("翻译服务", "bad", r.error.clone().unwrap_or_default()),
        None => check("翻译服务", "bad", "没有回应"),
    });
    checks
}

#[cfg(test)]
mod tests {
    use super::*;
    use system::RunningApp;

    fn app(name: &str, elevated: bool) -> RunningApp {
        RunningApp { process_name: name.into(), title: "t".into(), elevated }
    }

    #[test]
    fn names_programs_that_hide_their_keys() {
        let apps = [app("Word.exe", false), app("Taskmgr.exe", true)];
        let found = about_elevated(&apps, false);
        assert_eq!(found.status, "warn");
        assert!(found.message.contains("Taskmgr.exe") && !found.message.contains("Word"));
        assert_eq!(about_elevated(&apps, true).status, "ok");
    }

    #[test]
    fn names_excluded_programs_only_while_they_run() {
        let apps = [app("KeePass.exe", false)];
        assert_eq!(about_exceptions(&["keepass".into()], &apps).status, "warn");
        assert_eq!(about_exceptions(&["mstsc.exe".into(), " ".into()], &apps).status, "ok");
    }
}
