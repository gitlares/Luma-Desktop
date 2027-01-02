# Working on Luma Desktop

Read [the project overview](README.md), [development log](docs/development-log.md) and [roadmap](docs/roadmap.md) first. Preserve the [original design brief in Spanish](docs/es/vision.md) as historical context.

- Write code, identifiers, comments, documentation, examples, tests and commit messages in English. Keep user-facing messages localizable with English as the fallback. Maintain English and Spanish catalogs and test both. Respond to the project owner in Spanish.
- Distinguish documented capabilities, observed results and hypotheses. Cite versions, dates and sources when relevant. Never invent measurements. Compare alternatives against the same criteria, including maintenance and integration costs, and state what evidence would change the recommendation.
- Record only explicit decisions as approved. Questions and proposed ADRs do not grant approval. Present new architectural proposals for review before implementation. Require explicit approval for new dependencies or irreversible architecture changes. Keep authorized experiments reversible and scoped to the question. Do not seek repeated approval for authorized work.
- For exploratory requests, keep work documentary unless a prototype is requested. Record substantive investigations, results, open questions and links in the log. Answer conversational questions directly.
- Implement each cross-cutting capability once and expose a reusable API to every application that needs it. Preserve application independence and process isolation. Check for an existing API before adding one. Keep shared code free of application-specific imports and mandatory shell processes. See [native application ownership](docs/application-architecture.md).
- Apply KISS, DRY, SOLID and UNIX principles. Justify every abstraction and resident process. Use Rust for Luma runtime code.
- License original code under MIT. Review licenses, provenance, redistribution terms and cost before adding or updating dependencies, code, fonts, sounds or artwork. Follow [the review checklist](THIRD_PARTY.md), run the inventory check, preserve notices and flag uncertainty before distribution.

## Session and input

The first physical test on Magnolia and its optional display, seat and input dependencies were approved. See [the decision records](docs/architecture.md).

- Target a standalone native Wayland session selectable alongside GNOME on Ubuntu LTS. Keep GNOME available. Luma must work without a host compositor, GNOME Shell, Mutter, Sway, viewer or tunnel. Magnolia is the minimum reference hardware. Distinguish virtual tests from physical validation.
- Remain compatible with systemd and independent of any init. Use platform adapters and existing supervision, check direct and transitive dependencies, isolate Linux details for future BSD work and validate portability on real platforms. Avoid kernel changes and external keyboard remapping services.
- Follow Apple Human Interface Guidelines for macOS workflows, including control positions, menus, keyboard, mouse, gestures, Spaces, overviews, launcher and hot corners. Keep customization purposeful. Verify outcomes and document differences.
- Respect physical and logical positions on Apple and conventional keyboards. Command/Super controls applications and desktop actions, Control handles terminal and system operations, Option/Alt covers alternatives and text navigation, Shift modifies actions and selection. Never globally swap Control and Command.
- Cover editing, word and paragraph navigation, selection, windows, applications, desktops, screenshots, search, menus, preferences, clipboard, terminal, keyboard navigation, special characters and dead keys.
- Native apps declare semantic actions such as Copy, Paste, Undo, CloseWindow and QuitApplication. Use one owner per event and one source for bindings, configuration, labels and menus.
- For GTK, Qt, Electron, Wayland and applicable XWayland clients consider focus, reliable context, reserved and client shortcuts, inhibition, terminals, VMs, remote desktops, games, input methods and conflicts. Preserve original events when uncertain or unmatched.
- Command+C and Command+V should copy and paste in terminals. Preserve Control+C/D/Z/L for the terminal and its foreground process.
- Avoid unnecessary allocation, latency and unjustified IPC on the input path. Cover press, release, repeat, focus changes, disconnects, suspend and recovery without stuck modifiers. Preserve accessibility and international layouts.
- Require unit and integration tests. Update compatibility matrices and ADRs when evidence or decisions change.

## Graphics and resource budgets

1. Skip unnecessary rendering and presentation when nothing changes. Check idle timers, damage and presentation counts.
2. Reuse textures and buffers where possible. Justify copies and release temporary resources.
3. Measure each change before and after with equivalent conditions. Record CPU, PSS, graphics memory and relevant latency or frame timing.
4. Automate reproducible visual comparisons across resolutions and scales. Check text, icons, borders, layers and focus. Review and document intended differences before accepting a new baseline.
5. Account for CPU, memory, GPU, startup and maintenance costs of each dependency and resident service. Explain the benefit, alternatives and verification method.

Archive original screenshots of every version or build under [docs/screenshots](docs/screenshots/README.md). Never overwrite earlier captures. Record revision, platform, resolution, scale and scene. Use demo data, review privacy and distribution rights before publication and log any missing captures.

Aim for better efficiency than GNOME on Magnolia while preserving visual quality, responsiveness, stability and application compatibility. Compare equivalent physical workloads and account for the same session components. Report tradeoffs and avoid a fixed memory threshold. State the process boundary, include any on-demand launcher, and report the desktop at startup and again with Notes open. Keep before/after workloads comparable. Report CPU, graphics memory and presentation cadence separately. Use physical sessions for performance claims. Track release graph size, duplicate versions, binary size and build time alongside the all-features license inventory.

## Native applications

Write Luma's own applications in Rust. Follow Apple's macOS Human Interface Guidelines for placement, behavior and keyboard navigation while keeping Luma's artwork original. Measure launch cost, idle and active CPU, proportional memory and graphics work on Magnolia. Prefer on-demand tools. Clearly identify external application launchers and distinguish prototypes from complete replacements.

### PDF workflows

