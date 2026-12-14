# `npm run release:agent`: builds the window and the NSIS installer with its update signature (updater.key from DPAPI
# files), then (T59.3) the installer window Aisana-Setup around that NSIS installer: target\release\aisana-setup.exe.
# `npm run release:collect` then names them Aisana-Setup-<v>.exe and Aisana-<v>-nsis.exe (+ .sig).
# `-DryRun` prints the steps and the file names without building anything.
param([switch]$DryRun)
$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..")
$version = (Get-Content (Join-Path $root "package.json") -Raw | ConvertFrom-Json).version
$nsisDir = Join-Path $root "target\release\bundle\nsis"
$nsis = Join-Path $nsisDir "Aisana_${version}_x64-setup.exe"
$shell = Join-Path $root "target\release\aisana-setup.exe"
$installerUi = Test-Path (Join-Path $root "installer\ui\package.json")

function Invoke-Step([string]$what, [scriptblock]$run) {
  Write-Host "release:agent: $what"
  if ($DryRun) { return }
  & $run
  if ($LASTEXITCODE -ne 0) { throw "release:agent: '$what' failed with code $LASTEXITCODE" }
}

if (-not $DryRun) {
  . (Join-Path $PSScriptRoot "updater-key.ps1")
  Set-UpdaterEnv
}
Push-Location $root
try {
  Invoke-Step "npm run build:ui" { npm run build:ui }
  Invoke-Step "npm run tauri -- build -> $nsis (+ .sig)" { npm run tauri -- build }
  if (-not $DryRun) {
    if (-not (Test-Path $nsis)) { throw "release:agent: no NSIS installer at $nsis" }
    if (-not (Test-Path "$nsis.sig")) { throw "release:agent: no update signature at $nsis.sig" }
  }
  # The screens of the installer window (second agent, installer/ui); without them build.rs takes the stub page.
  if ($installerUi) { Invoke-Step "npm run build -w installer/ui" { npm run build -w installer/ui } }
  $env:AISANA_NSIS_PAYLOAD = $nsis
  Remove-Item Env:AISANA_INSTALL_BYTES -ErrorAction SilentlyContinue
  # T60.F: the `setup` profile (Cargo.toml: opt-level z, lto, strip) keeps the shell <= 6 MB without the payload;
  # `--release` made it 9 MB. It builds into target\setup, release:collect takes target\release\aisana-setup.exe.
  Invoke-Step "cargo build --profile setup -p aisana-setup (payload $nsis) -> $shell" { cargo build --profile setup -p aisana-setup }
  if (-not $DryRun) { Copy-Item (Join-Path $root "target\setup\aisana-setup.exe") $shell -Force }
  Write-Host "release:agent: $version -> Aisana-Setup-$version.exe, Aisana-$version-nsis.exe (+ .sig) by npm run release:collect"
} finally {
  Remove-Item Env:AISANA_NSIS_PAYLOAD -ErrorAction SilentlyContinue
  Pop-Location
  if (-not $DryRun) { Clear-UpdaterEnv }
}
