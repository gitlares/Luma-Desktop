# Luma identity

The supplied Luma icon was adapted with ImageGen to remove its outer background. Check luma.png on light and dark backgrounds before packaging. GPUI sets the color of the simplified luma-symbolic.svg menu bar mark. The original source stays private.

## PNG editing prompt

Edit the attached Luma Desktop icon. Only remove the exterior white background and gray shadow outside its rounded square. Preserve the full opaque squircle and its exact design, single folded L, curves, colors, inner gradients and highlights as closely as possible. Square desktop app icon PNG with true transparent exterior, narrow even transparent margins on all sides. No white halo, no mockup, no added elements, no lettering beyond the original L.

## Application icons

These original Luma vector designs are distributed under the repository MIT license. They contain no external artwork or fonts. The shell embeds Finder, Applications, Notes, Terminal, Calculator, Trazo and Settings. Calculator's source lives in `apps/calculator/org.luma.Calculator.svg`. The desktop package installs the Terminal, Trazo and Calculator sources as scalable icons.

The 100-unit viewBox defines the artwork. Keep the outer silhouette free of a white stroke. The shell selects one of twelve cached raster sizes based on physical pixels, capped at 192. See the [Wayland comparison](../../docs/screenshots/2027-01-02-icon-edges/README.md). Use full-color images for applications and keep `folder-symbolic.svg` as the tinted Finder list glyph.

The [Trazo icon](concepts/text-editor.svg) is installed as org.luma.Trazo for the standalone Trazo editor. Notes uses the folded sticky note instead.
