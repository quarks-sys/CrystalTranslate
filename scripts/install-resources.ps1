<#
.SYNOPSIS
    CrystalTranslate Optional Resource Installer (Human & AI-Agent Friendly CLI)
.DESCRIPTION
    Checks local hardware, installs optional Ollama runtime and local translation models
    (HY-MT1.5-1.8B, TranslateGemma 4B, Qwen3 4B/8B), and optionally updates CrystalTranslate config.json.
.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts/install-resources.ps1 -Check -Json
.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts/install-resources.ps1 -Resources "ollama_runtime,hy-mt1.5-1.8b" -AutoConfigureConfig "$env:APPDATA\com.crystaltranslate.desktop\config.json" -Json
#>
param(
    [string]$Resources = "",
    [switch]$AllRecommended,
    [switch]$Check,
    [string]$AutoConfigureConfig = "",
    [switch]$SwitchPrimaryToOllama,
    [switch]$Json
)

$ErrorActionPreference = "Stop"

function Write-Info([string]$Msg) {
    if (-not $Json) { Write-Host "[CrystalTranslate] $Msg" }
}

function Get-GpuInfo {
    try {
        if (Get-Command nvidia-smi -ErrorAction SilentlyContinue) {
            $line = (& nvidia-smi --query-gpu=name,memory.total --format=csv,noheader,nounits 2>$null | Select-Object -First 1)
            if ($line) {
                $parts = $line -split ","
                if ($parts.Count -ge 2) {
                    $vram = [math]::Round(([double]$parts[1].Trim()) / 1024.0, 1)
                    return @{ name = $parts[0].Trim(); vramGb = $vram }
                }
            }
        }
    } catch {}
    try {
        $vc = Get-CimInstance Win32_VideoController | Select-Object -First 1
        return @{ name = $vc.Name; vramGb = 0.0 }
    } catch {
        return @{ name = "Unknown GPU"; vramGb = 0.0 }
    }
}

function Get-InstalledOllamaModels {
    try {
        $resp = Invoke-RestMethod -Uri "http://127.0.0.1:11434/api/tags" -TimeoutSec 3 -ErrorAction Stop
        $arr = @($resp.models | ForEach-Object { $_.name })
        return ,$arr
    } catch {
        return ,@()
    }
}

function Ensure-OllamaRunning {
    $models = Get-InstalledOllamaModels
    if ($models.Count -gt 0) { return $true }
    try {
        $null = Invoke-RestMethod -Uri "http://127.0.0.1:11434/api/tags" -TimeoutSec 2 -ErrorAction Stop
        return $true
    } catch {}

    if (Get-Command ollama -ErrorAction SilentlyContinue) {
        Write-Info "Starting background ollama serve..."
        Start-Process -FilePath "ollama" -ArgumentList "serve" -WindowStyle Hidden
        for ($i = 0; $i -lt 15; $i++) {
            Start-Sleep -Seconds 1
            try {
                $null = Invoke-RestMethod -Uri "http://127.0.0.1:11434/api/tags" -TimeoutSec 2 -ErrorAction Stop
                return $true
            } catch {}
        }
    }
    return $false
}

function Install-OllamaRuntime {
    if (Get-Command ollama -ErrorAction SilentlyContinue) {
        return @{ id = "ollama_runtime"; status = "already_installed"; detail = (& ollama --version 2>&1 | Out-String).Trim() }
    }
    if (Get-Command winget -ErrorAction SilentlyContinue) {
        Write-Info "Installing Ollama via winget..."
        & winget install -e --id Ollama.Ollama --accept-package-agreements --accept-source-agreements | Out-Null
        # Refresh PATH for current session
        $env:Path = [System.Environment]::GetEnvironmentVariable("Path", "Machine") + ";" + [System.Environment]::GetEnvironmentVariable("Path", "User")
        if (Get-Command ollama -ErrorAction SilentlyContinue) {
            return @{ id = "ollama_runtime"; status = "installed"; detail = "Installed via winget" }
        }
    }
    Write-Info "Downloading official OllamaSetup.exe..."
    $installer = Join-Path $env:TEMP "OllamaSetup.exe"
    Invoke-WebRequest -Uri "https://ollama.com/download/OllamaSetup.exe" -OutFile $installer
    Start-Process -FilePath $installer -ArgumentList "/VERYSILENT" -Wait
    $env:Path = [System.Environment]::GetEnvironmentVariable("Path", "Machine") + ";" + [System.Environment]::GetEnvironmentVariable("Path", "User")
    return @{ id = "ollama_runtime"; status = "installed"; detail = "Installed via OllamaSetup.exe" }
}

function Install-HyMt15 {
    if (-not (Ensure-OllamaRunning)) {
        throw "Ollama service is not running. Install ollama_runtime first."
    }
    $mfPath = Join-Path $env:TEMP "CrystalTranslate-HY-MT1.5-1.8B.Modelfile"
    $mf = @'
FROM hf.co/mradermacher/HY-MT1.5-1.8B-GGUF:Q4_K_M

TEMPLATE """<｜hy_begin·of·sentence｜>{{- if .System }}{{ .System }}<｜hy_place·holder·no·3｜>{{ end }}{{- range $i, $_ := .Messages }}{{- if eq .Role "user" -}}<｜hy_User｜>{{ .Content }}{{- end }}{{- if eq .Role "assistant" -}}<｜hy_Bot｜>{{ .Content }}{{- end }}{{- end }}<｜hy_Bot｜>"""

PARAMETER stop "<｜hy_end·of·sentence｜>"
PARAMETER stop "<｜hy_User｜>"
PARAMETER stop "<｜hy_Bot｜>"
PARAMETER temperature 0.15
'@
    [System.IO.File]::WriteAllText($mfPath, $mf, (New-Object System.Text.UTF8Encoding($false)))
    Write-Info "Creating Ollama model hy-mt1.5-1.8b (~1.13GB download)..."
    & ollama create hy-mt1.5-1.8b -f $mfPath | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "ollama create hy-mt1.5-1.8b failed (exit $LASTEXITCODE)" }
    return @{ id = "hy-mt1.5-1.8b"; status = "installed"; modelName = "hy-mt1.5-1.8b" }
}

