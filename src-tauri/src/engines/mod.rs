pub mod explain;
pub mod glossary;
pub mod llm;
pub mod online;
pub mod opencc;

use crate::config::AppConfig;
use crate::lang::{detect_language, router::resolve_targets, DetectedLang};
use crate::storage::{CachedTranslation, GlossaryItem, Storage};
use explain::explain;
use llm::ChatModel;
use online::OnlineOutput;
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

/// What to translate, and how
pub struct Request<'a> {
    /// Chosen by the page that asked, so that it can tell streamed text of different requests apart
    pub id: Option<String>,
    pub text: &'a str,
    /// A language code, "both", or None to follow the settings
    pub target: Option<&'a str>,
    pub engine: Option<&'a str>,
    pub source_app: &'a str,
    pub record_history: bool,
    /// Also ask the second engine if the user wants to compare. Only useful where both are shown.
    pub compare: bool,
    /// Off when testing a service: an old answer would hide that it is down
    pub use_cache: bool,
}

struct Job<'a> {
    app: &'a AppHandle,
    cfg: &'a AppConfig,
    request_id: &'a str,
    text: &'a str,
    detected: DetectedLang,
    target: &'a str,
    glossary: &'a [GlossaryItem],
}

impl Job<'_> {
    fn online_text(&self) -> String {
        glossary::apply(self.text, self.target, self.glossary)
    }

    /// Services only know "Traditional Chinese", so the regional words are our part
    fn localized(&self, mut out: OnlineOutput) -> OnlineOutput {
        if matches!(self.target, "zh-TW" | "zh-HK") {
            out.text = opencc::localize(
                &out.text,
                self.target,
                self.cfg.routing.opencc_regional_idioms,
                self.glossary,
            );
        }
        out
    }

    /// Google and Bing with a staggered start, whichever answers first; then MyMemory.
    async fn hybrid(&self) -> Result<OnlineOutput, String> {
        let text = self.online_text();
        let mut errors = match online::race_google_bing(&self.cfg.engines, &text, self.target).await {
            Ok(out) => return Ok(out),
            Err(errors) => errors,
        };
        match online::translate_mymemory(&text, self.detected.as_code(), self.target).await {
            Ok(mut out) => {
                out.engine_label = format!("{}（备用）", out.engine_label);
                Ok(out)
            }
            Err(e) => {
                errors.push(e);
                Err(errors.join(" | "))
            }
        }
    }

    async fn google(&self) -> Result<OnlineOutput, String> {
        let client = online::build_http_client(&self.cfg.engines, 8)?;
        let text = self.online_text();
        let error = match online::translate_google(&client, &text, self.target).await {
            Ok(out) => return Ok(out),
            Err(e) => e,
        };
        if !self.cfg.engines.enable_failover {
            return Err(error);
        }
        let mut out = online::translate_bing(&client, &self.cfg.engines, &text, self.target)
            .await
            .map_err(|e| format!("{error} | {e}"))?;
        out.engine_label = format!("{}（备用）", out.engine_label);
        Ok(out)
    }

    async fn run(&self, engine_id: &str) -> Result<OnlineOutput, String> {
        let engines = &self.cfg.engines;
        match engine_id {
            "auto_hybrid" => self.hybrid().await.map(|out| self.localized(out)),
            "google" => self.google().await.map(|out| self.localized(out)),
            "bing" => {
                let client = online::build_http_client(engines, 8)?;
                online::translate_bing(&client, engines, &self.online_text(), self.target)
                    .await
                    .map(|out| self.localized(out))
            }
            "deepl" => {
                let client = online::build_http_client(engines, 10)?;
                online::translate_deepl(&client, engines, &self.online_text(), self.target).await
            }
            "openai" => {
                let o = &engines.openai;
                let model = ChatModel {
                    engine_id,
                    base_url: &o.base_url,
                    api_key: &o.api_key,
                    model: &o.model,
                    style: &o.style,
                    custom_prompt: &o.custom_prompt,
                    temperature: o.temperature,
                    stream: o.stream,
                };
                llm::translate_chat(self.app, engines, self.request_id, &model, self.text, self.target, self.glossary).await
            }
            "ollama" => {
                let o = &engines.ollama;
                let model = ChatModel {
                    engine_id,
                    base_url: &o.endpoint,
                    api_key: "",
                    model: &o.model,
                    style: &o.style,
                    custom_prompt: "",
                    temperature: 0.15,
                    stream: o.stream,
                };
                llm::translate_chat(self.app, engines, self.request_id, &model, self.text, self.target, self.glossary).await
            }
            "gemini" => {
                llm::translate_gemini(self.app, engines, self.request_id, self.text, self.target, self.glossary).await
            }
            _ => Err(format!("未知翻译引擎: {engine_id}")),
        }
    }
}

