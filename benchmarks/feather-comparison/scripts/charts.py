"""Generate dependency-free SVG figures from the retained CSV files."""

from pathlib import Path
import csv, math, statistics
from html import escape

charts = Path("charts")
charts.mkdir(exist_ok=True)


def rows(name):
    with open(f"results/summary/{name}.csv") as f:
        return list(csv.DictReader(f))


obs = rows("observations")


def graph(filename, title, unit, labels, lines, note):
    width, height = 820, 425
    left, top, right, bottom = 86, 100, 765, 314
    vals = [v for _, series in lines for v in series if v is not None]
    if not vals:
        return
    lo = min(0, min(vals))
    hi = max(vals)
    step = 10 ** math.floor(math.log10(max(0.01, hi - lo) / 4))
    step = next(s * step for s in (1, 2, 2.5, 5, 10) if s * step * 5 >= hi - lo)
    hi = math.ceil(hi / step) * step
    lo = math.floor(lo / step) * step
    if hi == lo:
        hi += step
    x = lambda i: left + (right - left) * i / (len(labels) - 1)
    y = lambda v: bottom - (bottom - top) * (v - lo) / (hi - lo)
    colors = ["#0a65b0", "#a23e21", "#0f8277", "#7959aa"]
    svg = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" role="img"><title>{escape(title)}</title><desc>{escape(note)}</desc>',
        '<rect width="100%" height="100%" fill="white"/><g font-family="system-ui, sans-serif">',
    ]

    def text(x, y, label, size=13, align="start", color="#293b50", weight=400):
        svg.append(
            f'<text x="{x:.2f}" y="{y:.2f}" font-size="{size}" font-weight="{weight}" text-anchor="{align}" fill="{color}">{escape(str(label))}</text>'
        )

    text(30, 36, title, 22, weight=650)
    text(30, 70, unit, 14)
    for i in range(round((hi - lo) / step) + 1):
        v = lo + i * step
        svg.append(f'<path d="M {left} {y(v):.2f} H {right}" stroke="#d8e1ed"/>')
        text(left - 12, y(v) + 5, f"{v:g}", align="end")
    for i, label in enumerate(labels):
        text(x(i), 341, label, align="middle")
    for j, (name, series) in enumerate(lines):
        color = colors[j]
        text(260 + 135 * j, 70, name, 14, color=color, weight=650)
        pairs = [(x(i), y(v), v) for i, v in enumerate(series) if v is not None]
        points = " ".join(f"{a:.2f},{b:.2f}" for a, b, v in pairs)
        svg.append(f'<polyline fill="none" stroke="{color}" stroke-width="2.6" points="{points}"/>')
        for a, b, v in pairs:
            svg.append(
                f'<circle cx="{a:.2f}" cy="{b:.2f}" r="4" fill="{color}"><title>{name} {v:.3f}</title></circle>'
            )
        if pairs:
            a, b, v = pairs[-1]
            text(a + 7, b + (16 if j else -6), f"{v:.1f}", 12, color=color, weight=600)
    text(30, 393, note, 13)
    (charts / (filename + ".svg")).write_text("\n".join(svg + ["</g></svg>"]) + "\n")


def value(tag, scene, field, role="session"):
    return next(
        (
            float(r[field])
            for r in obs
            if r["run"] == tag and r["scene"] == scene and r["role"] == role and r.get(field)
        ),
        None,
    )


def probe_chart(file, title, unit, field, labels, keys, note, role="session"):
    for side, desktop in [("l", "Luma"), ("f", "Feather")]:
        series = [
            (name, [value(side + "m1", k + "-" + key, field, role) for key in keys])
            for k, name in [("gpui", "GPUI"), ("tiny", "tiny-skia")]
        ]
        graph(side + "-" + file, title + " · " + desktop, unit, labels, series, note)


