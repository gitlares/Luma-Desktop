# Luma PDF

January 2, 2027 · First implementation approved for Trazo and Files. The Rust API remains experimental. The [benchmark record](../benchmarks/pdf-kit/README.md) includes inputs, harnesses, raw observations, build flags, exact versions and a visual comparison. This is an engineering review, not legal clearance.

## Printing from other applications

The local CUPS destination is **Luma PDF** (queue ID `Luma-PDF`). A client that can submit PDF jobs to CUPS can use it without linking to Luma. Try `lp -d Luma-PDF report.pdf` from a normal desktop account. The destination is unshared and registration leaves the default printer alone. In an active Luma session, choose the folder and filename in **Save as PDF**. The dialog selects the stem, keeps the extension, offers XDG places and new folders, and asks before replacing a file. Escape backs out of a confirmation or cancels the job. Without a listening panel, CUPS saves to `~/PDF` and numbers duplicates. Cancelling an accepted connection never triggers this fallback.

The panel implements [XDG Print](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.impl.portal.Print.html) on Luma's private session bus. The [desktop preference](../packaging/deb/luma-portals.conf) selects Luma for printing. Other interfaces remain with installed providers. Applications use `org.freedesktop.portal.Print`. PreparePrint returns a single-use token bound to the requesting connection and app for five minutes. Print accepts a seekable regular PDF file descriptor. Calling Print without a token opens the same chooser. The destination stays in the panel. [Request.Close](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.impl.portal.Request.html) dismisses pending dialogs. Other accepting queues discovered by lpstat are available through lp with default printer options.

The existing panel also listens on a private Unix socket for the local queue. The backend connects as the submitting user and waits for approval before streaming. A disconnected backend dismisses a pending prompt. File delivery uses a private temporary file in the selected folder. New files require hard link support. Replacements check directory identity and the selected file revision again before rename. Destination symlinks are rejected. This check cannot exclude a concurrent change between inspection and rename.

See [virtual session tests](screenshots/pdf-portal-188572e/README.md). The dialog is centered on the display. For XDG PDF jobs, Preview opens the shared viewer on the submitted descriptor. During PreparePrint the preview token stores a draft destination without granting write access. Print receives the PDF and reopens the dialog in preview mode. Back returns to the draft for explicit approval. Keep the request alive until the portal responds. The CUPS socket has no page data before approval. CUPS previews, parenting to an external Wayland window and advanced printer settings remain open.

The [CUPS backend](../crates/luma-pdf/src/printer.rs) accepts only PDF jobs and streams them unchanged. A print job can already have been transformed by its originating app. Use the original file for signed documents. Print settings such as ranges or scaling must be applied by the client. The backend does not validate signatures or parse page content. A PDF header is a format check only.

