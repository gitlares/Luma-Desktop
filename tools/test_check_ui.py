"""Exercise Cargo metadata policies without building or executing third-party code."""
import unittest
from unittest.mock import patch

import check_ui as ui


class Boundaries(unittest.TestCase):
    def setUp(self):
        self.packages = []
        self.nodes = []
        self.data = {"packages": self.packages, "resolve": {"root": "shell", "nodes": self.nodes}}
        self.client = self.add("shell", ui.SHELL, ("luma-ui", "gpui_platform", "luma-app"))
        self.library = self.add("luma-ui", ui.UI, ("gpui",))
        self.platform = self.add("gpui_platform", deps=("gpui_platform_linux",))
        self.platform["features"] = ["wayland"]
        self.add("gpui_platform_linux", deps=("gpui_renderer_wgpu",))
        self.add("gpui_renderer_wgpu")
        self.add("gpui")
        self.add("luma-app", ui.APP)

    def add(self, name, path=None, deps=(), key=None):
        key = key or name
        self.packages.append(dict(id=key, name=name, source=None if path else ui.CRATES_IO,
                                  manifest_path=str(path or f"/registry/{key}/Cargo.toml"),
                                  dependencies=[{"name": dep} for dep in deps]))
        node = dict(id=key, features=[], deps=[dict(pkg=dep, dep_kinds=[{"kind": None}])
                                              for dep in deps])
        self.nodes.append(node)
        return node

    def test_stock_toolkit_with_unrelated_workspace_member(self):
        self.add("sibling", ui.ROOT / "apps/sibling/Cargo.toml")
        self.assertEqual(ui.inspect(self.data, ui.SHELL)["gpui"], "gpui")

    def test_missing_local_lifecycle_crate(self):
        self.client["deps"].pop()
        with self.assertRaisesRegex(SystemExit, "local luma-app"):
            ui.inspect(self.data, ui.SHELL)

    def test_optional_toolkit_only(self):
        with patch.object(ui, "resolve", side_effect=[None, {"gpui": "a"}]):
            with self.assertRaisesRegex(SystemExit, "Optional features"):
                ui.check(ui.SHELL)

    def test_local_patch_even_with_matching_version(self):
        for name in ("gpui", "gpui_platform_linux", "gpui_renderer_wgpu"):
            pkg = next(p for p in self.packages if p["name"] == name)
            with self.subTest(crate=name), patch.dict(pkg, source=None):
                with self.assertRaisesRegex(SystemExit, "overrides " + name):
                    ui.inspect(self.data, ui.SHELL)

    def test_hidden_optional_ui_dependency(self):
        self.packages[1]["dependencies"].append({"name": "app-engine", "optional": True})
        with self.assertRaisesRegex(SystemExit, "additional luma-ui"):
            ui.inspect(self.data, ui.SHELL)

    def test_indirect_app_dependency_in_cli_build(self):
        cli = ui.ROOT / "apps/tool/Cargo.toml"
        self.packages[0]["manifest_path"] = str(cli)
        self.client["deps"] = [dict(pkg="helper", dep_kinds=[{"kind": "build"}])]
        self.add("helper", ui.ROOT / "crates/helper/Cargo.toml", ("other",))
        self.add("other", ui.ROOT / "apps/other/Cargo.toml")
        with self.assertRaisesRegex(SystemExit, "via other"):
            ui.inspect(self.data, cli)

    def test_two_gpui_identities(self):
        self.add("gpui", key="different")
        self.client["deps"].append(dict(pkg="different", dep_kinds=[{"kind": None}]))
        with self.assertRaisesRegex(SystemExit, "one resolved gpui"):
            ui.inspect(self.data, ui.SHELL)

    def test_wayland_missing(self):
        self.platform["features"].clear()
        with self.assertRaisesRegex(SystemExit, "lacks Wayland"):
            ui.inspect(self.data, ui.SHELL)

    def test_default_and_all_features_disagree(self):
        with patch.object(ui, "resolve", side_effect=[{"gpui": "a"}, {"gpui": "b"}]):
            with self.assertRaisesRegex(SystemExit, "Optional features"):
                ui.check(ui.SHELL)

    def test_version_drift_between_apps(self):
        with patch.object(ui, "resolve", return_value={"gpui": "other"}):
            with self.assertRaisesRegex(SystemExit, "source/version drift"):
                ui.check(ui.SHELL, {"gpui": "expected"})


if __name__ == "__main__":
    unittest.main()
