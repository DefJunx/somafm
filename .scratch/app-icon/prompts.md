# App icon prompts

Decisions (from the grilling session, 2026-12-14):

- Motif: a radio dial scale. Bone ticks rise from a thin baseline, every other tick longer, plus one taller violet needle about 60% across.
- App icon: about 9 ticks plus the needle on a flat charcoal rounded square at macOS margins, on a transparent background. One soft violet glow on the needle; everything else flat.
- Tray: the same silhouette reduced to about 5 ticks plus the needle, single colour bone on transparent, no glow. Also works as a macOS template image.
- Excluded: text or letters, anything resembling SomaFM's logo, microphones, radio sets, gradients, 3D, gloss, texture.

Palette: charcoal `#16171a`, bone `#e6e1d6`, violet `#8b5cff`.

## 1. App icon master (ChatGPT image generator)

```
A minimalist flat app icon, 1024x1024 pixels, transparent background.

Container: a single rounded square in flat charcoal #16171a, centered, 824x824 pixels (100px transparent margin on every side), corner radius about 185px (macOS app icon proportions). No border, no shadow, no gradient, no texture, no noise.

Motif: the scale of a radio tuning dial, seen flat and straight on. A thin horizontal baseline in bone #e6e1d6 runs across the lower-middle of the square, inset generously from both sides. Nine thin vertical ticks in bone #e6e1d6 rise from the baseline at even spacing, alternating long and short like dial graduations (long, short, long, short ...). Ticks are thin, crisp, with square ends, all the same stroke weight as the baseline.

The needle: one vertical line in vivid violet #8b5cff, a little thicker than the ticks, positioned about 60% of the way across the scale (slightly right of centre). It is clearly taller than every tick, rising well above the long ticks and crossing slightly below the baseline. It has one soft, subtle violet glow around it, the only glow in the image.

Style: geometric, precise, quiet, instrument-like, like a piece of audio hardware. Strong silhouette that stays legible when shrunk to 32x32. Lots of negative space. Perfectly symmetric spacing, pixel-crisp edges.

Do not include: any text, letters, numbers or logos; microphones, speakers, antennas, radio sets, headphones, sound waves or musical notes; gradients, 3D, bevels, gloss, reflections, drop shadows, perspective, background patterns or noise; any colours other than charcoal, bone and violet.
```

Follow-ups if needed:

- "Make the ticks thinner and the needle taller; keep everything else."
- "Reduce the glow by half; it should be a faint halo, not a light beam."
- "Remove anything outside the rounded square; the corners must be fully transparent."

## 2. Tray glyph and flat vector app icon (SVG, for an LLM)

```
Write two standalone SVG files. Output only the SVG code for each, no commentary.

Shared motif: a radio dial scale. A horizontal baseline with vertical ticks rising from it, alternating long and short, plus one taller "needle" line about 60% of the way across. Use only <rect> and <line> elements with square caps, all coordinates on whole numbers, no transforms, no filters except where stated, no text.

File 1: tray.svg (system tray / menu bar icon)
- viewBox="0 0 32 32", no background (transparent).
- Single colour: fill/stroke #e6e1d6 only. It must also work as a macOS template image, so shape is carried by alpha alone.
- Baseline: rect x=3 y=22 width=26 height=2.
- 5 ticks, each 2 units wide, evenly spaced across the baseline, rising from y=22 upward: alternate long (height 10) and short (height 6), starting with long.
- Needle: 3 units wide, at about 60% across (centered near x=19), clearly taller than the long ticks: from y=4 to y=27 (crossing below the baseline). Shift the nearest tick if it would touch the needle, so there is at least 2 units of empty space on each side of the needle.
- Must stay readable at 16x16: no gaps smaller than 2 units, no shape thinner than 2 units.

File 2: icon.svg (flat vector app icon)
- viewBox="0 0 1024 1024", transparent canvas.
- Rounded square: rect x=100 y=100 width=824 height=824 rx=185, fill #16171a.
- Baseline: bone #e6e1d6, 12 units thick, horizontal at about y=640, from x=232 to x=792.
- 9 ticks in bone, 12 units wide, evenly spaced along the baseline, rising from it: alternate long (height 200) and short (height 120), starting with long.
- Needle: violet #8b5cff, 20 units wide, centered at about 60% across the baseline (x near 568), from y=300 to y=690, at least 24 units clear of the nearest tick on each side (nudge ticks if needed).
- One glow on the needle only: a <filter> with feGaussianBlur stdDeviation about 10 on a duplicate of the needle at 35% opacity, drawn behind the needle. No other effects.
```

## Exporting

From the 1024 master (preferably the SVG `icon.svg`): `icon.png` 512, `128x128@2x.png` 256, `128x128.png` 128, `32x32.png` 32, then `icon.ico` (16/24/32/48/64/256) and `icon.icns`. Rasterise `tray.svg` to `tray.png` at 128x128 (`src-tauri/gpui/src/tray.rs` loads it).
