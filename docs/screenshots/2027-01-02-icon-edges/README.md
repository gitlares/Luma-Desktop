# Application edges · January 2, 2027

Local work based on c894b5e. Sway headless on Linux x86-64, GPUI 0.3.0, software rendering, 1080 × 760 at scale 1. The isolated comparison used the actual app_tile function with Dock and non-Dock shadows, not a capture of a full Luma session. Rows show 96, 60, 42, 33 and 24 logical pixels. Each image is an unedited grim capture.

- [Original](before.png) with the white SVG stroke and one 192-pixel texture.
- [Stroke removed](after.png) with the same single texture.
- [Size experiment](sizes.png) using the closest raster width. Upscaling 32 to 33 softened details.
- [Final](final.png) choosing the next available size at or above the requested physical width, capped at 192. Verify fractional scales and magnification on physical hardware before accepting a baseline.
