# Troubleshooting and limits

| Problem | Fix |
| --- | --- |
| The Move tool moves the whole layer, not my selection | The layer is a Smart Object. Rasterize it (Layer › Rasterize › Smart Object), or duplicate it first to keep an editable copy. |
| A filter changed the mask instead of the picture | The mask is selected: click the layer's picture thumbnail, then filter again. |
| Dots look blurry or show moiré | View at 100% (Ctrl+1). Size the image before dithering, and export at that size. |
| A glow doesn't show on thin lines | Raise Glow's Strength; on transparent layers the glow fills empty pixels around the lines. |
| The Dither Studio preview lags | Untick **Live** and press **Refresh**, or raise Cell Size while exploring. |
| Playback skips frames | Use **Render** instead of **Play**. |
| Motion says *FFmpeg not found* | Install FFmpeg (`winget install Gyan.FFmpeg`) or use **Locate FFmpeg…**. |
| Asset Search says Openverse's limit is used up | Wait a minute, or search Wikimedia Commons. |
| Settings lost after Apply | Convert to a Smart Object before Dither Studio, and save as `.pcraft`. |

| Limit | Value |
| --- | --- |
| Effects in one Dither Studio stack | 32 |
| Palette colours | 2–16 |
| Dither exports, plates, SVG, animation | Up to 40 megapixels |
| Copy rendered image | Up to 24 megapixels |
| Animation export | Up to 10,000 frames |
| Bake to timeline, imported video | About 2 GiB of frames |
| Batch | Up to 1,000 images |
