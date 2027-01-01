use crate::config::EnginesConfig;
use crate::engines::DictEntry;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use reqwest::{Client, Proxy};
use serde_json::Value;
use std::collections::HashMap;
use std::time::{Duration, Instant};

#[derive(Clone)]
struct BingWebSession {
    ig: String,
    iid: String,
    key: String,
    token: String,
    fetched_at: Instant,
}

/// Reusing a client keeps its connections open, which saves a proxy and TLS handshake per request
static CLIENTS: Lazy<Mutex<HashMap<String, Client>>> = Lazy::new(Default::default);

/// After Google rate-limits the GTX channel, asking again only delays the user
const GTX_PAUSE: Duration = Duration::from_secs(600);
static GTX_LIMITED_AT: Mutex<Option<Instant>> = Mutex::new(None);

static BING_SESSION_CACHE: Lazy<Mutex<Option<BingWebSession>>> = Lazy::new(|| Mutex::new(None));

pub struct OnlineOutput {
    pub text: String,
    pub engine_label: String,
    pub phonetic: Option<String>,
    pub dict_entries: Vec<DictEntry>,
}

pub fn build_http_client(cfg: &EnginesConfig, timeout_secs: u64) -> Result<Client, String> {
    build_http_client_with_force_direct(cfg, timeout_secs, false)
}

pub fn build_direct_http_client(timeout_secs: u64) -> Result<Client, String> {
    let mut cfg = EnginesConfig::default();
    cfg.proxy_mode = "none".into();
    build_http_client_with_force_direct(&cfg, timeout_secs, true)
}

fn build_http_client_with_force_direct(
    cfg: &EnginesConfig,
    timeout_secs: u64,
    force_direct: bool,
) -> Result<Client, String> {
    let proxy_url = match cfg.proxy_mode.as_str() {
        _ if force_direct => None,
        "none" => None,
        "custom" => Some(cfg.custom_proxy_url.trim().to_string()).filter(|u| !u.is_empty()),
        _ => detect_windows_system_proxy(),
    };
    let key = format!("{timeout_secs}|{}", proxy_url.as_deref().unwrap_or("direct"));
    if let Some(client) = CLIENTS.lock().get(&key) {
        return Ok(client.clone());
    }

    let mut builder = Client::builder()
        .pool_idle_timeout(Duration::from_secs(300))
        .tcp_keepalive(Duration::from_secs(30))
        .timeout(Duration::from_secs(timeout_secs))
        .connect_timeout(Duration::from_secs(5))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36");

    builder = match &proxy_url {
        Some(url) => match Proxy::all(url) {
            Ok(proxy) => builder.proxy(proxy),
            Err(e) if cfg.proxy_mode == "custom" => return Err(format!("代理地址无效: {e}")),
            Err(_) => builder,
        },
        None if force_direct || cfg.proxy_mode == "none" => builder.no_proxy(),
        None => builder,
    };

    let client = builder
        .build()
        .map_err(|e| format!("初始化 HTTP 客户端失败: {e}"))?;
    let mut clients = CLIENTS.lock();
    if clients.len() >= 8 {
        clients.clear(); // the proxy address changed many times
    }
    clients.insert(key, client.clone());
    Ok(client)
}

pub fn has_active_proxy(cfg: &EnginesConfig) -> bool {
    match cfg.proxy_mode.as_str() {
        "none" => false,
        "custom" => !cfg.custom_proxy_url.trim().is_empty(),
        _ => detect_windows_system_proxy().is_some(),
    }
}

