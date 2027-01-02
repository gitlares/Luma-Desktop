# XDG print preview

January 2, 2027. Working tree based on 0b38cfa, panel SHA-256 prefix 18cf9fad99ca. Magnolia Linux x86-64, Luma virtual Wayland, AMD RX 6500 XT, 1920 × 1080. Private bus, synthetic inputs.

- Spanish at 1×. [Chooser](review-start.png), [first page](review-ready.png) and [second page at 125%](review-zoom.png). PreparePrint deferred approval until Print provided the file. The destination did not exist during preview. The selected folder and edited filename survived the transition and saved bytes matched. Direct Print cancellation returned 1 and created no file.
- English at 1.5×. A GTK 3 probe exiting immediately after submission [closed its request](review-gtk.png). With a live GTK main loop, [preview](review-gtk2.png) showed the rendered page. Saved text was independently extracted with pdftotext. The isolated bus exposed Print only. The GTK settings warning and desktop watcher polling fallback persisted.
- Raw four-corner checks passed at both scales. Physical printers, sandboxed clients and installed sessions remain untested. CUPS-only jobs still stream after approval and do not offer preview.
