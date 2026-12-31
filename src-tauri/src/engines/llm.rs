use crate::config::EnginesConfig;
use crate::engines::online::build_http_client;
use crate::storage::GlossaryItem;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Instant;
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamChunkEvent {
    pub request_id: String,
    pub engine_id: String,
    pub target_lang: String,
    pub delta: String,
    pub full_text: String,
    pub done: bool,
    pub latency_ms: Option<u64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecommendedModelInfo {
    pub id: String,
    pub name: String,
    pub size_label: String,
    pub vram_label: String,
    pub description: String,
    pub pull_command: String,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OllamaStatus {
    pub reachable: bool,
    pub endpoint: String,
    pub models: Vec<String>,
    pub recommended_models: Vec<RecommendedModelInfo>,
    pub error: Option<String>,
}

fn target_name_for_prompt(code: &str) -> &'static str {
    match code {
        "en" => "English",
        "zh-Hans" => "Simplified Chinese (简体中文)",
        "zh-TW" => "Traditional Chinese with Taiwan natural idioms (台灣正體中文，符合台灣慣用語)",
        "zh-HK" => "Traditional Chinese with Hong Kong natural idioms (香港繁體中文)",
        "zh-Hant" => "Traditional Chinese (繁體中文)",
        _ => "Simplified Chinese",
    }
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
    let target_desc = target_name_for_prompt(target_code);
    let mut glossary_lines = Vec::new();
    for g in glossary {
        if !g.source_term.is_empty() && !g.target_term.is_empty() && text.contains(&g.source_term) {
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
        custom_prompt.trim().to_string()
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

pub async fn translate_openai_compatible(
    app: &AppHandle,
    cfg: &EnginesConfig,
    request_id: &str,
    engine_id: &str,
    base_url: &str,
    api_key: &str,
    model: &str,
    style: &str,
    custom_prompt: &str,
    temperature: f64,
    stream: bool,
    text: &str,
    target_code: &str,
    glossary: &[GlossaryItem],
) -> Result<(String, String), String> {
    let is_ollama = engine_id == "ollama";
    let label = if is_ollama {
        format!("本地 AI · {model}")
    } else {
        format!("AI · {model}")
    };

    let clean_base = base_url.trim().trim_end_matches('/');
    if clean_base.is_empty() {
        return Err("未配置模型服务 Base URL".into());
    }
    if !is_ollama && api_key.trim().is_empty() {
        return Err("请先填写 OpenAI 兼容 API Key".into());
    }

    let endpoint = if clean_base.ends_with("/chat/completions") {
        clean_base.to_string()
    } else if clean_base.ends_with("/v1") {
        format!("{clean_base}/chat/completions")
    } else {
        format!("{clean_base}/v1/chat/completions")
    };

    // Never proxy loopback Ollama requests
    let client = if is_ollama
        && (clean_base.contains("127.0.0.1") || clean_base.contains("localhost"))
    {
        reqwest::Client::builder()
            .no_proxy()
            .timeout(std::time::Duration::from_secs(45))
            .build()
            .map_err(|e| e.to_string())?
    } else {
        build_http_client(cfg, 45)?
    };

    let (sys_prompt, user_prompt) =
        build_prompts(text, target_code, style, custom_prompt, model, glossary);

    let mut messages = Vec::new();
    if !sys_prompt.is_empty() {
        messages.push(serde_json::json!({ "role": "system", "content": sys_prompt }));
    }
    messages.push(serde_json::json!({ "role": "user", "content": user_prompt }));

    let body = serde_json::json!({
        "model": model,
        "messages": messages,
        "temperature": temperature,
        "stream": stream,
    });

    let mut req = client.post(&endpoint).json(&body);
    if !api_key.trim().is_empty() {
        req = req.bearer_auth(api_key.trim());
    }

    let started = Instant::now();
    let resp = req
        .send()
        .await
        .map_err(|e| format!("{label} 请求失败: {e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let err_body = resp.text().await.unwrap_or_default();
        let snippet: String = err_body.chars().take(180).collect();
        return Err(format!("{label} 返回 {status}: {snippet}"));
    }

    if !stream {
        let json: Value = resp
            .json()
            .await
            .map_err(|e| format!("解析 {label} 响应失败: {e}"))?;
        let out = json
            .get("choices")
            .and_then(|v| v.get(0))
            .and_then(|v| v.get("message"))
            .and_then(|v| v.get("content"))
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("{label} 返回内容为空"))?
            .trim()
            .to_string();
        return Ok((out, label));
    }

    // Real-time SSE stream parsing
    let mut full = String::new();
    let mut buf = String::new();
    let mut byte_stream = resp.bytes_stream();

    while let Some(chunk) = byte_stream.next().await {
        let bytes = chunk.map_err(|e| format!("{label} 流式读取中断: {e}"))?;
        let piece = String::from_utf8_lossy(&bytes);
        buf.push_str(&piece);

        while let Some(nl_pos) = buf.find('\n') {
            let line = buf[..nl_pos].trim().to_string();
            buf.drain(..=nl_pos);

            if !line.starts_with("data:") {
                continue;
            }
            let data = line.trim_start_matches("data:").trim();
            if data == "[DONE]" || data.is_empty() {
                continue;
            }
            if let Ok(parsed) = serde_json::from_str::<Value>(data) {
                if let Some(delta) = parsed
                    .get("choices")
                    .and_then(|v| v.get(0))
                    .and_then(|v| v.get("delta"))
                    .and_then(|v| v.get("content"))
                    .and_then(|v| v.as_str())
                {
                    if !delta.is_empty() {
                        full.push_str(delta);
                        let _ = app.emit(
                            "crystal://stream-chunk",
                            StreamChunkEvent {
                                request_id: request_id.to_string(),
                                engine_id: engine_id.to_string(),
                                target_lang: target_code.to_string(),
                                delta: delta.to_string(),
                                full_text: full.clone(),
                                done: false,
                                latency_ms: None,
                                error: None,
                            },
                        );
                    }
                }
            }
        }
    }

    let final_text = full.trim().to_string();
    let _ = app.emit(
        "crystal://stream-chunk",
        StreamChunkEvent {
            request_id: request_id.to_string(),
            engine_id: engine_id.to_string(),
            target_lang: target_code.to_string(),
            delta: String::new(),
            full_text: final_text.clone(),
            done: true,
            latency_ms: Some(started.elapsed().as_millis() as u64),
            error: None,
        },
    );

    if final_text.is_empty() {
        return Err(format!("{label} 流式返回为空"));
    }

    Ok((final_text, label))
}

pub async fn translate_gemini(
    app: &AppHandle,
    cfg: &EnginesConfig,
    request_id: &str,
    text: &str,
    target_code: &str,
    glossary: &[GlossaryItem],
) -> Result<(String, String), String> {
    let api_key = cfg.gemini.api_key.trim();
    if api_key.is_empty() {
        return Err("请先填写 Google Gemini API Key".into());
    }
    let model = if cfg.gemini.model.trim().is_empty() {
        "gemini-2.5-flash"
    } else {
        cfg.gemini.model.trim()
    };
    let label = format!("Gemini · {model}");
    let client = build_http_client(cfg, 45)?;
    let (sys_prompt, user_prompt) =
        build_prompts(text, target_code, &cfg.gemini.style, "", model, glossary);

    let body = serde_json::json!({
        "systemInstruction": {
            "parts": [{ "text": sys_prompt }]
        },
        "contents": [{
            "role": "user",
            "parts": [{ "text": user_prompt }]
        }],
        "generationConfig": {
            "temperature": 0.2
        }
    });

    let started = Instant::now();
    if !cfg.gemini.stream {
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent?key={api_key}"
        );
        let resp = client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("{label} 请求失败: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("{label} 返回状态码 {}", resp.status()));
        }
        let json: Value = resp.json().await.map_err(|e| e.to_string())?;
        let out = json
            .get("candidates")
            .and_then(|v| v.get(0))
            .and_then(|v| v.get("content"))
            .and_then(|v| v.get("parts"))
            .and_then(|v| v.get(0))
            .and_then(|v| v.get("text"))
            .and_then(|v| v.as_str())
            .ok_or("Gemini 返回内容为空")?
            .trim()
            .to_string();
        return Ok((out, label));
    }

    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{model}:streamGenerateContent?alt=sse&key={api_key}"
    );
    let resp = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("{label} 流式请求失败: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("{label} 返回状态码 {}", resp.status()));
    }

    let mut full = String::new();
    let mut buf = String::new();
    let mut stream = resp.bytes_stream();

    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| format!("{label} 流式中断: {e}"))?;
        buf.push_str(&String::from_utf8_lossy(&bytes));
        while let Some(pos) = buf.find('\n') {
            let line = buf[..pos].trim().to_string();
            buf.drain(..=pos);
            if !line.starts_with("data:") {
                continue;
            }
            let data = line.trim_start_matches("data:").trim();
            if let Ok(parsed) = serde_json::from_str::<Value>(data) {
                if let Some(delta) = parsed
                    .get("candidates")
                    .and_then(|v| v.get(0))
                    .and_then(|v| v.get("content"))
                    .and_then(|v| v.get("parts"))
                    .and_then(|v| v.get(0))
                    .and_then(|v| v.get("text"))
                    .and_then(|v| v.as_str())
                {
                    if !delta.is_empty() {
                        full.push_str(delta);
                        let _ = app.emit(
                            "crystal://stream-chunk",
                            StreamChunkEvent {
                                request_id: request_id.to_string(),
                                engine_id: "gemini".to_string(),
                                target_lang: target_code.to_string(),
                                delta: delta.to_string(),
                                full_text: full.clone(),
                                done: false,
                                latency_ms: None,
                                error: None,
                            },
                        );
                    }
                }
            }
        }
    }

    let final_text = full.trim().to_string();
    let _ = app.emit(
        "crystal://stream-chunk",
        StreamChunkEvent {
            request_id: request_id.to_string(),
            engine_id: "gemini".to_string(),
            target_lang: target_code.to_string(),
            delta: String::new(),
            full_text: final_text.clone(),
            done: true,
            latency_ms: Some(started.elapsed().as_millis() as u64),
            error: None,
        },
    );

    if final_text.is_empty() {
        return Err("Gemini 流式返回为空".into());
    }
    Ok((final_text, label))
}