pub fn detect_windows_system_proxy() -> Option<String> {
    if let Ok(env_p) = std::env::var("HTTPS_PROXY").or_else(|_| std::env::var("HTTP_PROXY")) {
        let trimmed = env_p.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }

    #[cfg(windows)]
    unsafe {
        use windows::core::w;
        use windows::Win32::System::Registry::{
            RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
            REG_DWORD, REG_SZ,
        };

        let mut hkey = HKEY::default();
        let subkey = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings");
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey, 0, KEY_READ, &mut hkey).is_err() {
            return None;
        }

        let mut enabled: u32 = 0;
        let mut enabled_len = std::mem::size_of::<u32>() as u32;
        let mut val_type = REG_DWORD;
        let ok_enable = RegQueryValueExW(
            hkey,
            w!("ProxyEnable"),
            None,
            Some(&mut val_type),
            Some(&mut enabled as *mut u32 as *mut u8),
            Some(&mut enabled_len),
        )
        .is_ok();

        let mut result = None;
        if ok_enable && enabled != 0 {
            let mut buf = [0u16; 512];
            let mut buf_bytes = (buf.len() * 2) as u32;
            let mut str_type = REG_SZ;
            if RegQueryValueExW(
                hkey,
                w!("ProxyServer"),
                None,
                Some(&mut str_type),
                Some(buf.as_mut_ptr() as *mut u8),
                Some(&mut buf_bytes),
            )
            .is_ok()
            {
                let u16_len = (buf_bytes as usize / 2).min(buf.len());
                let raw = String::from_utf16_lossy(&buf[..u16_len])
                    .trim_end_matches('\0')
                    .trim()
                    .to_string();
                if !raw.is_empty() {
                    let chosen = if raw.contains('=') {
                        raw.split(';')
                            .find_map(|part| {
                                let p = part.trim();
                                p.strip_prefix("https=").or_else(|| p.strip_prefix("http="))
                            })
                            .unwrap_or(&raw)
                            .to_string()
                    } else {
                        raw
                    };
                    if chosen.contains("://") {
                        result = Some(chosen);
                    } else {
                        result = Some(format!("http://{chosen}"));
                    }
                }
            }
        }

        let _ = RegCloseKey(hkey);
        return result;
    }

    #[cfg(not(windows))]
    None
}

fn map_google_target(target_code: &str) -> &str {
    match target_code {
        "zh-Hans" => "zh-CN",
        "zh-TW" => "zh-TW",
        "zh-HK" => "zh-TW",
        "zh-Hant" => "zh-TW",
        "en" => "en",
        other => other,
    }
}

fn map_bing_target(target_code: &str) -> &str {
    match target_code {
        "zh-Hans" => "zh-Hans",
        "zh-TW" | "zh-HK" | "zh-Hant" => "zh-Hant",
        "en" => "en",
        other => other,
    }
}

fn map_deepl_target(target_code: &str) -> &str {
    match target_code {
        "zh-Hans" => "ZH-HANS",
        "zh-TW" | "zh-HK" | "zh-Hant" => "ZH-HANT",
        "en" => "EN-US",
        other => other,
    }
}

fn map_mymemory_pair(detected_code: &str, target_code: &str) -> (&'static str, &'static str) {
    let src = match detected_code {
        "en" => "en",
        "zh-Hant" => "zh-TW",
        "zh-Hans" | "zh-Neutral" => "zh-CN",
        _ => "en",
    };
    let dst = match target_code {
        "en" => "en",
        "zh-TW" | "zh-HK" | "zh-Hant" => "zh-TW",
        _ => "zh-CN",
    };
    (src, dst)
}

/// Wait this long for the first channel before asking the second one as well
const PROXY_HEAD_START: Duration = Duration::from_millis(50);
const DIRECT_HEAD_START: Duration = Duration::from_millis(600);

/// Ask Google and Bing with a staggered start and take the first good answer.
pub async fn race_google_bing(
    cfg: &EnginesConfig,
    text: &str,
    target_code: &str,
) -> Result<OnlineOutput, Vec<String>> {
    let client = build_http_client(cfg, 7).map_err(|e| vec![e])?;
    let google = {
        let (client, text, target) = (client.clone(), text.to_string(), target_code.to_string());
        async move { translate_google(&client, &text, &target).await }
    };
    let bing = {
        let (cfg, text, target) = (cfg.clone(), text.to_string(), target_code.to_string());
        async move { translate_bing(&client, &cfg, &text, &target).await }
    };
    if has_active_proxy(cfg) {
        first_success(google, bing, PROXY_HEAD_START).await
    } else {
        first_success(bing, google, DIRECT_HEAD_START).await
    }
}