- The package installs a local queue with [lpadmin](https://openprinting.github.io/cups/doc/man-lpadmin.html) and the distribution's authenticated job policy. It requires a working local CUPS 2 scheduler with the stock Ubuntu socket, spool and accounts. The owner-only backend opens a checked scheduler file, drops group memberships and root privileges, then writes as the job owner. Only regular desktop UIDs 1000–65533 with an owned home are supported. Existing symlink or group/world-writable PDF folders are rejected. New files use 0600. Jobs over 128 MiB are rejected. CUPS retains its own spool and history according to system policy.
- The [setup helper](../packaging/deb/setup-pdf) runs at package configuration or after CUPS starts on a systemd image. No dedicated Luma daemon runs. For other init systems with an offline installation, run `/usr/lib/luma/setup-pdf` as administrator once after CUPS starts. An existing queue of the same name is left alone. Removal skips pending jobs. CUPS 2 warns that [PPD drivers are deprecated](https://openprinting.github.io/cups/doc/man-lpadmin.html). Future work includes an IPP replacement. Do not claim support for every third-party print dialog.
- [Isolated test](../packaging/test-luma-pdf.sh) on Ubuntu 26.04.1 with CUPS 2.4.16 and no Ghostscript or cups-filters verified two users, duplicate names, ownership, byte equality, rejected impersonation, repeated setup, default preservation and removal. The test uses a disposable container and synthetic documents. AppArmor on a physical installation, sandboxed clients and browser/office print dialogs still need validation.

## Using Luma PDF

Depend on [luma-pdf](../crates/luma-pdf/Cargo.toml) from a native Rust client. This is a source API without a daemon or a public D-Bus endpoint. Applications choose features independently.

- With `export`, send a snapshot of paragraphs of styled runs to `export::compose` for bytes or `export::create` for a new private PDF. Call off the UI thread. Publication uses a temporary file and an exclusive hard link in the same directory. Filesystems without hard links cannot publish this way. The current layout is Letter, 54 pt side margins, DejaVu Sans 12 pt, 40 lines per page, 36 pt tabs. It wraps words and splits long strings at grapheme boundaries. Full bidi layout, font fallback, custom paper and exact GPDoc print layout remain open. Input limits are 2 MiB of text and 2,000 pages.
- With `viewer`, embed `Viewer::open(path, (width, height), language, cx)` as a GPUI entity. Reserve 32 logical pixels above the viewport for controls. Forward keys to `Viewer::key`. Files uses Space, previous/next buttons and 50–300% zoom. Only the requested page is retained. A change cancels the previous request and releases the old image through GPUI. GPU reclamation depends on the renderer.
- For thumbnails without UI dependencies, use `preview::Request::default().render(path, index, width, height)` off-thread. Keep a clone for cancellation. Pages start at zero. The output is opaque BGRA with a page count. The helper is resolved next to the client or in the installed Luma runtime. The helper loads the pinned sibling library only. Each request reopens the file and exits. There is no PNG intermediary or persistent cache.
- The Linux amd64 helper receives a read-only file descriptor, clears inherited environment through the launcher and closes extra descriptors. It applies resource limits and a [seccomp allowlist](https://docs.kernel.org/userspace-api/seccomp_filter.html) before parsing. It fails closed if confinement is unavailable. Limits per job are 128 MiB input, 512 MiB virtual memory, 6 CPU seconds, 12 wall seconds, 4096 pixels per edge and 16 MiB of output. Large zoom requests may exceed these limits. This initial design rereads the whole file per page. Tiling, shared GPU accounting across windows, password prompts and a sandbox audit remain pending.
- No document mutation path is implemented. Signature checks must precede any future editing feature. Hayro remains a benchmark alternative.

For standalone tests, build the worker with `cargo build --locked --release --features worker --manifest-path crates/luma-pdf/Cargo.toml`. Stage it beside the client and use `python3 packaging/deb/pdfium.py RUNTIME_DIR NOTICES_DIR` to extract the checked library. Set `LUMA_PDFIUM_WHEEL` to a local pinned wheel for offline staging. Run `cargo test --locked --features export --manifest-path crates/luma-pdf/Cargo.toml`. On native Linux, place the worker and library beside the resulting unit test executable and run that executable with `--include-ignored` for the end-to-end check. See [test evidence](screenshots/pdfkit-c4beb379/README.md).

## Required PDF workflows

These requirements apply across Luma. The historical Files baseline used disk PNGs and eager rendering.

| Operation | Shared system responsibility | Acceptance test |
| --- | --- | --- |
| View, preview or show thumbnails | Provide one viewer and reusable surfaces integrated with luma-ui. Keep engine types, calls and dependencies inside the framework. | Check app manifests, imports and subprocess calls. Files and other clients must use the same components without private viewers. |
| Scroll and zoom | Render requested pages or tiles on demand into memory. Cancel stale work and discard late results. Rasterize at the requested zoom and display scale. | Open a thousand-page file, jump to the end and change scale. Trace requested regions, actual raster dimensions and file writes. Reject speculative batches, stale images and intermediate PNGs on disk. |
| Manage memory | Limit caches by bytes. Count CPU buffers and GPU textures, evict under pressure and release closed documents. | Log occupancy against the configured budget during rapid zoom and scrolling across multiple windows. Include oversized pages and measure in-flight allocations separately. |
| Process external input | Isolate parsing, signature inspection, rendering and editing from applications and the compositor. Initialize only the engine needed by default. Avoid unnecessary resident services. | Trace engine startup and worker exit. Test malformed files, cancellation and worker crashes. Check that idle sessions retain no unnecessary process and other documents survive failure. |
| Generate a new PDF | Accept an immutable layout from Trazo, Notes or another producer. A writer such as Krilla may create a new PDF from this input. | Export unsaved RTF and verify selectable text, vector content and unchanged editor state. |
| Modify an existing PDF | Use the original document and requested changes. Preserve unrelated text, vectors, forms, metadata and other structures. Never automatically regenerate through Krilla or another creation backend, even for Save As, autosave, recovery or error handling. | Add a highlight and change one field. Reopen independently and compare text, vector objects, other field values and behavior, metadata, annotations, links and attachments. Assert zero calls to the generation route. |

### Safe editing and signatures

Classify the operation by the source document, regardless of the destination filename. A copy of an edited PDF still uses the modification route.

1. Inspect the original for digital signatures and modification restrictions before the first mutation. Distinguish a drawn mark, an empty signature field and a digital signature. Detection alone establishes neither validity nor trust.
2. For signed files, explain that changes may affect validity or appear as later revisions, and that a copy protects the original without guaranteeing a valid signature on the copy. Offer cancellation or an explicit save-copy workflow where permitted. Respect document restrictions. Keep the file read-only if inspection fails or permissions are unclear.
3. If preservation cannot be guaranteed for the requested change, explain the limitation and leave the source untouched. Never flatten, rasterize or rebuild as a fallback. Recheck the source revision before committing changes and repeat inspection if it changed.
4. Test signed, unsigned, restricted and inconclusive fixtures. Verify warnings precede edits, cancellation leaves the original byte-identical and failed saves preserve both the original and pending edits. Exercise these paths in English and Spanish.

## Original recommendation

Use a small Rust API owned by the system. Test **Krilla for new documents and PDFium for reading existing documents** as the first complete pairing. Treat **Hayro as the strongest alternative to PDFium** if matching the necessary text, annotation and form behavior proves feasible. Use only one default reader in production. For a first release limited to raster previews, Hayro deserves the first trial. Use the legacy Poppler CLI as a benchmark baseline only. Avoid shipping multiple engines for the same function without a documented reason.

Start by changing the unit of work in Files. At origin/main 5798e04, experiments/gpui/src/finder/extra.rs calls pdftoppm at 72 dpi, waits for pages 1–10 and enumerates their PNGs. With the exact command on Magnolia, ten scans took 3610.5 ms. Requesting only page one took 369.1 ms. This comparison holds the CLI and format constant. A memory reader can do better still, but the library measurements below exclude UI, IPC, PNG encoding and upload. They are not end-to-end user latency.

## Reading

Median of seven timed fresh processes, warm file cache, CPU rendering, Ryzen 5 5500, 7.5 GiB. T / V / S means text, vector and simulated scan. Memory is MiB. Final PSS apportions shared pages and includes engine caches. Peak resident size uses Linux VmHWM before teardown.

| Engine | First page 72 dpi, ms T / V / S | Ten pages 72 dpi, ms | Ten pages PSS | Ten pages peak RSS | First page 144 dpi, ms |
|---|---|---|---|---|---|
| Hayro 0.10 | 6.3 / 9.6 / 26.7 | 38.9 / 53.9 / 131.8 | 9.3 / 13.1 / 25.9 | 11.7 / 15.3 / 28.1 | 10.9 / 15.9 / 37.4 |
| PDFium 8216 | 16.2 / 28.6 / 40.7 | 28.2 / 146.4 / 236.1 | 5.8 / 7.9 / 27.6 | 8.1 / 10.8 / 30.0 | 20.6 / 48.1 / 40.2 |
| MuPDF 1.27 | 5.8 / 25.3 / 23.1 | 15.0 / 208.5 / 189.6 | 6.7 / 6.6 / 35.1 | 10.8 / 10.8 / 41.6 | 9.0 / 46.4 / 62.3 |
| Poppler 26.01 GLib/Cairo | 14.9 / 32.9 / 55.9 | 24.9 / 211.5 / 400.5 | 13.2 / 12.8 / 24.2 | 25.7 / 25.2 / 36.5 | 18.3 / 48.0 / 43.8 |

Hayro used 25.9 MiB PSS after ten scans but already 17.3 MiB on the first. PDFium went from 6.7 to 27.6 MiB and MuPDF from 9.7 to 35.1. Test cache retention after scrolling back, long idle and document close. At 144 dpi PDFium used 12.2 MiB PSS on one scan versus Hayro's 28.5. A single Letter page at 144 dpi requires about 7.4 MiB in 32-bit pixels. Holding ten adds about 74 MiB before GPU copies. Prefer visible tiles with a byte budget and cancellation.

[All measurements](../benchmarks/pdf-kit/results.txt) include wall-time ranges and CPU. On vectors MuPDF ranged from 205.5 to 332.3 ms. Do not infer tail latency from seven runs. [Page one](../benchmarks/pdf-kit/contact.png) shows similar overall composition with differing glyph antialiasing. The Vera source lacked Greek characters. This fixture cannot validate multilingual fidelity. Digital signatures, accessibility, OCR, PDF/A compliance and hostile inputs have not been certified.

## Generation

| Implementation | 1 page, ms / peak MiB | 10 pages | 100 pages | 100-page output |
|---|---|---|---|---|
| Krilla 0.8.2, simple-text | 4.6 / 6.3 | 18.4 / 6.2 | 150.0 / 6.6 | 113,059 bytes |
| Pango 1.57 + Cairo 1.18.4 | 17.1 / 14.8 | 36.3 / 14.8 | 227.4 / 15.2 | ~110,550 bytes |

The two writers embedded font subsets with Unicode maps. Extracted text matched across all six page counts and engines after normalizing whitespace, including Greek and accented Spanish. Visual review shows different spacing. Both inputs already had line and page breaks. Pango resolves system fonts and Krilla reads a specified font. Test the cost of fallback, shaping, bidirectional text, hyphenation and pagination before treating these numbers as editor performance.

## Licensing, Rust and maintenance

| Candidate | Terms and Rust boundary | Decision impact |
|---|---|---|
| [PDFium](https://pdfium.googlesource.com/pdfium/+/refs/heads/main/LICENSE) | BSD-style terms with additional notices. [pdfium-render](https://github.com/ajrcarey/pdfium-render) offers MIT or Apache-2.0. Pin wrapper and native ABI together. | Candidate for text selection, search, forms, annotations and page operations. [Calls must be serialized](https://pdfium.googlesource.com/pdfium/+/refs/heads/main/public/fpdfview.h). Build without [V8 and XFA](https://pdfium.googlesource.com/pdfium/+/refs/heads/main/README.md) initially. This limits dynamic forms. Requires a maintained build, notices and security updates. No browser runtime needed. |
| [Hayro](https://github.com/LaurenzV/hayro) | MIT or Apache-2.0. Rust, 80 external package versions in the test lockfile. Review default font and CMap assets separately. | Strong preview results. Upstream [documents limitations](https://docs.rs/hayro/latest/hayro/) around transparency groups and evolving APIs. Require text geometry, round-trip and forms tests before adopting as the full reader. |
| [MuPDF](https://mupdf.readthedocs.io/en/latest/license.html) | AGPL or negotiated commercial license. The [Rust wrapper](https://github.com/messense/mupdf-rs) has its own AGPL terms. | Strong integrated functionality and fastest text. A commercial deal must cover the actual adapter and distribution. Obtain a quote before budgeting. |
| [Poppler](https://poppler.freedesktop.org/) | Ubuntu library copyright lists GPL-2 or GPL-3. [Rust GLib bindings](https://docs.rs/crate/poppler-rs/latest) still link to the native library. | Useful existing external tool. Review combined-work obligations before linking into a permissively distributed app. |
| [Krilla](https://github.com/LaurenzV/krilla) | MIT or Apache-2.0. Rust, 60 external package versions for the simple-text test. | Positions glyphs, embeds fonts and supports tagged output modes. Luma must provide paragraph layout and pagination. Validate output independently. |
| [Cairo](https://www.cairographics.org/) + [Pango](https://docs.gtk.org/PangoCairo/) | Cairo LGPL 2.1 or MPL 1.1, Pango LGPL-2.1-or-later. Rust via gtk-rs bindings. | Existing shared libraries in the Ubuntu builder. Preserve license, source and relinking rights. Strong alternative if editor layout cannot be reused. No need to adopt GTK widgets. |
| [QPDF](https://qpdf.readthedocs.io/en/stable/overview.html) / [lopdf](https://github.com/J-F-Liu/lopdf) | QPDF Apache-2.0 via C API or CLI. lopdf MIT, Rust. | Structural operations such as merging or page organization. Defer until a real gap is found. Do not silently invalidate signatures or lose form data. |
| [Typst](https://github.com/typst/typst) / [Ghostscript](https://artifex.com/licensing/) | Typst Apache-2.0, Rust. Ghostscript AGPL or commercial. | Typesetting and conversion respectively. Neither replaces all reader functions. No measured speed or RAM claim for these alternatives. |

The measured C libraries used direct native calls. No speed claims are made for their Rust wrappers. Hayro and Krilla ran as Rust release executables. Wrapper, engine, embedded assets and distribution terms are separate reviews. [AGPL sections 5–6](https://opensource.org/license/agpl-3.0) distinguish aggregation from combined works and specify source obligations. Process separation alone is not license clearance. Keep originals under MIT and audit shipped notices, source access, font embedding and patch ownership before adoption.

## Proposed boundaries and decision gates

1. **Shared API.** Expose page sizes, render regions, text and quadrilaterals, links, document permissions, annotations and form capabilities through Luma types. Keep engine handles private. Files, Mail and a future viewer consume the same reader. Start without persistent disk caches.
2. **Untrusted documents.** Use a constrained worker launched on demand, read-only file access through a descriptor, no network, bounded memory, CPU and page size, and cancellable requests. Start one serialized PDFium queue per worker. Recycle it on failure or document close. Verify sandbox enforcement on each target OS. Never parse arbitrary attachments in the compositor. Benchmark startup and transfer overhead.
3. **One print layout.** Trazo and Notes supply immutable content and styles. Shape and paginate once using physical page units. Share a page representation across print preview, printer output and direct PDF export. Keep UI controls in luma-ui. Export must not change the original document path, undo stack or dirty state. Desktop-wide printing and third-party applications require additional integration.
4. **Editing.** Begin with selection, copy, find, navigation, rotation, highlighting and notes. Test saving a copy and reopening in independent readers. Separate drawn signatures from certificate validation. Defer OCR, destructive redaction, XFA and signature creation until reviewed.
5. **Before choosing.** Use a rights-cleared corpus with complex scripts, CJK, missing fonts, transparency, ICC, password prompts, rotated scans, links, annotations, forms, tagged files and thousand-page documents. Measure P50 and P95 over at least 30 trials, peak and retained PSS, frame times, energy, package size and crash recovery on Magnolia and the Intel Mac. Prefer Hayro if it clears the same must-have fidelity and editing requirements. Prefer Pango/Cairo if duplicating layout outweighs Krilla's measured gains. Require the workflow tests above before accepting a replacement.
