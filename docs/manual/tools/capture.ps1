<#
.SYNOPSIS
    Captures the screenshots for the Dithershop manual by driving a private app instance over the
    control channel. Uses the public-domain "Great Wave" (Hokusai) as the demo image.

.EXAMPLE
    ./docs/manual/tools/capture.ps1 -Exe target/debug/photocraft.exe -Image <folder with great-wave.jpg> -Out target/manual/shots
#>
param(
    [Parameter(Mandatory)] [string]$Exe,
    [Parameter(Mandatory)] [string]$ImageDir,
    [string]$ImageName = 'Great Wave.jpg',
    [string]$Out = 'target/manual/shots',
    [int]$Port = 47871
)
$ErrorActionPreference = 'Stop'
$Out = (New-Item -ItemType Directory -Force $Out).FullName
$ImageDir = (Resolve-Path $ImageDir).Path
$catalog = Get-Content (Join-Path (Split-Path $Out) 'catalog.json') -Raw | ConvertFrom-Json
$config = Join-Path (Split-Path $Out) 'config'
Remove-Item -Recurse -Force $config -ErrorAction SilentlyContinue
$env:PHOTOCRAFT_CONFIG_DIR = $config
$token = Join-Path (Split-Path $Out) 'token'
Remove-Item $token -ErrorAction SilentlyContinue
$app = Start-Process -FilePath (Resolve-Path $Exe) -ArgumentList "--new-instance --control $Port --control-token-file `"$token`" --automation-read-root `"$ImageDir`" --automation-write-root `"$Out`"" -PassThru
$until = (Get-Date).AddSeconds(40)
do { Start-Sleep -Milliseconds 250; if ($app.HasExited) { throw 'app exited' }; try { $p = [Net.Sockets.TcpClient]::new('127.0.0.1', $Port); $p.Dispose(); break } catch { if ((Get-Date) -gt $until) { throw } } } while ($true)
$client = [Net.Sockets.TcpClient]::new('127.0.0.1', $Port); $client.ReceiveTimeout = 120000
$reader = [IO.StreamReader]::new($client.GetStream()); $writer = [IO.StreamWriter]::new($client.GetStream(), [Text.UTF8Encoding]::new($false)); $writer.AutoFlush = $true
$script:n = 0
function Invoke-App([string]$Method, $Params = @{}) {
    $script:n++
    $writer.WriteLine((@{id = $script:n; method = $Method; params = $Params } | ConvertTo-Json -Depth 40 -Compress))
    $r = $reader.ReadLine() | ConvertFrom-Json
    if (!$r.ok) { throw "$Method failed: $($r.error)" }
    $r.result
}
function Try-App([string]$Method, $Params = @{}) { try { Invoke-App $Method $Params } catch { Write-Warning $_; $null } }
function Run-App([string]$c, $p = @{}) { Invoke-App 'engine.execute' @{command = $c; params = $p } }
function Shot([string]$name) { Start-Sleep -Milliseconds 350; $null = Invoke-App 'ui.screenshot' @{path = "$name.png" } }
function Close-Dialogs {
    for ($k = 0; $k -lt 4; $k++) {
        $d = (Invoke-App 'ui.inspect').dialogs | Select-Object -First 1
        if (!$d) { return }
        $null = Try-App 'ui.dialog.cancel' @{dialog = $d.id }
    }
}
function Studio($p) { Invoke-App 'ui.menu.invoke' @{id = 'filter.filterGallery'; params = @{ui = $p } } }
function Wait-Studio { for ($i = 0; $i -lt 100; $i++) { Start-Sleep -Milliseconds 200; $r = Studio @{}; if (!$r.rendering -and $r.previewMs -gt 0) { return $r } } }

