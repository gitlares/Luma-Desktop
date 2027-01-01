"""Small, closed set of grants for the two bundled test modules."""
from dataclasses import dataclass
from pathlib import Path
import re
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parent
GRANTS = {
    "clock": ("local-minute", {"status"}),
    "reading": ("word-count", {"view-menu", "toolbar", "context-menu"}),
}


@dataclass(frozen=True)
class Extension:
    key: str
    name: str
    source: str
    surfaces: frozenset
    module: bytes


def load(key, root=ROOT / "plugins"):
    source, allowed = GRANTS[key]
    path = root / key
    manifest = (path / "plugin.toml").read_bytes()
    if len(manifest) > 2048:
        raise ValueError("Manifiesto demasiado grande")
    spec = tomllib.loads(manifest.decode())
    if (set(spec) != {"id", "api", "name", "input", "surfaces"}
            or spec["id"] != key or type(spec["api"]) is not int or spec["api"] != 1
            or spec["input"] != source or not isinstance(spec["surfaces"], list)
            or not spec["surfaces"] or not set(spec["surfaces"]) <= allowed
            or not re.fullmatch(r"[\w áéíóú]{1,32}", spec["name"])):
        raise ValueError("API o permiso no admitido")
    with (path / "plugin.wasm").open("rb") as file:
        module = file.read(65537)
    if len(module) > 65536 or not module.startswith(b"\0asm"):
        raise ValueError("Módulo inválido")
    return Extension(key, spec["name"], source, frozenset(spec["surfaces"]), module)


def run(module, value):
    # Never run this blocking call on GTK's thread.
    result = subprocess.run(
        [sys.executable, "-I", str(ROOT / "worker.py"), str(value)],
        input=module, capture_output=True, timeout=2, check=True,
    )
    text = result.stdout.decode()
    if not 1 <= len(text) <= 32 or not text.isprintable():
        raise ValueError("Respuesta de extensión inválida")
    return text
