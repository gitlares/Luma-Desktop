# Rendering decision for native applications

**Recommendation for review, 1 January 2027.** Keep Smithay for composition, GPUI for native apps and luma-ui as their single component library. Fund one bounded optimization cycle before extending the application suite. The current GPUI implementation has a significant per-process cost. Treat the low-memory CPU implementation as a credible alternative under an explicit test gate.

Read the [measurements](gpui-vs-tiny-skia.md), [source audit](feather-architecture.md), [reproduction steps](PROTOCOL.md) and [build records](environment/BUILD.md) together. The evidence covers one physical machine. No backend migration, new shipping dependency or product policy is implied.

## What the evidence supports

1. **Does Feather use fewer resources?** Yes for idle PSS and graphics memory on this system. CPU varies by action. The GPU and CPU package power sensors sometimes favor opposite desktops. A universal win cannot be inferred.
2. **What belongs to GPUI?** The 800×600 UI on Luma costs 42.8 MiB of client PSS versus 2.4 for the CPU client. That gap includes toolkit features, driver, text and presentation paths. The small client deliberately omits complex text shaping and editing. This comparison cannot assign a fraction of desktop memory to one dependency.
3. **What belongs to composition?** Both servers use hardware composition. The same client can change the server's resource use, PSS sharing and device clocks. The two servers have different shell boundaries. The cross matrix measures these combinations. It cannot isolate a pure compositor tax.
4. **What belongs to processes?** On Luma, 20 copies of one GPUI executable added 397.8 MiB. Twenty windows in one process added 72.4 MiB. Executable copies with separate file identities added substantially more. Overlap, resource sharing and independent GPU contexts all matter.
5. **Empty GPUI window?** One new 800×600 client on Luma occupied 40.86 MiB PSS and reported 25.14 MiB resident VRAM. Additional windows do not each incur that startup cost.
6. **Another process?** The last ten identical GPUI processes added 18.24 MiB each on average on Luma. The second added 22.33 MiB. A different executable is costlier because fewer file pages can be shared.
7. **Equivalent CPU client?** Empty 800×600 used 1.81 MiB. The UI client used 2.44. The final ten processes added 2.47 MiB each. Presentation still allocates server resources.
8. **Ten apps?** Ten processes with the same UI added 215.39 versus 27.41 MiB on Luma. The corresponding total session PSS was 337.44 versus 151.07 MiB. These are real process counts with identical synthetic content.
9. **GPUI advantages?** Repeated image transforms and changing multilingual labels consumed less session CPU in the measured uncached comparisons, including the speed build of the CPU renderer. Graphics acceleration helps with those particular operations. Confirm with full application workloads.
10. **CPU raster advantages?** Window startup, small damaged regions, static graphics memory and multi-process scaling. Row caching also beat GPUI in the list test. This required about two additional MiB in the CPU client.
11. **Intel laptop from 2015?** Favor the CPU approach for a low-memory static utility as a hypothesis. A shared-memory GPU changes the accounting. Verify the real device, renderer availability, native panel scale, thermal throttling, video, input and battery drain before choosing its backend. No Intel result was collected here.
12. **Magnolia?** Use GPUI with budgets. Its measured strengths match animated, image-heavy work. Keep app count, driver allocations and frame pacing under review.
13. **Can GPUI be made smaller?** Yes for this probe. The isolated build saved about 5 MiB of session PSS and 20 MiB of card VRAM per single-client comparison. Session CPU rose during scrolling. A static pixel match covers one scene. It does not establish international font, fallback, high-DPI or animation equivalence.
14. **One architecture?** Maintain one application API. Keep design tokens and domain actions independent of renderer details where practical. Do not create a second widget hierarchy for speculative portability.
15. **Hybrid?** Consider only if measured target-device constraints persist after optimization. One small bounded raster task inside the current pipeline is cheaper to maintain than a separate UI stack. Measure upload and synchronization costs.
16. **Ideas from Feather?** Prototype bounded caches, background preparation, visible-only rasterization, damage tracking and explicit reclamation. Do not adopt global allocator changes. The tested process-local settings changed PSS by less than the variation between repeated trials.
17. **Cost of a toolkit?** A raster crate provides drawing. A production toolkit needs layout, focus, composition, bidi text, grapheme editing, keyboard navigation, IME, accessibility, menus, clipboard, drag-and-drop, animation clocks, localization, scaling, diagnostics and regression tests. Two backends across 20 applications and four scales imply at least 160 app/backend/scale combinations per visual state instead of 80. This illustrative test matrix excludes locales and input devices. A schedule or headcount would be speculative.
18. **New apps?** Keep existing native work on luma-ui. Delay broad expansion until the resource gates pass.
19. **Starting today?** On Magnolia, select GPUI for an interactive native suite subject to a memory budget. For many static tools on a constrained Intel machine, test a CPU toolkit first. The choice depends on measured workload and required UX.
20. **Current project?** Continue on GPUI with small, reversible changes. Reconsider it if the optimized implementation fails the actual hardware and workflow tests. Existing investment alone carries no weight.


