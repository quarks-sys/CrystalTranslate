use crate::engines::llm::ollama_models;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Stdio;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionalResourceItem {
    pub id: String,
    pub category: String,
    pub name: String,
    pub size_label: String,
    pub vram_requirement: String,
    pub description: String,
    pub installed: bool,
    pub requires_ollama: bool,
    pub recommended_for_gpu: bool,
    pub cli_command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceEnvInfo {
    pub os_label: String,
    pub gpu_name: String,
    pub gpu_vram_gb: f64,
    pub winget_available: bool,
    pub ollama_installed: bool,
    pub ollama_running: bool,
    pub ollama_endpoint: String,
    /// Names of the models that can be chosen
    pub models: Vec<String>,
    pub config_path: String,
    pub script_path: String,
    pub resources: Vec<OptionalResourceItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceLogEvent {
    pub resource_id: String,
    pub line: String,
    pub status: String, // "running" | "success" | "error"
}

fn command_exists(name: &str) -> bool {
    let mut cmd = std::process::Command::new("where");
    cmd.arg(name);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn detect_gpu() -> (String, f64) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Prefer nvidia-smi for accurate VRAM reporting (>4GB GPUs wrap AdapterRAM in 32-bit WMI)
        if let Ok(out) = std::process::Command::new("nvidia-smi")
            .args([
                "--query-gpu=name,memory.total",
                "--format=csv,noheader,nounits",
            ])
            .creation_flags(0x0800_0000)
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout);
                if let Some(first) = s.lines().next() {
                    let parts: Vec<&str> = first.split(',').map(|p| p.trim()).collect();
                    if parts.len() >= 2 {
                        let mb: f64 = parts[1].parse().unwrap_or(0.0);
                        return (parts[0].to_string(), (mb / 1024.0 * 10.0).round() / 10.0);
                    }
                }
            }
        }
        // Fallback WMI query
        if let Ok(out) = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "(Get-CimInstance Win32_VideoController | Select-Object -First 1 Name).Name",
            ])
            .creation_flags(0x0800_0000)
            .output()
        {
            if out.status.success() {
                let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !name.is_empty() {
                    return (name, 0.0);
                }
            }
        }
    }
    ("集成显卡 / 未知 GPU".into(), 0.0)
}