function Install-OllamaPullModel([string]$ModelName) {
    if (-not (Ensure-OllamaRunning)) {
        throw "Ollama service is not running. Install ollama_runtime first."
    }
    Write-Info "Pulling Ollama model $ModelName..."
    & ollama pull $ModelName | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "ollama pull $ModelName failed (exit $LASTEXITCODE)" }
    return @{ id = $ModelName; status = "installed"; modelName = $ModelName }
}

$gpu = Get-GpuInfo
$ollamaBin = [bool](Get-Command ollama -ErrorAction SilentlyContinue)
$modelsBefore = Get-InstalledOllamaModels

if ($Check) {
    $report = @{
        os = [System.Environment]::OSVersion.VersionString
        gpu = $gpu
        wingetAvailable = [bool](Get-Command winget -ErrorAction SilentlyContinue)
        ollamaInstalled = $ollamaBin
        ollamaRunning = ($modelsBefore.Count -gt 0 -or (Ensure-OllamaRunning))
        installedModels = $modelsBefore
        recommended = @(
            if ($gpu.vramGb -ge 5.0) { "ollama_runtime", "hy-mt1.5-1.8b", "translategemma:4b" }
            else { "ollama_runtime", "hy-mt1.5-1.8b" }
        )
    }
    if ($Json) { $report | ConvertTo-Json -Depth 6 } else { $report | Format-List }
    exit 0
}

$targetList = @()
if ($AllRecommended) {
    $targetList += "ollama_runtime"
    $targetList += "hy-mt1.5-1.8b"
    if ($gpu.vramGb -ge 5.0) { $targetList += "translategemma:4b" }
} elseif (-not [string]::IsNullOrWhiteSpace($Resources)) {
    $targetList = @($Resources -split "," | ForEach-Object { $_.Trim() } | Where-Object { $_ -ne "" })
} else {
    Write-Error "Specify -Check, -AllRecommended, or -Resources 'ollama_runtime,hy-mt1.5-1.8b'"
    exit 1
}

$results = @()
$lastInstalledModel = ""

foreach ($resId in $targetList) {
    try {
        switch ($resId) {
            "ollama_runtime" {
                $r = Install-OllamaRuntime
                $results += $r
            }
            "hy-mt1.5-1.8b" {
                $r = Install-HyMt15
                $lastInstalledModel = "hy-mt1.5-1.8b"
                $results += $r
            }
            "translategemma:4b" {
                $r = Install-OllamaPullModel "translategemma:4b"
                $lastInstalledModel = "translategemma:4b"
                $results += $r
            }
            "qwen3:4b" {
                $r = Install-OllamaPullModel "qwen3:4b"
                $lastInstalledModel = "qwen3:4b"
                $results += $r
            }
            "qwen3:8b" {
                $r = Install-OllamaPullModel "qwen3:8b"
                $lastInstalledModel = "qwen3:8b"
                $results += $r
            }
            default {
                $results += @{ id = $resId; status = "error"; error = "Unknown resource ID: $resId" }
            }
        }
    } catch {
        $results += @{ id = $resId; status = "error"; error = $_.Exception.Message }
    }
}

# PowerShell 5.1 writes UTF-8 with a byte order mark, which JSON readers reject. Write without it,
# check the result, and swap the file in one step so that a failure leaves the settings untouched.
function Save-ConfigSafely([string]$Path, $Config) {
    $full = (Resolve-Path -LiteralPath $Path).ProviderPath
    $tmp = "$full.install.tmp"
    $text = $Config | ConvertTo-Json -Depth 32
    $null = $text | ConvertFrom-Json
    [System.IO.File]::WriteAllText($tmp, $text, (New-Object System.Text.UTF8Encoding($false)))
    [System.IO.File]::Replace($tmp, $full, [NullString]::Value)
}

$configUpdated = $false
$configError = ""
if (-not [string]::IsNullOrWhiteSpace($AutoConfigureConfig) -and -not [string]::IsNullOrWhiteSpace($lastInstalledModel)) {
    if (Test-Path -LiteralPath $AutoConfigureConfig) {
        try {
            $cfg = Get-Content -LiteralPath $AutoConfigureConfig -Raw -Encoding UTF8 | ConvertFrom-Json
            $cfg.engines.ollama.model = $lastInstalledModel
            if ($SwitchPrimaryToOllama) {
                $cfg.engines.primaryEngine = "ollama"
            }
            Save-ConfigSafely $AutoConfigureConfig $cfg
            $configUpdated = $true
        } catch {
            $configError = "Settings were not changed: $($_.Exception.Message)"
            Write-Info $configError
        }
    } else {
        $configError = "Settings file not found: $AutoConfigureConfig"
        Write-Info $configError
    }
}

$finalOutput = @{
    ok = (@($results | Where-Object { $_.status -eq "error" }).Count -eq 0)
    gpu = $gpu
    results = $results
    installedModels = (Get-InstalledOllamaModels)
    configUpdated = $configUpdated
    configError = $configError
    configuredModel = $lastInstalledModel
}

if ($Json) {
    $finalOutput | ConvertTo-Json -Depth 8
} else {
    Write-Info "Finished! Installed models: $($finalOutput.installedModels -join ', ')"
}
