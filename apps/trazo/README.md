# Trazo

A standalone Rust document editor built with Luma’s window controls and GPDoc 0.4.0. The desktop ID is `org.luma.Trazo`. Each document runs on demand in its own process. There is no resident server.

## Try it in a Wayland session

```sh
cargo test --manifest-path apps/trazo/Cargo.toml --locked
cargo run --manifest-path apps/trazo/Cargo.toml --locked -- apps/trazo/tests/cocoa.rtf
```

Omit the filename for a blank document. The toolbar opens a path field for Open and Save As. Enter a local path with a .txt or .rtf extension. Use a new name for Save As. New and Open launch separate windows. The title shows a dot for unsaved edits. Closing a modified document offers save, discard and cancel.

Command or Control with N, O, S, Shift+S, W and Q controls documents. B, I and U toggle formatting. A, X, C, V, Z and Shift+Z control selection, clipboard and history. English is the fallback and Spanish follows LUMA_LANGUAGE or the process locale.

## First milestone

- UTF-8 TXT preserves an optional BOM, LF or CRLF and final blank lines. Mixed line endings are rejected. To preserve styles, save formatted text as RTF.
- Basic RTF supports paragraphs, tabs, Unicode, bold, italic and underline. Unknown controls are rejected. Simple Cocoa RTF with the supported header opens as an editable copy. Font, tab-stop and color metadata are omitted from that copy. Keep the original. The fixture was generated on macOS with textutil.
- Use small local files. I/O is synchronous and limited to 2 MiB with further paragraph and control limits. Existing paths are checked against the original bytes before replacement. This is not a file lock. Atomic replacement preserves Unix mode bits but does not copy extended attributes or ACLs. New paths require hard-link support.
- No autosave, crash recovery, search, printing, full macOS RTF fidelity, RTFD, office documents or PDF export yet. The desktop entry advertises compatible MIME types without changing default associations. The path field is temporary pending native file dialogs.
