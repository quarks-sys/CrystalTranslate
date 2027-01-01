<#
.SYNOPSIS
    Packages CrystalTranslate shareable release outputs (NSIS Installer + Portable ZIP) into .\release\
#>
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$pkg = Get-Content (Join-Path $root "package.json") -Raw | ConvertFrom-Json
$version = $pkg.version

Write-Host "[1/3] Running Crystal UI Spec static audit..."
node scripts/spec-audit.mjs
if ($LASTEXITCODE -ne 0) { throw "Spec audit failed" }

Write-Host "[2/3] Building Tauri v2 release binary & NSIS installer..."
# Keep this computer's folder names, such as the user name, out of the published program
$env:CARGO_ENCODED_RUSTFLAGS = @(
    "--remap-path-prefix=$env:USERPROFILE=~",
    "--remap-path-prefix=$root=."
) -join [char]0x1f
& npx.cmd tauri build
if ($LASTEXITCODE -ne 0) { throw "tauri build failed" }

Write-Host "[3/3] Assembling shareable release folder & Portable ZIP..."
$releaseDir = Join-Path $root "release"
New-Item -ItemType Directory -Force -Path $releaseDir | Out-Null

# Copy NSIS installer
$nsisFiles = Get-ChildItem (Join-Path $root "src-tauri\target\release\bundle\nsis\*_${version}_*.exe") -ErrorAction SilentlyContinue
foreach ($f in $nsisFiles) {
    Copy-Item $f.FullName -Destination $releaseDir -Force
}

# Build Portable ZIP
$portableStage = Join-Path $releaseDir "CrystalTranslate_${version}_x64-portable"
if (Test-Path $portableStage) { Remove-Item $portableStage -Recurse -Force }
New-Item -ItemType Directory -Force -Path (Join-Path $portableStage "scripts") | Out-Null

Copy-Item (Join-Path $root "src-tauri\target\release\crystal-translate.exe") (Join-Path $portableStage "CrystalTranslate.exe") -Force
Copy-Item (Join-Path $root "scripts\install-resources.ps1") (Join-Path $portableStage "scripts\") -Force
Copy-Item (Join-Path $root "resources.manifest.json") $portableStage -Force
Copy-Item (Join-Path $root "AI_INSTALL_GUIDE.md") $portableStage -Force
Copy-Item (Join-Path $root "README.md") $portableStage -Force
Copy-Item (Join-Path $root "LICENSE") $portableStage -Force
Set-Content -Path (Join-Path $portableStage "portable.flag") -Value "Portable mode enabled: data stored in ./user_data/" -Encoding UTF8

$zipPath = Join-Path $releaseDir "CrystalTranslate_${version}_x64-portable.zip"
if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
Compress-Archive -Path (Join-Path $portableStage "*") -DestinationPath $zipPath -Force

Write-Host ""
Write-Host "Release artifacts ready in: $releaseDir"
Get-ChildItem $releaseDir | Select-Object Name, Length | Format-Table -AutoSize
