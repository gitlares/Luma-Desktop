# PDF export options · January 2, 2027

See the [system-level review and measurements](../../docs/luma-pdf.md). The [shared PDF workflows](../../docs/luma-pdf.md#required-pdf-workflows) apply. Krilla was subsequently selected for new documents. Trazo calls only the system API and embeds the shared viewer. These options concern new PDFs generated from editor documents. The table records the alternatives before implementation. This engineering review does not clear an image for distribution.

| Option | Fit for Trazo | Packaging review |
| --- | --- | --- |
| [Cairo PDF](https://www.cairographics.org/manual/cairo-PDF-Surfaces.html) and [PangoCairo](https://docs.gtk.org/PangoCairo/) | Pango lays out styled paragraphs. The shared layout layer would paginate and paint to a PDF surface. Test line breaks against GPDoc. | The Ubuntu builder already has libcairo2 1.18.4-3 and libpangocairo-1.0-0 1.57.0-1ubuntu0.1 through librsvg. Prefer dynamic linking. Review [Cairo licensing](https://www.cairographics.org/), Pango LGPL-2.1-or-later, binding licenses, notices, source and relinking rights. Verify actual runtime dependencies with dpkg-shlibdeps. |
| [Krilla](https://github.com/LaurenzV/krilla) | Rust PDF writer. The shared export layer must supply layout, positioned glyphs, font data and page breaks. Investigate reuse of GPDoc layout at print size. | MIT or Apache-2.0 upstream. Audit the selected feature graph, notices, binary size and embedded font rights. |
| [Ghostscript](https://github.com/ArtifexSoftware/ghostpdl/blob/master/LICENSE) | Conversion or postprocessing. Still requires a separate layout stage for GPDoc. | AGPL or [commercial agreement](https://artifex.com/licensing/). Review any integration separately from distribution of an independent package. |

Under [AGPL sections 5 and 6](https://opensource.org/license/agpl-3.0), genuine aggregation does not extend the license to independent works. Distributing binaries still requires license notices and a compliant corresponding source route. Review the precise image, versions, patches and distribution method. Calling a separate process alone does not resolve whether two programs form one work.

Test candidates with the same TXT and RTF fixtures. Include Spanish, complex scripts, mixed styles, tabs, blank lines, long words, A4 and Letter boundaries. Compare extracted text and rendered pages, font embedding, export latency, memory and package size. Export should snapshot unsaved edits without changing the document path, dirty flag or undo history. Check write failures and existing destinations.

## Proposed ownership across Luma

Trazo owns document semantics, formatting and the Export action. Notes supplies its own document content. Share text layout and pagination where the two editors have equivalent needs. Both the direct export and print preview should consume the same immutable page description, including paper size, margins and positioned glyphs. A shared output layer writes the PDF, and the print workflow can send the same pages to a printer. Keep the dialog components in luma-ui and the PDF implementation outside the UI toolkit. Load on demand without a permanent process.

Evaluate reading existing PDFs separately. At origin/main 5798e04, experiments/gpui/src/finder/extra.rs calls pdftoppm for up to ten pages at 72 dpi. Compare that baseline with on-demand rendering for Files and a future viewer. Check zoom, searchable text, annotation fidelity and isolation of untrusted files. A common interface can support different readers and writers. External applications need a separate print integration path.

Workflow references include Apple's [print dialog](https://support.apple.com/es-es/guide/mac-help/mchlp1531/mac) and [PDFKit](https://developer.apple.com/documentation/pdfkit). See the system review for implementation status.