/// Both run as tasks: cancelling the slower request would close its warm connection.
async fn first_success<T: Send + 'static>(
    first: impl std::future::Future<Output = Result<T, String>> + Send + 'static,
    second: impl std::future::Future<Output = Result<T, String>> + Send + 'static,
    head_start: Duration,
) -> Result<T, Vec<String>> {
    let flatten = |r: Result<Result<T, String>, tokio::task::JoinError>| {
        r.unwrap_or_else(|e| Err(e.to_string()))
    };
    let mut first = tokio::spawn(first);
    let early = tokio::time::timeout(head_start, &mut first).await;
    let first_error = match early {
        Ok(r) => match flatten(r) {
            Ok(v) => return Ok(v),
            Err(e) => Some(e),
        },
        Err(_) => None,
    };
    let mut second = tokio::spawn(second);
    if let Some(e1) = first_error {
        return flatten(second.await).map_err(|e2| vec![e1, e2]);
    }
    let (result, other) = tokio::select! {
        r = &mut first => (flatten(r), second),
        r = &mut second => (flatten(r), first),
    };
    match result {
        Ok(v) => Ok(v),
        Err(e1) => flatten(other.await).map_err(|e2| vec![e1, e2]),
    }
}

/// Open connections shortly before they are needed. Sends no user text.
pub async fn warm_up(cfg: &EnginesConfig) {
    const INTERVAL: Duration = Duration::from_secs(50);
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    if !matches!(cfg.primary_engine.as_str(), "auto_hybrid" | "google" | "bing") {
        return;
    }
    {
        let mut last = LAST.lock();
        if last.is_some_and(|t| t.elapsed() < INTERVAL) {
            return;
        }
        *last = Some(Instant::now());
    }
    let google = async {
        if has_active_proxy(cfg) {
            if let Ok(client) = build_http_client(cfg, 7) {
                let _ = client.get("https://clients5.google.com/generate_204").send().await;
            }
        }
    };
    let bing = async {
        if cfg.bing_azure_key.trim().is_empty() {
            if let Ok(client) = build_direct_http_client(7) {
                let _ = fetch_bing_web_session(&client).await;
            }
        }
    };
    tokio::join!(google, bing);
}

/// Bing accepts 1000 characters at a time, and Google rejects long addresses
const MAX_CHUNK_CHARS: usize = 900;

/// Cut after a line, else a sentence, else a comma or space. Joining the parts gives the input.
fn split_chunks(text: &str, max_chars: usize) -> Vec<&str> {
    let mut chunks = Vec::new();
    let mut rest = text;
    while let Some((limit, _)) = rest.char_indices().nth(max_chars) {
        let head = &rest[..limit];
        let after_last = |chars: &[char]| {
            head.char_indices()
                .rev()
                .find(|(_, c)| chars.contains(c))
                .map(|(i, c)| i + c.len_utf8())
                .filter(|&end| end >= limit / 3) // avoid tiny parts
        };
        let end = after_last(&['\n'])
            .or_else(|| after_last(&['。', '！', '？', '；', '…']))
            .or_else(|| head.rfind(". ").map(|i| i + 2).filter(|&end| end >= limit / 3))
            .or_else(|| after_last(&['，', '、', ',', ' ']))
            .unwrap_or(limit);
        chunks.push(&rest[..end]);
        rest = &rest[end..];
    }
    if !rest.is_empty() {
        chunks.push(rest);
    }
    chunks
}

