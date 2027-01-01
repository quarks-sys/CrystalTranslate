# Starts the app from source without a console window. Used by the desktop shortcut.
$root = Split-Path -Parent $PSScriptRoot
$log = Join-Path $env:TEMP "crystal-translate-dev.log"
$exe = Join-Path $root "src-tauri\target\debug\crystal-translate.exe"

function Show-Message([string]$Text) {
    Add-Type -AssemblyName System.Windows.Forms
    [void][System.Windows.Forms.MessageBox]::Show($Text, "晶译")
}

# Already running: starting the program again only brings its window to the front
if (Get-Process crystal-translate -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }) {
    Start-Process $exe
    exit
}

# A second double-click while the first one is still compiling
$created = $false
$mutex = New-Object System.Threading.Mutex($true, "CrystalTranslateDevStart", [ref]$created)
if (-not $created) {
    Show-Message "正在启动，请稍等。第一次或改过代码后可能要一两分钟。"
    exit
}

Set-Location -LiteralPath $root
& cmd.exe /d /c "npx.cmd tauri dev > `"$log`" 2>&1"
$code = $LASTEXITCODE
$mutex.ReleaseMutex()

# A normal exit from the tray returns 0. Report only failures that stopped the program from starting.
$appStarted = Select-String -LiteralPath $log -Pattern "Running.*crystal-translate" -Quiet
if ($code -ne 0 -and -not $appStarted) {
    Show-Message "启动失败。请把这个文件发给 Claude 查看：`n$log"
}
