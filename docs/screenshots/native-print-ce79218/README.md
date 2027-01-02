# Native printing from Trazo

January 2, 2027. Working tree based on ce79218. Magnolia, Linux x86-64, virtual Luma Wayland display at 1920 × 1080, private bus, AMD RX 6500 XT. Debug binaries and a synthetic 75-line UTF-8 document. The preview worker and PDFium came from the existing Linux lab. Original compositor frames, no physical printer.

## Spanish at 1× with the installed compositor

[Command+P](es1/first.png) opened the common sheet. Letter changed from two pages to [three in landscape](es1/wide.png). The [layout menu](es1/pick.png) needed scrolling, so the subsequent build removed the redundant automatic entry for fixed native choices and tightened those menu rows. [Two logical pages per sheet](es1/two.png) reduced the result to two sheets. [Page 9](es1/invalid.png) blocked confirmation. Selecting 2–3 and confirming twice [returned to Trazo](es1/save.png). pdfinfo reported one 792 × 612 pt sheet. pdftotext found lines 30 and 59 at the heads of its two columns.

The installed compositor placed both windows at the same origin. That exposed the light editor behind the top left of the sheet and invalidated the uniform-background corner measurement. The panel logged the polling fallback for the desktop watcher.

## Current compositor and final build

SHA-256 prefixes for the panel, Trazo and compositor are f60ff33f7d4d, f9c2567fc9cc and 52f6442556e7. With the compositor from main the sheet uses the centered fallback. The editor remains independently focusable.

- Spanish, 1×. Typed an unsaved x, then Command+P. [Portrait](es2/portrait.png) showed two pages. [Landscape](es2/choices.png) showed three pages and all four layout choices. Selected four pages per sheet, opened the [larger preview](es2/four.png) and [saved](es2/saved.png). Text extraction began with x01 in the PDF and the original text file still began with 01.
- English, 1.5×. [Preview](en/ready.png) followed by [cancel and minimize](en/cancelled.png). No PDF was created.
- A separate test producer delivered the generated sample unchanged with Trazo minimized to isolate the sheet perimeter. Both [1×](es2/corners.png) (586, 201, 748 × 576, radius 22) and [1.5×](en/corners.png) (399, 86, 1122 × 864, radius 33) passed the four-corner raw frame check. Escape reported cancellation to both producers.

Private-session GTK portal activation logged display and inotify warnings. The native path did not use the GTK backend. No dark mode, packaged build, physical performance or hardware print verification in this pass.
