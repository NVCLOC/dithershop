# Motion, animation and video

Any Dither Studio stack can move: a still image becomes a seamless loop, and a video is dithered frame by frame.

![The Motion section](images/studio-motion.jpg)

## The clock

Open **MOTION** in Dither Studio's left column.

| Control | What it sets |
| --- | --- |
| Frames | Length of the animation (a video starts at its own frame count) |
| FPS | Playback and export speed |
| Loop range | The frames that repeat; past the end, time wraps to the start |
| Transport | `|<` first frame, `<` `>` step, **Play**, **Render**, and the playhead slider |

## Temporal patterns

Pick a **Pattern** to animate without keys. **Speed** is whole cycles per loop and **Amount** is strength. Every pattern ends where it began, so loops are seamless.

| Pattern | What moves |
| --- | --- |
| Drift / Scan | The screen slides sideways / downward; particles drift sideways / fall one grid cell per loop; a lens flare's rays turn |
| Orbit / Sway | The screen circles / rocks side to side; a lens flare or the particle field circles / sways |
| Pulse | Threshold rises and falls (offset on Character Screen; brightness on flares and particles; haze on Sky; intensity on Aurora) |
| Breathe | Contrast swells (as Pulse on flares, particles, Sky and Aurora) |
| Flicker | Brightness jumps each frame (screens, flares, particles, aurora) |
| Shimmer | Fresh grain each frame (new placement on Shape Screen and particles) |
| Ripple | Midtones wave; an aurora's or Wave Displace's phase runs a full turn; a flare or the sun grows and shrinks |
| Reveal | Shape and Character Screen cells appear over the first 80% of the loop, in the screen's **Reveal Order** (an ASCII "typing in" effect) |

## Keyframes

1. Move the playhead to a frame.
2. Open **Keys on …** and tick a setting to key it at the playhead.
3. Move to another frame and drag that setting's slider: it reads *(keyed)* and sets a key.
4. Choose each key's ease: Hold, Linear, Ease in, Ease out or Ease in-out.

Any numeric setting can be keyed, including Bend Amount, character Depth and Offset, and glow settings. Keys travel with their effect and save in presets and projects.

**Play** keeps real time and skips slow frames; **Render** draws each frame once and then plays at full speed.

## Export

| Button | Output |
| --- | --- |
| GIF… | A looping GIF |
| PNGs… | Numbered PNG frames in a folder |
| MP4… | An H.264 video, keeping a video's audio in sync |
| Bake to timeline | A video layer in the document, shown in the Timeline panel |

![The Timeline panel](images/timeline.jpg)

## Video

**File › Open Video…** opens an MP4, MOV, M4V, WebM, MKV or AVI as a document with a video layer and timeline. Open Dither Studio on the video layer: frames and FPS follow the clip, and the preview shows the frame at the playhead. Export with **MP4…** to keep the sound.

MP4 and video use **FFmpeg**, which you install separately (`winget install Gyan.FFmpeg`). Dithershop finds it on PATH, or choose `ffmpeg.exe` with **Locate FFmpeg…** in Motion.

## The Timeline panel

**Window › Timeline** shows the document's frames: play, step, scrub, and set the frame rate. A Dither Studio smart filter with motion follows the timeline, so **File › Export › Render Video** renders it too.
