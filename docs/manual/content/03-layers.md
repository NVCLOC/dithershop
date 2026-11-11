# Layers, masks and Smart Objects

An image is a stack of **layers**, like sheets of glass: upper layers cover lower ones where they have pixels. The **Layers** panel shows the stack.

![The Layers panel](images/panel-layers.jpg)

## Working with layers

| Task | How |
| --- | --- |
| New empty layer | Layer › New › Layer… (Ctrl+Shift+N), or the + button in the Layers panel |
| Copy the selection to a new layer | Ctrl+J (Layer › New › Layer Via Copy) |
| Cut the selection to a new layer | Ctrl+Shift+J |
| Duplicate a layer | Layer › Duplicate Layer… |
| Show or hide | Click the eye |
| Reorder | Drag in the panel, or Ctrl+[ and Ctrl+] |
| Rename | Double-click the name |
| Opacity and blend mode | The controls at the top of the Layers panel. **Screen** and **Add** brighten, which suits glows and light leaks; **Multiply** darkens. |
| Group | Ctrl+G |
| Merge down / flatten | Layer › Merge Down / Layer › Flatten Image |

The **Background** layer is the bottom layer of a flattened photo. It cannot be transparent or moved below others; double-click it to turn it into a normal layer.

## Masks

A **layer mask** hides parts of a layer without erasing them: black hides, white shows, grey is partly see-through.

1. Make a selection of what should stay visible.
2. **Layer › Layer Mask › Reveal Selection** (or the mask button in the Layers panel).
3. Paint on the mask with black or white to refine it. Click the layer thumbnail to go back to editing pixels.

When a mask is selected, filters and painting apply to the **mask**, not the pixels. Click the layer's picture thumbnail before filtering.

## Smart Objects

A **Smart Object** wraps a layer so filters stay editable and scaling never loses quality. **Layer › Smart Objects › Convert to Smart Object** creates one.

- Filters applied to it (including **Dither Studio**) become **smart filters** listed under it. Double-click one to edit it, click its eye to hide it.
- You cannot paint on, erase or move part of a Smart Object. To do that, **Layer › Rasterize › Smart Object** turns it back into pixels (its smart filters are applied permanently). To keep the editable version, duplicate the layer first (Ctrl+J) and rasterize the copy.

## Adjustment layers and layer styles

**Adjustment layers** (the Adjustments panel, or Layer › New Adjustment Layer) change the colour or tone of everything below without changing the pixels. **Layer styles** (the fx button) add drop shadows, glows, strokes and overlays that update as you edit.

![The Adjustments panel](images/panel-adjustments.jpg)
