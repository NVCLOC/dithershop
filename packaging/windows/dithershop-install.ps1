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

    With -AgentControl every launch of Dithershop (Start Menu, a double-clicked file, the taskbar)
    starts its local control channel: loopback only, bearer token in
    %APPDATA%\Dithershop\agent-control.token, settings in %APPDATA%\Dithershop\agent-control.json.
    MCP agents then connect to the window that is already open. It also installs
    dithershop-cli.exe beside the app and writes %APPDATA%\Dithershop\mcp.json: an MCP server
    entry any MCP client (Claude Code, Claude Desktop, Cursor, ...) can use to drive the open app.
    Agents can open files only inside the -ReadRoot folders and save only inside -WriteRoot.
    -AgentGuide copies a Markdown file of rules for agents to %APPDATA%\Dithershop\agent-guide.md;
    the MCP server sends it to every agent when it connects. The MCP server is registered with the
    agent apps found on this computer (Claude Code, Claude Desktop, Codex, Antigravity); each
    config is backed up first.

    -AgentsOnly sets up (or changes) agent control for an existing install, such as one from the
    MSI, without copying the app again.

.EXAMPLE
    ./packaging/windows/dithershop-install.ps1
    ./packaging/windows/dithershop-install.ps1 -Source target/release/photocraft.exe
    ./packaging/windows/dithershop-install.ps1 -Uninstall
    ./packaging/windows/dithershop-install.ps1 -AgentControl -ReadRoot "$HOME\Pictures" -WriteRoot "$HOME\Pictures\Dithershop" -AgentGuide .\agent-guide.md
    & "$env:LOCALAPPDATA\Programs\Dithershop\dithershop-install.ps1" -AgentsOnly -ReadRoot "$HOME\Pictures" -WriteRoot "$HOME\Pictures\Dithershop"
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
    [string]$WriteRoot = [Environment]::GetFolderPath('MyPictures'),
    # Rules for agents (Markdown), sent by the MCP server to every agent. Kept from the last
    # install when omitted.
    [string]$AgentGuide,
    # Only set up agent control for the app already installed (from the MSI or an earlier run).
    [switch]$AgentsOnly
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$AppName = 'Dithershop'
$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\$AppName"
$Exe = Join-Path $InstallDir "$AppName.exe"
$Shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) "$AppName.lnk"
# Per-user uninstall registration: what Settings > Apps lists for this account.
$UninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$AppName"

# An upgrade only waits for the app itself: MCP clients keep dithershop-cli (the agent bridge)
# running, and the upgrade moves a locked CLI aside. Uninstalling removes the folder, so it waits
# for everything.
function Assert-NotRunning([switch]$AllowCli) {
    $running = Get-Process -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -and $_.Path.StartsWith($InstallDir, [StringComparison]::OrdinalIgnoreCase) } |
        Where-Object { -not ($AllowCli -and $_.ProcessName -eq 'dithershop-cli') }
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

$DataDir = Join-Path $env:APPDATA $AppName
$TokenFile = Join-Path $DataDir 'agent-control.token'
$CliExe = Join-Path $InstallDir 'dithershop-cli.exe'

# Registers the MCP server with the agent apps installed for this user, backing each config up.
function Register-AgentApps($server) {
    $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
    $utf8 = [Text.UTF8Encoding]::new($false)
    foreach ($p in @((Join-Path $env:APPDATA 'Claude\claude_desktop_config.json'), (Join-Path $HOME '.gemini\config\mcp_config.json'))) {
        if (-not (Test-Path -LiteralPath (Split-Path $p))) { continue }
        $data = [pscustomobject]@{}
        if (Test-Path -LiteralPath $p) {
            Copy-Item -LiteralPath $p -Destination "$p.bak-$stamp"
            $text = [IO.File]::ReadAllText($p)
            if ($text.Trim()) { $data = $text | ConvertFrom-Json }
        }
        if (-not $data.PSObject.Properties['mcpServers']) { $data | Add-Member -NotePropertyName mcpServers -NotePropertyValue ([pscustomobject]@{}) }
        $data.mcpServers | Add-Member -NotePropertyName dithershop -NotePropertyValue ([pscustomobject]$server) -Force
        [IO.File]::WriteAllText($p, ($data | ConvertTo-Json -Depth 32), $utf8)
        Write-Host "Registered with $p"
    }
    $codex = Join-Path $HOME '.codex\config.toml'
    if (Test-Path -LiteralPath (Split-Path $codex)) {
        $q = { param($v) '"' + (($v -replace '\\', '\\') -replace '"', '\"') + '"' }
        $block = "[mcp_servers.dithershop]`ncommand = $(& $q $server.command)`nargs = [$(($server.args | ForEach-Object { & $q $_ }) -join ', ')]`nstartup_timeout_sec = 60`n"
        $text = if (Test-Path -LiteralPath $codex) { [IO.File]::ReadAllText($codex) } else { '' }
        if ($text) { Copy-Item -LiteralPath $codex -Destination "$codex.bak-$stamp" }
        $pattern = [regex]'(?m)^\[mcp_servers\.dithershop\]\r?\n(?:(?!\[).*(?:\r?\n|$))*'
        $new = if ($pattern.IsMatch($text)) { $pattern.Replace($text, [Text.RegularExpressions.MatchEvaluator] { param($m) "$block`n" }, 1) } elseif ($text) { $text.TrimEnd() + "`n`n" + $block } else { $block }
        [IO.File]::WriteAllText($codex, $new, $utf8)
        Write-Host "Registered with $codex"
    }
    if (Get-Command claude -ErrorAction SilentlyContinue) {
        & claude mcp remove dithershop --scope user *> $null
        & claude mcp add dithershop --scope user -- $server.command @($server.args) *> $null
        if ($LASTEXITCODE -eq 0) { Write-Host 'Registered with Claude Code' }
    }
}

