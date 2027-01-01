use super::explain::request_error;
use super::glossary::applies;
use super::online::{self, build_direct_http_client, build_http_client, OnlineOutput};
use crate::config::EnginesConfig;
use crate::lang::table;
use crate::storage::GlossaryItem;
use futures_util::StreamExt;
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamChunkEvent {
    pub request_id: String,
    pub engine_id: String,
    pub target_lang: String,
    pub full_text: String,
    pub done: bool,
}

fn style_instruction(style: &str) -> &'static str {
    match style {
        "academic" => "Use precise, formal academic terminology and concise scholarly phrasing.",
        "business" => "Use polished, courteous professional business phrasing.",
        "technical" => "Preserve software/engineering identifiers, code tokens, and standard technical terminology.",
        "taiwan_idiomatic" => "Prefer authentic Taiwan everyday phrasing and regional vocabulary where appropriate.",
        _ => "Keep the translation natural, accurate, and faithful to the original tone.",
    }
}

fn build_prompts(
    text: &str,
    target_code: &str,
    style: &str,
    custom_prompt: &str,
    model_name: &str,
    glossary: &[GlossaryItem],
) -> (String, String) {
    let target_desc = table::find(target_code).prompt;
    let mut glossary_lines = Vec::new();
    for g in glossary {
        if applies(g, target_code) && text.to_lowercase().contains(&g.source_term.trim().to_lowercase()) {
            glossary_lines.push(format!("- \"{}\" => \"{}\"", g.source_term, g.target_term));
        }
    }

    // Specialized concise prompt for HY-MT1.5 models
    if model_name.to_lowercase().contains("hy-mt") {
        let mut user = format!(
            "Translate the following segment into {target_desc}, without additional explanation:\n\n{text}"
        );
        if !glossary_lines.is_empty() {
            user = format!(
                "Use these exact terminology mappings:\n{}\n\n{}",
                glossary_lines.join("\n"),
                user
            );
        }
        return (String::new(), user);
    }

    let mut sys = if !custom_prompt.trim().is_empty() {
        // The same key translates both ways, so the language is never part of what the user wrote
        format!("{}\nTranslate into {target_desc}. Output only the translation.", custom_prompt.trim())
    } else {
        format!(
            "You are a professional translator. Translate the user's text directly into {target_desc}. {} Output ONLY the translation without explanations, quotes, or markdown wrappers.",
            style_instruction(style)
        )
    };

    if !glossary_lines.is_empty() {
        sys.push_str("\nMandatory glossary terms:\n");
        sys.push_str(&glossary_lines.join("\n"));
    }

    (sys, text.to_string())
}

pub struct ChatModel<'a> {
    /// "openai" or "ollama"
    pub engine_id: &'a str,
    pub base_url: &'a str,
    pub api_key: &'a str,
    pub model: &'a str,
    pub style: &'a str,
    pub custom_prompt: &'a str,
    pub temperature: f64,
    pub stream: bool,
}

const TRUNCATED: &str = "译文太长，被模型截断了，请少选一些文字再试";
const INTERRUPTED: &str = "译文没有传完，请再试一次";

/// Some models write down their thinking first. Only what follows is the translation.
fn without_thinking(text: &str) -> &str {
    let text = text.trim_start();
    if let Some(end) = text.rfind("</think>") {
        return text[end + "</think>".len()..].trim();
    }
    if text.starts_with("<think") || "<think".starts_with(text) { "" } else { text.trim() }
}

/// Splits a stream into lines. Works on bytes: a Chinese character can arrive in two halves.
#[derive(Default)]
struct Lines(Vec<u8>);

impl Lines {
    fn push(&mut self, bytes: &[u8]) -> Vec<String> {
        self.0.extend_from_slice(bytes);
        let Some(end) = self.0.iter().rposition(|&b| b == b'\n') else { return Vec::new() };
        let complete: Vec<u8> = self.0.drain(..=end).collect();
        String::from_utf8_lossy(&complete).lines().map(|l| l.trim().to_string()).collect()
    }

    /// The last line may end without a line break
    fn finish(&mut self) -> Vec<String> {
        self.push(b"\n")
    }
}

