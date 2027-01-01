# Architecture and compatibility

The [Rust compositor](../experiments/compositor/src/main.rs) uses Smithay 0.7.1, EGL and OpenGL ES. The [GPUI shell](../experiments/gpui/src/main.rs) uses wgpu with Vulkan/RADV on Magnolia. Wayland connects clients to the compositor. On the physical backend DRM/KMS and GBM drive the output. Mixing APIs does not establish how many buffers are copied. Trace imports, synchronization and memory before proposing a renderer change.

The GPUI process currently contains Notes, the panel and the Dock. The physical launcher exits when either the shell or the compositor exits. A failed clock extension and a failed shell are distinct cases. Only the first has an isolated demonstration. XDG popup grab handling is incomplete. Test nested submenus, outside clicks, client exit and Escape before relying on external menus.

## Decision records

### ADR 001 · Standalone display and input

**Approved for the first physical experiment only.** Using another compositor simplifies prototyping but delegates input and window policy. Use the existing Smithay backend with optional GBM, libseat and libinput support on Ubuntu LTS. Keep Linux-specific access behind the backend. The seat provider controls device access. libinput supplies events and XKB handles layout and modifiers. Seat loss currently ends the experiment. Verify pause, resume and authorization before general deployment. [Original decision](es/adr/001-sesion-independiente.md).

### ADR 002 · One owner per action

**Proposed.** A compositor cannot infer document selection, tabs or undo history. Independent app bindings drift from menus. Let native apps declare semantic actions and enabled states. Resolve desktop shortcuts in the compositor, local commands in the app and menu labels from the same descriptors. Invalidate stale menu requests on a focus change. Avoid a menu round trip per key. [Original proposal](es/adr/002-acciones-y-atajos.md).

### ADR 003 · Contextual translation

**Proposed.** Preserve client input by default. A global modifier swap breaks terminal control sequences and a late modifier substitution can leave mismatched press and release events. Consider a narrow app profile only where focus, inhibition and event ordering are reliable. Never infer context by inspecting typed content. [Original proposal](es/adr/003-compatibilidad-contextual.md).

## Compatibility targets

| Client | Preferred behavior | Limitation or next check |
|---|---|---|
| Native Luma | App actions drive menus, labels and shortcuts | Notes demonstrates a subset. Shared API remains proposed. |
| GTK and Qt | Use exported actions or menus when available | Test real popups, dialogs, focus changes and fallback to client menus. |
| Electron and browsers | Preserve web and application bindings | App identity does not reveal editor or page context. |
| Terminals | Command+C/V copy and paste, Control+C/D/Z/L reach the terminal | Verify terminal-specific bindings. Unit tests cover compositor pass-through only. |
| Other Wayland apps | Forward unknown combinations unchanged | Respect input methods, dead keys and shortcut inhibition. |
| XWayland | Validate separately when enabled | No current integration. |
| Games, VMs and remote desktops | Preserve captured input and provide a deliberate escape path | Verify grabs and inhibition before enabling remapping. |

A universal third-party menu cannot be assumed. Keep local menus accessible when an application exposes no equivalent actions. Review the [original menu research](es/investigacion/01-menu-global.md), [keyboard matrix](es/investigacion/05-sesion-y-teclado.md) and [workflow roadmap](roadmap.md).

See the [GTK and KDE menu integration review](gtk-bridge.md) for proposed discovery, fallback and licensing checks.