fn locate_install_script() -> String {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidates = [
                dir.join("scripts").join("install-resources.ps1"),
                dir.join("install-resources.ps1"),
            ];
            for p in candidates {
                if p.exists() {
                    return p.to_string_lossy().to_string();
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        let p1 = cwd.join("scripts").join("install-resources.ps1");
        if p1.exists() {
            return p1.to_string_lossy().to_string();
        }
        if let Some(parent) = cwd.parent() {
            let p2 = parent.join("scripts").join("install-resources.ps1");
            if p2.exists() {
                return p2.to_string_lossy().to_string();
            }
        }
    }
    "scripts/install-resources.ps1".into()
}

pub async fn get_resource_environment(data_dir: &Path, ollama_endpoint: &str) -> ResourceEnvInfo {
    let (gpu_name, gpu_vram_gb) = tokio::task::spawn_blocking(detect_gpu)
        .await
        .unwrap_or_else(|_| ("未知 GPU".into(), 0.0));
    let winget_available = tokio::task::spawn_blocking(|| command_exists("winget"))
        .await
        .unwrap_or(false);
    let ollama_bin = tokio::task::spawn_blocking(|| command_exists("ollama"))
        .await
        .unwrap_or(false);
    let models = ollama_models(ollama_endpoint).await;
    let running = models.is_some();
    let models = models.unwrap_or_default();

    let has_model = |needle: &str| -> bool {
        let lower = needle.to_lowercase();
        models
            .iter()
            .any(|m| m.to_lowercase().contains(&lower))
    };

    let resources = vec![
        OptionalResourceItem {
            id: "ollama_runtime".into(),
            category: "runtime".into(),
            name: "Ollama（运行模型的程序）".into(),
            size_label: "~750 MB".into(),
            vram_requirement: "CPU 或 NVIDIA/AMD GPU".into(),
            description: "在本机运行翻译模型的程序，下面的模型都需要它。装好后会在后台运行。".into(),
            installed: ollama_bin || running,
            requires_ollama: false,
            recommended_for_gpu: true,
            cli_command: "winget install -e --id Ollama.Ollama --accept-package-agreements --accept-source-agreements".into(),
        },
        OptionalResourceItem {
            id: "hy-mt1.5-1.8b".into(),
            category: "model".into(),
            name: "Tencent HY-MT1.5 1.8B (Q4_K_M)".into(),
            size_label: "~1.13 GB".into(),
            vram_requirement: ">= 2 GB 显存".into(),
            description: "最小最快，专门做翻译，适合大多数电脑。".into(),
            installed: has_model("hy-mt1.5"),
            requires_ollama: true,
            recommended_for_gpu: true,
            cli_command: "powershell -ExecutionPolicy Bypass -File scripts/install-resources.ps1 -Resources hy-mt1.5-1.8b".into(),
        },
        OptionalResourceItem {
            id: "translategemma:4b".into(),
            category: "model".into(),
            name: "Google TranslateGemma 4B".into(),
            size_label: "~3.3 GB".into(),
            vram_requirement: ">= 5 GB 显存".into(),
            description: "译文更准，支持 55 种语言，需要好一些的显卡。".into(),
            installed: has_model("translategemma"),
            requires_ollama: true,
            recommended_for_gpu: gpu_vram_gb >= 5.0 || gpu_vram_gb == 0.0,
            cli_command: "ollama pull translategemma:4b".into(),
        },
        OptionalResourceItem {
            id: "qwen3:4b".into(),
            category: "model".into(),
            name: "Alibaba Qwen3 4B".into(),
            size_label: "~2.6 GB".into(),
            vram_requirement: ">= 4 GB 显存".into(),
            description: "中文表达自然，也能按学术、商务等风格翻译。".into(),
            installed: has_model("qwen3:4b"),
            requires_ollama: true,
            recommended_for_gpu: gpu_vram_gb >= 4.0 || gpu_vram_gb == 0.0,
            cli_command: "ollama pull qwen3:4b".into(),
        },
    ];

    ResourceEnvInfo {
        os_label: "Windows 11 / 10 (x64)".into(),
        gpu_name,
        gpu_vram_gb,
        winget_available,
        ollama_installed: ollama_bin || running,
        ollama_running: running,
        ollama_endpoint: ollama_endpoint.trim().to_string(),
        models,
        config_path: data_dir.join("config.json").to_string_lossy().to_string(),
        script_path: locate_install_script(),
        resources,
    }
}

pub async fn install_optional_resource(
    app: AppHandle,
    resource_id: String,
    data_dir: String,
) -> Result<(), String> {
    let emit_log = |line: String, status: &str| {
        let _ = app.emit(
            "crystal://resource-log",
            ResourceLogEvent {
                resource_id: resource_id.clone(),
                line,
                status: status.to_string(),
            },
        );
    };

    emit_log(format!("开始准备安装可选资源: {resource_id}"), "running");

    // Build self-contained PowerShell command so it works both in repo and standalone NSIS install!
    let ps_script = match resource_id.as_str() {
        "ollama_runtime" => {
            r#"
$ErrorActionPreference = 'Stop'
if (Get-Command ollama -ErrorAction SilentlyContinue) {
    Write-Output "[OK] 本机已安装 Ollama: $(ollama --version)"
    exit 0
}
if (Get-Command winget -ErrorAction SilentlyContinue) {
    Write-Output "[INFO] 正在通过 winget 安装 Ollama..."
    winget install -e --id Ollama.Ollama --accept-package-agreements --accept-source-agreements
    exit $LASTEXITCODE
}
Write-Output "[INFO] 未检测到 winget，正在下载官方 OllamaSetup.exe..."
$tmp = Join-Path $env:TEMP "OllamaSetup.exe"
Invoke-WebRequest -Uri "https://ollama.com/download/OllamaSetup.exe" -OutFile $tmp
Write-Output "[INFO] 正在静默安装 Ollama..."
Start-Process -FilePath $tmp -ArgumentList "/VERYSILENT" -Wait
Write-Output "[OK] Ollama 安装流程完成"
"#
            .to_string()
        }
        "hy-mt1.5-1.8b" => {
            let modelfile_dir = Path::new(&data_dir).join("modelfiles");
            let _ = std::fs::create_dir_all(&modelfile_dir);
            let mf_path = modelfile_dir.join("HY-MT1.5-1.8B.Modelfile");
            let mf_content = r#"FROM hf.co/mradermacher/HY-MT1.5-1.8B-GGUF:Q4_K_M

TEMPLATE """<｜hy_begin·of·sentence｜>{{- if .System }}{{ .System }}<｜hy_place·holder·no·3｜>{{ end }}{{- range $i, $_ := .Messages }}{{- if eq .Role "user" -}}<｜hy_User｜>{{ .Content }}{{- end }}{{- if eq .Role "assistant" -}}<｜hy_Bot｜>{{ .Content }}{{- end }}{{- end }}<｜hy_Bot｜>"""

PARAMETER stop "<｜hy_end·of·sentence｜>"
PARAMETER stop "<｜hy_User｜>"
PARAMETER stop "<｜hy_Bot｜>"
PARAMETER temperature 0.15
"#;
            let _ = std::fs::write(&mf_path, mf_content);
            let mf_escaped = mf_path.to_string_lossy().replace('\'', "''");
            format!(
                r#"
$ErrorActionPreference = 'Stop'
if (-not (Get-Command ollama -ErrorAction SilentlyContinue)) {{
    throw "请先安装 Ollama 本地模型运行引擎，再拉取 HY-MT1.5-1.8B 模型。"
}}
Write-Output "[INFO] 正在拉取并构建 Tencent HY-MT1.5-1.8B (Q4_K_M, ~1.13GB)..."
ollama create hy-mt1.5-1.8b -f '{mf_escaped}'
if ($LASTEXITCODE -ne 0) {{ throw "ollama create 失败，退出码 $LASTEXITCODE" }}
Write-Output "[OK] hy-mt1.5-1.8b 已安装就绪！"
"#
            )
        }
        "translategemma:4b" | "qwen3:4b" | "qwen3:8b" => {
            format!(
                r#"
$ErrorActionPreference = 'Stop'
if (-not (Get-Command ollama -ErrorAction SilentlyContinue)) {{
    throw "请先安装 Ollama 本地模型运行引擎，再拉取模型 {resource_id}。"
}}
Write-Output "[INFO] 正在通过 Ollama 下载 {resource_id}..."
ollama pull {resource_id}
if ($LASTEXITCODE -ne 0) {{ throw "ollama pull 失败，退出码 $LASTEXITCODE" }}
Write-Output "[OK] 模型 {resource_id} 下载完成！"
"#
            )
        }
        _ => return Err(format!("不支持的可选资源 ID: {resource_id}")),
    };

    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps_script])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("无法启动资源安装子进程: {e}"))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let app_out = app.clone();
    let rid_out = resource_id.clone();
    let out_task = tokio::spawn(async move {
        if let Some(out) = stdout {
            let mut reader = BufReader::new(out).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                let clean = line.trim().to_string();
                if !clean.is_empty() {
                    let _ = app_out.emit(
                        "crystal://resource-log",
                        ResourceLogEvent {
                            resource_id: rid_out.clone(),
                            line: clean,
                            status: "running".into(),
                        },
                    );
                }
            }
        }
    });

    let app_err = app.clone();
    let rid_err = resource_id.clone();
    let err_task = tokio::spawn(async move {
        if let Some(err) = stderr {
            let mut reader = BufReader::new(err).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                let clean = line.trim().to_string();
                if !clean.is_empty() {
                    let _ = app_err.emit(
                        "crystal://resource-log",
                        ResourceLogEvent {
                            resource_id: rid_err.clone(),
                            line: clean,
                            status: "running".into(),
                        },
                    );
                }
            }
        }
    });

    let status = child.wait().await.map_err(|e| e.to_string())?;
    let _ = out_task.await;
    let _ = err_task.await;

    if status.success() {
        emit_log(format!("资源 {resource_id} 安装并校验成功！"), "success");
        Ok(())
    } else {
        let msg = format!("安装失败（退出码 {:?}），请检查网络或代理设置后重试", status.code());
        emit_log(msg.clone(), "error");
        Err(msg)
    }
}

