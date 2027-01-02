# Architecture and compatibility

The [Rust compositor](../experiments/compositor/src/main.rs) uses Smithay 0.7.1, EGL and OpenGL ES. The [GPUI shell](../experiments/gpui/src/main.rs) uses wgpu with Vulkan/RADV on Magnolia. Wayland connects clients to the compositor. On the physical backend DRM/KMS and GBM drive the output. Mixing APIs does not establish how many buffers are copied. Trace imports, synchronization and memory before proposing a renderer change.

The [physical launcher](../experiments/compositor/session.sh) supervises the compositor, the panel with its Dock and a separate Notes owner. A one-shot reader can defer Notes until the first launch. Settings runs in its own GPUI process. A bounded panel restart keeps client windows alive. After a compositor failure the launcher restarts it up to three times and reopens Luma's own apps. Other clients close. XDG popup grab handling is incomplete. Test nested submenus, outside clicks, client exit and Escape before relying on external menus.

## Decision records

### ADR 001 · Standalone display and input

**Approved for the first physical experiment only.** Using another compositor simplifies prototyping but delegates input and window policy. Use the existing Smithay backend with optional GBM, libseat and libinput support on Ubuntu LTS. Keep Linux-specific access behind the backend. The seat provider controls device access. libinput supplies events and XKB handles layout and modifiers. Seat loss pauses output and input and the session resumes when the seat returns. Console switches are verified on Magnolia with logind. Verify seatd, suspend and authorization before general deployment. [Original decision](es/adr/001-sesion-independiente.md).

### ADR 002 · One owner per action

**Proposed.** A compositor cannot infer document selection, tabs or undo history. Independent app bindings drift from menus. Let native apps declare semantic actions and enabled states. Resolve desktop shortcuts in the compositor, local commands in the app and menu labels from the same descriptors. Invalidate stale menu requests on a focus change. Avoid a menu round trip per key. [Original proposal](es/adr/002-acciones-y-atajos.md).

### ADR 003 · Contextual translation

**Proposed.** Preserve client input by default. A global modifier swap breaks terminal control sequences and a late modifier substitution can leave mismatched press and release events. Consider a narrow app profile only where focus, inhibition and event ordering are reliable. Never infer context by inspecting typed content. [Original proposal](es/adr/003-compatibilidad-contextual.md).

### ADR 004 · Evaluate Vulkan composition on Magnolia

