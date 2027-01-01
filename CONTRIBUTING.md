# Contributing to Luma Desktop

Start with a workflow you know. A shortcut that fails in a particular application or a screenshot of blurry text at a specific scale is a useful contribution.

## Report or propose a change

[Open an issue](https://github.com/gitlares/Luma-Desktop/issues/new) with the smallest reproducible example. Include the revision, distribution, GPU, driver, output size, scale and whether the session was physical or virtual. For input issues, include the focused application, keyboard type and layout. Explain the expected keyboard, mouse and accessibility behavior. Remove personal content, paths and credentials from logs and screenshots.

Discuss architecture, new dependencies and resident services before implementation. Include alternatives, licensing, resource costs and what you would measure.

## Prepare a patch

Write development materials and examples in English. Use the [GPUI catalogs](experiments/gpui/locales/) for visible shell messages and update both languages. Follow the [lab setup](experiments/compositor/README.md). From the project root, with both sets of dependencies fetched, run

```sh
./experiments/extensions/build.sh
cargo test --locked --release --manifest-path experiments/compositor/Cargo.toml
cargo test --locked --release --features monitor --manifest-path experiments/compositor/Cargo.toml
cargo test --locked --release --manifest-path experiments/gpui/Cargo.toml
python3 tools/check_licenses.py
```

The monitor unit tests need native build dependencies and do not take control of a display. Try the virtual lab first. Include unit tests and a reproducible integration check. For input, cover press, repeat, release, focus changes and recovery, including terminal Control sequences.

Compare the same workload before and after. State the hardware, processes, duration and repetitions. Separate idle from interactive samples and PSS from graphics memory. Check idle frames and justify new textures, copies and services. For visible changes, run the visual comparison, review text, edges, icons, focus and pointer alignment, and preserve [versioned captures](docs/screenshots/README.md).

Open a focused pull request from a branch in your fork. Link the issue, describe user-visible changes, explain what you tested and identify known limitations. Contribute only work you can distribute under [MIT](LICENSE). Preserve third-party notices and follow [the license review](THIRD_PARTY.md).
