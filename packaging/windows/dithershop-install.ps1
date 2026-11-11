<#
.SYNOPSIS
    Installs Dithershop for the current Windows account as a standard application, or removes it.

.DESCRIPTION
    Copies the app to %LOCALAPPDATA%\Programs\Dithershop, adds a Start Menu shortcut, and
    registers it under Settings > Apps > Installed apps, where Uninstall runs this script with
    -Uninstall. No administrator rights are needed. Preferences and recovery files in
    %APPDATA%\Dithershop belong to the user and survive an uninstall or reinstall.

    Re-running the script upgrades the installed copy in place. It refuses while Dithershop is
    running from the install folder, so the executable is never half-replaced.

    With -AgentControl the Start Menu shortcut also starts Dithershop's local control channel
    (loopback only, bearer token in %APPDATA%\Dithershopgent-control.token), installs
    dithershop-cli.exe beside the app, and writes %APPDATA%\Dithershop\mcp.json: an MCP server
    entry any MCP client (Claude Code, Claude Desktop, Cursor, ...) can use to drive the open app.
    Agents can open and save files only inside the -ReadRoot and -WriteRoot folders.

.EXAMPLE
    ./packaging/windows/dithershop-install.ps1
    ./packaging/windows/dithershop-install.ps1 -Source target/release/photocraft.exe
    ./packaging/windows/dithershop-install.ps1 -Uninstall
    ./packaging/windows/dithershop-install.ps1 -AgentControl -ReadRoot D:\Photos -WriteRoot D:\Photos\Edits
#>
[CmdletBinding()]
param(
    # The built Dithershop executable. Defaults to the packaged build in dist/.
    [string]$Source,
    # The headless/MCP command-line tool. Defaults to dist/dithershop-cli.exe.
    [string]$Cli,
    [switch]$Uninstall,
    # Let MCP agents drive the running app (see the description).
    [switch]$AgentControl,
    [int]$ControlPort = 7878,
    # Folders agents may open files from (the first is searched first) and save into.
    [string[]]$ReadRoot = @([Environment]::GetFolderPath('MyPictures')),
    [string]$WriteRoot = [Environment]::GetFolderPath('MyPictures')
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$AppName = 'Dithershop'
$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\$AppName"
$Exe = Join-Path $InstallDir "$AppName.exe"
$Shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) "$AppName.lnk"
# Per-user uninstall registration: what Settings > Apps lists for this account.
$UninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$AppName"

function Assert-NotRunning {
    $running = Get-Process -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -and $_.Path.StartsWith($InstallDir, [StringComparison]::OrdinalIgnoreCase) }
    if ($running) {
        throw "$AppName is running from $InstallDir (process $($running[0].Id)). Close it and try again."
    }
}

if ($Uninstall) {
    Assert-NotRunning
    Remove-Item -LiteralPath $Shortcut -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $UninstallKey -Recurse -Force -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath $InstallDir) {
        Remove-Item -LiteralPath $InstallDir -Recurse -Force
    }
    Write-Host "$AppName was removed. Your settings in $(Join-Path $env:APPDATA $AppName) were kept."
    return
}

$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot '..\..')
# A release zip holds the app, the CLI and the manual beside this script; a checkout keeps them in dist/.
$Packaged = Test-Path -LiteralPath (Join-Path $PSScriptRoot 'Dithershop.exe')
if (-not $Source) { $Source = if ($Packaged) { Join-Path $PSScriptRoot 'Dithershop.exe' } else { Join-Path $RepoRoot 'dist\Dithershop-Production.exe' } }
$Source = (Resolve-Path -LiteralPath $Source).Path
if (-not (Test-Path -LiteralPath $Source -PathType Leaf)) { throw "-Source must be the Dithershop executable, not a folder: $Source" }
$Icon = Join-Path $RepoRoot 'assets\app-icon\dithershop\dithershop.ico'
if (-not $Cli) { $Cli = if ($Packaged) { Join-Path $PSScriptRoot 'dithershop-cli.exe' } else { Join-Path $RepoRoot 'dist\dithershop-cli.exe' } }
$DataDir = Join-Path $env:APPDATA $AppName
$TokenFile = Join-Path $DataDir 'agent-control.token'
$CliExe = Join-Path $InstallDir 'dithershop-cli.exe'
$Notices = 'LICENSE-MIT', 'LICENSE-APACHE', 'NOTICE', 'ATTRIBUTION.md' |
    ForEach-Object { Join-Path $RepoRoot $_ } | Where-Object { Test-Path -LiteralPath $_ }

Assert-NotRunning
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

