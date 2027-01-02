# Finder parity

Luma labels this application **Files**. This list compares it with macOS Finder.

Reference: the [Mac User Guide for Finder](https://support.apple.com/guide/mac-help/finder-mchlp2605/mac), walked menu by menu. The goal is 1:1 behavior. It is not met yet.

- **Probe**: exercised by `experiments/compositor/probe-finder.sh` in a virtual session on Magnolia.
- **Unit**: covered by unit tests, not driven through the window.
- **Built**: implemented and compiling, not exercised.
- **Pending**: possible on Linux, not built.
- **No**: depends on Apple services or hardware.

No item here has been checked on a physical display or compared side by side with a Mac.

| Area | Function | State |
| --- | --- | --- |
| Views | Icons, list, columns, gallery (⌘1–4) | Probe |
| Views | View options: icon size, grid, text, label side, item info, previews, list columns | Built |
| Views | Group by name, kind, dates, size | Probe (kind) |
| Views | Sort by name, kind, dates, size; folders on top | Built |
| Views | List disclosure triangles | Probe |
| Views | Path, status, sidebar, preview pane, toolbar, tab bar toggles | Built |
| Views | Per-folder view settings, Use as Defaults | Unit |
| Views | Clean Up, free icon placement, column resizing | Pending |
| Search | Name matching, scopes, filters by kind, dates, size, tag; contents of small text files | Probe (name), unit |
| Search | Smart Folders: create and save; reopen and remove are built | Probe (save) |
| Search | Editing a Smart Folder's name in place, any-of and nested rules, more attributes | Pending |
| Search | Contents of PDF and office files | Pending, needs an indexer |
| Files | New folder, rename, duplicate, copy, move, drag and drop, undo and redo | Probe |
| Files | Batch rename: replace text, add text, format | Probe (replace), unit |
| Files | Alias, new folder with selection | Probe |
| Files | Compress, color tags | Probe |
| Files | Conflicts: keep both, replace, skip, merge folders, apply to all | Probe (keep both), unit (merge, skip) |
| Files | Copy progress and stop (also ⌘.) | Built; stopping is unit tested |
| Files | Open With, and always open a type with an app | Built |
| Files | Print, Slideshow, inspector | Pending |
| Trash | Move, put back, empty, delete immediately, 30-day removal | Probe (move, undo), unit |
| Info | Kind, size, where, dates, permissions | Probe |
| Info | Editing permissions; summary of several items | Built |
| Info | Comments | Probe |
| Info | Lock, custom icon | Pending |
| Quick Look | Images and text | Probe (text) |
| Quick Look | PDF pages on demand through Luma PDF and video stills through the system thumbnailer | Probe |
| Quick Look | Audio and video playback, office files | Pending |
| Sidebar | Favorites, add and remove, locations, tags, saved searches | Built |
| Sidebar | Reordering, choosing which sections show | Pending |
| Go | Back, forward, enclosing, standard folders, Go to Folder, Computer | Probe (some) |
| Go | Recent folders, listed in Go to Folder | Built |
| Go | Connect to Server without a password (smb, sftp with keys) | Built, no server tried |
| Go | Server passwords, network browsing | Pending |
| Volumes | List and eject mounted volumes | Built |
| Windows | Tabs, new window, move tab to a window | Probe (tabs) |
| Windows | Merge windows, show all tabs, cycle windows inside Finder | Pending |
| Desktop | Icons for `~/Desktop`: select, open, Move to Trash, live updates | Probe (`LUMA_PROBE=desktop`) |
| Desktop | Dragging an app from Applications to the desktop or the Dock | Probe |
| Desktop | Stacks, free placement, renaming on the desktop, dragging desktop icons | Pending |
| Settings | New window target, extensions, warnings, Trash, search scope, tags | Probe (opens) |
| System | AirDrop, iCloud Drive, Shared, Time Machine, Quick Actions and Services | No |
| Text | Input methods and dead keys in name and search fields | Pending (L14) |
| Access | Screen reader labels | Pending |

## Smart Folders and indexing

A Smart Folder is a saved query that runs again when opened. It needs no resident service. Today the search walks the folders, capped at 500 results and 100,000 entries, so a large home can be incomplete and slow. It does not refresh while it stays open.

Observed on Magnolia on January 1, 2027:

- `plocate` 1.1.23 is installed (553 KB package). It indexes names from a daily timer and has no resident process. It could speed up name searches across the computer, with results up to a day old.
- `localsearch` 3.11.2 (GNOME's indexer, about 1.9 MB for the main package) is installed and offers full-text search, including documents. No `localsearch` process was running during this check. Its memory, CPU and disk cost under Luma are not measured.

Proposal, not approved: keep walking folders for now. Measure `localsearch` on Magnolia (idle PSS, first-index CPU and time, database size) before deciding on it for content search.

## Known risks

- Tags use the `user.xdg.tags` attribute through `gio`. Copies to another volume drop them.
- One file operation runs at a time.
- Quick Look uses the [shared PDF viewer](luma-pdf.md) with one page at a time. Video stills require the optional `totem-video-thumbnailer`; missing video support falls back to file details.
- The window does not watch the folder. It refreshes on activation and after its own changes.
- Image previews decode the whole file. Memory in photo folders is not measured.

## Session activation

Keep the Files identity org.luma.Finder and use luma-gpui --finder with zero or more local folder paths. Direct launches run the session election before GPUI starts. An empty request or --new follows the saved start-location preference. Explicit folders use independent windows in the running application. Command + N uses the same in-process open_window path. The [lifecycle checks](../benchmarks/application-lifecycle/README.md) cover window ownership separately from file operations.
