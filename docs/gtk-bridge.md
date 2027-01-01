# GTK integration research note

Status: proposed investigation. No new dependency or resident service has been approved.

| Integration | Inputs | What Luma can offer |
|---|---|---|
| Native | A Luma application publishes semantic actions, menu hierarchy and state | Full menus, shortcuts and search from the same action definitions |
| Compatible | An external application exports menus or actions | Show only verified commands, preserve enabled state and parameters, and keep local controls available |
| Universal | Only compositor-managed window state is known | Minimize, hide, switch and request close. Do not infer document commands from pixels. |

Investigate **luma-gtk-bridge** independently from compositor and input work. A GTK menu button can have an internal [menu model](https://docs.gtk.org/gtk4/method.MenuButton.set_menu_model.html) that a Wayland surface does not expose. An exported action group alone does not define labels, ordering, grouping or the active document.

1. Test exported D-Bus menus first, then exported GAction groups. Verify window identity, focus changes, typed parameters, availability and stale requests. Match native and Flatpak installations.
2. Compare an opt-in GTK 4 integration with AT-SPI discovery for applications without exports. Evaluate permissions, privacy, accessibility effects, failure isolation, version support, overhead and maintenance. Treat a GTK fork as a high-maintenance alternative. Never bypass application isolation.
3. Prototype a single action source for the global menu, shortcut labels and launcher search. Keep discovery off the keyboard path. Revoke stale actions on focus, disconnect or permission changes. Do not require a particular init system.
4. Publish a per-application compatibility matrix and resource measurements before proposing implementation. Keep the universal window menu and the application's own interface usable if discovery fails.

## Protocol review for Wayland

Before attempting any integration inside GTK, test the following with a Luma compositor build in a private session.

| Reference | Evidence and experiment |
|---|---|
| [KDE AppMenu XML](https://wayland.app/protocols/kde-appmenu) | org_kde_kwin_appmenu_manager.create associates a menu object with a wl_surface. set_address supplies a service name and object path. Resolve com.canonical.dbusmenu separately. Check whether Qt actually selects an exporter on native Wayland. A registrar using X11 window IDs alone is insufficient. |
| [GTK Shell XML](https://wayland.app/protocols/gtk-shell) | gtk_surface1.set_dbus_properties supplies the unique bus name and optional app, window and menu paths. Resolve org.gtk.Menus and org.gtk.Actions separately. An absent path cannot identify a private popover. Confirm the supported interface version before advertising it. |
| [Orbit Global Menu](https://github.com/Unmade760/orbit-global-menu) and its [application notes](https://github.com/Unmade760/orbit-global-menu/blob/main/docs/enabling-menus.md) | Study focused menu search, JSON mappings and GTK 3/4 applications that explicitly set a menubar. Results under Mutter are evidence for a prototype, not a Luma test. Orbit declares GPL-3.0-or-later. Use it as behavioral research only. |
| [Vala Panel AppMenu](https://github.com/rilian-la-te/vala-panel-appmenu) | Examine older GTK module and menu importer boundaries. Verify toolkit versions and licensing separately before any reuse. Do not assume GTK 4 support. |

The February 2026 KDE issue mentioned in discussion has no verified issue ID here. Do not cite it as evidence. The protocol descriptions support testing both paths without requiring KWin or GNOME Shell. They do not guarantee client support.

### Feasibility matrix before implementation

| Family | First test | Confidence |
|---|---|---|
| Native Luma | Switch two windows and verify enabled actions and search targets | Under our control, API still pending |
| Qt 5, Qt 6 and KDE | Check each plugin and version for an AppMenu address and working D-Bus endpoint | Promising with export, otherwise unknown |
| GTK 3 and GTK 4 | Use a menubar fixture alongside a private hamburger menu | Promising for explicit menu exports only |
| LibreOffice | Identify actual backend and integration package | Conditional |
| Firefox, VS Code, Electron | Record application version, native Wayland vs XWayland and export settings | Conditional, no XWayland support in Luma yet |
| libadwaita or GTK 4 without exports | Keep local menus and provide window controls | No universal extraction demonstrated |

### Common action model

Treat protocol endpoints as client claims. Resolve the focused surface, validate the bus owner and object path, track owner changes and drops, scope window vs application actions and reject stale generations after focus changes. Normalize source, action ID, hierarchy, localized label, target type/value, enabled and checked state, shortcut and window identity. Reuse this model for the panel, launcher search and keyboard labels. The proposed Luma Menu Service may start as a module, with no extra daemon. Avoid D-Bus calls per keystroke.

If a fallback mapping is worth testing, use an explicit opt-in, version-scoped profile. For example, investigate the following data for GNOME Text Editor. This example is unverified and intentionally inert.

```json
{"app_id":"org.gnome.TextEditor","menu":"File","action":"New","candidate_shortcut":"Ctrl+N","verified":false}
```

A shortcut cannot establish whether a command is enabled, what document it targets, or whether an open dialog changes its meaning. Prefer exported actions and never invoke an unverified mapping automatically. Measure focus churn and menu latency with real clients before approving an adapter. No dependency, protocol implementation or external source code was added by this review.

### External evidence · January 1, 2027

[Feather's Qt and GTK report](https://github.com/Zumka1991/feather-de/blob/6b5f6d291046f0c5006c6f3fc20bfce24442a67c/docs/APPMENU.md#gtk) includes a later GTK section after the initial Qt milestone. It reports nested GTK 3 and GTK 4 tests with explicit menubars. Check the same behaviors independently in Luma with original fixtures. Exercise a disabled action, a toggle, a submenu, a target value, a changed action and a focus switch. Ensure previous subscriptions end, malformed graphs are bounded and a shortcut label is only shown when supported by evidence. An internal popover without an export remains outside this path. Do not advertise a global menubar until the exported actions remain reachable on failure. This is a research reference under GPL-3.0-or-later.

## Optional surface address lab

Build the compositor with `--features menu-lab` for isolated protocol checks. The ordinary HDMI build keeps this experiment disabled. It registers GTK shell v1 and KDE AppMenu v2. The GTK declaration describes only the first wire version of the [GTK interface](https://github.com/GNOME/gtk/blob/main/gdk/wayland/protocol/gtk-shell.xml). It advertises zero global menu capabilities so a client can keep its own controls. Startup notification, modal state, bell and presentation requests have no effect in this discovery experiment.

For [KDE AppMenu](https://wayland.app/protocols/kde-appmenu), check the address on the menu object, and clear the association when the current object is released. Metadata is associated with the originating Wayland surface. Both families can coexist. Invalid names or paths are discarded. Logs report field presence only. Presence is not evidence of D-Bus ownership, permission, a valid menu model or a working action.

Before dispatching anything, verify the claimed D-Bus peer against the client and sandbox, subscribe to ownership changes, pin requests to the focused window and revoke pending work on disconnect. Decode the menu model and action types outside the compositor input path. Validate enabled state, nested menus, translations and focus changes before advertising global menu support.

### Magnolia observations, January 1, 2027

In an isolated native Wayland preview of the optional compositor, a GTK4 GtkApplication with an explicit menubar reported a bar, application action path, window action path and unique bus name. GNOME Text Editor sent both action paths and a unique name but neither menu path. Qt 6 QDBusViewer bound version 1 of the KDE manager but sent no menu address in this test. A separate minimal protocol client completed creation, address submission and release against version 2. Run `python3 probe-appmenu.py` in the compositor directory with the preview's XDG_RUNTIME_DIR and check the lab log for `Menu lab KDE bus=true menu=true`.

These checks establish metadata reception. Displaying and invoking a verified third-party menu remains open. The experiment has no additional resident service.