# Stage the executable beside its final name, then swap, so a failed copy leaves the old one.
$staged = "$Exe.new"
Remove-Item -LiteralPath $staged -Recurse -Force -ErrorAction SilentlyContinue
Copy-Item -LiteralPath $Source -Destination $staged -Force
# Copy over the old file rather than move: Move-Item refuses an existing destination on some
# systems, and a scanner may hold the old file for a moment, so retry briefly.
for ($try = 1; ; $try++) {
    try { [IO.File]::Copy($staged, $Exe, $true); break }
    catch { if ($try -ge 10) { Remove-Item -LiteralPath $staged -Force; throw }; Start-Sleep -Milliseconds 500 }
}
Remove-Item -LiteralPath $staged -Force
foreach ($file in @($Notices) + @($Icon)) {
    if (-not (Test-Path -LiteralPath $file)) { continue }
    $target = Join-Path $InstallDir (Split-Path -Leaf $file)
    # Explorer keeps the shortcut's icon file mapped; an unchanged file needs no copy, and a
    # locked one must not stop the upgrade halfway (the shortcut and Apps entry come after).
    if ((Test-Path -LiteralPath $target) -and (Get-FileHash -LiteralPath $target).Hash -eq (Get-FileHash -LiteralPath $file).Hash) { continue }
    try { Copy-Item -LiteralPath $file -Destination $InstallDir -Force }
    catch { Write-Warning "Kept the existing $(Split-Path -Leaf $file): $($_.Exception.Message)" }
}
# The HTML manual (Help › Dithershop Manual), built by docs/manual/tools/build.py into dist/manual.
$Manual = if (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'manual\index.html')) { Join-Path $PSScriptRoot 'manual' } else { Join-Path $RepoRoot 'dist\manual' }
if (Test-Path -LiteralPath (Join-Path $Manual 'index.html')) {
    Remove-Item -LiteralPath (Join-Path $InstallDir 'manual') -Recurse -Force -ErrorAction SilentlyContinue
    Copy-Item -LiteralPath $Manual -Destination (Join-Path $InstallDir 'manual') -Recurse -Force
} else {
    Write-Warning "No manual in ${Manual}: Help > Dithershop Manual will say it isn't installed."
}
# A portable marker would send settings next to the exe; an installed copy uses %APPDATA%.
foreach ($marker in 'portable.txt', 'Dithershop.portable') {
    Remove-Item -LiteralPath (Join-Path $InstallDir $marker) -Force -ErrorAction SilentlyContinue
}
# Uninstall runs this script from the install folder, so it works after the repository moves.
$Uninstaller = Join-Path $InstallDir 'uninstall.ps1'
Copy-Item -LiteralPath $PSCommandPath -Destination $Uninstaller -Force

$arguments = ''
if ($AgentControl) {
    if ($ControlPort -lt 1024 -or $ControlPort -gt 65535) { throw "-ControlPort must be 1024-65535" }
    if (-not (Test-Path -LiteralPath $Cli)) { throw "Agent control needs the CLI: build it and copy it to $Cli, or pass -Cli" }
    Copy-Item -LiteralPath $Cli -Destination $CliExe -Force
    New-Item -ItemType Directory -Force -Path $DataDir | Out-Null
    $roots = foreach ($r in $ReadRoot) { (Resolve-Path -LiteralPath $r).Path }
    $write = (Resolve-Path -LiteralPath $WriteRoot).Path
    # The app creates the token file on first launch and reuses it; the bridge reads the same file.
    $parts = @('--control', $ControlPort, '--control-token-file', "`"$TokenFile`"")
    foreach ($r in $roots) { $parts += @('--automation-read-root', "`"$r`"") }
    $parts += @('--automation-write-root', "`"$write`"")
    $arguments = $parts -join ' '
    $server = [ordered]@{ command = $CliExe; args = @('mcp', '--bridge', "127.0.0.1:$ControlPort", '--control-token-file', $TokenFile) }
    $config = [ordered]@{ mcpServers = [ordered]@{ dithershop = $server } }
    # UTF-8 without a byte-order mark: some MCP clients reject JSON that starts with one.
    [IO.File]::WriteAllText((Join-Path $DataDir 'mcp.json'), ($config | ConvertTo-Json -Depth 5), [Text.UTF8Encoding]::new($false))
}

$shell = New-Object -ComObject WScript.Shell
$link = $shell.CreateShortcut($Shortcut)
$link.TargetPath = $Exe
$link.Arguments = $arguments
$link.WorkingDirectory = $InstallDir
$link.IconLocation = "$Exe,0"
$link.Description = 'Dithershop image editor'
$link.Save()

$version = (Get-Item -LiteralPath $Exe).VersionInfo.ProductVersion
$sizeKb = [int]((Get-ChildItem -LiteralPath $InstallDir -File | Measure-Object Length -Sum).Sum / 1KB)
New-Item -Path $UninstallKey -Force | Out-Null
$values = [ordered]@{
    DisplayName     = $AppName
    DisplayVersion  = "$version"
    DisplayIcon     = "$Exe,0"
    InstallLocation = $InstallDir
    UninstallString = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$Uninstaller`" -Uninstall"
    InstallDate     = (Get-Date -Format 'yyyyMMdd')
}
foreach ($name in $values.Keys) {
    New-ItemProperty -Path $UninstallKey -Name $name -Value $values[$name] -PropertyType String -Force | Out-Null
}
foreach ($name in 'NoModify', 'NoRepair') {
    New-ItemProperty -Path $UninstallKey -Name $name -Value 1 -PropertyType DWord -Force | Out-Null
}
New-ItemProperty -Path $UninstallKey -Name EstimatedSize -Value $sizeKb -PropertyType DWord -Force | Out-Null

Write-Host "$AppName $version installed to $InstallDir"
Write-Host "Start Menu: $Shortcut"
if ($AgentControl) {
    Write-Host "Agent control: 127.0.0.1:$ControlPort while Dithershop is open from the Start Menu"
    Write-Host "MCP config:    $(Join-Path $DataDir 'mcp.json')"
}