async fn translate_with(
    job: Job<'_>,
    storage: &Storage,
    engine_id: &str,
    target_label: &str,
    use_cache: bool,
) -> EngineResult {
    let started = Instant::now();
    let result = |out: OnlineOutput, engine: &str, from_cache: bool| EngineResult {
        engine_id: engine.into(),
        engine_label: out.engine_label,
        target_lang: job.target.into(),
        target_label: target_label.into(),
        translated_text: out.text,
        phonetic: out.phonetic,
        dict_entries: out.dict_entries,
        latency_ms: if from_cache { 0 } else { started.elapsed().as_millis() as u64 },
        from_cache,
        error: None,
    };

    // Chinese to Chinese needs no network (< 1 ms)
    let routing = &job.cfg.routing;
    let chinese_only = job.detected.is_chinese() && job.target.starts_with("zh");
    if engine_id == "opencc"
        || (chinese_only && routing.use_opencc_for_chinese_conversion && engine_id == "auto_hybrid")
    {
        let text =
            opencc::convert_chinese(job.text, job.target, routing.opencc_regional_idioms, job.glossary);
        let out = OnlineOutput {
            text,
            engine_label: opencc::LABEL.into(),
            phonetic: None,
            dict_entries: Vec::new(),
        };
        return result(out, "opencc", false);
    }

    let cache_key = format!("{engine_id}::{}::{}", job.target, job.text);
    if let Some(hit) = use_cache.then(|| storage.cache_get(&cache_key)).flatten() {
        let out = OnlineOutput {
            text: hit.translated_text,
            engine_label: format!("{} · 缓存", hit.engine_label),
            phonetic: hit.phonetic,
            dict_entries: hit.dict_json.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
        };
        return result(out, engine_id, true);
    }

    match job.run(engine_id).await {
        Ok(out) => {
            if use_cache {
                let dict_json = (!out.dict_entries.is_empty())
                    .then(|| serde_json::to_string(&out.dict_entries).ok())
                    .flatten();
                let entry = CachedTranslation {
                    translated_text: out.text.clone(),
                    engine_label: out.engine_label.clone(),
                    phonetic: out.phonetic.clone(),
                    dict_json,
                };
                storage.cache_put(cache_key, job.text, entry, job.cfg.general.save_history);
            }
            result(out, engine_id, false)
        }
        Err(error) => {
            eprintln!("[engine] {engine_id}: {error}");
            EngineResult {
                engine_id: engine_id.into(),
                engine_label: engine_id.into(),
                target_lang: job.target.into(),
                target_label: target_label.into(),
                translated_text: String::new(),
                phonetic: None,
                dict_entries: Vec::new(),
                latency_ms: started.elapsed().as_millis() as u64,
                from_cache: false,
                error: Some(explain(engine_id, &error)),
            }
        }
    }
}

pub async fn run_translation(
    app: &AppHandle,
    cfg: &AppConfig,
    storage: &Storage,
    request: Request<'_>,
) -> TranslationResponse {
    let request_id = request.id.unwrap_or_else(|| Uuid::new_v4().to_string());
    let text = request.text.trim();
    let detected = detect_language(text);
    let targets = resolve_targets(detected, &cfg.routing, request.target);
    let glossary = storage.list_glossary().unwrap_or_default();

    let chosen = request.engine.filter(|s| !s.is_empty());
    let primary = chosen.unwrap_or(&cfg.engines.primary_engine);
    let second = cfg.engines.secondary_engine.as_str();
    let compare = request.compare
        && cfg.engines.compare_mode
        && targets.len() == 1
        && chosen.is_none()
        && second != primary;

    let jobs = targets.iter().flat_map(|target| {
        std::iter::once(primary).chain(compare.then_some(second)).map(move |engine| (target, engine))
    });
    let results: Vec<EngineResult> = futures_util::future::join_all(jobs.map(|(target, engine)| {
        let job = Job {
            app,
            cfg,
            request_id: &request_id,
            text,
            detected,
            target: &target.code,
            glossary: &glossary,
        };
        translate_with(job, storage, engine, &target.label, request.use_cache)
    }))
    .await;

    let mut history_id = None;
    if request.record_history && cfg.general.save_history && !text.is_empty() {
        if let Some(first) = results.iter().find(|r| r.error.is_none() && !r.translated_text.is_empty()) {
            history_id = storage
                .insert_history(
                    text,
                    &first.translated_text,
                    detected.as_code(),
                    &first.target_lang,
                    &first.engine_label,
                    request.source_app,
                    cfg.general.max_history_items,
                )
                .ok();
        }
    }

    TranslationResponse {
        request_id,
        source_text: text.to_string(),
        detected_lang: detected,
        detected_label: detected.label_zh().to_string(),
        results,
        history_id,
        timestamp: chrono::Utc::now().timestamp_millis(),
    }
}
