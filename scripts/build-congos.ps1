param(
    [string]$Version = "0.1.0",
    [switch]$SkipRustyfiles,
    [switch]$SkipWacos
)

$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
$Work = Join-Path (Split-Path -Parent $Root) "congos_build_src"
$Dist = Join-Path $Root "dist"

$AuthorName = "CongDev"
$CompanyName = "Nguyen Chi Cong (CongDev)"
$RepoUrl = "https://github.com/nguyenchicong035/ConGOS"
$Copyright = "Copyright (C) 2026 CongDev (nguyenchicong035)"

New-Item -ItemType Directory -Force $Work | Out-Null
if (Test-Path $Dist) { Remove-Item -Recurse -Force $Dist }
New-Item -ItemType Directory -Force $Dist | Out-Null

function Patch-Required([string]$File, [string]$Before, [string]$After) {
    $src = [IO.File]::ReadAllText($File)
    if (!$src.Contains($Before)) { throw "Update integration mismatch: $File $Before" }
    [IO.File]::WriteAllText($File, $src.Replace($Before, $After), [Text.UTF8Encoding]::new($false))
}

function Sync-Repo($Name, $Url) {
    $pins = @{
        PixelPerch = '4fd1a14aefda37c1446587bfc567d6acb99cf0ec'
        rustyfiles = 'f32732c7e18e219538cc75e23ff2a9a28b79121c'
        WacOS = '7a525064f4f2d371a3e4b7488e935280cd58b9bc'
    }
    $rev = $pins[$Name]
    if (!$rev) { throw "Unknown component $Name" }
    $dir = Join-Path $Work "$Name-$rev"
    if (!(Test-Path (Join-Path $dir ".git"))) {
        git init -q $dir | Out-Host
        if ($LASTEXITCODE) { throw "Cannot initialize $Name" }
    }
    git -C $dir fetch --depth 1 $Url $rev | Out-Host
    if ($LASTEXITCODE) { throw "Cannot fetch $Name $rev" }
    git -C $dir checkout -q --detach --force $rev | Out-Host
    if ($LASTEXITCODE) { throw "Cannot check out $Name $rev" }
    return $dir
}

Write-Host "==> [1/5] Building ConGOS WinRust Host..."
Push-Location $Root
cargo build --release -p congos-host
if ($LASTEXITCODE -ne 0) { throw "congos-host build failed" }
Copy-Item "target\release\congos-host.exe" (Join-Path $Dist "congos.exe")
Pop-Location

Write-Host "==> [2/5] Syncing, Rebranding & Building Dynamic Module..."
$pp = Sync-Repo "PixelPerch" "https://github.com/nguyenchicong035/PixelPerch.git"

$ppCargo = Join-Path $pp "Cargo.toml"
$ppCargoText = Get-Content -Raw -Encoding UTF8 $ppCargo
$ppCargoText = $ppCargoText -replace 'authors = \["Rover1218"\]', "authors = [`"$AuthorName`"]"
$ppCargoText = $ppCargoText -replace 'https://github\.com/Rover1218/PixelPerch', $RepoUrl
Set-Content -NoNewline -Encoding UTF8 $ppCargo $ppCargoText

$ppUpd = Join-Path $pp "src\update\mod.rs"
$ppUpdText = (Get-Content -Raw -Encoding UTF8 $ppUpd) -replace 'https://github\.com/Rover1218/PixelPerch', $RepoUrl
Set-Content -NoNewline -Encoding UTF8 $ppUpd $ppUpdText
# ConGOS owns downloads. Never parse its package as a PixelPerch installer.
Patch-Required $ppUpd 'pub fn sync(by_itself: bool, tx: &EventSender) {' 'pub fn sync(by_itself: bool, tx: &EventSender) { return;'
foreach ($fn in 'check_now','ask_install') {
    Patch-Required $ppUpd "pub fn $fn() {" ('pub fn ' + $fn + '() { return crate::controls::system::open("https://github.com/nguyenchicong035/ConGOS/releases/latest");')
}

$ppRc = Join-Path $pp "res\app.rc"
$ppRcText = @"
1 24 "app.manifest"
1 ICON "pixelperch.ico"

1 VERSIONINFO
FILEVERSION 0,1,0,0
PRODUCTVERSION 0,1,0,0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "$CompanyName"
      VALUE "Comments", "$RepoUrl"
      VALUE "FileDescription", "ConGOS Dynamic Island"
      VALUE "FileVersion", "0.1.0.0"
      VALUE "InternalName", "pixelperch"
      VALUE "LegalCopyright", "$Copyright"
      VALUE "OriginalFilename", "pixelperch.exe"
      VALUE "ProductName", "ConGOS"
      VALUE "ProductVersion", "0.1.0.0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"@
Set-Content -NoNewline -Encoding ASCII $ppRc $ppRcText

$cfgPath = Join-Path $pp "src\config\mod.rs"
$cfgText = Get-Content -Raw -Encoding UTF8 $cfgPath
$cfgText = $cfgText -replace '#\[default\]\s+Follow,\s+Primary,', "Follow,`r`n    #[default]`r`n    Primary,"
$cfgText = $cfgText -replace 'follow: FollowMode::Follow', 'follow: FollowMode::Primary'
Set-Content -NoNewline -Encoding UTF8 $cfgPath $cfgText

Push-Location $pp
cargo build --release
if ($LASTEXITCODE -ne 0) { throw "Dynamic module build failed" }
Copy-Item "target\release\pixelperch.exe" (Join-Path $Dist "pixelperch.exe")
Pop-Location

if (-not $SkipRustyfiles) {
    Write-Host "==> [3/5] Syncing, Rebranding & Building ConGOS Explorer..."
    $rf = Sync-Repo "rustyfiles" "https://github.com/nguyenchicong035/rustyfiles.git"
    $installer = Join-Path $rf "crates\rf-app\src\installer.rs"
    $app = Join-Path $rf "crates\rf-app\src\lib.rs"
    Patch-Required $installer 'https://github.com/gelenmedya/rustyfiles' $RepoUrl
    Patch-Required $installer 'fn manager() -> Option<UpdateManager> {' 'fn manager() -> Option<UpdateManager> { return None;'
    Patch-Required $installer 'pub fn check(download: bool) {' 'pub fn check(download: bool) { let _ = std::process::Command::new("explorer.exe").arg("https://github.com/nguyenchicong035/ConGOS/releases/latest").spawn(); return;'
    Patch-Required $app 'installer::startup();' '/* ConGOS handles installation */'
    Patch-Required $app 'installer::spawn_checks(cx, |cx| cx.refresh_windows());' '/* ConGOS checks the suite */'
    Patch-Required $app 'addons_page::start_checks(cx);' '/* no external background add-on updates */'
    $rfRc = Join-Path $rf "crates\rf-app\rustyfiles.rc"
    $rfRcText = Get-Content -Raw -Encoding UTF8 $rfRc
    $rfRcText = $rfRcText -replace 'VALUE "CompanyName", "Gelen Medya"', "VALUE `"CompanyName`", `"$CompanyName`""
    $rfRcText = $rfRcText -replace 'VALUE "FileDescription", "rustyfiles"', 'VALUE "FileDescription", "ConGOS Explorer"'
    $rfRcText = $rfRcText -replace 'VALUE "ProductName", "rustyfiles"', 'VALUE "ProductName", "ConGOS"'
    $rfRcText = $rfRcText -replace 'VALUE "InternalName", "rustyfiles"', "VALUE `"LegalCopyright`", `"$Copyright`"`r`n      VALUE `"Comments`", `"$RepoUrl`"`r`n      VALUE `"InternalName`", `"rustyfiles`""
    Set-Content -NoNewline -Encoding UTF8 $rfRc $rfRcText

    Push-Location $rf
    cargo build --release --locked -p rf-app
    if ($LASTEXITCODE -ne 0) { throw "Explorer build failed" }
    Copy-Item "target\release\rustyfiles.exe" (Join-Path $Dist "rustyfiles.exe")
    Pop-Location
}

