# Luma PDF destination dialog

January 2, 2027. Working tree based on 188572e. Magnolia, Linux x86-64, AMD RX 6500 XT, Luma virtual Wayland session at 1920 × 1080. Spanish UI with temporary home, generated files, Luma artwork and private D-Bus. Original PNG captures from the compositor. Build IDs below are SHA-256 prefixes of stripped panel executables.

- f6d0227ffd44 at 1×. [Initial placement](port-first.png) and the port-* sequence show the original development iteration.
- 56a6beca160d at 1×. [Centered dialog](luma-save.png), [replacement](luma-replace.png), [new folder](luma-folder.png) and [GTK 3](luma-gtk.png). GTK used GTK_USE_PORTAL=1. A fresh GTK print job produced extractable sample text. The test directory contained only the Print provider, so GTK warned that the Settings portal was absent.
- 6351f5e5446c at 1.5×. [Portal](luma-scale.png) and [CUPS backend](luma-cups.png). Compositor abc556c1cc57 for both centered builds. The raw corner check passed at (663, 256), 594 × 438, radius 14 and (515, 168), 891 × 657, radius 21.

The system xdg-desktop-portal forwarded PreparePrint and Print, including a direct Print and Request.Close. Saved files matched the synthetic source. Tested cancellation, folder creation and interrupted clients through the socket. A disposable Linux container ran the release CUPS backend as root with a synthetic job, dropped privileges and relayed the socket over SSH to this panel. The saved file matched all 28,588 bytes, mode 0600. The backend exited successfully. This test did not run a physical queue or the installed session under AppArmor.

The panel reported a file watcher limit and used its existing desktop polling fallback. English, dark appearance, physical printers, external parent windows, sandboxed apps and the full installed package were not covered.
