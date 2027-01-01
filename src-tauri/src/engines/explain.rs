//! Technical errors go to the log. People get one sentence that says what to do.

/// The address of a failed request can hold a key or the text being translated, so drop it.
pub fn request_error(what: &str, error: reqwest::Error) -> String {
    let kind = if error.is_timeout() {
        "timeout"
    } else if error.is_connect() {
        "connect"
    } else {
        "request"
    };
    format!("{what} [{kind}]: {}", error.without_url())
}

pub fn explain(engine_id: &str, error: &str) -> String {
    let has = |words: &[&str]| words.iter().any(|w| error.contains(w));
    // Our own messages already say what to do
    if error.starts_with("请") || error.starts_with("译文") {
        return error.to_string();
    }
    if engine_id == "ollama" {
        return if has(&["404"]) {
            "本地模型里没有这个模型，请到「高级设置 → 引擎与模型」重新选择".into()
        } else if has(&["[timeout]"]) {
            "本地模型太久没有回应，可能还在加载，请过一会儿再试".into()
        } else if !has(&["[connect]"]) {
            "本地模型出错了，可能是显存不够。请换小一点的模型，或换回在线翻译".into()
        } else {
            "本地模型没有运行。请先打开 Ollama，或到「高级设置 → 引擎与模型」换回在线翻译".into()
        };
    }
    if has(&["401", "403"]) {
        "密钥不对或没有权限，请到「高级设置 → 引擎与模型」检查".into()
    } else if has(&["404"]) {
        "找不到这个模型或地址，请到「高级设置 → 引擎与模型」检查".into()
    } else if has(&["429", "额度"]) && !has(&["[connect]", "[timeout]"]) {
        "翻译服务说请求太多了，请过几分钟再试".into()
    } else if has(&["[connect]", "[timeout]", "[request]"]) {
        "连不上翻译服务，请检查网络或代理后再试".into()
    } else {
        "翻译服务暂时出错，请过一会儿再试".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_to_do() {
        assert!(explain("google", "Google GTX 返回 429 Too Many Requests").contains("几分钟"));
        assert!(explain("auto_hybrid", "a [connect]: x | Google 返回 429").contains("网络"));
        assert!(explain("openai", "AI 返回 401 Unauthorized").contains("密钥"));
        assert!(explain("ollama", "本地 AI [connect]: refused").contains("Ollama"));
        assert!(explain("ollama", "本地 AI 返回 500 Internal Server Error").contains("显存"));
        assert_eq!(explain("gemini", "请先填写 Google Gemini API Key"), "请先填写 Google Gemini API Key");
    }

    #[tokio::test]
    async fn errors_never_contain_the_address() {
        let error = reqwest::Client::builder()
            .no_proxy()
            .build()
            .unwrap()
            .get("http://127.0.0.1:9/translate?q=秘密&key=my-key")
            .send()
            .await
            .unwrap_err();
        let text = request_error("测试", error);
        assert!(text.contains("[connect]"), "{text}");
        assert!(!text.contains("my-key") && !text.contains("translate") && !text.contains("%E7"), "{text}");
    }
}