/// What one message of a service contains: new text, and why it stopped
struct Piece {
    text: String,
    finish: Option<String>,
}

fn chat_piece(json: &Value, field: &str) -> Piece {
    let choice = &json["choices"][0];
    Piece {
        text: choice[field]["content"].as_str().unwrap_or_default().into(),
        finish: choice["finish_reason"].as_str().map(Into::into),
    }
}

fn gemini_piece(json: &Value) -> Piece {
    let candidate = &json["candidates"][0];
    let parts = candidate["content"]["parts"].as_array().cloned().unwrap_or_default();
    Piece {
        // Models that think mark those parts
        text: parts.iter().filter(|p| p["thought"] != true).filter_map(|p| p["text"].as_str()).collect(),
        finish: candidate["finishReason"]
            .as_str()
            .or_else(|| json["promptFeedback"]["blockReason"].as_str())
            .map(Into::into),
    }
}

/// An incomplete answer must never replace the text of the user
fn check_finish(finish: Option<&str>) -> Result<(), String> {
    match finish {
        Some("length" | "MAX_TOKENS") => Err(TRUNCATED.into()),
        Some("SAFETY" | "PROHIBITED_CONTENT" | "BLOCKLIST" | "RECITATION" | "content_filter") => {
            Err("译文被模型的内容限制拦下了".into())
        }
        Some("error" | "insufficient_system_resource" | "OTHER") => Err(INTERRUPTED.into()),
        _ => Ok(()),
    }
}

/// Send a request and collect the answer, telling the pages about streamed text
struct Call<'a> {
    app: &'a AppHandle,
    request_id: &'a str,
    engine_id: &'a str,
    target_code: &'a str,
    label: String,
}

impl Call<'_> {
    fn emit(&self, full: &str, done: bool) {
        let event = StreamChunkEvent {
            request_id: self.request_id.into(),
            engine_id: self.engine_id.into(),
            target_lang: self.target_code.into(),
            full_text: full.into(),
            done,
        };
        let _ = self.app.emit("crystal://stream-chunk", event);
    }

    async fn run(
        &self,
        request: reqwest::RequestBuilder,
        stream: bool,
        read: impl Fn(&Value) -> Piece,
    ) -> Result<OnlineOutput, String> {
        let label = &self.label;
        let response = request.send().await.map_err(|e| request_error(label, e))?;
        if !response.status().is_success() {
            // The body can repeat the key or the text, so only the status is kept
            return Err(format!("{label} 返回 {}", response.status()));
        }

        let mut full = String::new();
        let mut finish = None;
        if stream {
            let mut complete = false;
            let mut lines = Lines::default();
            let mut bytes = response.bytes_stream();
            loop {
                let chunk = bytes.next().await.transpose().map_err(|e| request_error(label, e))?;
                let ready = match &chunk {
                    Some(chunk) => lines.push(chunk),
                    None => lines.finish(),
                };
                let before = full.len();
                for line in ready {
                    let Some(data) = line.strip_prefix("data:") else { continue };
                    complete |= data.trim() == "[DONE]";
                    if let Ok(json) = serde_json::from_str::<Value>(data.trim()) {
                        // A service that fails halfway says so here, after a successful status
                        if !json["error"].is_null() {
                            return Err(INTERRUPTED.into());
                        }
                        let piece = read(&json);
                        full.push_str(&piece.text);
                        finish = piece.finish.or(finish);
                    }
                }
                if full.len() > before {
                    self.emit(without_thinking(&full), false);
                }
                if chunk.is_none() {
                    break;
                }
            }
            if !complete && finish.is_none() {
                return Err(INTERRUPTED.into());
            }
        } else {
            let json: Value = response.json().await.map_err(|e| request_error(label, e))?;
            let piece = read(&json);
            (full, finish) = (piece.text, piece.finish);
        }

        let text = without_thinking(&full).to_string();
        if stream {
            self.emit(&text, true);
        }
        check_finish(finish.as_deref())?;
        if text.is_empty() {
            return Err(format!("{label} 返回内容为空"));
        }
        Ok(OnlineOutput {
            text,
            engine_label: label.clone(),
            phonetic: None,
            dict_entries: Vec::new(),
        })
    }
}

