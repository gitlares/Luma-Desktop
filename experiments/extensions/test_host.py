import subprocess
import tempfile
import unittest
from pathlib import Path
from wasmtime import wat2wasm
from host import ROOT, load, run


class Plugins(unittest.TestCase):
    def test_clock(self):
        self.assertEqual(run(load("clock").module, 7), "00:07")
        self.assertEqual(run(load("clock").module, 1439), "23:59")

    def test_surfaces(self):
        plugin = load("reading")
        self.assertEqual(plugin.surfaces, {"toolbar", "view-menu", "context-menu"})
        for count, label in [(0, "0 min"), (200, "1 min"), (201, "2 min")]:
            self.assertEqual(run(plugin.module, count), label)

    def test_permissions(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "clock"
            folder.mkdir()
            original = (ROOT / "plugins/clock/plugin.toml").read_text()
            for bad in ['api = 2', 'input = "clipboard"', 'surfaces = ["close"]',
                        'shortcut = "Cmd+Q"']:
                key = bad.split()[0]
                rest = [s for s in original.splitlines() if s.split()[0] != key]
                (folder / "plugin.toml").write_text("\n".join(rest + [bad]))
                with self.assertRaises(ValueError):
                    load("clock", Path(tmp))

    def test_faults_are_local(self):
        for snippet in [
            '(loop br 0) i32.const 0', 'unreachable', 'i32.const -1',
            'i32.const 0', # missing NUL
        ]:
            with self.subTest(snippet=snippet):
                module = wat2wasm(f"""(module (memory (export "memory") 1)
                    (data (i32.const 0) "{'x'*65}")
                    (func (export "render") (param i32) (result i32) {snippet}))""")
                with self.assertRaises(subprocess.CalledProcessError):
                    run(module, 0)
        for declaration in ['(memory (export "memory") 33)',
                            '(import "host" "read" (func)) (memory (export "memory") 1)']:
            module = wat2wasm(f"""(module {declaration} (data (i32.const 0) "X")
                (func (export "render") (param i32) (result i32) i32.const 0))""")
            with self.assertRaises(subprocess.CalledProcessError):
                run(module, 0)
        self.assertEqual(run(load("reading").module, 10), "1 min")