**Approved for isolated physical tests.** The owner approved optional ash, Naga and wgpu dependencies to compare the two Vulkan paths on Magnolia. Keep the existing GLES compositor as the control. The [hardware capability check](development-log.md#vulkan-capability-check-on-magnolia) establishes that a Vulkan trial is worth testing. It does not prove lower memory or complete DMA-BUF interoperability.

1. Identify the actual client and scanout formats, modifiers, strides and synchronization requirements. Trace imports, copies and GPU allocations through the existing path.
2. In an isolated trial with the same Wayland clients, import a real panel buffer, composite over the same wallpaper and present into the existing two GBM scanout buffers. Verify opaque alpha for XRGB, color fidelity, synchronization and safe buffer reuse. Retain damage tracking and the idle path. Do not insert CPU readback into normal rendering.
3. Before switching defaults, repeat the physical comparison with feature parity, including client compatibility, shadows, glass and cursor. Alternate builds, isolate earlier labs, and measure at least three idle and motion intervals per scene. Include the panel, compositor and on-demand helper in the empty scene. Separately report the same client workload, VRAM, GPU time, CPU, PSS, frame intervals and visual regressions.

The alternatives are to keep GLES and address panel residency first, or to trial a Vulkan renderer and pay the cost of implementing imports, fences, rendering and effects. Favor the latter only if repeated gains justify its maintenance cost. Any new dependency needs review before implementation. One API across processes does not imply a single device context or shared allocations.

Both Vulkan variants share a [scene and damage tracker](../experiments/compositor/src/vulkan.rs), an [import adapter](../experiments/compositor/src/vulkan/memory.rs) and a [WGSL kernel](../experiments/compositor/src/vulkan.wgsl). The raw variant uses ash with build-time Naga translation. The managed variant uses wgpu 31.0.1 for device creation, pipeline validation and dispatch. It needs Vulkan HAL access for external storage buffers and queue ownership. Both keep the GPUI process independent so that a panel failure can leave client documents intact.

The [wgpu Vulkan HAL](https://docs.rs/wgpu-hal/31.0.1/wgpu_hal/vulkan/struct.Device.html#method.texture_from_dmabuf_fd) also exposes single-plane image import. The trial deliberately uses linear buffers through [externally owned Vulkan handles](https://docs.rs/wgpu-hal/31.0.1/wgpu_hal/vulkan/struct.Buffer.html#method.from_raw_externally_owned) and [wgpu's HAL interface](https://docs.rs/wgpu/31.0.1/wgpu/struct.Device.html#method.create_buffer_from_hal) to hold the input representation constant. It does not establish the cost of tiled image sampling or a shared in-process device. Reconsider the default after wider client validation and repeated [physical tests](renderer-lab.md).

### ADR 005 · Compositor lock and local account verification

**Approved for an experimental release.** The compositor owns visibility and input. A short-lived, unprivileged Rust helper calls the system Linux-PAM library. The desktop can stay locked through a panel failure and deny access after a failed check. The login manager still starts new sessions. A panel overlay alone cannot enforce focus or protect secondary outputs. The tradeoff is a Linux-specific authentication adapter and additional code in the compositor. See [the lock boundary, reproduction steps and limits](session-lock.md).

### ADR 006 · Accounts and the login screen

**Approved on January 2, 2027**, including the `accountsservice` package. The owner asked for a graphical login screen and a Users & Groups pane. Physical validation remains open.

Luma keeps no account data or passwords. Ubuntu's own parts do the work, and Luma draws the windows.

| Task | Owner |
|---|---|
| Check the password and open the session | greetd with PAM. The login screen only speaks its protocol. |
| Create, rename, edit and delete accounts | AccountsService over D-Bus, started on demand. |
| Ask an administrator for permission | polkit. Settings registers its own authentication agent only while a change is pending. |
| Change your own password | `/usr/bin/passwd`, with both passwords on standard input. |
| Change between people | A second greetd on consoles 8 to 12, from the template `luma-switch@`. A polkit rule lets whoever is at the computer start only that unit. |
| Choose who logs in automatically | A systemd template that writes `/etc/luma/autologin`, behind polkit. |

- Passwords travel through pipes, sockets and D-Bus only. They never appear in arguments, files or logs, and the buffers Luma owns are wiped after use. AccountsService receives a yescrypt hash.
- Ubuntu's policy lets one administrator password cover the changes that the same Settings window makes in the next five minutes. Other programs have to ask again.
- Luma refuses to delete or demote the last administrator.
- The login screen is a fullscreen client of the same compositor. It runs as greetd's own user, starts no session and exits after login, so it adds no resident process.
- If the login screen does not draw in time or stops, tuigreet takes its place. The other consoles keep their text login, and `luma.text` on the kernel command line skips the graphical screen.

- Renaming changes only the visible name. The account name, its number and its home folder stay.
- The session left behind is locked first, and any session locks again when its console returns while someone else is logged in. Open sessions are found in `/proc`, from the owner and console of each compositor, so no service keeps a list. The login screen shows an open session instead of starting another for the same person.
- After the time chosen in Settings, Lock Screen, the compositor turns the displays off. Input turns them on again and is not delivered to anyone. A password is needed after the chosen delay. Video players and presentations prevent it through `idle-inhibit`.
- Nothing locks an account whose password is empty or disabled, such as the one on live media, because PAM would never open it again.

Alternatives: GDM brings GNOME Shell and its memory. SDDM brings Qt. Writing to `/etc/shadow` from a Luma helper would duplicate security code that Ubuntu already maintains. A failure of AccountsService on a supported system, or a second desktop that needs the same pane, would reopen the decision.

The lock and the login screen share the same account data and measurements, drawn by the compositor in one case and by GPUI in the other. Guest access, editing groups, screen savers and sleep are not included. Changing users needs systemd. Elsewhere the menu does not appear.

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

## Application process decision

Use [per-session application ownership](application-architecture.md) for native applications. Keep GPUI, luma-ui, Smithay and native Wayland. This supersedes the initial process-per-document design for Trazo. The independent Notes owner remains separate from the panel.
