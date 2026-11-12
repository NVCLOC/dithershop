<#
.SYNOPSIS
    Builds Dithershop.exe and dithershop-cli.exe for a release into dist\, with no personal paths
    inside.

.DESCRIPTION
    Rust embeds source paths in panic messages (the cargo registry under your home folder, and
    this checkout). Released binaries must not carry the builder's user name, so the build maps
    the home folder to "~" and the checkout to "." (--remap-path-prefix), then checks the result.

    -UpdateRepo owner/name turns on Help > Check for Updates against that repository's public
    releases (DITHERSHOP_UPDATE_REPO); without it the item stays hidden.
    -Toolchain picks a rustup toolchain, for example "+stable-x86_64-pc-windows-gnu".

.EXAMPLE
    .\packaging\windows\build-release.ps1 -Toolchain +stable-x86_64-pc-windows-gnu
#>
param(
    [string]$UpdateRepo = $env:DITHERSHOP_UPDATE_REPO,
    [string]$Toolchain = ''
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$homeDir = [Environment]::GetFolderPath('UserProfile')
Set-Location $root

# Separate flags with 0x1f (CARGO_ENCODED_RUSTFLAGS), so paths with spaces stay whole.
$sep = [char]0x1f
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$homeDir=~", "--remap-path-prefix=$root=.") -join $sep
Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue
if ($UpdateRepo) {
    if ($UpdateRepo -notmatch '^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$') { throw "UpdateRepo must be owner/name" }
    $env:DITHERSHOP_UPDATE_REPO = $UpdateRepo
} else {
    Remove-Item Env:DITHERSHOP_UPDATE_REPO -ErrorAction SilentlyContinue
}
$env:PHOTOCRAFT_BUILD_SHA = (git rev-parse --short HEAD).Trim()
$env:PHOTOCRAFT_BUILD_DATE = Get-Date -Format yyyy-MM-dd

$cargoArgs = @()
if ($Toolchain) { $cargoArgs += $Toolchain }
$cargoArgs += @('build', '--release', '-p', 'photocraft', '-p', 'photocraft-cli')
# Cargo reports progress on stderr, which Windows PowerShell turns into errors under Stop:
# judge the build by its exit code instead.
$ErrorActionPreference = 'Continue'
& cargo @cargoArgs 2>&1 | ForEach-Object { "$_" }
$code = $LASTEXITCODE
$ErrorActionPreference = 'Stop'
if ($code -ne 0) { throw "cargo build failed" }

New-Item -ItemType Directory -Force (Join-Path $root 'dist') | Out-Null
$strip = Get-Command strip.exe -ErrorAction SilentlyContinue
foreach ($pair in @(@('photocraft.exe', 'Dithershop.exe'), @('photocraft-cli.exe', 'dithershop-cli.exe'))) {
    $from = Join-Path $root "target\release\$($pair[0])"
    $to = Join-Path $root "dist\$($pair[1])"
    if ($strip) { & $strip.Source -o $to $from } else { Copy-Item -Force $from $to }
    # Guard: the builder's home folder must not appear in a released binary.
    $text = [System.Text.Encoding]::ASCII.GetString([System.IO.File]::ReadAllBytes($to))
    if ($text.IndexOf($homeDir, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
        throw "$($pair[1]) still contains the home folder path; not releasing it"
    }
    Write-Host "Built $to"
}