## Decision criteria and sensitivity

These are priorities for review. No normalization makes a missing battery measurement comparable to a memory counter. A single total would imply precision unsupported by this study.

| Criterion | Weight | Direction and confidence |
|---|---:|---|
| RAM and scaling | 20% | CPU client and Feather desktop, large gaps on both hosts |
| Fluency and latency | 20% | Similar display cadence for many loads. CPU client has a lighter startup path. Input-to-photon remains unknown |
| Energy | 15% | Mixed, no direct system or battery power measurement |
| CPU | 10% | Depends on invalidation, caching, compiler profile and scene |
| GPU memory | 10% | CPU client, even after allowing for server-side presentation |
| Older hardware | 10% | Unmeasured. Test separately |
| Maintenance | 10% | One existing integrated toolkit reduces independently owned behavior. This is an engineering judgment |
| Visual and functional consistency | 5% | One component library, regardless of backend. The raster prototype omits production editing and accessibility |

Doubling memory importance strengthens the case for a CPU toolkit in a suite of many simultaneous processes. Doubling autonomy leaves a decision blocked on battery or wall energy, including the display and graphics-memory clocks. Prioritizing complex animated and rescaled content strengthens the case for GPU rendering given the image and text results. Simple rectangles, narrow invalidations and cached lists are counterexamples. The recommendation assumes responsive native applications with rich text, accessibility and animation are essential. It would change for a strictly static, low-memory product.

## Scope and maintenance

* **Keep stock GPUI** as the reference. Its Linux platform, text layout, input routing and retained graphics resources reduce the number of platform services we must implement. Luma still owns application actions, focus behavior, localized labels and accessibility verification. The current process model exceeds the measured CPU alternative in RAM.
* **Optimize GPUI first.** Compare one change at a time against the reference. Instrument buffer high-water marks, glyph misses and text fallback. Keep the current renderer fallback. Avoid tracking a permanent GPUI fork and prefer upstreamable changes. The compact profile reduces binary cost but can increase CPU work substantially. Verify each hot path.
* **Build on tiny-skia** only if profiling of actual requirements demonstrates a worthwhile benefit. Fast builds and a small dependency tree aid iteration. Budget independent text shaping, event delivery, damage and coordinate transforms. Verify international composition, semantic accessibility and clipboard ownership before committing.
* **Two renderers** multiply pixel, input and upgrade tests. Shared colors alone cannot guarantee the same focus order, text selection, line breaks or motion. A bounded worker that produces a cached image is much easier to contain. Test its copy costs and worker lifetime.
* **A renderer-independent luma-ui API** is technically conceivable. Current components expose GPUI types and callbacks. Supporting a second renderer would require a layout and state boundary plus platform-specific focus, semantics, image, font and gesture adapters. Do not build it in anticipation of a hypothetical target.
* **Other frameworks** would restart the same layout, integration and accessibility evaluation. No observed blocker requires a third toolkit for this decision. Both current paths still require platform and driver verification outside Magnolia.

## Next product experiments, in order

1. Measure search as an on-demand panel window with lazy, bounded catalog and icon loading. Compare against the separate helper across repeated open, cancel and launch cycles. Test panel failure and recovery without losing application data. Keep a separate helper if catalog work blocks the main thread or weakens isolation.
2. Reuse one process for extra windows of the same application. Keep separate applications isolated. Recheck 1, 2, 5, 10 and 20 windows, file-backed memory, VRAM, descriptors, process exit and crash containment. Distinguish GPU resources from ordinary RAM.
3. Separate initial buffer size, atlas dimensions, font loading, fallback backend and worker limits. Match font coverage, RTL, input methods, accessibility and fallback behavior. Repeat after a resize burst and after inactivity. A larger sustained CPU, GPU or energy cost requires review before integration.
4. Schedule animations from display callbacks and monotonic time. Retarget motion from current position and velocity. Skip frames without damage. Reuse unchanged content and invalidate only affected regions, including blur and shadow margins. Treat the 13.338 ms refresh interval as an end-to-end budget. Validate consecutive deliveries, missed vblanks, input handling, reduced motion, warm and cold caches and zero animation work after settling. Verify Dock hover, interruptible hiding, menu transitions, minimize and restoration separately.
5. Repeat real mixed applications on a target Intel laptop before broadening the suite. Reopen the CPU-renderer question if tuned GPUI still creates memory pressure, poor battery life or missed frames there. Do not use estimates from a discrete GPU for a shared-memory system.
