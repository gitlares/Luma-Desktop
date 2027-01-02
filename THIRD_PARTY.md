# License review

The [MIT license](LICENSE) covers original Luma code, examples and documentation. Keep the copyright and permission notice when redistributing the software. Dependencies and adapted code retain their terms. The code license does not grant trademark rights or establish redistribution rights for separately supplied artwork, fonts, screenshots or sounds.

## Source inventory

Run `python3 tools/check_licenses.py` after fetching the compositor, GPUI and Trazo locked Cargo graphs for Linux x86-64. It uses Cargo metadata offline with all features, including the physical backend. It compares package names, versions and declared licenses against [the inventory](docs/licenses/linux.tsv). It checks that the participating Luma crates declare MIT. A mismatch requires review. Inspect the diff with `python3 tools/check_licenses.py --print` before updating the inventory.

This is a metadata check. It cannot verify authorship, inspect bundled files, identify every linked native library, or generate complete notices. It includes build and development dependencies. Check each shipping target and actual binary separately.

| Component | Terms and follow-up |
|---|---|
| Smithay 0.7.1 | MIT. Keep the [upstream notice](experiments/compositor/LICENSE-Smithay) with the adapted sample code. |
| GPUI 0.3.0 | Apache-2.0. Include the license and applicable upstream notices. Identify modified upstream files if any. |
| Vulkan experiments | ash 0.38.0+1.3.281, naga 31.0.1 and wgpu 31.0.1 each declare MIT OR Apache-2.0. Use MIT and preserve the respective notices. Already present transitively on Linux. Only the experiments pull them into the compositor graph. |
| GPUI renderer experiment | gpui_renderer_wgpu 0.3.0, Apache-2.0. The [build tool](tools/build_gpui_lab.py) verifies the locked archive, marks modifications to the local manifest, context, atlas, renderer and optional Cosmic Text adapter and keeps upstream source out of this repository. Include upstream license and applicable notices with any distribution of the modified binary. |
| Wasmi 0.46 | Choose MIT under the dual license. The bundled Rust/Wasm examples are Luma code. |
| option-ext 0.2.0 | MPL-2.0, an unmodified transitive dependency. For binary distribution, retain notices and tell recipients how to get the [corresponding source](https://crates.io/crates/option-ext/0.2.0), including any future modifications to covered files. |
| self_cell 1.3.0 | Choose the Apache-2.0 alternative. |
| Other Rust dependencies | Retain applicable MIT, BSD, ISC, Unicode, Zlib and other notices. Satisfy every part of an AND expression and record the selected option for alternatives. Check older slash expressions against the upstream files. |
| Luma PDF export | [Krilla 0.8.2](https://github.com/LaurenzV/krilla/tree/3ffdf0588cf98050aad6edba51ca70162e1fb5b5) under MIT. Preserve its [license](docs/licenses/krilla/LICENSE_MIT) and [upstream acknowledgements](docs/licenses/krilla/NOTICE.md) absent at the crate root. The ICC profiles carry CC0. SVG conversion is disabled. Retain Apache and all dependency notices. System [DejaVu](https://dejavu-fonts.github.io/License.html) supplies fonts for subsets. Review embedded font notices for release. |
| Desktop print portal | Ubuntu xdg-desktop-portal 1.21.1+ds-1ubuntu3.2 tested as a separate system package. LGPL-2.1-or-later. Retain distribution notices. The panel implements the [D-Bus Print interface](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.impl.portal.Print.html) with the existing zbus dependency. |
| CUPS printing | Ubuntu cups-daemon and cups-client 2.4.16-1ubuntu1.6 tested as separate packages. [Apache-2.0 with exceptions](https://github.com/OpenPrinting/cups/blob/master/LICENSE). Retain distribution copyright files. The original Luma backend and queue description are MIT. This path uses no Ghostscript or linked CUPS library. Reassess the legacy PPD interface before CUPS 3. |
| PDFium | [PDFium](https://pdfium.googlesource.com/pdfium/+/refs/heads/main/LICENSE) 161.0.8216.0 from [pypdfium2 5.16.1](https://pypi.org/project/pypdfium2/5.16.1/) amd64 manylinux wheel. [Package helper](packaging/deb/pdfium.py) pins both hashes, stages the native library and includes upstream BUILD_LICENSES under pdfium. No Python bindings installed. This software includes FreeType, the work of the FreeType Project (www.freetype.org), and software developed by the Independent JPEG Group. Review third-party notices and update the pin for security fixes before release. |
| Native stack | Check the exact packages for Wayland, Mesa, DRM, GBM, libseat, libinput, udev, libxkbcommon and font libraries. Rust binding licenses do not cover native libraries. |
| Older GTK example | Review system GTK and PyGObject under their own LGPL terms. Review the pinned Python Wasmtime distribution separately, including its Apache license with LLVM exception. |
| Inter | Installed separately. Include the SIL Open Font License and copyright if bundling [Inter](https://rsms.me/inter/). |
| Visual assets | Keep provenance with each asset. Check redistribution and modification rights before adding artwork to a package. See the wallpaper provenance below. Personal overrides and Hello Grey are excluded. |

## Before distribution

Review the source, license files, exceptions and notices for every dependency change. Include required texts, attribution, source access and relinking arrangements where applicable in the actual package. Check binary contents and system libraries, document unresolved items and withhold any asset or package whose distribution rights remain uncertain. On January 1, 2027 the owner approved publishing `luma-desktop` and `luma-os` as experimental packages. They contain Luma's own files and the Rust crates in the inventory, without fonts, wallpapers, icon packs or Ubuntu packages. `packaging/deb/notices.py` adds every license file found in the Linux crates. For 29 crates published without one, it lists the declared license, authors and source, with the MIT and Apache-2.0 texts. It also points to the source of option-ext. This was not a legal review. The live image is not cleared. It contains Ubuntu and, for some Macs, a proprietary driver. Its start screen runs Ubuntu's `plymouth` (GPL-2+) with `plymouth-label`, which installs `fonts-ubuntu` under the Ubuntu Font Licence. Luma's theme and images are original. The boot menu font is converted from DejaVu Sans Mono when the image is built.

References include the [MIT text](https://opensource.org/license/mit), [Apache 2.0 terms](https://www.apache.org/licenses/LICENSE-2.0) and [Mozilla MPL FAQ](https://www.mozilla.org/en-US/MPL/2.0/FAQ/).

## Locally resolved Dock artwork

The Dock, switcher and preferences load locally installed icons at runtime. The repository contains original fallback marks and no copy of an external icon pack. The Magnolia captures may show GNOME Calculator (Ubuntu package `gnome-calculator` 1:50.0-1ubuntu1) and Ptyxis (`ptyxis` 50.1-1ubuntu2). The Ubuntu copyright files list multiple terms. They do not establish an individual license for every visible icon. Keep these depictions outside the MIT grant for Luma software. Review the original artwork and applicable notices before distributing screenshots or bundling artwork.

The optional network adapter invokes an already-installed nmcli as a separate executable. Magnolia reports NetworkManager 1.54.3 and the Ubuntu package copyright lists GPL-2+ for the general source with component exceptions. No NetworkManager source, library or executable is bundled. Check the actual package notices before shipping it. Finder and Terminal marks in assets/brand are original Luma SVGs. The pointers and waiting ball in assets/cursors are original Luma artwork drawn as paths in this repository. No Apple cursor, font or third-party theme was copied.

Finder resolves icons from the local system on demand. Keep captures of the full application catalog private pending review of third-party marks. Launching a selected desktop entry invokes the optional system command `gio launch` (GLib 2.88.0 on Magnolia, Ubuntu package `libglib2.0-bin`). The package lists LGPL-2.1+ for the general source with exceptions. Luma bundles neither GLib nor a new icon theme. Recheck notices if distributing those packages.

### Optional notification receiver · 2027-01-01

The panel directly enables the existing MIT-licensed zbus 6.12.0 with service and default-rt features. No new package versions or daemons. Keep the locked notices. Linux release trees with and without notifications contain both zbus majors. GPUI's [AccessKit Unix](https://docs.rs/crate/accesskit_unix/0.22.1) and [ashpd 0.13](https://docs.rs/crate/ashpd/0.13.13) still require 5.x. The newer portal, notify-rust and oo7 paths already use 6.x. Recheck with `cargo tree --locked --edges normal --features notifications -i zbus@5.19.3` and the same command for 6.12.0 in experiments/gpui. Revisit when the accessibility and portal consumers migrate. Forcing a different major would require porting those consumers.

### Bundled wallpapers · 2027-01-02

Luma ships its original vector sky and three project PNGs under `assets/wallpapers/`. The owner requested inclusion of `magnolia.png`, `eclipse.png` and `indigo.png`. Their embedded C2PA metadata identifies ChatGPT (gpt-image) as the creation tool and trained algorithmic media as the source type. The package preserves the original files and metadata. See [OpenAI Terms of Use, Content](https://openai.com/policies/terms-of-use/#content) for output ownership and similarity limits. Metadata identifies the generation method and does not establish exclusive rights or clear third-party inputs. The Fluir shader animates the selected image at runtime. User-supplied replacements remain local.

### Native appearance · 2027-01-01

Luma uses its own GPUI drawing code, inline vector paths and GLSL. No additional Rust dependency, icon pack or background service. The optional local HEIC slot uses the installed ImageMagick decoder during selection and startup. HEIC support depends on the host build. The image and any captures of private wallpaper trials must remain outside the distribution. See the [Dragonfruit licensing and design review](docs/native-appearance.md#design-research-and-licensing) for the boundary between design research and reuse.

### Optional application menu discovery

The `menu-lab` feature uses wayland-server 0.31.14, wayland-backend 0.3.17, wayland-scanner 0.31.11 and wayland-protocols-plasma 0.3.12 directly. All four packages already appear in the combined Linux inventory with MIT metadata. The upstream KDE AppMenu XML bundled with the Plasma bindings carries a separate LGPL-2.1-or-later notice for David Edmundson. Preserve applicable notices and review generated binding and source distribution requirements before shipping an experimental build. The repo includes an independently written minimal GTK v1 wire declaration. No Feather or Dragonfruit implementation or artwork was imported.

[macs.tsv](experiments/gpui/src/macs.tsv) lists identifiers, family names and release dates of Intel Macs as facts. They were compiled by hand from Apple's public "Identify your Mac" support pages, linked from the [compositor guide](experiments/compositor/README.md#interaction-and-settings). No Apple text, artwork or font is included. Product names are trademarks of Apple Inc. and only identify the hardware. The computers drawn in About are original.

## Trazo

Trazo uses [gpdoc](https://github.com/hhhjin/gpdoc) 0.4.0, its core, plugin API and the paragraph, bold, italic and underline plugins under MIT (2026 gpdoc contributors). The Linux dependency inventory includes the editor. The package notice collector reads the corresponding license files from the locked registry sources. Use MIT for the additional dual-licensed versions of latex-rust, font-types, read-fonts and skrifa. The wasm-only GPUI backend is outside the Linux build. The Cocoa RTF test fixture contains original sample text, with no embedded fonts or images.

The packaged Linux GPUI backend uses a marked local change to gpui_platform_linux 0.3.0 (Apache-2.0) in src/linux/wayland/client.rs. The build verifies the original archive checksum, guards keyboard events before keymap initialization and preserves the original Cargo cache and locks. luma-app uses the already reviewed async-channel 2.5.0 and GPUI versions.
