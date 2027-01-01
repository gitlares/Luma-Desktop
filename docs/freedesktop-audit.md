# Desktop interoperability audit

Scope: all 34 entries of the [freedesktop.org specification repository](https://specifications.freedesktop.org/) at the time of the Magnolia test, plus related services, Wayland and portal observations. This is a coverage and gap audit of Luma's source and live environment. Conformance requires further protocol tests. The [historical wiki](https://www.freedesktop.org/wiki/Specifications/) includes additional drafts and withdrawn proposals.

## Evidence and limits

- [Compositor initialization](../experiments/compositor/src/main.rs), [delegates](../experiments/compositor/src/delegates.rs), [input](../experiments/compositor/src/input.rs) and [workspaces](../experiments/compositor/src/workspaces.rs) establish what the server actually handles.
- [Shell](../experiments/gpui/src/main.rs), [preferences](../experiments/gpui/src/settings.rs), [network](../experiments/gpui/src/network.rs), [physical launcher](../experiments/compositor/standalone.sh) and [process recovery](../experiments/compositor/session.sh) cover the remaining first-party desktop components. The GTK experiment and Sway test are excluded.
- Magnolia ran Ubuntu 26.04.1 LTS with a real HDMI output. A read-only registry query and private session bus introspection are recorded below. An advertised protocol, installed program or transitive Cargo dependency alone does not demonstrate a working feature.
- **Partial** means some implementation exists. **Host** means the integration belongs primarily to an external provider or package, with interoperability still to verify. **Gap** means no corresponding complete desktop facility in the reviewed implementation. **Legacy** covers X11 paths that need separate validation if XWayland is added.
- **P0** blocks trusted daily use or reliable input. **P1** covers core desktop tasks. **P2** extends compatibility. **P3** covers packaging, optional features and conditional legacy support.

## Specification inventory

| Specification | Status | Priority | Evidence and acceptance test |
|---|---|---|---|
| [appstream](https://www.freedesktop.org/software/appstream/docs/) | Host | P3 | Package metadata belongs to distributions. Validate a Luma metainfo file before packaging. |
| [autostart](https://specifications.freedesktop.org/autostart/latest) | Gap | P1 | The launcher starts two known roles. Test Hidden overrides, TryExec and desktop filtering in an isolated profile before running user entries. |
| [basedir](https://specifications.freedesktop.org/basedir/latest) | Partial | P0 | Private runtime and XDG preferences exist. Check absolute paths, fallbacks, permissions, state and data search order. Keep ephemeral lab profiles separate. |
| [clipboard](https://specifications.freedesktop.org/clipboard/latest) | Legacy | P1 | X11 selection rules do not cover native clients. Test UTF-8 selection ownership and conversion when XWayland is enabled. |
| [clipboard-extensions](https://specifications.freedesktop.org/clipboard-extensions/latest) | Legacy | P2 | No clipboard manager. Test SAVE_TARGETS and owner exit before offering persistence. Avoid retaining sensitive content. |
| [dbus](https://dbus.freedesktop.org/doc/dbus-specification.html) | Partial | P0 | A private session bus and activation environment work. Test service ownership changes, timeouts, sandboxing and cleanup. No direct init binding is needed. |
| [desktop-entry](https://specifications.freedesktop.org/desktop-entry/latest) | Partial | P1 | [Finder](../experiments/gpui/src/applications.rs) honors desktop IDs, basic localization, TryExec and visibility. GIO opened Calculator in a virtual lab. Test actions, field codes, escaping, locale variants and D-Bus activation. |
| [fhs](https://specifications.freedesktop.org/fhs/latest) | Host | P3 | Development binaries run from the build tree. Validate staged install paths, data directories and uninstall against distribution packaging rules. |
| [global-shortcuts](https://specifications.freedesktop.org/global-shortcuts/latest) | Partial | P0 | Reserved shortcuts exist. Audit draft conflict rules and inhibition with games, remoting, terminals and international layouts. Distinguish the separate portal. |
| [help-system](https://specifications.freedesktop.org/help-system/latest) | Host | P3 | No installed Luma help. Test localized help URI handoff to an installed viewer. |
| [icon-naming](https://specifications.freedesktop.org/icon-naming/latest) | Partial | P2 | Finder and the Dock resolve local names and fall back to original marks. Verify symbolic names and size variants. |
| [icon-theme](https://specifications.freedesktop.org/icon-theme/latest) | Partial | P1 | A short theme list covers common sizes. Test inheritance, HiDPI variants and missing icons against a conforming resolver. |
| [idle-inhibit](https://specifications.freedesktop.org/idle-inhibit/latest) | Gap | P0 | No session idle policy. Verify the D-Bus draft separately from Wayland idle inhibition, revocation on disconnect and secure lock. |
| [intent-apps](https://specifications.freedesktop.org/intent-apps/latest) | Gap | P2 | Track the draft for choosing default applications by intent. Test unsupported hosts without overriding user choices. |
| [menu](https://specifications.freedesktop.org/menu/latest) | Gap | P1 | Finder uses a flat list. Test category allocation and merging against the menu specification. The focused application menu is a separate protocol. |
| [mime-apps](https://specifications.freedesktop.org/mime-apps/latest) | Host | P1 | Use the installed resolver for file and URL defaults. Test per-user precedence, removed associations and sandbox handoff. |
| [mpris](https://specifications.freedesktop.org/mpris/latest) | Gap | P2 | No media controls. Test discovery, capability flags, multiple players and owner disappearance. |
| [notification](https://specifications.freedesktop.org/notification/latest) | Partial | P1 | [Optional panel service](../experiments/gpui/src/notifications/bus.rs) on a private bus handles text, replacement, timeout and close signals. Actions, images, portal delivery and persistence remain open. |
| [polkit](https://www.freedesktop.org/software/polkit/docs/latest/) | Host | P0 | No Luma authentication agent. Integrate the distribution's authorization stack before privileged settings. Check denial and cancellation. |
| [recent-files](https://specifications.freedesktop.org/recent-files/latest) | Host | P2 | Temporary Notes does not register files. Respect privacy controls and the user's recent-document store before adding search. |
| [secret-service](https://specifications.freedesktop.org/secret-service/latest) | Host | P0 | The bus lists an activatable provider. Test unlocking and cancellation with dummy data before using credentials. Never build a parallel secret store. |
| [shortcuts](https://specifications.freedesktop.org/shortcuts/latest) | Partial | P1 | XKB keysyms are used directly. Round-trip the standard shortcut syntax independently of macOS display labels. |
| [shared-mime-info](https://specifications.freedesktop.org/shared-mime-info/latest) | Host | P1 | Reuse the installed MIME database. Verify ambiguous globs, content detection and unknown types before opening files. |
| [sound-naming](https://specifications.freedesktop.org/sound-naming/latest) | Gap | P3 | No desktop event sounds. Map known events to existing names, respect mute and check asset rights. |
| [sound-theme](https://specifications.freedesktop.org/sound-theme/latest) | Gap | P3 | Test theme inheritance, disabled sounds and fallback without a new resident player. |
| [startup-notification](https://specifications.freedesktop.org/startup-notification/latest) | Legacy | P2 | No X startup matching. Test client feedback separately from native xdg-activation and focus-stealing prevention. |
| [status-notifier-item](https://specifications.freedesktop.org/status-notifier-item/latest) | Gap | P1 | The Wi-Fi menu is internal. Test watcher and host registration, menu activation, item removal and untrusted icons. |
| [systemtray](https://specifications.freedesktop.org/systemtray/latest) | Legacy | P3 | No X tray manager. Assess a compatibility bridge only for applications missing a modern status item. |
| [terminal-intent](https://specifications.freedesktop.org/terminal-intent/latest) | Gap | P1 | Check terminal selection and argument handling using the draft. Validate a working directory and a command containing spaces. |
| [thumbnail](https://specifications.freedesktop.org/thumbnail/latest) | Host | P2 | No file-thumbnail service in Luma. Use the shared cache with failure records and invalidation. Live window previews are separate. |
| [trash](https://specifications.freedesktop.org/trash/latest) | Host | P2 | Delegate to a file manager. Test restore and name collisions with temporary files across mount points. |
| [wm](https://specifications.freedesktop.org/wm/latest) | Legacy | P2 | Native window management uses xdg-shell. For XWayland verify EWMH active window, workspaces, fullscreen and urgency. |
| [xembed](https://specifications.freedesktop.org/xembed/latest) | Legacy | P3 | No X embedding. Evaluate only with identified legacy clients and a clear focus boundary. |
| [xsettings](https://specifications.freedesktop.org/xsettings/latest) | Legacy | P2 | No X settings manager. Check XWayland font, theme and scale propagation separately from native settings. |

## Live registry and service audit

The physical session advertised exactly these 12 globals via wayland-info. Versions are server maxima.

| Area | Advertised globals | Remaining evidence |
|---|---|---|
| Surfaces | wl_compositor 5, wl_subcompositor 1, wl_shm 2, zwp_linux_dmabuf_v1 5 | Test explicit synchronization, buffer release, unsupported formats and software clients. |
| Windows | xdg_wm_base 6, zwlr_layer_shell_v1 4 | Exercise nested popups, modal parents, resize, cancellation, activation and focus across desktops. |
| Display | wl_output 4, zxdg_output_manager_v1 3, wp_fractional_scale_manager_v1 1, wp_viewporter 1 | Validate physical fractional scale, unplug and per-display behavior. |
| Input | wl_seat 9, wl_data_device_manager 3 | Data-device focus is set. The compositor-originated drag send hook is empty. Test transfer between unrelated clients, owner exit and drag cancellation. |

No advertised session lock, primary selection, text input v3, input method, activation, idle inhibition, pointer constraints, relative pointer, shortcut inhibition, presentation timing, KDE AppMenu or GTK Shell globals were observed. Check the [Wayland protocol catalog](https://wayland.app/protocols/) before adding any extension. An absent global does not rule out a different mechanism for the same user-facing task.

The test bus had active Desktop, Documents and PermissionStore portal services plus the GTK backend. Installed portal versions were 1.21.1 and GTK backend 1.15.3. Introspection showed Account, Camera, DynamicLauncher, Email, FileChooser, GameMode, Inhibit, Location, MemoryMonitor, NetworkMonitor, Notification, OpenURI, PowerProfileMonitor, Print, ProxyResolver, Realtime, Settings, Trash and WebExtensions. ScreenCast, Screenshot, RemoteDesktop and GlobalShortcuts were absent in this session. The [portal API](https://flatpak.github.io/xdg-desktop-portal/docs/) needs end-to-end tests with native and sandboxed clients. A direct lab capture from DRM is not a user-facing screenshot service.

FileManager1 and Secret Service were activatable, without active owners at inspection. Test file URI escaping, Reveal in Files and XBEL history with disposable data. NetworkManager 1.54.3 provided Wi-Fi state via the existing optional nmcli tool. No network configuration was changed.

### Scope outside the current catalog

The older wiki also names X selections, UTF8_STRING, XDND, X Direct Save, X clipboard management, ICC profiles and cursor conventions. Revisit those with XWayland, color management and theming. Media metadata, OpenRaster, application packages, collaborative services and historical configuration proposals have no current Luma consumer. Keep withdrawn specifications out of the implementation backlog. Desktop search, accessibility, the [GTK/KDE menu bridge](gtk-bridge.md) and workspace design require separate review.

## Recommended sequence

1. Gate private work on secure lock, seat revocation, recoverable documents and a supported authorization agent. Re-test failure of each component independently.
2. Use XDG desktop entry discovery, icon themes, MIME defaults and activation for one shared launcher and Dock index. Validate file chooser, URI, notification, clipboard, input method and drag interoperability with GTK, Qt and Electron.
3. Test portal backend selection and add consent-mediated capture and shortcuts only with measured CPU and memory budgets. Evaluate the menu protocols independently. Use existing host services wherever they satisfy the contract.
4. Introduce XWayland only against a named legacy application matrix. Track each required X11 standard and process cost separately.

## Reproduce

From a terminal inside a disposable Luma session with its own environment, use the following read-only commands. Keep raw output private. Record versions and interface names, excluding addresses, device identifiers and application data.

```sh
wayland-info | grep '^interface:'
busctl --address="$DBUS_SESSION_BUS_ADDRESS" list --no-pager
busctl --address="$DBUS_SESSION_BUS_ADDRESS" introspect org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop
```

These commands are Ubuntu lab diagnostics. The desktop runtime has no dependency on busctl. Repeat after backend or distribution changes.
