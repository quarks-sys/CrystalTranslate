pub mod llm;
pub mod online;
pub mod opencc;

use crate::config::AppConfig;
use crate::lang::{detect_language, router::resolve_targets, DetectedLang};
use crate::storage::{CachedTranslation, GlossaryItem, Storage};
use serde::{Deserialize, Serialize};
use std::time::Instant;
use tauri::AppHandle;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DictEntry {
    pub pos: String,
    pub terms: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineResult {
    pub engine_id: String,
    pub engine_label: String,
    pub target_lang: String,
    pub target_label: String,
    pub translated_text: String,
    pub phonetic: Option<String>,
    pub dict_entries: Vec<DictEntry>,
    pub latency_ms: u64,
    pub from_cache: bool,
    pub streaming: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslationResponse {
    pub request_id: String,
    pub source_text: String,
    pub detected_lang: DetectedLang,
    pub detected_label: String,
    pub results: Vec<EngineResult>,
    pub history_id: Option<String>,
    pub timestamp: i64,
}

async fn execute_single_engine(
    app: &AppHandle,
    cfg: &AppConfig,
    storage: &Storage,
    request_id: &str,
    engine_id: &str,
    text: &str,
    detected: DetectedLang,
    target_code: &str,
    target_label: &str,
    glossary: &[GlossaryItem],
) -> EngineResult {
    let started = Instant::now();

    // Fast path: Chinese <-> Chinese offline OpenCC (< 1ms)
    let is_zh_to_zh = detected.is_chinese() && target_code.starts_with("zh");
    if engine_id == "opencc"
        || (is_zh_to_zh && cfg.routing.use_opencc_for_chinese_conversion && engine_id == "auto_hybrid")
    {
        let (converted, label) = opencc::convert_chinese(
            text,
            target_code,
            cfg.routing.opencc_regional_idioms,
            glossary,
        );
        return EngineResult {
            engine_id: "opencc".into(),
            engine_label: label.into(),
            target_lang: target_code.into(),
            target_label: target_label.into(),
            translated_text: converted,
            phonetic: None,
            dict_entries: Vec::new(),
            latency_ms: started.elapsed().as_millis() as u64,
            from_cache: false,
            streaming: false,
            error: None,
        };
    }

    // Check LRU cache (0ms hit)
    let cache_key = format!("{}::{}::{}", engine_id, target_code, text);
    if let Some(hit) = storage.cache_get(&cache_key) {
        let dict_entries = hit
            .dict_json
            .as_deref()
            .and_then(|s| serde_json::from_str::<Vec<DictEntry>>(s).ok())
            .unwrap_or_default();
        return EngineResult {
            engine_id: engine_id.into(),
            engine_label: format!("{} · 缓存", hit.engine_label),
            target_lang: target_code.into(),
            target_label: target_label.into(),
            translated_text: hit.translated_text,
            phonetic: hit.phonetic,
            dict_entries,
            latency_ms: 0,
            from_cache: true,
            streaming: false,
            error: None,
        };
    }

    let result: Result<(String, String, Option<String>, Vec<DictEntry>), String> = match engine_id {
        "auto_hybrid" => {
            // Smart multi-channel failover:
            // - With active proxy: Google (GTX -> clients5) -> Bing CN (direct LLM NMT) -> MyMemory (direct)
            // - Without proxy (direct China/LAN): Bing CN (direct LLM NMT) -> Google (GTX -> clients5) -> MyMemory (direct)
            let client_res = online::build_http_client(&cfg.engines, 7);
            let proxy_on = online::has_active_proxy(&cfg.engines);
            let mut errors: Vec<String> = Vec::new();
            let mut outcome: Option<online::OnlineOutput> = None;

            if proxy_on {
                if let Ok(ref client) = client_res {
                    match online::translate_google(client, text, target_code).await {
                        Ok(out) => outcome = Some(out),
                        Err(e) => errors.push(e),
                    }
                    if outcome.is_none() {
                        match online::translate_bing(client, &cfg.engines, text, target_code).await {
                            Ok(mut out) => {
                                out.engine_label = format!("{} (自动切换)", out.engine_label);
                                outcome = Some(out);
                            }
                            Err(e) => errors.push(e),
                        }
                    }
                }
            } else {
                if let Ok(ref client) = client_res {
                    match online::translate_bing(client, &cfg.engines, text, target_code).await {
                        Ok(out) => outcome = Some(out),
                        Err(e) => errors.push(e),
                    }
                    if outcome.is_none() {
                        match online::translate_google(client, text, target_code).await {
                            Ok(mut out) => {
                                out.engine_label = format!("{} (自动切换)", out.engine_label);
                                outcome = Some(out);
                            }
                            Err(e) => errors.push(e),
                        }
                    }
                }
            }

            if outcome.is_none() {
                match online::translate_mymemory(text, detected.as_code(), target_code).await {
                    Ok(mut out) => {
                        out.engine_label = format!("{} (备用通道)", out.engine_label);
                        outcome = Some(out);
                    }
                    Err(e) => errors.push(e),
                }
            }

            match outcome {
                Some(out) => {
                    let final_txt = postprocess_chinese_variant(
                        &out.text,
                        target_code,
                        cfg.routing.opencc_regional_idioms,
                        glossary,
                    );
                    Ok((final_txt, out.engine_label, out.phonetic, out.dict_entries))
                }
                None => Err(format!("全部在线通道暂不可用：{}", errors.join(" | "))),
            }
        }
        "google" => match online::build_http_client(&cfg.engines, 8) {
            Ok(client) => match online::translate_google(&client, text, target_code).await {
                Ok(out) => {
                    let final_txt = postprocess_chinese_variant(
                        &out.text,
                        target_code,
                        cfg.routing.opencc_regional_idioms,
                        glossary,
                    );
                    Ok((final_txt, out.engine_label, out.phonetic, out.dict_entries))
                }
                Err(google_err) => {
                    if cfg.engines.enable_failover {
                        match online::translate_bing(&client, &cfg.engines, text, target_code).await {
                            Ok(out) => {
                                let final_txt = postprocess_chinese_variant(
                                    &out.text,
                                    target_code,
                                    cfg.routing.opencc_regional_idioms,
                                    glossary,
                                );
                                Ok((
                                    final_txt,
                                    format!("{} (容错接管)", out.engine_label),
                                    out.phonetic,
                                    out.dict_entries,
                                ))
                            }
                            Err(bing_err) => Err(format!("{google_err} | 必应备线：{bing_err}")),
                        }
                    } else {
                        Err(google_err)
                    }
                }
            },
            Err(e) => Err(e),
        },
        "bing" => match online::build_http_client(&cfg.engines, 8) {
            Ok(client) => match online::translate_bing(&client, &cfg.engines, text, target_code).await {
                Ok(out) => {
                    let final_txt = postprocess_chinese_variant(
                        &out.text,
                        target_code,
                        cfg.routing.opencc_regional_idioms,
                        glossary,
                    );
                    Ok((final_txt, out.engine_label, out.phonetic, out.dict_entries))
                }
                Err(e) => Err(e),
            },
            Err(e) => Err(e),
        },
        "deepl" => match online::build_http_client(&cfg.engines, 10) {
            Ok(client) => match online::translate_deepl(&client, &cfg.engines, text, target_code).await {
                Ok(out) => Ok((out.text, out.engine_label, out.phonetic, out.dict_entries)),
                Err(e) => Err(e),
            },
            Err(e) => Err(e),
        },
        "openai" => {
            let o = &cfg.engines.openai;
            llm::translate_openai_compatible(
                app,
                &cfg.engines,
                request_id,
                "openai",
                &o.base_url,
                &o.api_key,
                &o.model,
                &o.style,
                &o.custom_prompt,
                o.temperature,
                o.stream,
                text,
                target_code,
                glossary,
            )
            .await
            .map(|(t, l)| (t, l, None, Vec::new()))
        }
        "gemini" => llm::translate_gemini(app, &cfg.engines, request_id, text, target_code, glossary)
            .await
            .map(|(t, l)| (t, l, None, Vec::new())),
        "ollama" => {
            let ol = &cfg.engines.ollama;
            llm::translate_openai_compatible(
                app,
                &cfg.engines,
                request_id,
                "ollama",
                &ol.endpoint,
                "",
                &ol.model,
                &ol.style,
                "",
                0.15,
                ol.stream,
                text,
                target_code,
                glossary,
            )
            .await
            .map(|(t, l)| (t, l, None, Vec::new()))
        }
        _ => Err(format!("未知翻译引擎: {engine_id}")),
    };

    let elapsed = started.elapsed().as_millis() as u64;
    match result {
        Ok((translated_text, engine_label, phonetic, dict_entries)) => {
            let dict_json = if dict_entries.is_empty() {
                None
            } else {
                serde_json::to_string(&dict_entries).ok()
            };
            storage.cache_put(
                cache_key,
                CachedTranslation {
                    translated_text: translated_text.clone(),
                    engine_label: engine_label.clone(),
                    phonetic: phonetic.clone(),
                    dict_json,
                },
            );
            EngineResult {
                engine_id: engine_id.into(),
                engine_label,
                target_lang: target_code.into(),
                target_label: target_label.into(),
                translated_text,
                phonetic,
                dict_entries,
                latency_ms: elapsed,
                from_cache: false,
                streaming: false,
                error: None,
            }
        }
        Err(err) => EngineResult {
            engine_id: engine_id.into(),
            engine_label: engine_id.into(),
            target_lang: target_code.into(),
            target_label: target_label.into(),
            translated_text: String::new(),
            phonetic: None,
            dict_entries: Vec::new(),
            latency_ms: elapsed,
            from_cache: false,
            streaming: false,
            error: Some(err),
        },
    }
}

fn postprocess_chinese_variant(
    text: &str,
    target_code: &str,
    regional_idioms: bool,
    glossary: &[GlossaryItem],
) -> String {
    if target_code == "zh-TW" || target_code == "zh-HK" {
        let (conv, _) = opencc::convert_chinese(text, target_code, regional_idioms, glossary);
        return conv;
    }
    let mut out = text.to_string();
    for term in glossary {
        if !term.source_term.is_empty()
            && !term.target_term.is_empty()
            && (term.target_lang == "all" || term.target_lang == target_code)
        {
            out = out.replace(&term.source_term, &term.target_term);
        }
    }
    out
}

pub async fn run_translation(
    app: &AppHandle,
    cfg: &AppConfig,
    storage: &Storage,
    request_id: Option<String>,
    text: &str,
    target_override: Option<&str>,
    engine_override: Option<&str>,
    source_app: &str,
    record_history: bool,
) -> TranslationResponse {
    let req_id = request_id.unwrap_or_else(|| Uuid::new_v4().to_string());
    let cleaned = text.trim();
    let detected = detect_language(cleaned);
    let targets = resolve_targets(detected, &cfg.routing, target_override);
    let glossary = storage.list_glossary().unwrap_or_default();

    let primary = engine_override
        .filter(|s| !s.is_empty())
        .unwrap_or(cfg.engines.primary_engine.as_str());

    let mut tasks = Vec::new();
    for target in &targets {
        tasks.push((primary.to_string(), target.code.clone(), target.label.clone()));
        if cfg.engines.compare_mode
            && targets.len() == 1
            && engine_override.is_none()
            && cfg.engines.secondary_engine != primary
        {
            tasks.push((
                cfg.engines.secondary_engine.clone(),
                target.code.clone(),
                target.label.clone(),
            ));
        }
    }

    let glossary_ref = &glossary;
    let futures = tasks.into_iter().map(|(eng, t_code, t_label)| {
        let req_id_clone = req_id.clone();
        async move {
            execute_single_engine(
                app,
                cfg,
                storage,
                &req_id_clone,
                &eng,
                cleaned,
                detected,
                &t_code,
                &t_label,
                glossary_ref,
            )
            .await
        }
    });

    let results: Vec<EngineResult> = futures_util::future::join_all(futures).await;

    let mut history_id: Option<String> = None;
    if record_history && cfg.general.save_history && !cleaned.is_empty() {
        if let Some(first_ok) = results
            .iter()
            .find(|r| r.error.is_none() && !r.translated_text.is_empty())
        {
            if let Ok(hid) = storage.insert_history(
                cleaned,
                &first_ok.translated_text,
                detected.as_code(),
                &first_ok.target_lang,
                &first_ok.engine_label,
                source_app,
                cfg.general.max_history_items,
            ) {
                history_id = Some(hid);
            }
        }
    }

    TranslationResponse {
        request_id: req_id,
        source_text: cleaned.to_string(),
        detected_lang: detected,
        detected_label: detected.label_zh().to_string(),
        results,
        history_id,
        timestamp: chrono::Utc::now().timestamp_millis(),
    }
}