Follow the [Luma PDF rules and acceptance tests](docs/luma-pdf.md#required-pdf-workflows). Apply these rules to every Luma app, shell preview and thumbnail provider.

- Use the shared system API and viewer. Never build an app-specific PDF viewer or call PDF engines directly, including PDFium, Krilla and Hayro.
- Render only requested pages or regions on demand. Bound caches by bytes, rasterize again at the target zoom and display scale, and never use intermediate PNG files on disk.
- Isolate external document processing. Start engines lazily, avoid simultaneous engine initialization by default and avoid unnecessary resident services.
- Keep new PDF generation separate from existing PDF modification, including Save As. Never automatically regenerate an existing document with Krilla or another writer. Preserve text, vectors, forms and metadata. Refuse unsafe saves.
- Detect digital signatures before modification. Explain the consequences and require a decision before proceeding. Treat inconclusive detection as unknown.

### Native icon and window checks

For each new native application or change to its icon, window chrome or renderer, complete the applicable checks before publishing the change.

- Keep a single approved SVG for the package and the shell. Map the exact desktop and Wayland ID through the native artwork cache in `experiments/gpui/src/dock.rs` and the application catalog. Include apps outside the default pins. Never add a default pin just to make the renderer find an icon. Use the physical size at the current scale, including magnification and drag. Keep the generic image path for external apps.
- Extend `native_icons_render_in_color_and_reuse_their_source` to cover the new ID and all cached sizes. Verify transparency, antialiasing and cache reuse. Inspect original captures of the installed desktop entry in the grid and in the Dock at rest and magnified. Reject jagged contours, white rims, double backgrounds and clipped artwork.
- Use luma-ui controls and a consistent radius for floating window surfaces. Apply matching radii to opaque title bars, sidebars, bottom panels and other children that touch the perimeter. GPUI rectangular overflow clipping alone leaves square corners. Check all four corners over a contrasting background in normal, resized and alternate content states. Respect fullscreen and tiled geometry.
- Check 1× and a fractional or high-density scale in Luma. For a light window over a dark background, run `python3 tools/check_window_corners.py FRAME.rgba FRAME_WIDTH X Y WIDTH HEIGHT RADIUS` on the raw preview using physical pixels. Compare before and after at native resolution. Archive evidence and identify any untested modes explicitly.

### Application process architecture

Follow [application architecture](docs/application-architecture.md). Use GPUI, native Wayland and hardware acceleration with Smithay. Keep independent apps in independent failure domains. Normally use one primary graphical process per application per user graphical session. Modules and crates do not define process boundaries. Document security, stability, isolation or lifecycle exceptions.

- Reuse the running instance and compatible graphics resources for additional windows, documents, tabs and views. Never relaunch the executable from inside the app for these. Route concurrent external and desktop-entry requests before graphics startup. Scope IPC to the user's session, respect compositor activation and focus, and avoid permanent brokers.
- Keep document contents, history, selection, edits and recovery independent. Protect unsaved work, distinguish window close from application quit, release closed resources and stop after the final window unless justified work remains.
- Keep one Settings identity, process, main window, sidebar and Dock entry. Load categories as internal sections on demand. Isolate privileged work.
- Evaluate the shell's existing graphics runtime for lightweight surfaces. Preserve responsiveness and restartability. Keep blocking work off UI threads and unrelated apps out of the shell.
- Check luma-ui first and reuse common controls, navigation, toolbars, interactions and tokens. Keep business logic in the app. Share nonvisual lifecycle code separately where justified.
- Measure marginal process and window costs on real apps. Avoid redundant GPUI and device initialization. Initialize lazily, bound caches, release resources and avoid idle redraw. Preserve international fonts, accessibility and hardware support. Keep dependency patches reproducible and reversible.

**Definition of done.** Verify applicable lifecycle, multiple windows and documents, activation, release, failure isolation, keyboard, localization, unsaved work, Dock and switcher integration, performance and regressions. Record virtual and physical coverage separately. See the [lifecycle probes](benchmarks/application-lifecycle/README.md).

## Release ownership and retention

- Daniel alone decides when a specific numbered Alpha moves from Development to Stable. Passing tests, merging a PR, a Git tag, elapsed time, or permission to publish Development never authorize Stable. Record the exact version and Daniel's explicit promotion instruction. If the requested build is ambiguous, stop before publishing.
- Keep one source branch, `main`, and short-lived work branches. Stable and Development are signed APT channels. `apt-testing` is the existing Development URL. `gh-pages` is the website. Never publish packages as a side effect of merging or deploying the website.
- Use a unique increasing Alpha number for each new public candidate. Record the source commit, package version, both SHA-256 digests, tests and limitations. Keep commit IDs out of Software Update. Update CHANGELOG.md, both README files, the website and the English and Spanish package notes. Keep unreleased changes distinct.
- Publish to Development only with authorization. For Stable, retrieve Daniel's chosen Development pair by exact version, verify the signed index and both digests, and promote those files without rebuilding. A newer candidate never substitutes for the approved version. Confirm the published hashes and keep rollback available.
- Never prune, overwrite or delete published package binaries, previous versions, releases, tags, signing keys or rollback copies as part of publishing. A separate cleanup needs Daniel's specific approval. Replace only current channel metadata after verifying packages. Keep the ISO local. Do not publish a modified Ubuntu image.
- Before cleanup check ownership, dirty files, worktrees and integration into origin/main. Remove only your own fully integrated temporary branch and worktree. Never discard another agent's changes, an open PR or unmerged work. Follow the coordination protocol and [release procedure](packaging/deb/updates.md).