pub async fn probe_ollama_status(endpoint: &str) -> OllamaStatus {
    let base = endpoint.trim().trim_end_matches('/');
    let base = if base.is_empty() {
        "http://127.0.0.1:11434"
    } else {
        base
    };

    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(std::time::Duration::from_secs(3))
        .build();

    let mut installed_models: Vec<String> = Vec::new();
    let mut reachable = false;
    let mut error: Option<String> = None;

    if let Ok(cli) = client {
        match cli.get(format!("{base}/api/tags")).send().await {
            Ok(resp) if resp.status().is_success() => {
                reachable = true;
                if let Ok(json) = resp.json::<Value>().await {
                    if let Some(arr) = json.get("models").and_then(|v| v.as_array()) {
                        for m in arr {
                            if let Some(name) = m.get("name").and_then(|v| v.as_str()) {
                                installed_models.push(name.to_string());
                            }
                        }
                    }
                }
            }
            Ok(resp) => {
                error = Some(format!("服务响应异常: HTTP {}", resp.status()));
            }
            Err(_) => {
                error = Some("未检测到正在运行的本地 Ollama 服务（可选组件，不影响免 Key 在线翻译与离线简繁）".into());
            }
        }
    }

    let has_model = |needle: &str| -> bool {
        let lower = needle.to_lowercase();
        installed_models
            .iter()
            .any(|m| m.to_lowercase().contains(&lower))
    };

    let recommended_models = vec![
        RecommendedModelInfo {
            id: "hy-mt1.5-1.8b".into(),
            name: "Tencent HY-MT1.5 1.8B".into(),
            size_label: "~1.13 GB (Q4_K_M)".into(),
            vram_label: "2 GB 显存即可流畅运行".into(),
            description: "腾讯专为机器翻译打造的前沿轻量模型，支持术语干预、毫秒首字响应，极适合常驻本地翻译。".into(),
            pull_command: "ollama run hf.co/mradermacher/HY-MT1.5-1.8B-GGUF:Q4_K_M".into(),
            installed: has_model("hy-mt1.5"),
        },
        RecommendedModelInfo {
            id: "translategemma:4b".into(),
            name: "Google TranslateGemma 4B".into(),
            size_label: "~3.3 GB".into(),
            vram_label: "6 GB 显存（RTX 2060 极佳）".into(),
            description: "Google 基于 Gemma 3 打造的 55 语种专业翻译模型，长难句语义与中英互译地道度极高。".into(),
            pull_command: "ollama pull translategemma:4b".into(),
            installed: has_model("translategemma"),
        },
        RecommendedModelInfo {
            id: "qwen3:4b".into(),
            name: "Alibaba Qwen3 4B".into(),
            size_label: "~2.6 GB".into(),
            vram_label: "4-6 GB 显存".into(),
            description: "通义千问新一代中英双语模型，兼顾繁简地区习惯与自然流畅润色。".into(),
            pull_command: "ollama pull qwen3:4b".into(),
            installed: has_model("qwen3:4b"),
        },
    ];

    OllamaStatus {
        reachable,
        endpoint: base.to_string(),
        models: installed_models,
        recommended_models,
        error,
    }
}