/// Translate long text in parts at the same time. If one part fails, all of it fails, so the
/// user never gets a text with missing sentences.
async fn in_chunks<'a, Fut>(
    text: &'a str,
    target_code: &str,
    translate: impl Fn(&'a str) -> Fut,
) -> Result<OnlineOutput, String>
where
    Fut: std::future::Future<Output = Result<OnlineOutput, String>>,
{
    let chunks = split_chunks(text, MAX_CHUNK_CHARS);
    if chunks.len() <= 1 {
        return translate(text).await;
    }
    let parts = futures_util::future::try_join_all(chunks.iter().map(|chunk| {
        let core = chunk.trim();
        let request = (!core.is_empty()).then(|| translate(core));
        async move {
            match request {
                Some(request) => request.await.map(Some),
                None => Ok(None),
            }
        }
    }))
    .await?;

    let mut joined = String::new();
    let mut label = String::new();
    for (chunk, part) in chunks.iter().zip(parts) {
        let start = chunk.len() - chunk.trim_start().len();
        joined.push_str(&chunk[..start]);
        if let Some(part) = part {
            joined.push_str(&part.text);
            label = part.engine_label;
            let tail = &chunk[chunk.trim_end().len()..];
            // Chinese has no space between sentences, other languages need one
            let needs_space = tail.is_empty() && !target_code.starts_with("zh");
            joined.push_str(if needs_space { " " } else { tail });
        }
    }
    Ok(OnlineOutput {
        text: joined.trim().to_string(),
        engine_label: label,
        phonetic: None,
        dict_entries: Vec::new(),
    })
}

pub async fn translate_google(
    client: &Client,
    text: &str,
    target_code: &str,
) -> Result<OnlineOutput, String> {
    in_chunks(text, target_code, |part| translate_google_part(client, part, target_code)).await
}

pub async fn translate_bing(
    client: &Client,
    cfg: &EnginesConfig,
    text: &str,
    target_code: &str,
) -> Result<OnlineOutput, String> {
    if cfg.bing_azure_key.trim().is_empty() {
        // Fetch the session once instead of once per part
        if let Ok(direct) = build_direct_http_client(7) {
            let _ = fetch_bing_web_session(&direct).await;
        }
    }
    in_chunks(text, target_code, |part| translate_bing_part(client, cfg, part, target_code)).await
}

/// Google Translate with automatic GTX -> clients5 (dict-chrome-ex) fallback
async fn translate_google_part(
    client: &Client,
    text: &str,
    target_code: &str,
) -> Result<OnlineOutput, String> {
    // Only single words get phonetics and dictionary entries from GTX. Everything else uses the
    // channel that is not rate-limited.
    if text.split_whitespace().count() > 1 || !text.is_ascii() {
        if let Ok(out) = translate_google_clients5(client, text, target_code).await {
            return Ok(out);
        }
    }
    let limited = GTX_LIMITED_AT.lock().is_some_and(|t| t.elapsed() < GTX_PAUSE);
    let gtx = if limited {
        Err("Google GTX 限流中，已跳过".to_string())
    } else {
        translate_google_gtx(client, text, target_code).await
    };
    match gtx {
        Ok(out) => Ok(out),
        Err(gtx_err) => match translate_google_clients5(client, text, target_code).await {
            Ok(out) => Ok(out),
            Err(c5_err) => Err(format!("{gtx_err}；clients5 备线：{c5_err}")),
        },
    }
}

async fn translate_google_gtx(
    client: &Client,
    text: &str,
    target_code: &str,
) -> Result<OnlineOutput, String> {
    let tl = map_google_target(target_code);
    let url = format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={}&dt=t&dt=bd&dt=rm&q={}",
        tl,
        urlencoding::encode(text)
    );

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Google GTX 连接失败: {e}"))?;

    if !resp.status().is_success() {
        if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            *GTX_LIMITED_AT.lock() = Some(Instant::now());
        }
        return Err(format!("Google GTX 返回 {}", resp.status()));
    }

    let json: Value = resp
        .json()
        .await
        .map_err(|e| format!("解析 Google GTX 响应失败: {e}"))?;

    let mut translated = String::new();
    let mut phonetic: Option<String> = None;

    if let Some(sentences) = json.get(0).and_then(|v| v.as_array()) {
        for seg in sentences {
            if let Some(piece) = seg.get(0).and_then(|v| v.as_str()) {
                translated.push_str(piece);
            }
            if phonetic.is_none() {
                if let Some(p) = seg.get(3).and_then(|v| v.as_str()) {
                    if !p.trim().is_empty() {
                        phonetic = Some(p.trim().to_string());
                    }
                } else if let Some(p) = seg.get(2).and_then(|v| v.as_str()) {
                    if !p.trim().is_empty() {
                        phonetic = Some(p.trim().to_string());
                    }
                }
            }
        }
    }

    let mut dict_entries = Vec::new();
    if let Some(bd) = json.get(1).and_then(|v| v.as_array()) {
        for group in bd.iter().take(4) {
            let pos = group
                .get(0)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let terms: Vec<String> = group
                .get(1)
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .take(6)
                        .collect()
                })
                .unwrap_or_default();
            if !pos.is_empty() && !terms.is_empty() {
                dict_entries.push(DictEntry { pos, terms });
            }
        }
    }

    if translated.trim().is_empty() {
        return Err("Google GTX 返回为空".into());
    }

    Ok(OnlineOutput {
        text: translated.trim().to_string(),
        engine_label: "Google 极速翻译".into(),
        phonetic,
        dict_entries,
    })
}

