# Building a native Luma app

Every new Luma desktop application must use `luma-ui` for shared interface components. Luma's target is full coverage of the [Apple Human Interface Guidelines for macOS](https://developer.apple.com/design/human-interface-guidelines/designing-for-macos) that apply to each workflow. Track gaps explicitly. Using this crate alone does not establish parity. Use original or appropriately licensed artwork, fonts and sounds.

## Start with the shared crate

Keep the Rust application in its own directory under `apps/`, with its own Cargo package, binary and window lifecycle. Follow [Terminal](../../apps/terminal/Cargo.toml) for the directory layout. From `apps/<name>/Cargo.toml`, declare the local UI library alongside the approved GPUI version.

```toml
[dependencies]
luma-ui = { path = "../../crates/luma-ui" }
gpui = "=0.3.0"
```

The snippet covers the shared controls only. Use the approved platform bootstrap for a Wayland app. Keep desktop integration optional and verify startup outside Luma. Never import a panel, Dock or compositor module to get a control.

[The public API](src/lib.rs) currently provides these building blocks.

- Use `row()` for horizontal groups with centered children.
- For standard window controls, call `lights` with localized close, minimize and zoom labels. The app handles `WindowAction` and owns confirmation, persistence and shutdown. The current `Hide` variant represents the yellow minimize button. Do not treat it as an app-wide hide command.
- Resolve supported shortcuts through `CommandAction::resolve` and use the binding table for labels. Dispatch only actions the focused view supports. Physical Control belongs to the program. Preserve input composition and the application’s own context.

Example for a window without unsaved work, using labels from the caller's locale catalog.

```rust
use gpui::{Div, Window};
use luma_ui::{WindowAction, lights};

fn controls(window: &Window, labels: [&'static str; 3]) -> Div {
    lights(window, labels, |action, w, _| match action {
        WindowAction::Close => w.remove_window(),
        WindowAction::Hide => w.minimize_window(),
        WindowAction::Full => w.toggle_fullscreen(),
    })
}
```

## When a control is missing

Check the [component guidance](https://developer.apple.com/design/human-interface-guidelines/components) and observe the corresponding Mac interaction. Build the reusable control in `crates/luma-ui` with its first real consumer. Pass localized strings, state and action callbacks in. Keep file operations, terminal sessions, system settings and service access in the app. Avoid speculative abstractions and new resident services. New dependencies need approval.

Before marking a component verified, record the target behavior, observed result, evidence and outstanding differences for each applicable item.

| Check | Evidence |
|---|---|
| Visual states | Compare active, inactive, focused, pressed, hovered and disabled states in light and dark appearances. Include long English and Spanish labels. |
| Interaction | Test pointer hit areas, dismissal, keyboard traversal, focus restoration and [keyboard shortcuts](https://developer.apple.com/design/human-interface-guidelines/keyboards). Verify commands execute once. |
| [Accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility) | Verify accessible names, roles, values, focus visibility, contrast and reduced motion. A GPUI element ID alone is insufficient. |
| Rendering | Save real captures at 1×, fractional scale and 2×. Compare text, icons, alignment, animation interruption and clipping. |
| Efficiency and portability | Measure idle frames, CPU, PSS, VRAM and frame timing before and after on Magnolia. Verify the app can open and close under another Wayland desktop. |

## Adoption inventory at 46d1e61

| Consumer | Shared today | Work remaining |
|---|---|---|
| [Terminal](../../apps/terminal/src/main.rs) | Direct use of lights, row and CommandAction | Tab strip, search, profiles and confirmation surfaces remain local. |
| [Notes](../../experiments/gpui/src/main.rs) | Window controls through the GPUI adapter | Move reusable toolbar buttons and visual states to the crate. Keep note state local. |
| [Finder](../../experiments/gpui/src/finder.rs) and [Settings](../../experiments/gpui/src/settings.rs) | Window controls through the same adapter | Their shared toolbar capsule still lives in [chrome.rs](../../experiments/gpui/src/chrome.rs). Extract it first with both consumers and paired captures. |
| Panel, Dock and launcher | GPUI shell surfaces in the same package | Reuse applicable controls. Ordinary window buttons do not belong on these surfaces. |

GNOME Calculator and Ptyxis are external clients. The compositor has no UI crate requirement. Current shared controls do not yet cover all native menus, appearance tokens, accessibility semantics or macOS window behaviors.

## Application boundary

Use this crate for shared window controls, toolbar actions, navigation, interaction patterns and tokens. Check existing controls before adding another. Use [luma-app](../luma-app/src/lib.rs) for session activation before graphics startup. Keep document registries, file policy, terminal sessions and application actions with the owner.
