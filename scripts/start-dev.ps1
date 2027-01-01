# Runs the app from this folder's source without the development tools, which need about 470 MB.
# Used by the desktop shortcut. Compiles only when the source changed. Nothing is installed.
# While changing code, use `npx.cmd tauri dev` instead: it refreshes by itself.
$root = Split-Path -Parent $PSScriptRoot
$log = Join-Path $env:TEMP "crystal-translate-dev.log"
$built = Join-Path $root "src-tauri\target\debug\crystal-translate.exe"
# A copy, because `tauri dev` overwrites the original with one that needs the development tools
$exe = Join-Path $root "src-tauri\target\daily\crystal-translate.exe"

function Show-Message([string]$Text, [int]$Seconds = 0) {
    [void](New-Object -ComObject WScript.Shell).Popup($Text, $Seconds, "晶译", 0x1040)
}

function Get-App([string]$Path) {
    Get-Process crystal-translate -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $Path }
}

# Without a console, messages go to a file. They never contain the translated text.
function Start-App {
    if (Get-App $exe) {
        Start-Process $exe # the running copy comes to the front
    } else {
        Start-Process $exe -RedirectStandardError (Join-Path $env:TEMP "crystal-translate-app.log")
    }
}

function Test-SourceChanged {
    if (-not (Test-Path -LiteralPath $exe)) { return $true }
    $since = (Get-Item -LiteralPath $exe).LastWriteTime
    $folders = "src", "public", "src-tauri\src", "src-tauri\icons", "src-tauri\capabilities"
    $files = "index.html", "popup.html", "package-lock.json", "vite.config.ts",
        "src-tauri\Cargo.toml", "src-tauri\Cargo.lock", "src-tauri\build.rs", "src-tauri\tauri.conf.json"
    $items = @(Get-ChildItem -LiteralPath ($folders | ForEach-Object { Join-Path $root $_ }) -Recurse) +
        @(Get-Item -LiteralPath ($files | ForEach-Object { Join-Path $root $_ }))
    [bool]($items | Where-Object { $_.LastWriteTime -gt $since } | Select-Object -First 1)
}

# Someone is working on the code: starting the program again brings its window to the front
if (Get-App $built) {
    Start-Process $built
    exit
}

$changed = Test-SourceChanged
if (-not $changed) {
    Start-App
    exit
}

$created = $false
$mutex = New-Object System.Threading.Mutex($true, "CrystalTranslateDevStart", [ref]$created)
if (-not $created) { exit } # an earlier double-click is compiling and has said so

# Shown beside the compiler, closes by itself
$notice = [powershell]::Create().AddScript({
    [void](New-Object -ComObject WScript.Shell).Popup("代码有更新，正在准备，大约要一两分钟。好了会自动打开。", 8, "晶译", 0x1040)
})
[void]$notice.BeginInvoke()

Set-Location -LiteralPath $root
$started = Get-Date
& cmd.exe /d /c "npx.cmd tauri build --debug --no-bundle > `"$log`" 2>&1"
$ok = $LASTEXITCODE -eq 0

if ($ok) {
    Get-App $exe | Stop-Process -Force
    for ($i = 0; $i -lt 50 -and (Get-App $exe); $i++) { Start-Sleep -Milliseconds 100 }
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $exe) | Out-Null
    try {
        Copy-Item -LiteralPath $built -Destination $exe -Force -ErrorAction Stop
        # Code saved while compiling must count as newer next time
        (Get-Item -LiteralPath $exe).LastWriteTime = $started
    } catch {
        $ok = $false
        Add-Content -LiteralPath $log -Value $_.Exception.Message
    }
}
$mutex.ReleaseMutex()

if (Test-Path -LiteralPath $exe) { Start-App }
if (-not $ok) {
    $what = if (Test-Path -LiteralPath $exe) { "新代码没有编译成功，先打开了上一个能用的版本。" } else { "启动失败。" }
    Show-Message "$what`n请把这个文件发给 Claude 查看：`n$log"
}