async fn translate_google_clients5(
    client: &Client,
    text: &str,
    target_code: &str,
) -> Result<OnlineOutput, String> {
    let tl = map_google_target(target_code);
    let url = format!(
        "https://clients5.google.com/translate_a/t?client=dict-chrome-ex&sl=auto&tl={}&q={}",
        tl,
        urlencoding::encode(text)
    );

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Google clients5 连接失败: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Google clients5 返回 {}", resp.status()));
    }

    let json: Value = resp
        .json()
        .await
        .map_err(|e| format!("解析 Google clients5 响应失败: {e}"))?;

    // Format can be [["translated", "en"]] or ["translated"]
    let translated = if let Some(arr) = json.as_array() {
        let mut parts = Vec::new();
        for item in arr {
            if let Some(s) = item.as_str() {
                parts.push(s.to_string());
            } else if let Some(inner) = item.as_array() {
                if let Some(s) = inner.first().and_then(|v| v.as_str()) {
                    parts.push(s.to_string());
                }
            }
        }
        parts.join("")
    } else {
        String::new()
    };

    if translated.trim().is_empty() {
        return Err("Google clients5 返回为空".into());
    }

    Ok(OnlineOutput {
        text: translated.trim().to_string(),
        engine_label: "Google 词典通道".into(),
        phonetic: None,
        dict_entries: Vec::new(),
    })
}

fn extract_between<'a>(haystack: &'a str, prefix: &str, suffix: &str) -> Option<&'a str> {
    let start = haystack.find(prefix)? + prefix.len();
    let rest = &haystack[start..];
    let end = rest.find(suffix)?;
    Some(&rest[..end])
}

async fn fetch_bing_web_session(client: &Client) -> Result<BingWebSession, String> {
    {
        let guard = BING_SESSION_CACHE.lock();
        if let Some(sess) = guard.as_ref() {
            if sess.fetched_at.elapsed() < Duration::from_secs(420) {
                return Ok(sess.clone());
            }
        }
    }

    let html = client
        .get("https://cn.bing.com/translator")
        .header("Accept-Language", "zh-CN,zh;q=0.9,en;q=0.8")
        .send()
        .await
        .map_err(|e| format!("连接必应翻译页失败: {e}"))?
        .text()
        .await
        .map_err(|e| format!("读取必应翻译页失败: {e}"))?;

    let ig = extract_between(&html, "IG:\"", "\"")
        .ok_or("未解析到必应 IG 参数")?
        .to_string();
    let iid = extract_between(&html, "data-iid=\"", "\"")
        .unwrap_or("translator.5028")
        .to_string();

    let params_slice = extract_between(&html, "params_AbusePreventionHelper = [", "]")
        .or_else(|| extract_between(&html, "params_AbusePreventionHelper=[", "]"))
        .ok_or("未解析到必应安全令牌参数")?;
    let mut split = params_slice.split(',');
    let key = split
        .next()
        .ok_or("缺少必应 key")?
        .trim()
        .trim_matches('"')
        .to_string();
    let token = split
        .next()
        .ok_or("缺少必应 token")?
        .trim()
        .trim_matches('"')
        .to_string();

    if key.is_empty() || token.is_empty() {
        return Err("必应令牌为空".into());
    }

    let session = BingWebSession {
        ig,
        iid,
        key,
        token,
        fetched_at: Instant::now(),
    };
    *BING_SESSION_CACHE.lock() = Some(session.clone());
    Ok(session)
}