try {
    $null = Invoke-App 'auth' @{token = [IO.File]::ReadAllText($token).Trim() }
    $null = Invoke-App 'ui.resize' @{width = 1440; height = 900 }
    Shot 'home'
    $null = Invoke-App 'app.open' @{path = $ImageName }
    $null = Run-App 'image.imageSize' @{width = 1600; resample = 'bicubic' }
    $null = Try-App 'ui.menu.invoke' @{id = 'view.fitOnScreen' }
    Shot 'workspace'

    # Every tool with its options bar.
    foreach ($t in $catalog.tools) {
        try { $null = Invoke-App 'ui.set' @{tool = $t.name } } catch { Write-Warning "tool $($t.name): $_"; continue }
        Shot "tool-$($t.name)"
    }
    $null = Invoke-App 'ui.set' @{tool = 'Move' }

    # A clean layout to compare against: shots of panels, dialogs and menus are cropped to what
    # changed from it (crop.py).
    function Reset-Layout { $null = Try-App 'ui.menu.invoke' @{id = 'window.workspace.resetWorkspace' }; Close-Dialogs }
    Reset-Layout
    Shot 'base'

    # Every panel: open it on a clean layout, capture.
    foreach ($m in $catalog.menus | Where-Object { $_.id -like 'window.panel.*' }) {
        Reset-Layout
        Shot "pre-panel-$($m.id.Substring(13))"
        if ($null -eq (Try-App 'ui.menu.invoke' @{id = $m.id })) { continue }
        Shot "panel-$($m.id.Substring(13))"
        $null = Try-App 'ui.menu.invoke' @{id = $m.id }
    }
    Reset-Layout

    # Each top-level menu, opened by clicking its title.
    $titles = [ordered]@{ File = 60; Edit = 94; Image = 135; Layer = 182; Type = 224; Select = 269; Filter = 314; View = 356; Window = 407; Help = 455 }
    foreach ($menu in $titles.Keys) {
        Shot "pre-menu-$menu"
        $null = Invoke-App 'ui.click' @{x = $titles[$menu]; y = 18 }
        Shot "menu-$menu"
        $null = Invoke-App 'ui.key' @{key = 'Escape' }
        Start-Sleep -Milliseconds 200
    }
    Reset-Layout

    # Common dialogs.
    foreach ($id in 'image.imageSize', 'image.canvasSize', 'image.adjustments.levels', 'image.adjustments.curves', 'image.adjustments.hueSaturation', 'image.adjustments.blackWhite', 'select.colorRange', 'filter.blur.gaussianBlur', 'filter.distort.wave', 'layer.layerStyle.dropShadow', 'edit.preferences.general', 'file.new') {
        Reset-Layout
        Shot "pre-dialog-$id"
        if ($null -eq (Try-App 'ui.menu.invoke' @{id = $id; params = @{} })) { continue }
        Shot "dialog-$id"
        Reset-Layout
        $null = Try-App 'ui.key' @{key = 'Escape' }
    }
    $d = (Invoke-App 'ui.inspect').dialogs | Select-Object -First 1
    $null = Try-App 'ui.menu.invoke' @{id = 'file.new'; params = @{} }
    $d = (Invoke-App 'ui.inspect').dialogs | Select-Object -First 1
    if ($d) { $null = Try-App 'ui.dialog.set' @{dialog = $d.id; field = '__category'; value = 'Instagram' }; Shot 'dialog-new-instagram'; Close-Dialogs }

    # Dither Studio. A stack with motion is applied first so the studio reopens with Motion open.
    $null = Run-App 'layer.smartObjects.convertToSmartObject'
    $palette = @('#0b1020', '#22356f', '#4f7fd6', '#e9efe0')
    $null = Run-App 'filter.ditherStudio' @{ditherStudio = $true; motion = @{duration = 24; fps = 12; pattern = 'drift' }; effects = @(@{filter = 'paletteDither'; params = @{algorithm = 'bayer8'; cellSize = 2; palette = $palette } }) }
    $null = Run-App 'edit.undo'
    $null = Invoke-App 'ui.menu.invoke' @{id = 'filter.ditherStudio'; params = @{} }
    $null = Wait-Studio
    Shot 'studio-overview'
    $null = Studio @{params = @{algorithm = 'floydSteinberg' } }; $null = Wait-Studio; Shot 'studio-diffusion'
    $null = Studio @{params = @{algorithm = 'waveHorizontal'; bend = @(0..32 | ForEach-Object { , @(($_ / 32), [Math]::Round([Math]::Sin($_ / 32 * 6.2832), 3)) }); bendAmount = 30; bendRepeat = 2 } }; $null = Wait-Studio; Shot 'studio-bend'
    $null = Studio @{params = @{bendAmount = 0; algorithm = 'bayer8' } }
    $null = Studio @{add = $true; filter = 'glow'; params = @{threshold = 60; radius = 12; strength = 90; tint = 70; hue = 215 } }; $null = Wait-Studio; Shot 'studio-glow'
    $null = Studio @{add = $true; filter = 'lightOrbs'; params = @{density = 40; spacing = 70; size = 6; tint = 75 } }; $null = Wait-Studio; Shot 'studio-orbs'
    $null = Studio @{delete = $true }; $null = Studio @{delete = $true }
    $null = Studio @{add = $true; filter = 'shapeScreen'; params = @{cellSize = 14 } }; $null = Wait-Studio; Shot 'studio-shapes'
    $null = Studio @{filter = 'characterScreen'; params = @{cellSize = 10; depth = 12 } }; $null = Wait-Studio; Shot 'studio-characters'
    $null = Studio @{delete = $true }
    $null = Studio @{select = 0; frame = 8 }; $null = Wait-Studio; Shot 'studio-motion'
    $null = Studio @{cancel = $true }

    # Asset Search.
    $null = Invoke-App 'ui.menu.invoke' @{id = 'window.panel.assets'; params = @{query = 'seamless rusty metal texture'; search = $true } }
    for ($i = 0; $i -lt 80; $i++) { Start-Sleep -Milliseconds 300; $r = Invoke-App 'ui.menu.invoke' @{id = 'window.panel.assets'; params = @{query = 'seamless rusty metal texture' } }; if (!$r.busy -and $r.thumbnails -ge 8) { break } }
    Shot 'assets'
    $null = Invoke-App 'ui.menu.invoke' @{id = 'window.panel.assets' }

    # Timeline with a baked loop.
    $null = Run-App 'layer.dither.bakeAnimation' @{stack = @{ditherStudio = $true; motion = @{duration = 12; fps = 12; pattern = 'drift' }; effects = @(@{filter = 'paletteDither'; params = @{algorithm = 'bayer8'; cellSize = 2; palette = $palette } }) } }
    $null = Try-App 'ui.menu.invoke' @{id = 'window.panel.timeline' }
    Shot 'timeline'
    Write-Output "captured $((Get-ChildItem $Out -Filter *.png).Count) screenshots"
} finally {
    $client.Dispose()
    if (!$app.HasExited) { Stop-Process -Id $app.Id }
}
