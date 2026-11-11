# Getting started

Dithershop is a layered image editor with a full dithering studio built in. This manual covers every tool, panel and menu, and walks through the dithering, animation and export workflows step by step.

![The Dithershop workspace with an image open](images/workspace.jpg)

## Install and open

Open the Start menu (Windows) or your application menu (Linux) and type **Dithershop**. To install, upgrade or remove it, see [Files, export and installing](files.html#installing).

When Dithershop starts you see the **Home** screen: create a new file, open one, or pick a recent file.

![The Home screen](images/home.jpg)

## Your first dithered image

1. **File › Open…** (Ctrl+O) and choose a photo.
2. **Filter › Dither Studio…**. The studio fills the window with a live preview.
3. Pick a screen under **TREATMENTS** on the left (try *Floyd–Steinberg* or *Bayer 8×8*).
4. On the right, set **Cell Size**, **Threshold** and **Contrast**, and choose colours under **PALETTE**.
5. Click **Apply stack**. It is one undoable step: Ctrl+Z takes it back.
6. **File › Export › Export As…** to save a PNG.

To keep the dither editable, choose **Layer › Smart Objects › Convert to Smart Object** before opening Dither Studio. The stack is then a *smart filter*: double-click it in the Layers panel to change any setting later. Save as `.pcraft` to keep everything.

## Getting help

- **Help › Dithershop Manual** (F1) opens this manual.
- Hover over any button for its name and shortcut.
- **Edit › Search** (Ctrl+F) finds any menu command by name.