async fn translate_bing_cn_web(
    client: &Client,
    text: &str,
    target_code: &str,
) -> Result<OnlineOutput, String> {
    let sess = fetch_bing_web_session(client).await?;
    let to = map_bing_target(target_code);
    let url = format!(
        "https://cn.bing.com/ttranslatev3?isVertical=1&&IG={}&IID={}.1",
        sess.ig, sess.iid
    );

    let form = [
        ("fromLang", "auto-detect"),
        ("text", text),
        ("to", to),
        ("token", sess.token.as_str()),
        ("key", sess.key.as_str()),
        ("tryFetchingGenderDebiasedTranslations", "true"),
    ];

    let resp = client
        .post(&url)
        .header("Referer", "https://cn.bing.com/translator")
        .header("Origin", "https://cn.bing.com")
        .form(&form)
        .send()
        .await
        .map_err(|e| format!("必应翻译请求失败: {e}"))?;

    if !resp.status().is_success() {
        *BING_SESSION_CACHE.lock() = None;
        return Err(format!("必应翻译返回状态码 {}", resp.status()));
    }

    let json: Value = resp
        .json()
        .await
        .map_err(|e| format!("解析必应翻译响应失败: {e}"))?;

    let first_trans = json
        .get(0)
        .and_then(|v| v.get("translations"))
        .and_then(|v| v.get(0));

    let translated = first_trans
        .and_then(|v| v.get("text"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            *BING_SESSION_CACHE.lock() = None;
            "必应翻译响应中缺少译文".to_string()
        })?;

    let phonetic = first_trans
        .and_then(|v| v.get("transliteration"))
        .and_then(|v| v.get("text"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    Ok(OnlineOutput {
        text: translated.trim().to_string(),
        engine_label: "Bing 微软神经翻译".into(),
        phonetic,
        dict_entries: Vec::new(),
    })
}

async fn translate_bing_part(
    client: &Client,
    cfg: &EnginesConfig,
    text: &str,
    target_code: &str,
) -> Result<OnlineOutput, String> {
    if !cfg.bing_azure_key.trim().is_empty() {
        let to = map_bing_target(target_code);
        let body = serde_json::json!([{ "Text": text }]);
        let url = format!(
            "https://api.cognitive.microsofttranslator.com/translate?api-version=3.0&to={to}"
        );
        let region = if cfg.bing_azure_region.trim().is_empty() {
            "global"
        } else {
            cfg.bing_azure_region.trim()
        };
        let resp = client
            .post(&url)
            .header("Ocp-Apim-Subscription-Key", cfg.bing_azure_key.trim())
            .header("Ocp-Apim-Subscription-Region", region)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Azure Translator 请求失败: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!("Azure Translator 返回状态码 {}", resp.status()));
        }
        let json: Value = resp
            .json()
            .await
            .map_err(|e| format!("解析 Azure 响应失败: {e}"))?;
        let translated = json
            .get(0)
            .and_then(|v| v.get("translations"))
            .and_then(|v| v.get(0))
            .and_then(|v| v.get("text"))
            .and_then(|v| v.as_str())
            .ok_or("Azure 响应缺少译文")?;
        return Ok(OnlineOutput {
            text: translated.trim().to_string(),
            engine_label: "Azure 微软翻译".into(),
            phonetic: None,
            dict_entries: Vec::new(),
        });
    }

    // Prefer direct connection for cn.bing.com (fast & accessible in China even without VPN),
    // falling back to configured proxy client if direct fails.
    if let Ok(direct_client) = build_direct_http_client(7) {
        if let Ok(out) = translate_bing_cn_web(&direct_client, text, target_code).await {
            return Ok(out);
        }
    }
    translate_bing_cn_web(client, text, target_code).await
}

