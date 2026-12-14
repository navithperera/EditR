# EditR for macOS

## Design constitution

One workspace has four visual styles. People should be able to change style in the middle of a sentence. Keep the same destinations, commands, inspection panels, confirmation steps, focus order and reading width in every style. Keep active work visible and disclose specialist controls where they are used. Preserve approval, privacy, undo and recovery paths even when they are rarely used.

Use SwiftUI and AppKit on macOS 26. Keep view files flat. Use system controls and SF Symbols. No theme-specific screen trees, global mutable palette, extra UI dependency or remote font. Never tie a view identity, data load or task to style. Preserve existing preference keys. Give every custom action a keyboard path and accessible name. Convey state in words or symbols as well as colour.

## Audit and decisions

The main cost was competing controls. Home showed eight equal tiles even with nothing waiting and another grid of eight actions. The large live voice prompt preceded the entire library. Chat repeated its state through an animated mark and text. Settings offered two style selectors. The original title bar lets its selection glide before mounting expensive content. Keep this interaction. Branches around entire content views changed identity when switching to or from Native. Atlas read a process-wide theme. The Markdown editor reapplied attributes on unrelated updates.

Keep the strengths of the original app, including one split view, existing vault and chat models, the editor's undo manager, explicit permissions, the Atlas layouts, familiar shortcuts, bundled typefaces and seed-based OKLCH colours.

| Place | Responsibility |
| --- | --- |
| Window | Home, Atlas and Chat in the original draggable title bar control and View menu. Use ⌘1, ⌘2 and ⌘3. Route both through the same focused binding. Keep ⌘N, ⌘K and ⇧⌘B. Show the inspector button only where available. |
| Sidebar | Folder menu, contextual list, approval mode, sync time and Settings. Show recent titles and kind symbols. Paths remain in help, Atlas and the inspector. Keep the Home return action available when a recent note is open. |
| Home | Offer list and tile layouts. Pending decisions first, then collections and hands-free access. Keep the operator and scope visible. Put maintenance, import and briefing export under Organize. The memory count opens Atlas. |
| Notes | Keep document identity scoped to the vault and path. Respect the editor font and size in every style. Avoid restyling on unrelated updates. The inspector edits metadata. Collapsed details are available with it closed. |
| Atlas | Prioritise the map. Keep layout, camera controls, legend and Add Memory. Use Settings › Search & Atlas to set the opening layout. In-session switches leave that preference intact. Resolve colours in the displaying window. |
| Chat | Keep the conversation and composer on a common reading axis. Solo, Group and Council are one segmented control and share one transcript. Solo is the default; a chip under the composer names the model and effort and opens the effort slider, each stop a model with its own effort. Keep live status, folder sharing and Computer Use visible. Use native effort adjustment with haptic feedback at band changes. |
| Review and search | Keep approval separate from appearance. Name the effect of changing write policy. Mark inserted and removed lines. Give failed previews a retry. Show search progress, errors and no matches in the palette. |
| Settings and sheets | Group memories and connections. A single set of previews selects style. Keep appearance independent. Offer local model setup after vault selection. Preserve pairing, remote sharing and recovery warnings. |

## Visual contract

* Native uses system typography, system selection and system toolbar material. Restrict custom glass to floating controls. Use an opaque surface when Reduce Transparency is enabled.
* Folio uses Newsreader or the user's sans heading choice, warm paper, fine rules, restrained rust accents and cool link ink. Keep controls legible in sans.
* Bloom uses the existing accent preference as a seed, with related navigation, surface, container and ink tones. Use rounded shapes for controls and small tonal icon backgrounds. Preserve the same row geometry.
* Retro uses the [Retro design rules](../Design/RETRO.md) for typography, pixel art and progress. Keep the same destinations and labels.
* Keep the 250 pt ideal sidebar, 320 pt for review, conflicts and history, 40 pt minimum Home rows, 720 pt Home column and 760 pt conversation column. Keep text flexible. Avoid aligning with fixed spaces or changing dimensions per style.
* WindowTheme supplies appearance and style. Theme resolves colours, typography, contrast, shapes and motion. Keep editrCanvas, editrCard and editrField structurally stable. A floating control may swap its background only. Avoid deferred work on style changes. Respect Reduce Motion. The editor keeps its own line metrics.

## References and limits

The installed Duet welcome screen showed a serif headline, compact sans copy, quiet neutral surfaces and a single high-contrast main action. The two supplied recordings showed a stable composer as adjacent panels moved, restrained selection feedback, and compact theme previews that stayed in place during changes. Keep navigation and the Settings form anchored while colours change. [Anthropic's description](https://claude.com/resources/articles/claude-duet-waitlist-lifted) describes prioritised decisions and an ongoing conversation. The ordering of EditR's queue and the quieter chat are our interpretation. [Apple's Liquid Glass guidance](https://developer.apple.com/documentation/technologyoverviews/adopting-liquid-glass) informed the toolbar and sparse floating materials. [Google's Material 3 guidance](https://developer.android.com/develop/ui/compose/designsystems/material3) informed colour roles, type and shape. Bloom uses EditR's own colour math.

## Verification for future changes

Run `make verify` and, in a macOS desktop session, `scripts/design-checks.sh`. The latter mounts the production Markdown input inside the shared modifiers, makes a real edit, checks all twelve directed transitions at two speeds and two window sizes, then exercises undo and redo. It also checks 256 foreground and surface combinations. Keep test vaults isolated with EDITR_SUPPORT_DIR. Never use personal notes in screenshots.

Before release, compare Home, an edited note, search results, Atlas, chat, permissions, review and Settings in light and dark. Exercise sidebar resizing, inspector state, long translated labels, VoiceOver, full keyboard access, increased contrast and reduced motion and transparency. Repeat during streaming, model progress and a device interruption. Do not infer coverage of these scenarios from the editor test alone.
