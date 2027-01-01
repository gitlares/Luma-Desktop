#!/usr/bin/env python3
"""Pack assets/cursors/shapes.svg as an Xcursor theme. Needs rsvg-convert and ImageMagick.

Apps and the compositor read the same files. The artwork is 32 logical pixels for a
nominal size of 24, rendered once per supported output scale so nothing is resampled.
Two larger sizes keep enlarged pointers sharp. Update SIZES in cursor.rs with SCALES.
"""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "assets/cursors/shapes.svg"
OUTPUT = ROOT / "experiments/compositor/target/cursors/Luma"
SCALES = (1, 1.25, 1.5, 1.75, 2, 4, 8)
ANIMATED_LIMIT = 4  # Thirty frames at the largest size would take 8 MB per shape.
CANVAS, NOMINAL, PERIOD = 32, 24, 1000
# CSS names first, then names that older X11 and toolkit code asks for.
ALIASES = {
    "default": "left_ptr arrow top_left_arrow",
    "text": "xterm ibeam",
    "pointer": "hand1 hand2 pointing_hand",
    "grab": "openhand",
    "grabbing": "closedhand fleur dnd-move",
    "wait": "watch",
    "progress": "left_ptr_watch half-busy",
    "help": "dnd-ask question_arrow whats_this",
    "not-allowed": "no-drop crossed_circle forbidden dnd-none",
    "copy": "dnd-copy",
    "alias": "dnd-link link",
    "all-scroll": "move all-resize size_all",
    "crosshair": "cross tcross",
    "cell": "plus",
    "ew-resize": "e-resize w-resize left_side right_side sb_h_double_arrow size_hor",
    "ns-resize": "n-resize s-resize top_side bottom_side sb_v_double_arrow size_ver",
    "nwse-resize": "nw-resize se-resize top_left_corner bottom_right_corner size_fdiag",
    "nesw-resize": "ne-resize sw-resize top_right_corner bottom_left_corner size_bdiag",
    "col-resize": "split_h",
    "row-resize": "split_v",
}
SHADOW = """<filter id="shadow" x="0" y="0" width="32" height="32" filterUnits="userSpaceOnUse">
<feGaussianBlur in="SourceAlpha" stdDeviation=".9"/><feOffset dy=".9"/>
<feComponentTransfer><feFuncA type="linear" slope=".38"/></feComponentTransfer>
<feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter>"""


def render(defs, body, scale, angle=0):
    """Premultiplied BGRA, the Xcursor pixel layout on little-endian machines."""
    size = round(CANVAS * scale)
    svg = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {CANVAS} {CANVAS}">{SHADOW}'
           + defs.replace("rotate(0 16 16)", f"rotate({angle:g} 16 16)")
           + f'<g filter="url(#shadow)">{body}</g></svg>')
    png = subprocess.run(["rsvg-convert", "-w", str(size), "-h", str(size)],
                         input=svg.encode(), stdout=subprocess.PIPE, check=True).stdout
    rgba = subprocess.run(["magick", "png:-", "-depth", "8", "rgba:-"],
                          input=png, stdout=subprocess.PIPE, check=True).stdout
    assert len(rgba) == size * size * 4
    out = bytearray(rgba)
    for i in range(0, len(out), 4):
        r, g, b, a = out[i:i + 4]
        out[i:i + 3] = bytes((c * a + 127) // 255 for c in (b, g, r))
    return bytes(out)


def pack(images):
    """images: (nominal, width, hot x, hot y, delay, pixels)"""
    entry = struct.Struct("<3I")
    head = struct.pack("<4s3I", b"Xcur", 16, 0x10000, len(images))
    offset = len(head) + entry.size * len(images)
    toc, chunks = b"", b""
    for nominal, width, x, y, delay, pixels in images:
        toc += entry.pack(0xfffd0002, nominal, offset + len(chunks))
        chunks += struct.pack("<9I", 36, 0xfffd0002, nominal, 1, width, width, x, y, delay) + pixels
    return head + toc + chunks


def build(output):
    ET.register_namespace("", "http://www.w3.org/2000/svg")
    tree = ET.parse(SOURCE).getroot()
    ns = "{http://www.w3.org/2000/svg}"
    defs = ET.tostring(tree.find(f"{ns}defs"), encoding="unicode")
    temporary = output.with_name(output.name + ".new")
    shutil.rmtree(temporary, ignore_errors=True)
    folder = temporary / "cursors"
    folder.mkdir(parents=True)
    with ThreadPoolExecutor(4) as pool:
        for group in tree.findall(f"{ns}g"):
            name = group.get("id")
            hot = [float(v) for v in group.get("data-hotspot").split()]
            frames = int(group.get("data-frames", 1))
            body = ET.tostring(group, encoding="unicode")
            jobs = [(s, f) for s in SCALES
                    if frames == 1 or s <= ANIMATED_LIMIT for f in range(frames)]
            pixels = pool.map(lambda j: render(defs, body, j[0], 360 * j[1] / frames), jobs)
            delay = round(PERIOD / frames) if frames > 1 else 0
            (folder / name).write_bytes(pack([
                (round(NOMINAL * s), round(CANVAS * s), round(hot[0] * s), round(hot[1] * s), delay, p)
                for (s, _), p in zip(jobs, pixels)]))
            for alias in ALIASES.get(name, "").split():
                (folder / alias).symlink_to(name)
    (temporary / "index.theme").write_text("[Icon Theme]\nName=Luma\nComment=Luma pointers\n")
    shutil.rmtree(output, ignore_errors=True)
    temporary.rename(output)


if __name__ == "__main__":
    build(Path(sys.argv[1]) if len(sys.argv) > 1 else OUTPUT)