fn is_local(address: &str) -> bool {
    ["127.0.0.1", "localhost", "[::1]"].iter().any(|host| address.contains(host))
}

fn chat_endpoint(base: &str) -> String {
    let last = base.rsplit('/').next().unwrap_or_default();
    // Not every service uses v1: /api/paas/v4, /api/v3, /v1beta/openai
    let versioned = last == "openai"
        || last.strip_prefix('v').is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit()));
    if base.ends_with("/chat/completions") {
        base.to_string()
    } else if versioned {
        format!("{base}/chat/completions")
    } else {
        format!("{base}/v1/chat/completions")
    }
}

pub async fn translate_chat(
    app: &AppHandle,
    cfg: &EnginesConfig,
    request_id: &str,
    model: &ChatModel<'_>,
    text: &str,
    target_code: &str,
    glossary: &[GlossaryItem],
) -> Result<OnlineOutput, String> {
    let local = model.engine_id == "ollama";
    let base = model.base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err("请先填写模型服务的地址".into());
    }
    if !local && model.api_key.trim().is_empty() {
        return Err("请先填写 OpenAI 兼容 API Key".into());
    }
    // A model on this computer must not go through the proxy
    let client = if is_local(base) { build_direct_http_client(45)? } else { build_http_client(cfg, 45)? };
    let endpoint = chat_endpoint(base);
    let call = Call {
        app,
        request_id,
        engine_id: model.engine_id,
        target_code,
        label: if local { format!("本地 AI · {}", model.model) } else { format!("AI · {}", model.model) },
    };

    let ask = |part: &str, stream: bool, temperature: bool| {
        let (system, user) =
            build_prompts(part, target_code, model.style, model.custom_prompt, model.model, glossary);
        let mut messages = Vec::new();
        if !system.is_empty() {
            messages.push(serde_json::json!({ "role": "system", "content": system }));
        }
        messages.push(serde_json::json!({ "role": "user", "content": user }));
        let mut body = serde_json::json!({
            "model": model.model,
            "messages": messages,
            "stream": stream,
        });
        if temperature {
            body["temperature"] = model.temperature.into();
        }
        if local {
            body["reasoning_effort"] = "none".into(); // thinking only makes a translation slow
        }
        let mut request = client.post(&endpoint).json(&body);
        if !model.api_key.trim().is_empty() {
            request = request.bearer_auth(model.api_key.trim());
        }
        request
    };

    // Ollama silently drops the beginning of a text that exceeds its small default context
    if local && text.chars().count() > online::MAX_CHUNK_CHARS {
        let call = &call;
        let ask = &ask;
        return online::in_chunks(text, target_code, |part| async move {
            call.run(ask(part, false, true), false, |json| chat_piece(json, "message")).await
        })
        .await;
    }
    let field = if model.stream { "delta" } else { "message" };
    let send = |temperature| {
        call.run(ask(text, model.stream, temperature), model.stream, |json| chat_piece(json, field))
    };
    match send(true).await {
        // Models that think refuse a temperature
        Err(e) if !local && e.contains("返回 400") => send(false).await,
        answer => answer,
    }
}

pub async fn translate_gemini(
    app: &AppHandle,
    cfg: &EnginesConfig,
    request_id: &str,
    text: &str,
    target_code: &str,
    glossary: &[GlossaryItem],
) -> Result<OnlineOutput, String> {
    let api_key = cfg.gemini.api_key.trim();
    if api_key.is_empty() {
        return Err("请先填写 Google Gemini API Key".into());
    }
    let model = match cfg.gemini.model.trim() {
        "" => "gemini-2.5-flash",
        model => model,
    };
    let (system, user) = build_prompts(text, target_code, &cfg.gemini.style, "", model, glossary);
    let body = serde_json::json!({
        "systemInstruction": { "parts": [{ "text": system }] },
        "contents": [{ "role": "user", "parts": [{ "text": user }] }],
        "generationConfig": { "temperature": 0.2 }
    });
    let method = if cfg.gemini.stream { "streamGenerateContent?alt=sse" } else { "generateContent" };
    // The key goes into a header: addresses end up in logs and error messages
    let request = build_http_client(cfg, 45)?
        .post(format!("https://generativelanguage.googleapis.com/v1beta/models/{model}:{method}"))
        .header("x-goog-api-key", api_key)
        .json(&body);
    let call = Call {
        app,
        request_id,
        engine_id: "gemini",
        target_code,
        label: format!("Gemini · {model}"),
    };
    call.run(request, cfg.gemini.stream, gemini_piece).await
}

