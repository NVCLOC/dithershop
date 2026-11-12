# Selections

A selection limits edits to part of the image. It shows as a moving dotted outline ("marching ants").

![The Select menu](images/menu-Select.jpg)

## Making selections

| To select | Use |
| --- | --- |
| A rectangle or ellipse | Rectangular or Elliptical Marquee (M) |
| One row or column of pixels | Single Row / Single Column Marquee |
| A freehand or straight-edged shape | Lasso, Polygonal Lasso, Magnetic Lasso (L) |
| An object such as a person or animal | Object Selection (W): drag a box around it. Best for cut-outs. |
| An area by painting | Quick Selection (W) |
| Areas of similar colour | Magic Wand (W), or Select › Color Range… |
| The main subject, or the sky | Select › Subject, Select › Sky |
| Everything / nothing | Ctrl+A / Ctrl+D |

## Select Subject and Object Selection

**Select › Subject** and the **Object Selection** tool use a learned salient-object model: they find *objects* (an animal, a person, a group of birds, a wave), not just the area whose colour stands out. The model's map decides what the subject is; the edges are then refined against the image's colours and re-cut at full resolution.

- **Fast model (built in):** about a second on most computers.
- **HQ model (optional download):** **Select › Download HQ Subject Model…** fetches a 179 MB model once (checked before it is kept) into the `models` folder of Dithershop's settings folder. From then on Select Subject runs both models together, which finds finer outlines and every one of several subjects; it takes a few seconds.

Select Subject runs in the background: the window keeps working, the status bar shows progress, and **Esc** cancels it. Running it again on the same pixels answers at once.

**Picking one of several subjects.** With the **Object Selection** tool (W), hover over a subject: the model's outline of just that object appears, and a click selects it. Shift-click adds the next one, Alt-click removes one. The model looks at the image once, so moving from object to object is quick.

Agents choose the model with `select.subjectModel`, list the separate objects with `select.objects` and select one with `select.objects {"index": n}` (`auto`, `fast`, `quality`, or `classic` for the older colour-based method).

Hold **Shift** to add to a selection, **Alt** to subtract. **Select › Inverse** (Ctrl+Shift+I) swaps selected and unselected. **Select › Modify** grows, shrinks, smooths or feathers the edge.

## Using a selection

- **Move part of the image**: with a pixel layer selected, drag inside the selection with the Move tool (V). Alt-drag moves a copy. (On a Smart Object, rasterize first.)
- **Copy to a new layer**: Ctrl+J.
- **Fill or delete**: Edit › Fill… or Delete.
- **Mask**: Layer › Layer Mask › Reveal Selection.
- **Limit a filter or Dither Studio**: the effect only changes the selected area.

## Glitch: drag strips around

1. Rasterize the layer if it is a Smart Object.
2. Select a thin horizontal strip with the Rectangular Marquee.
3. Drag it sideways with the Move tool; hold Shift to keep it level. Repeat with other strips.
4. For a pixel-stretch smear, select one row with the Single Row Marquee, press Ctrl+J, then Ctrl+T and drag the box's edge to stretch it.

For automatic glitches, Dither Studio has **Signal Tear** and **Block Compression**.

![Color Range](images/dialog-select.colorRange.jpg)
