<#
.SYNOPSIS
    Builds Dithershop-<version>-x64.msi from dist\ (Dithershop.exe, dithershop-cli.exe, manual\).

.DESCRIPTION
    Needs WiX Toolset 5:  dotnet tool install --global wix --version 5.0.2
    The package is validated with `wix msi validate` afterwards. Per-user packages keep files under
    %LOCALAPPDATA%, which three machine-install rules (ICE38, ICE64, ICE91) flag; those are skipped,
    and every other check runs.

.EXAMPLE
    ./packaging/windows/msi/build-msi.ps1 -Version 1.0.2
#>
param(
    [Parameter(Mandatory)] [ValidatePattern('^\d+\.\d+\.\d+$')] [string]$Version,
    [string]$Out = 'target\release-pkg'
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..\..')).Path
$dist = Join-Path $repo 'dist'
foreach ($need in 'Dithershop.exe', 'dithershop-cli.exe', 'manual\index.html') {
    if (-not (Test-Path -LiteralPath (Join-Path $dist $need))) { throw "dist\$need is missing: build the app and the manual first (see README › Build from source)" }
}
$wix = Get-Command wix -ErrorAction SilentlyContinue
if (-not $wix) {
    $local = Join-Path $env:USERPROFILE '.dotnet\tools\wix.exe'
    if (Test-Path -LiteralPath $local) { $wix = $local } else { throw 'WiX Toolset 5 is not installed: dotnet tool install --global wix --version 5.0.2' }
}
New-Item -ItemType Directory -Force (Join-Path $repo $Out) | Out-Null
$msi = Join-Path (Join-Path $repo $Out) "Dithershop-$Version-x64.msi"
& $wix build (Join-Path $PSScriptRoot 'Dithershop.wxs') -arch x64 -o $msi `
    -d "Version=$Version" -d "Dist=$dist" -d "Repo=$repo" -d "Icon=$(Join-Path $repo 'assets\app-icon\dithershop\dithershop.ico')"
if ($LASTEXITCODE -ne 0) { throw "wix build failed ($LASTEXITCODE)" }
# Windows Installer's own consistency checks (ICE), minus the three a per-user install trips.
& $wix msi validate $msi -sice ICE38 -sice ICE64 -sice ICE91
if ($LASTEXITCODE -ne 0) { throw "MSI validation failed ($LASTEXITCODE)" }
Remove-Item -LiteralPath ([IO.Path]::ChangeExtension($msi, '.wixpdb')) -ErrorAction SilentlyContinue
Write-Host "Built $msi ($([math]::Round((Get-Item $msi).Length / 1MB, 1)) MB)"