pub async fn translate_mymemory(
    text: &str,
    detected_code: &str,
    target_code: &str,
) -> Result<OnlineOutput, String> {
    let (src, dst) = map_mymemory_pair(detected_code, target_code);
    if src == dst {
        return Err("MyMemory 源目标语种相同".into());
    }
    let client = build_direct_http_client(7)?;
    let url = format!(
        "https://api.mymemory.translated.net/get?q={}&langpair={}|{}",
        urlencoding::encode(text),
        src,
        dst
    );
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("MyMemory 请求失败: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("MyMemory 返回 {}", resp.status()));
    }
    let json: Value = resp
        .json()
        .await
        .map_err(|e| format!("解析 MyMemory 响应失败: {e}"))?;
    let translated = json
        .get("responseData")
        .and_then(|v| v.get("translatedText"))
        .and_then(|v| v.as_str())
        .ok_or("MyMemory 响应缺少译文")?;
    if translated.trim().is_empty() || translated.contains("MYMEMORY WARNING") {
        return Err("MyMemory 额度已达当日上限".into());
    }
    Ok(OnlineOutput {
        text: translated.trim().to_string(),
        engine_label: "MyMemory 公共翻译".into(),
        phonetic: None,
        dict_entries: Vec::new(),
    })
}

pub async fn translate_deepl(
    client: &Client,
    cfg: &EnginesConfig,
    text: &str,
    target_code: &str,
) -> Result<OnlineOutput, String> {
    let endpoint = cfg.deepl_endpoint.trim();
    if endpoint.is_empty() {
        return Err("请先配置 DeepL / DeepLX 端点地址".into());
    }

    let target_lang = map_deepl_target(target_code);
    let is_official = endpoint.contains("deepl.com");

    if is_official {
        if cfg.deepl_api_key.trim().is_empty() {
            return Err("使用官方 DeepL API 需填写 API Key，或填写自建 DeepLX 端点".into());
        }
        let body = serde_json::json!({
            "text": [text],
            "target_lang": target_lang,
        });
        let resp = client
            .post(endpoint)
            .header(
                "Authorization",
                format!("DeepL-Auth-Key {}", cfg.deepl_api_key.trim()),
            )
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("DeepL 请求失败: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!("DeepL 返回状态码 {}", resp.status()));
        }
        let json: Value = resp
            .json()
            .await
            .map_err(|e| format!("解析 DeepL 响应失败: {e}"))?;
        let translated = json
            .get("translations")
            .and_then(|v| v.get(0))
            .and_then(|v| v.get("text"))
            .and_then(|v| v.as_str())
            .ok_or("DeepL 响应缺少译文")?;
        Ok(OnlineOutput {
            text: translated.trim().to_string(),
            engine_label: "DeepL 精译".into(),
            phonetic: None,
            dict_entries: Vec::new(),
        })
    } else {
        let body = serde_json::json!({
            "text": text,
            "source_lang": "auto",
            "target_lang": target_lang,
        });
        let mut req = client.post(endpoint).json(&body);
        if !cfg.deepl_api_key.trim().is_empty() {
            req = req.bearer_auth(cfg.deepl_api_key.trim());
        }
        let resp = req
            .send()
            .await
            .map_err(|e| format!("DeepLX 请求失败: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("DeepLX 返回状态码 {}", resp.status()));
        }
        let json: Value = resp
            .json()
            .await
            .map_err(|e| format!("解析 DeepLX 响应失败: {e}"))?;
        let translated = json
            .get("data")
            .and_then(|v| v.as_str())
            .ok_or("DeepLX 响应缺少 data 字段")?;
        Ok(OnlineOutput {
            text: translated.trim().to_string(),
            engine_label: "DeepLX".into(),
            phonetic: None,
            dict_entries: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_keep_every_character() {
        let lines = "第一条：请检查文件。\n".repeat(200);
        let sentence = "我们明天开会，请准备材料。".repeat(200);
        let english = "Please check the file. ".repeat(200);
        let solid = "字".repeat(2500);
        for text in [&lines, &sentence, &english, &solid] {
            let chunks = split_chunks(text, 900);
            assert_eq!(&chunks.concat(), text);
            assert!(chunks.iter().all(|c| c.chars().count() <= 900));
        }
        assert!(split_chunks(&lines, 900)[0].ends_with('\n'));
        assert!(split_chunks(&sentence, 900)[0].ends_with('。'));
        assert!(split_chunks("", 900).is_empty());
        assert_eq!(split_chunks("短句", 900), ["短句"]);
    }

    #[tokio::test]
    async fn long_text_is_rejoined_or_fails_as_a_whole() {
        let text = "甲。\n".repeat(600);
        let echo = |part: &str| {
            let text = part.replace('甲', "A").replace('。', ".");
            async move {
                Ok(OnlineOutput {
                    text,
                    engine_label: "t".into(),
                    phonetic: None,
                    dict_entries: Vec::new(),
                })
            }
        };
        let out = in_chunks(&text, "en", echo).await.unwrap();
        assert_eq!(out.text, "A.\n".repeat(600).trim());
        let count = std::cell::Cell::new(0);
        let failing = |part: &str| {
            count.set(count.get() + 1);
            let (bad, request) = (count.get() == 2, echo(part));
            async move { if bad { Err("x".to_string()) } else { request.await } }
        };
        assert!(in_chunks(&text, "en", failing).await.is_err());
    }

    async fn answer(ms: u64, r: Result<&'static str, &str>) -> Result<&'static str, String> {
        let r = r.map_err(String::from);
        tokio::time::sleep(Duration::from_millis(ms)).await;
        r
    }

    #[tokio::test]
    async fn race_takes_the_first_good_answer() {
        let start = Duration::from_millis(30);
        let run = |a, b| first_success(a, b, start);
        assert_eq!(run(answer(5, Ok("a")), answer(0, Ok("b"))).await, Ok("a"));
        assert_eq!(run(answer(400, Ok("a")), answer(5, Ok("b"))).await, Ok("b"));
        assert_eq!(run(answer(5, Err("x")), answer(5, Ok("b"))).await, Ok("b"));
        assert_eq!(run(answer(80, Ok("a")), answer(5, Err("y"))).await, Ok("a"));
        let both = run(answer(5, Err("x")), answer(5, Err("y"))).await;
        assert_eq!(both, Err(vec!["x".to_string(), "y".to_string()]));
    }

    #[tokio::test]
    #[ignore]
    async fn live_online_smoke() {
        let cfg = EnginesConfig::default();
        let sys_proxy = detect_windows_system_proxy();
        println!("detected_system_proxy = {:?}", sys_proxy);
        let client = build_http_client(&cfg, 8).expect("client build");

        let bing = translate_bing(&client, &cfg, "按住快捷键并选取文字自动翻译", "en").await;
        println!("Bing ZH->EN: {:?}", bing.as_ref().map(|o| (&o.engine_label, &o.text)));
        assert!(bing.is_ok(), "Bing failed: {:?}", bing.err());

        let bing_en = translate_bing(&client, &cfg, "Crystal Liquid Glass refracts light.", "zh-Hans").await;
        println!("Bing EN->ZH: {:?}", bing_en.as_ref().map(|o| (&o.engine_label, &o.text)));
        assert!(bing_en.is_ok(), "Bing EN->ZH failed: {:?}", bing_en.err());

        let google = translate_google(&client, "Crystal Liquid Glass refracts light.", "zh-Hans").await;
        println!("Google EN->ZH: {:?}", google.as_ref().map(|o| (&o.engine_label, &o.text)));

        let mm = translate_mymemory("Crystal Liquid Glass refracts light.", "en", "zh-Hans").await;
        println!("MyMemory EN->ZH: {:?}", mm.as_ref().map(|o| (&o.engine_label, &o.text)));
        assert!(mm.is_ok(), "MyMemory failed: {:?}", mm.err());
    }
}
