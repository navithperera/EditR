# Retro · Computational Modernism

Retro belongs to the [shared EditR workspace](../docs/macos-design.md). A person editing a note can switch styles and continue the same sentence. Keep the editor, routes, keyboard commands, split views, sheets, tasks and approval controls mounted. Store style separately from appearance and the Home layout.

## What guided the design

The [Mistral homepage](https://mistral.ai/) and [brand system](https://mistral.ai/brand/) pair a precise grid and large, plain type with small areas of intense colour. The [studio case study](https://www.brightscout.com/work/mistral) shows the range of illustration within that structure. [Vibe](https://mistral.ai/products/vibe) and the [documentation](https://docs.mistral.ai/) informed the quieter treatment of working surfaces.

We considered using the grid alone, leading with spectrum graphics, or building each page around an illustration. The first lost character, the second competed with status colours and the third took space from the work. Use the grid throughout, the spectrum for small landmarks and progress, and the bird at moments of orientation. The illustrations and animation are original to EditR.

## Working rules

* **Structure.** Use the shared spacing scale, one-point rules and three-point corners. Keep labels aligned across styles. Preserve system window controls, menus, focus indicators and familiar symbols. In settings, dense lists, review and permissions, reduce decorative detail.
* **Type.** Avenir Next in medium and bold carries prose and headings. JetBrains Mono gives small metadata a consistent rhythm. Respect imported faces and the separate editor preference. Use brackets around real counts, keep accessible labels descriptive and never invent diagnostics, prompts or coordinates.
* **Colour.** Daylight uses warm paper #F7F6F2, ink #191919 and action #AD3016. Midnight uses #15151B, #F2F0E9 and #FFB642. Use the corresponding on-colour from Theme. Cobalt supports links and green indicates success. Reserve the six discrete yellow to red steps in PixelSpectrum for graphics. Keep meaning in words and symbols. Never set body copy in the spectrum.
* **Artwork.** PixelReader is a kingfisher perched on an open notebook. The 21 by 18 cell drawing uses negative space to separate the beak, feet and pages. Draw whole squares at integral scales without interpolation. Inspect the silhouette at actual size on both surfaces. Hide decorative pixels from accessibility. Keep the editor, errors and confirmations clear of mascots.
* **Motion.** PixelActivity advances at eight ticks per second during work. A square chase represents waiting and a travelling crest accompanies writing. Use filled segments only for measured progress and expose the actual percentage. Pause in the background and hold a static pose under Reduce Motion. Never fake completion or keep a decorative timer running on idle pages.
* **Boundaries.** Avoid screen-wide orange fills, gradients in pixel art, CRT effects, terminal chrome, simulated typing, animated wallpaper and copied brand marks. Extend Theme and the existing components. Keep artwork independent of the engine.

## Review

Run `scripts/design-checks.sh --gallery` on macOS. Compare the four list renders in Daylight and four tile renders in Midnight under `build/design`. Inspect `retro-motion.gif` for the selection border, search cycle and writing rhythm. The gallery uses synthetic notes. It does not exercise connected assistants or device permissions. Follow the shared release checklist for live workflows and accessibility.
