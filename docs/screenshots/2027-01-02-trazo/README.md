# Trazo · January 2, 2027

Local work based on c0ccaa2. Original grim captures in Docker on Linux x86-64, Sway 1.11 headless Wayland, 1080 × 760, scale 1, software rendering. All examples are demo data. No physical baseline was replaced.

- Initial window, Cocoa import and path entry before the Enter fix and before Inter was installed: [first](first.png), [floating](save.png), [path](field.png).
- Enter fix with fallback fonts: [sample](es.png) and [close confirmation](close.png).
- Final Inter build with [demo RTF](Cuaderno.rtf): [Spanish](inter.png) and [English](en.png).

One launch with a wtype virtual keyboard already attached panicked in gpui_platform_linux 0.3.0 at wayland/client.rs:2122 while handling modifiers without a keymap. Starting the window before attaching the synthetic keyboard worked. Physical keyboard startup on Magnolia is unverified.
