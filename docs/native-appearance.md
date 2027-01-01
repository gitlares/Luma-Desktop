# Native window and Dock appearance

This experiment uses original Luma controls and artwork in GPUI. The [Apple materials guidance](https://developer.apple.com/design/human-interface-guidelines/materials) distinguishes the navigation layer from reading surfaces. The [Dock settings guide](https://support.apple.com/en-me/guide/mac-help/mchlp1119/mac) describes user controls. Neither source provides a complete numerical specification for Apple's Dock. The measurements below are estimates from privately supplied screenshots, interpreted at 2×. No Apple template, icon, font, wallpaper or reference screenshot ships in this repository.

| Reference observation | Implementation and remaining difference |
| --- | --- |
| Window controls are about 14 points across with centers 23 points apart, 26 points below the top. | Shared GPUI controls use a thin rim, directional shading, shadow, inactive colors and hover symbols. Notes retains its existing action dispatch. Finder and Settings use the platform window methods. |
| The toolbar is about 52 points tall. The sidebar runs up behind the controls. | Shared logical widths drive the native layouts and the compositor. Notes has a sidebar toggle and separate reading surface. Folder management, rich text tools and a third Notes column remain open. |
| The Settings reference uses a 232-point sidebar, 32-point navigation rows, a 29-point search field and grouped controls. | Only supported pages are present. The preview illustrates tint with original Luma graphics. Account sync, icon variants and third-party theme integration are outside this build. |
| The large Dock icon is about 2.25 times its resting width in the supplied example. The shelf height stays fixed. | At 54 points the current 96-point peak gives 1.78×. A 42-point base can reach approximately 2.29×. Pointer distance weights nearby icons continuously. Reduced motion suppresses growth and bounce. |
| Background colors diffuse through the sidebar. | The ordinary GLES compositor caches at most three native sidebar backdrops. Each uses approximately one texel per eight logical points before the finishing filter. The client text remains at output resolution. Filtering is visual, never a privacy boundary. |

The first input rectangle of the Dock layer describes the shelf and the remaining rectangles cover the visible icon targets. The compositor uses the first rectangle to position the rim inside a fixed backing texture. Animated changes reuse that texture while the underlying content is unchanged. This avoids an extra control channel. The lab Vulkan renderer has a different feature set.

## Design research and licensing

[Dragonfruit](https://github.com/binbuf/dragonfruit/tree/fc57d761e4edb90e4dd161a08e3d4d4177e2fa4f) also uses Smithay and a Rust compositor, with a Qt Quick shell. We reviewed documentation only. Its [license](https://github.com/binbuf/dragonfruit/blob/main/LICENSE.md) covers its own components, design system and scripts under GPL-3.0-or-later. Luma keeps its original code MIT. We have imported no Dragonfruit code, design files, tests or art. Reusing GPL-covered implementation in a combined distributed work would require a separate review of [GPLv3 section 5](https://opensource.org/license/gpl-3-0). Its [third-party notices](https://github.com/binbuf/dragonfruit/blob/main/NOTICE) distinguish the original projects. If needed, review upstream [Tabler](https://github.com/tabler/tabler-icons/blob/main/LICENSE) and [Phosphor](https://github.com/phosphor-icons/core/blob/main/LICENSE) separately and retain their MIT notices. Neither is added here.

Three useful comparisons for future work:

- Compare a [shared design system](https://github.com/binbuf/dragonfruit/blob/main/docs/design/10-design-system.md) and [Settings parity review](https://github.com/binbuf/dragonfruit/blob/main/docs/design/25-system-settings-visual-parity.md) against Luma's small shared Rust view helpers. Measure geometry from our own references and inventory only controls that actually work.
- Use [interaction evidence](https://github.com/binbuf/dragonfruit/blob/main/docs/design/evidence-and-acceptance.md) alongside images. Check a real click above the shelf, preference persistence, focus, and the return path. Keep physical performance evidence separate from virtual visual checks.
- Compare [menu export handling](https://github.com/binbuf/dragonfruit/blob/main/docs/design/06-global-menu.md) against [Luma's proposed fallback](gtk-bridge.md). Test native actions, exported menus and compositor-controlled commands separately. A separate service would need its own cost and lifecycle justification.

## Feather DE

[Feather DE](https://github.com/Zumka1991/feather-de/tree/6b5f6d291046f0c5006c6f3fc20bfce24442a67c) describes a compositor-integrated shell and separate Rust clients with a shared drawing library. Its [license statement](https://github.com/Zumka1991/feather-de#license) applies GPL-3.0-or-later to its original code and artwork. Its fonts have separate terms. This comparison uses published behavior only. Nothing from the project was incorporated into Luma.

- **Glass.** The [project overview](https://github.com/Zumka1991/feather-de#shell-features) describes multiscale blur, a distance-based rim and refraction. Evaluate an independent dual-Kawase filter only if the current low-resolution backdrop fails legibility tests. Compare still frames, overlapping text, moving backgrounds, GPU time and texture allocations. The reported idle figure is not a measurement on Magnolia.
- **Memory.** [Font checks](https://github.com/Zumka1991/feather-de/blob/master/docs/MEMORY_CHECKS.md) suggest tracking fallback families and glyph storage separately. Test Latin text, international text and icon-only controls. Keep normal language fallback intact.
- **Window controls.** [Decorations](https://github.com/Zumka1991/feather-de/blob/master/docs/DECORATIONS.md) distinguish compositor-drawn and client-drawn headers. Validate each with real GTK and Qt applications before considering a policy for third-party clients.
- **Actions.** [Global menu tests](https://github.com/Zumka1991/feather-de/blob/master/docs/APPMENU.md#gtk) are a useful precedent for [the Luma bridge study](gtk-bridge.md). The same normalized actions can feed menu search. Test stale focus and dynamic state first.

## Application browser

The owner's compact and expanded references show two states. The [Spotlight shortcuts](https://support.apple.com/en-mt/guide/mac-help/mchl4d69efd3/27/mac/27) inform the Applications command. Apple's [motion guidance](https://developer.apple.com/design/human-interface-guidelines/motion) describes interaction and accessibility. These references do not establish a timing curve for this transition. Luma uses its own exponential approach with a rate of 24 per second, a 32 ms step cap and a 1% settling threshold. The transition can reverse from its current position. Reduce Motion snaps directly to the destination.

The 560 × 58 logical search field expands into a seven-column grid up to 846 × 580. The shadow follows its input rectangle. Only the fully expanded grid requests a fourth, downsampled backdrop. The catalog and image cache belong to the temporary process. Closing it releases them. This trades warm launch speed for lower residency. Only the Applications control is available in the compact view. The additional scopes, suggestions row and recent ranking in the reference remain open.
