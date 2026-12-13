<#
.SYNOPSIS
  Lantern core (radiance, novpn build) for Aether Desktop: dist-engine/lantern/lantern.exe
.DESCRIPTION
  1.8.0 (same version). Lantern's open-source client core
  (github.com/getlantern/radiance, GPL-3.0) is built from a PINNED commit with
  the `novpn` tag - no TUN, no service, one mixed SOCKS5/HTTP listener on
  loopback - together with Aether's launcher (native/lantern/aetherlantern),
  which is copied into radiance's tree as cmd/aetherlantern so radiance's own
  go.mod and replace directives apply.

  OPTIONAL by design: any failure prints a warning and exits 0, and the payload
  simply has no engine\lantern. The app then says "This build has no Lantern
  core" for the two Lantern modes only; every other mode is unaffected.
#>
param(
  [Parameter(Mandatory = $true)][string]$Arch,
  [string]$Commit = '3b8106bd4142326a3202a7a4ff510d7435eab9fd'
)

$ErrorActionPreference = 'Continue'
$root     = Split-Path -Parent $PSScriptRoot
$work     = Join-Path $root '.native/radiance'
$launcher = Join-Path $root 'native/lantern/aetherlantern/main.go'
$outDir   = Join-Path $root 'dist-engine/lantern'
$outExe   = Join-Path $outDir 'lantern.exe'
$tags     = 'novpn,with_gvisor,with_quic,with_wireguard,with_utls'

function Skip([string]$why) {
  Write-Host "::warning::[lantern] $why - SKIPPING Lantern. This payload carries no engine\lantern; every other mode is unaffected."
  Remove-Item $outDir -Recurse -Force -ErrorAction SilentlyContinue
  exit 0
}

$goarch = switch ($Arch) {
  'x64'   { 'amd64' }
  'x86'   { '386' }
  'arm64' { 'arm64' }
  default { '' }
}
if (-not $goarch) { Skip "unknown architecture '$Arch'" }
if (-not (Get-Command go -ErrorAction SilentlyContinue))  { Skip 'no Go toolchain' }
if (-not (Get-Command git -ErrorAction SilentlyContinue)) { Skip 'no git' }
if (-not (Test-Path $launcher)) { Skip "launcher source $launcher is missing" }

Write-Host "==> [lantern] radiance $($Commit.Substring(0, 12)) for windows/$goarch"
if (-not (Test-Path (Join-Path $work '.git'))) {
  Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Force -Path $work | Out-Null
  git -C $work init -q
  git -C $work remote add origin 'https://github.com/getlantern/radiance.git'
}
$fetched = $false
foreach ($i in 1..3) {
  git -C $work fetch -q --depth 1 origin $Commit
  if ($LASTEXITCODE -eq 0) { $fetched = $true; break }
  Write-Host "    fetch attempt $i failed, retrying..."
  Start-Sleep -Seconds (10 * $i)
}
if (-not $fetched) { Skip "could not fetch radiance $Commit" }
git -C $work checkout -q --force FETCH_HEAD
if ($LASTEXITCODE -ne 0) { Skip 'checkout failed' }
New-Item -ItemType Directory -Force -Path (Join-Path $work 'cmd/aetherlantern') | Out-Null
Copy-Item $launcher (Join-Path $work 'cmd/aetherlantern/main.go') -Force

New-Item -ItemType Directory -Force -Path $outDir | Out-Null
# radiance asks for a newer Go than the runner's; let go fetch that toolchain.
$env:GOTOOLCHAIN = 'auto'
$env:GOFLAGS     = '-mod=mod'
$env:CGO_ENABLED = '0'
$env:GOOS        = 'windows'
$env:GOARCH      = $goarch
Push-Location $work
try {
  go build -trimpath -tags $tags -ldflags '-s -w -buildid=' -o $outExe ./cmd/aetherlantern
  $code = $LASTEXITCODE
} finally {
  Pop-Location
  Remove-Item Env:GOOS, Env:GOARCH, Env:CGO_ENABLED, Env:GOFLAGS -ErrorAction SilentlyContinue
}
if ($code -ne 0 -or -not (Test-Path $outExe)) { Skip "go build failed for windows/$goarch (exit $code)" }

$size = [math]::Round((Get-Item $outExe).Length / 1MB, 1)
Write-Host "==> [lantern] staged dist-engine/lantern/lantern.exe ($size MB)"
Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
exit 0