pub fn build_ai_install_prompt(env: &ResourceEnvInfo, selected_ids: &[String]) -> String {
    let targets = if selected_ids.is_empty() {
        "ollama_runtime, hy-mt1.5-1.8b".to_string()
    } else {
        selected_ids.join(", ")
    };

    format!(
        r#"请你作为我的 AI 安装助手，帮我自动安装并配置 CrystalTranslate（晶译）的可选本地翻译资源。

【当前本机环境信息】
- 操作系统：{os}
- 显卡硬件：{gpu}（显存约 {vram} GB）
- Winget 状态：{winget}
- Ollama 状态：{ollama}（服务地址：{endpoint}）
- 配置文件路径：{cfg_path}
- 自动化安装脚本：{script_path}

【需要你代为安装的可选资源】
- 目标资源 ID：{targets}

【请按以下标准步骤执行】
1. 优先读取仓库根目录的 `AI_INSTALL_GUIDE.md` 与 `resources.manifest.json`（若当前目录没有仓库，可直接运行下述命令）。
2. 检查目标资源与本机显存兼容性；若未安装 Ollama 且需要本地模型，先通过 `winget install -e --id Ollama.Ollama --accept-package-agreements --accept-source-agreements` 安装并确保 `ollama serve` 运行。
3. 若存在 `{script_path}`，直接执行：
   `powershell -ExecutionPolicy Bypass -File "{script_path}" -Resources "{targets}" -AutoConfigureConfig "{cfg_path}" -Json`
   并解析返回的 JSON 验证每个资源的安装状态。
4. 通过请求 `{endpoint}/api/tags` 验证所拉取模型已可用，并确认 `{cfg_path}` 中 `engines.ollama.model` 已更新为刚安装的模型名称（不覆盖我的其他偏好设置）。
5. 完成后向我汇报安装结果、实测模型响应速度，以及如何在 CrystalTranslate 引擎页切换到该本地模型。"#,
        os = env.os_label,
        gpu = env.gpu_name,
        vram = env.gpu_vram_gb,
        winget = if env.winget_available { "可用" } else { "不可用" },
        ollama = if env.ollama_running {
            "已安装且运行中"
        } else if env.ollama_installed {
            "已安装但未启动"
        } else {
            "未安装"
        },
        endpoint = env.ollama_endpoint,
        cfg_path = env.config_path,
        script_path = env.script_path,
        targets = targets
    )
}