# Writes the agent settings every launch reads, the MCP entry and the guide, then registers.
function Set-AgentControl {
    if ($ControlPort -lt 1024 -or $ControlPort -gt 65535) { throw "-ControlPort must be 1024-65535" }
    New-Item -ItemType Directory -Force -Path $DataDir | Out-Null
    New-Item -ItemType Directory -Force -Path $WriteRoot | Out-Null
    $roots = foreach ($r in $ReadRoot) { (Resolve-Path -LiteralPath $r).Path }
    $write = (Resolve-Path -LiteralPath $WriteRoot).Path
    # Every launch reads these (apps/photocraft/src/agent_config.rs), so the shortcut needs no
    # arguments. The app creates the token file on first launch; the bridge reads the same file.
    $agent = [ordered]@{ port = $ControlPort; tokenFile = $TokenFile; readRoots = @($roots); writeRoot = $write }
    [IO.File]::WriteAllText((Join-Path $DataDir 'agent-control.json'), ($agent | ConvertTo-Json -Depth 4), [Text.UTF8Encoding]::new($false))
    $GuideFile = Join-Path $DataDir 'agent-guide.md'
    if ($AgentGuide) { Copy-Item -LiteralPath (Resolve-Path -LiteralPath $AgentGuide).Path -Destination $GuideFile -Force }
    $mcpArgs = @('mcp', '--bridge', "127.0.0.1:$ControlPort", '--control-token-file', $TokenFile)
    if (Test-Path -LiteralPath $GuideFile) { $mcpArgs += @('--guide-file', $GuideFile) }
    $server = [ordered]@{ command = $CliExe; args = $mcpArgs }
    $config = [ordered]@{ mcpServers = [ordered]@{ dithershop = $server } }
    # UTF-8 without a byte-order mark: some MCP clients reject JSON that starts with one.
    [IO.File]::WriteAllText((Join-Path $DataDir 'mcp.json'), ($config | ConvertTo-Json -Depth 5), [Text.UTF8Encoding]::new($false))
    Register-AgentApps $server
    Write-Host "Agents may read: $($roots -join ', ')"
    Write-Host "Agents save into: $write"
}

if ($AgentsOnly) {
    if (-not (Test-Path -LiteralPath $CliExe)) { throw "Dithershop isn't installed in $InstallDir (install it with the MSI or this script first)" }
    Set-AgentControl
    Write-Host "Agent control is on: 127.0.0.1:$ControlPort whenever Dithershop is open (restart Dithershop if it is open)"
    Write-Host "MCP config: $(Join-Path $DataDir 'mcp.json')"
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
$Notices = 'LICENSE-MIT', 'LICENSE-APACHE', 'NOTICE', 'ATTRIBUTION.md' |
    ForEach-Object { Join-Path $RepoRoot $_ } | Where-Object { Test-Path -LiteralPath $_ }

Assert-NotRunning -AllowCli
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
    if (-not (Test-Path -LiteralPath $Cli)) { throw "Agent control needs the CLI: build it and copy it to $Cli, or pass -Cli" }
    # MCP clients keep the bridge running, which locks the CLI: Windows lets a running program be
    # renamed, so the old copy moves aside and is deleted by a later install.
    Get-ChildItem -LiteralPath $InstallDir -Filter 'dithershop-cli.old-*.exe' -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath $CliExe) {
        try { Copy-Item -LiteralPath $Cli -Destination $CliExe -Force }
        catch {
            Rename-Item -LiteralPath $CliExe -NewName "dithershop-cli.old-$(Get-Date -Format yyyyMMddHHmmss).exe"
            Copy-Item -LiteralPath $Cli -Destination $CliExe -Force
        }
    } else {
        Copy-Item -LiteralPath $Cli -Destination $CliExe -Force
    }
    Set-AgentControl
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
    Write-Host "Agent control: 127.0.0.1:$ControlPort whenever Dithershop is open"
    Write-Host "MCP config:    $(Join-Path $DataDir 'mcp.json')"
}
