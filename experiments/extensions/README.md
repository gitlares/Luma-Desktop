# Extension isolation experiment

This early GTK 4 example tests whether a failed extension can leave the editor usable. It simulates a menu bar and Dock inside a single window. Use [the compositor lab](../compositor/README.md) for the Rust desktop.

## Run on Linux

Use Python 3.11 or later with system PyGObject, GTK 4, SVG support and Rust. The original test used Rust 1.93.1, GTK 4.22, PyGObject 3.56.2 and Wasmtime 51.0.0.

```sh
rustup target add wasm32-unknown-unknown
./experiments/extensions/build.sh
python3 -m venv --system-site-packages .venv
.venv/bin/python -m pip install -r experiments/extensions/requirements.txt
.venv/bin/python -m unittest discover -s experiments/extensions
./experiments/extensions/launch.sh
```

Use `--safe` to skip extensions. The demo uses left Alt for Command. Try Reading Time through View, the toolbar and the context menu. Choose Simulate Clock Failure to send minute 1440 to the clock. Verify that editing and reading time still work. Minimize with Alt+M, restore from the Dock and choose Restart Extensions. Try full screen and Escape, then Alt+W and reopen. Alt+Q discards the temporary note. Browser previews can intercept keyboard input.

## Experimental contract

The host accepts two known IDs and checks requested surfaces, input and API version. It rejects unknown fields including shortcut declarations. Each invocation calls render(i32) in a temporary process and reads a NUL-terminated UTF-8 result. The clock receives a local minute and the reading estimate receives a word count. Luma owns the widgets.

The host permits one outstanding request per module and waits up to two seconds off the GTK thread. The worker has no WASI or imported functions. It uses 50,000 fuel units, 2 MiB of linear memory and one second of CPU per process. This does not bound compiler memory or total RSS. Use bundled examples only. Before accepting third-party packages, test saturation, provenance, revocation, whole-process limits and recovery. Measure startup cost against a persistent worker. See [the original study in Spanish](../../docs/es/investigacion/02-extensiones.md).
