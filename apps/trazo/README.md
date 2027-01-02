# Trazo

A standalone Rust document editor built with Luma’s window controls and GPDoc 0.4.0. The desktop ID is `org.luma.Trazo`. Documents share one [session process](../../docs/application-architecture.md) and GPUI runtime. Each window owns an independent editor, selection, undo history and file state. There is no resident server.

## Try it in a Wayland session

```sh
cargo test --manifest-path apps/trazo/Cargo.toml --locked
cargo run --manifest-path apps/trazo/Cargo.toml --locked -- apps/trazo/tests/cocoa.rtf
```

Pass several local files in one invocation. Canonical paths and symlinks reuse an open window. With no argument, activate an existing window or offer up to twenty abandoned drafts on startup. Enter recovers a copy and Escape defers it. Discard removes that draft. Use `--new` to always open a blank document. Open and Save As display an [in-window file chooser](../../docs/screenshots/trazo-2f518ce6/README.md). Click a folder or select it with Up or Down and press Enter. Use the parent button to go up. Click a TXT or RTF document to open it, or type a relative or absolute file path. Save As preserves the typed name while navigating. Choose .txt or .rtf by editing the extension. Escape cancels. Hidden files and filenames with control characters or invalid UTF-8 are omitted from the list. Use a new name for Save As. New and Open launch separate windows. The title shows a dot for unsaved edits. Closing a modified document offers save, discard and cancel. Command + Q reviews edits across the application. Discard decisions are staged until review finishes. Cancel preserves pending documents. Explicit saves remain on disk.

Command or Control with N, O, S, Shift+S, W and Q controls documents. B, I and U toggle formatting. A, X, C, V, Z and Shift+Z control selection, clipboard and history. English is the fallback and Spanish follows LUMA_LANGUAGE or the process locale.

## Export PDF

Choose Export PDF or press Command/Control + Shift + E. Enter a new name in the chooser. Trazo snapshots current edits and sends paragraphs with bold, italic and underline to [Luma PDF](../../docs/luma-pdf.md). Export neither saves the source nor clears its recovery draft. Existing destinations are rejected. This version uses Letter, fixed margins and 12-point DejaVu Sans. Unsupported glyphs can prevent export.

## Find and replace

Command or Control + F opens the two fields. Search is literal and case-sensitive by default within a paragraph, including across adjacent formatted runs. Ignore case and Whole words apply to navigation and both replacement commands. Case matching uses one-to-one lowercase mappings and preserves accents. Word characters include letters, numbers, underscores and combining marks U+0300–036F. These rules do not provide locale-specific segmentation or Unicode normalization. Enter finds the next occurrence, Shift + Enter moves back, and G or Shift + G with the main modifier works from the document. Tab switches fields. In the replacement field Enter replaces the selected match and finds the next. Command or Control + Enter replaces all matches as a single undo step. Replacements take the first matched character’s formatting. Clear the replacement to delete matches. Escape closes the bar. A bulk operation is limited to 2,000 matches and 2 MiB of replacement text.

## Recovery

After an edit, Trazo schedules a checkpoint after two seconds. The draft is separate from the original. The directory is `$XDG_STATE_HOME/luma/trazo` or `~/.local/state/luma/trazo`. Each window locks its own snapshot. A recovered draft opens as a modified document without a destination path. Save or explicitly discard it to clear the snapshot. A clean document needs no draft. The most recent changes can be lost if the process exits before the next checkpoint. Snapshots are unencrypted GPDoc JSON, limited to 16 MiB and written with Unix mode 0600 under a private directory.

## File support and limitations

- UTF-8 TXT preserves an optional BOM, LF or CRLF and final blank lines. Mixed line endings are rejected. To preserve styles, save formatted text as RTF.
- Basic RTF supports paragraphs, tabs, Unicode, bold, italic and underline. Unknown controls are rejected. Simple Cocoa RTF with the supported header opens as an editable copy. Font, tab-stop and color metadata are omitted from that copy. Keep the original. The fixture was generated on macOS with textutil.
- Use small local files. The first file loads before the event loop. Subsequent reads, saves and draft writes use background jobs. Files are limited to 2 MiB with further paragraph and control limits. Existing paths are checked against the original bytes before replacement. This is not a file lock. Atomic replacement preserves Unix mode bits but does not copy extended attributes or ACLs. New paths require hard-link support.
- No automatic writes to the original file, printing, full macOS RTF fidelity, RTFD or office documents yet. The desktop entry advertises compatible MIME types without changing default associations. The local chooser does not provide network mounts, previews or folder creation.
