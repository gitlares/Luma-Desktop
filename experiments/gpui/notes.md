# Notes persistence

The standalone `luma-gpui --notes` client uses `$XDG_DATA_HOME/luma/notes/notes.toml`, defaulting to `~/.local/share/luma/notes/notes.toml`. The panel never opens the notebook. Combined lab mode remains temporary. A first launch without a file opens an empty note. Repeated New commands reuse the blank draft. The first line supplies the title and the next nonblank line supplies the preview. Editing moves that note to the top. Keyboard navigation uses logical lines and Unicode scalar boundaries. This is a plain-text editor with an 8192-byte limit per note. It does not implement rich attachments, arbitrary selections, folders or sync.

Typing, cut, paste, undo and redo save the notebook and active index. The user can retry from the header or with Command+S. Each write goes to a private file, syncs it, replaces the live snapshot by rename and syncs its directory. One background write runs at a time. Edits made meanwhile trigger a follow-up snapshot. A writer lock prevents two sessions from silently overwriting each other. Invalid or unknown data blocks editing until the problem is resolved. The last confirmed save survives an interrupted temporary write. Pending changes can be lost on forced exit. This is local plaintext, without encryption, version history or cloud sync.

## Verification

Run `cargo test --locked` in this directory. The storage test covers an empty profile, Unicode, multiple notes, private permissions, writer contention, an interrupted temporary file, failed writes, retry and invalid snapshots.

On January 2, 2027, a private virtual Luma session on Magnolia used a disposable home and data directory. Create a note with Command+N. After a confirmed save, create a directory named `.notes.tmp` in that disposable notebook directory to block the next write. Edit the note, verify the previous file remains unchanged, remove the empty directory, click Retry and verify the new file. Kill only the test client after confirmation and reopen it with the same data directory. [Original captures and results](../../docs/screenshots/trazo-0f05026a/README.md). Physical logout, real disk exhaustion and power loss remain open under L61.
