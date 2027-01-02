"""Reapply the pinned Luma experiment inside an isolated probe workspace."""

import tempfile
import hashlib
from pathlib import Path
import shutil
import os

root = Path.cwd()
path = root / "luma/tools/build_gpui_lab.py"
probe = root / "microbench/gpui"
target = root / "tuning-target"
# The original lab helper builds a panel. Use the same patch and the probe binary instead.
source = path.read_text()
if (
    hashlib.sha256(source.encode()).hexdigest()
    != "149f5fcbf64631cf68b9804df8269c648ad6bd21afa8070874a1b0c19d9dc8bc"
):
    raise RuntimeError("Re-audit the pinned helper before building")
assert source.count("compact/luma-gpui") == 1
source = source.replace("compact/luma-gpui", "compact/probe-gpui")
namespace = dict(__file__=str(path), __name__="trial")
exec(compile(source, str(path), "exec"), namespace)
namespace.update(project=probe, target=target)
os.environ.update(LUMA_LAZY_FONTS="1", LUMA_NOTIFICATIONS="0")
with tempfile.TemporaryDirectory(dir=target) as tmp:
    namespace["build"](Path(tmp))
shutil.copy2(target / "luma-gpui-vulkan", root / "bin/probe-tuned")
