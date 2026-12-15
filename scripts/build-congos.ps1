param(
    [string]$Version = "0.1.0",
    [switch]$SkipRustyfiles,
    [switch]$SkipWacos
)

$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
$Work = Join-Path $Root "build_src"
$Dist = Join-Path $Root "dist"

New-Item -ItemType Directory -Force $Work | Out-Null
if (Test-Path $Dist) { Remove-Item -Recurse -Force $Dist }
New-Item -ItemType Directory -Force $Dist | Out-Null

function Sync-Repo($Name, $Url) {
    $dir = Join-Path $Work $Name
    if (Test-Path (Join-Path $dir ".git")) {
        git -C $dir fetch --depth 1 origin main
        git -C $dir reset --hard origin/main
    } else {
        git clone --depth 1 $Url $dir
    }
    return $dir
}

Write-Host "==> [1/4] Building ConGOS WinRust Host..."
Push-Location $Root
cargo build --release -p congos-host
if ($LASTEXITCODE -ne 0) { throw "congos-host build failed" }
Copy-Item "target\release\congos-host.exe" (Join-Path $Dist "congos.exe")
Pop-Location

Write-Host "==> [2/4] Syncing & Building PixelPerch (Dynamic Island WinRust)..."
$pp = Sync-Repo "PixelPerch" "https://github.com/nguyenchicong035/PixelPerch.git"
$cfgPath = Join-Path $pp "src\config\mod.rs"
$cfgText = Get-Content -Raw $cfgPath
$cfgText = $cfgText -replace '#\[default\]\s+Follow,\s+Primary,', "Follow,`r`n    #[default]`r`n    Primary,"
$cfgText = $cfgText -replace 'follow: FollowMode::Follow', 'follow: FollowMode::Primary'
Set-Content -NoNewline -Encoding UTF8 $cfgPath $cfgText

Push-Location $pp
cargo build --release
if ($LASTEXITCODE -ne 0) { throw "PixelPerch build failed" }
Copy-Item "target\release\pixelperch.exe" (Join-Path $Dist "pixelperch.exe")
Pop-Location

if (-not $SkipRustyfiles) {
    Write-Host "==> [3/4] Syncing & Building rustyfiles (Explorer GPUI)..."
    $rf = Sync-Repo "rustyfiles" "https://github.com/nguyenchicong035/rustyfiles.git"
    Push-Location $rf
    cargo build --release --locked -p rf-app
    if ($LASTEXITCODE -ne 0) { throw "rustyfiles build failed" }
    Copy-Item "target\release\rustyfiles.exe" (Join-Path $Dist "rustyfiles.exe")
    Pop-Location
}

if (-not $SkipWacos) {
    Write-Host "==> [4/4] Syncing & Building WacOS (Shell + TitleBars)..."
    $wacos = Sync-Repo "WacOS" "https://github.com/nguyenchicong035/WacOS.git"
    $nomes = Join-Path $wacos "src\comum\nomes.h"
    $nText = Get-Content -Raw -Encoding UTF8 $nomes
    $nText = $nText -replace 'L"WacOSFinder\.exe"', 'L"rustyfiles.exe"'
    $nText = $nText -replace 'L"WacOSSettings\.exe"', 'L"congos.exe"'
    Set-Content -NoNewline -Encoding UTF8 $nomes $nText

    Push-Location $wacos
    cmd /c "build.cmd shell"
    if ($LASTEXITCODE -ne 0) { throw "WacOS shell build failed" }
    cmd /c "build.cmd janelas"
    if ($LASTEXITCODE -ne 0) { throw "WacOS janelas build failed" }
    foreach ($f in @("WacOSShell.exe", "WacOSTitleBars.exe", "WacOSWindow.dll", "WacOSWindow32.dll", "WacOSGancho.dll", "WacOSGancho32.dll")) {
        $p = Join-Path $wacos "bin\$f"
        if (Test-Path $p) { Copy-Item $p (Join-Path $Dist $f) }
    }
    Pop-Location
}

Write-Host "==> Packaging ConGOS-Package.zip + update.json..."
$zipPath = Join-Path $Root "ConGOS-Package.zip"
if (Test-Path $zipPath) { Remove-Item -Force $zipPath }
Compress-Archive -Path "$Dist\*" -DestinationPath $zipPath -CompressionLevel Optimal

$size = (Get-Item $zipPath).Length
$hash = (Get-FileHash $zipPath -Algorithm SHA256).Hash.ToLower()
$manifest = @{
    version = $Version
    size    = $size
    sha256  = $hash
    asset   = "ConGOS-Package.zip"
} | ConvertTo-Json -Compress
Set-Content -NoNewline -Encoding UTF8 (Join-Path $Root "update.json") $manifest
Write-Host "Done! Package: $zipPath ($size bytes, sha256=$hash)"
