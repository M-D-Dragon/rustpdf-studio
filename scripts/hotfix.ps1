param(
  [Parameter(Mandatory = $true)]
  [string]$Version,

  [string]$Notes = "",

  [switch]$FullMsi,

  [switch]$Publish
)

$ErrorActionPreference = "Stop"

if ($Version -notmatch '^\d+\.\d+\.\d+(\.\d+)?$') {
  throw "Format de version invalide: '$Version' (attendu: ex. 0.9.1.1 ou 0.9.2)"
}

# Cargo & WiX/MSI n'acceptent que 3 segments numériques (MAJOR.MINOR.PATCH)
$parts = $Version.Split('.')
$threePart = "$($parts[0]).$($parts[1]).$($parts[2])"
$tag = "v$Version"

Write-Host "==> Mode Hotfix Rapide : version affichée v$Version (crate $threePart)" -ForegroundColor Cyan

function Read-Utf8Text {
  param([string]$RelPath)
  $abs = [System.IO.Path]::GetFullPath((Join-Path (Get-Location) $RelPath))
  return [System.IO.File]::ReadAllText($abs, [System.Text.UTF8Encoding]::new($false))
}

function Write-Utf8NoBom {
  param([string]$RelPath, [string]$Text)
  $abs = [System.IO.Path]::GetFullPath((Join-Path (Get-Location) $RelPath))
  [System.IO.File]::WriteAllText($abs, $Text, [System.Text.UTF8Encoding]::new($false))
}

# 1. Mise à jour synchronisée des fichiers de version (lecture + écriture UTF-8 sans BOM)
$pkg = Read-Utf8Text "package.json"
$pkg = $pkg -replace '"version"\s*:\s*"[^"]+"', "`"version`": `"$threePart`""
Write-Utf8NoBom "package.json" $pkg

$cargo = Read-Utf8Text "src-tauri/Cargo.toml"
$cargo = $cargo -replace '(?m)^version\s*=\s*"[^"]+"', "version = `"$threePart`""
Write-Utf8NoBom "src-tauri/Cargo.toml" $cargo

$tconf = Read-Utf8Text "src-tauri/tauri.conf.json"
$tconf = $tconf -replace '"version"\s*:\s*"[^"]+"', "`"version`": `"$threePart`""
Write-Utf8NoBom "src-tauri/tauri.conf.json" $tconf

$upd = Read-Utf8Text "src-tauri/src/updater/mod.rs"
$upd = $upd -replace 'pub const APP_DISPLAY_VERSION:\s*&str\s*=\s*"[^"]+"', "pub const APP_DISPLAY_VERSION: &str = `"$Version`""
Write-Utf8NoBom "src-tauri/src/updater/mod.rs" $upd

$wf = Read-Utf8Text ".github/workflows/release.yml"
$wf = $wf -replace "default:\s*'v[^']+'", "default: '$tag'"
$wf = $wf -replace "\(ex:\s*v[^\)]+\)", "(ex: $tag)"
Write-Utf8NoBom ".github/workflows/release.yml" $wf

# 2. Vérifications rapides
Write-Host "==> Vérification Svelte/TS & tests Rust..." -ForegroundColor Cyan
pnpm check
if ($LASTEXITCODE -ne 0) { throw "pnpm check a échoué" }
cargo test --manifest-path src-tauri/Cargo.toml
if ($LASTEXITCODE -ne 0) { throw "cargo test a échoué" }

# 3. Compilation rapide (EXE + Portable ZIP seul ~11 Mo) ou Full MSI
if ($FullMsi) {
  Write-Host "==> Compilation complète Frontend + Rust + MSI..." -ForegroundColor Cyan
  pnpm tauri build
  if ($LASTEXITCODE -ne 0) { throw "pnpm tauri build a échoué" }
} else {
  Write-Host "==> Mode Hotfix Ultra-Rapide : build Frontend + EXE Tauri sans packager MSI (--no-bundle)..." -ForegroundColor Green
  pnpm tauri build --no-bundle
  if ($LASTEXITCODE -ne 0) { throw "pnpm tauri build --no-bundle a échoué" }
}

New-Item -ItemType Directory -Force -Path "src-tauri/target/release/bundle/portable" | Out-Null
$zipPath = "src-tauri/target/release/bundle/portable/RustPDF.Studio_${Version}_windows-x64-portable.zip"
Compress-Archive -Path "src-tauri/target/release/rustpdf-studio.exe" -DestinationPath $zipPath -Force

$sums = @()
if ($FullMsi) {
  $msi = Get-ChildItem "src-tauri/target/release/bundle/msi/*_${threePart}_*.msi" | Select-Object -First 1
  if ($msi) {
    $hm = (Get-FileHash $msi.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    $sums += "$hm  $($msi.Name.Replace(' ', '.'))"
  }
}
$hz = (Get-FileHash $zipPath -Algorithm SHA256).Hash.ToLowerInvariant()
$sums += "$hz  $(Split-Path $zipPath -Leaf)"
$sumsPath = "src-tauri/target/release/bundle/SHA256SUMS.txt"
$sums | Out-File -FilePath $sumsPath -Encoding ascii

Write-Host "==> Artéfact(s) Hotfix générés :" -ForegroundColor Green
Get-Content $sumsPath

if ($Publish) {
  Write-Host "==> Commit, tag $tag et publication GitHub Release..." -ForegroundColor Cyan
  git add -A
  git commit -m "hotfix($tag): rapid patch release"
  git tag $tag
  git push origin main --tags
  $relNotes = if ($Notes) { $Notes } else { "Correctif rapide **$tag** — patch portable direct (~11 Mo) applicable en 1 clic sans réinstaller." }
  $assets = @($zipPath, $sumsPath)
  if ($FullMsi -and $msi) { $assets += $msi.FullName }
  gh release create $tag @assets --title "RustPDF Studio $tag (Hotfix)" --notes $relNotes
}