rates = [0, 1, 10, 30, 60, 75]
keys = [f"anim-{hz}-1" for hz in rates]
probe_chart(
    "frequency",
    "Session CPU by target rate",
    "% of one logical core",
    "cpu",
    rates,
    keys,
    "Requested updates per second. Verify achieved delivery counts in observations.csv.",
)
probe_chart(
    "delivery",
    "Observed DRM event rate",
    "deliveries / s",
    "delivered_hz",
    rates,
    keys,
    "Requested updates per second. Other visible surfaces can also trigger a delivery.",
)
dims = [(400, 300), (800, 600), (1280, 720), (1920, 1080)]
probe_chart(
    "pixels",
    "Empty client and surface size",
    "client PSS · MiB",
    "pss",
    [str(w) + "×" + str(h) for w, h in dims],
    [f"empty-0-1-{w}-{h}" for w, h in dims],
    "Requested logical size at 1×. Check draws.csv for any compositor constraints.",
    "client",
)
loads = ["UI", "Text", "List", "Images", "Motion"]
scenes = ["ui-0-1", "text-30-1", "list-60-10000", "images-30-48", "anim-75-1"]
probe_chart(
    "power",
    "Radeon power under load",
    "GPU PPT · W",
    "gpu_w",
    loads,
    scenes,
    "Mean of sensor samples. Whole GPU, including composition. No estimate of wall power.",
)
probe_chart(
    "package",
    "CPU package under load",
    "package · W",
    "package_w",
    loads,
    scenes,
    "Package energy divided by sample duration, including system and measurement work.",
)
probe_chart(
    "energy",
    "Radeon energy over each trial",
    "GPU PPT · J",
    "gpu_j",
    rates,
    keys,
    "Target Hz. Static trial lasts 2 s, moving trials last 4 s. Compare clients within a load only.",
)

for side, desktop in [("l", "Luma"), ("f", "Feather")]:
    series = [
        (name, [value(side + "m1", k + "-anim-75-1", q) for q in ("p50", "p95", "p99")])
        for k, name in [("gpui", "GPUI"), ("tiny", "tiny-skia")]
    ]
    graph(
        side + "-frame",
        "DRM delivery intervals at 75 requested Hz · " + desktop,
        "ms",
        ["p50", "p95", "p99"],
        series,
        "One continuous 4 s sample per client. These points describe the trial, including stalls.",
    )
    series = [
        (name, [value(side + "a5", "idle" + str(i), "pss") for i in range(15)])
        for side, name in (("l", "Luma"), ("f", "Feather"))
    ]
    graph(
        "idle",
        "Fifteen minutes of inactivity",
        "session PSS · MiB",
        list(range(1, 16)),
        series,
        "Each point ends a one-minute sample in the same login. The horizontal axis counts samples.",
    )
if Path("results/summary/scaling.csv").exists():
    scale = rows("scaling")
    for side, desktop in (("l", "Luma"), ("f", "Feather")):
        for field, title, code in (
            ("delta", "Session RAM", "ram"),
            ("card_vram", "Device VRAM", "vram"),
            ("card_gtt", "Device GTT", "gtt"),
        ):
            counts = [1, 2, 5, 10, 20]

            def grab(k, n, mode="process"):
                return next(
                    (
                        float(r[field])
                        for r in scale
                        if r["run"].startswith(side)
                        and r["framework"] == k
                        and r["n"] == str(n)
                        and r["mode"] == mode
                    ),
                    None,
                )

            series = [
                (name, [grab(k, n) for n in counts])
                for k, name in (("gpui", "GPUI"), ("tiny", "tiny-skia"))
            ]
            graph(
                side + "-" + code,
                title + " by process count · " + desktop,
                "Δ MiB",
                counts,
                series,
                "Change from this series’ empty desktop. Each process opens one 800×600 UI. Counts are discrete.",
            )
            if field == "delta":
                series = [
                    (name, [grab(k, "closed", m) for m in ["process", "window", "binary"]])
                    for k, name in (("gpui", "GPUI"), ("tiny", "tiny-skia"))
                ]
                graph(
                    side + "-retention",
                    "RAM after all clients closed · " + desktop,
                    "Δ PSS · MiB",
                    ["Processes", "Windows", "Separate copies"],
                    series,
                    "Residual session PSS relative to the pre-test sample. Includes caches and helpers.",
                )