/// Names of the models that Ollama has, or None if it is not running
pub async fn ollama_models(endpoint: &str) -> Option<Vec<String>> {
    let base = match endpoint.trim().trim_end_matches('/').trim_end_matches("/v1") {
        "" => "http://127.0.0.1:11434",
        base => base,
    };
    let response = build_direct_http_client(3).ok()?.get(format!("{base}/api/tags")).send().await.ok()?;
    let json: Value = response.error_for_status().ok()?.json().await.ok()?;
    let models = json["models"].as_array().cloned().unwrap_or_default();
    Some(models.iter().filter_map(|m| m["name"].as_str().map(Into::into)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_split_between_packets_stay_whole() {
        let line = "data: {\"choices\":[{\"delta\":{\"content\":\"你好，世界\"}}]}\n";
        for cut in 1..line.len() {
            let mut lines = Lines::default();
            let mut all = lines.push(&line.as_bytes()[..cut]);
            all.extend(lines.push(&line.as_bytes()[cut..]));
            let json: Value = serde_json::from_str(all.concat().strip_prefix("data:").unwrap()).unwrap();
            assert_eq!(chat_piece(&json, "delta").text, "你好，世界", "cut at {cut}");
        }
        let mut lines = Lines::default();
        assert!(lines.push(b"data: end").is_empty());
        assert_eq!(lines.finish(), ["data: end"]);
    }

    #[test]
    fn thinking_is_not_part_of_the_translation() {
        assert_eq!(without_thinking("<think>hm\nhm</think>\n\nHello"), "Hello");
        assert_eq!(without_thinking("<think>still going"), "");
        assert_eq!(without_thinking("<th"), "");
        assert_eq!(without_thinking("I <think> so"), "I <think> so");
        assert_eq!(without_thinking(" Hello "), "Hello");
    }

    #[test]
    fn own_instructions_still_name_the_language() {
        let (system, user) = build_prompts("你好", "ja", "natural", "语气亲切", "m", &[]);
        assert!(system.starts_with("语气亲切") && system.contains("Japanese"));
        assert_eq!(user, "你好");
    }

    #[test]
    fn addresses_of_common_services() {
        for (base, path) in [
            ("https://api.deepseek.com", "/v1/chat/completions"),
            ("https://api.openai.com/v1", "/chat/completions"),
            ("https://open.bigmodel.cn/api/paas/v4", "/chat/completions"),
            ("https://ark.cn-beijing.volces.com/api/v3", "/chat/completions"),
            ("https://generativelanguage.googleapis.com/v1beta/openai", "/chat/completions"),
            ("https://example.com/v1/chat/completions", ""),
        ] {
            assert_eq!(chat_endpoint(base), format!("{base}{path}"));
        }
    }

    #[test]
    fn incomplete_answers_are_errors() {
        assert!(check_finish(Some("insufficient_system_resource")).is_err());
        let json = serde_json::json!({ "choices": [{ "message": { "content": "Hel" }, "finish_reason": "length" }] });
        assert!(check_finish(chat_piece(&json, "message").finish.as_deref()).is_err());
        assert!(check_finish(Some("stop")).is_ok() && check_finish(None).is_ok());
        let json = serde_json::json!({ "promptFeedback": { "blockReason": "SAFETY" } });
        assert!(check_finish(gemini_piece(&json).finish.as_deref()).is_err());
        let json = serde_json::json!({ "candidates": [{ "content": { "parts": [
            { "text": "hmm", "thought": true }, { "text": "Hel" }, { "text": "lo" }] }, "finishReason": "STOP" }] });
        assert_eq!(gemini_piece(&json).text, "Hello");
    }
}