if (-not $SkipWacos) {
    Write-Host "==> [4/5] Syncing, Rebranding & Building ConGOS Shell..."
    $wacos = Sync-Repo "WacOS" "https://github.com/nguyenchicong035/WacOS.git"

    Patch-Required (Join-Path $wacos "src\shell\main.cpp") 'atualizacao::Start(g_msg);' '/* ConGOS manages updates */'
    $nomes = Join-Path $wacos "src\comum\nomes.h"
    $nText = Get-Content -Raw -Encoding UTF8 $nomes
    $nText = $nText -replace 'L"WacOSFinder\.exe"', 'L"rustyfiles.exe"'
    $nText = $nText -replace 'L"WacOSSettings\.exe"', 'L"congos.exe"'
    Set-Content -NoNewline -Encoding UTF8 $nomes $nText

    $rec = Join-Path $wacos "tools\recursos.ps1"
    $recText = Get-Content -Raw -Encoding UTF8 $rec
    $recText = $recText -replace 'VALUE "CompanyName", "WacOS"', "VALUE `"CompanyName`", `"$CompanyName`""
    $recText = $recText -replace 'https://github\.com/renzyxx/WacOS', $RepoUrl
    $recText = $recText -replace 'Copyright \(c\) 2026 renzyxx\. All rights reserved\.', $Copyright
    $recText = $recText -replace 'VALUE "ProductName", "WacOS"', 'VALUE "ProductName", "ConGOS"'
    $recText = $recText -replace 'WacOS \(Menu Bar, Dock and Spotlight\)', 'ConGOS Shell (Menu Bar, Dock and Spotlight)'
    $recText = $recText -replace 'WacOS Title Bars', 'ConGOS Title Bars'
    $recText = $recText -replace 'WacOS Window Frames', 'ConGOS Window Frames'
    Set-Content -NoNewline -Encoding UTF8 $rec $recText

    Push-Location $wacos
    cmd /c "build.cmd shell"
    if ($LASTEXITCODE -ne 0) { throw "Shell build failed" }
    cmd /c "build.cmd janelas"
    if ($LASTEXITCODE -ne 0) { throw "TitleBars build failed" }
    foreach ($f in @("WacOSShell.exe", "WacOSTitleBars.exe", "WacOSWindow.dll", "WacOSWindow32.dll", "WacOSGancho.dll", "WacOSGancho32.dll")) {
        $p = Join-Path $wacos "bin\$f"
        if (Test-Path $p) { Copy-Item $p (Join-Path $Dist $f) }
    }
    Pop-Location
}

Write-Host "==> [5/5] Packaging ConGOS-Package.zip + update.json + ConGOS-Setup.exe..."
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

Push-Location $Root
cargo build --release -p congos-setup
if ($LASTEXITCODE -ne 0) { throw "congos-setup build failed" }
Copy-Item "target\release\congos-setup.exe" (Join-Path $Root "ConGOS-Setup.exe")
Pop-Location

Write-Host "Done! ConGOS-Setup.exe + ConGOS-Package.zip ($size bytes, sha256=$hash)"
