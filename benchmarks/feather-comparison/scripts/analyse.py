"""Derive tables from the retained, identity-free session counters."""

import csv, gzip, json, math, statistics as st, re
from collections import defaultdict
from pathlib import Path as P

raw = P("results/raw")
dest = P("results/summary")
dest.mkdir(parents=True, exist_ok=True)


def write(name, rows):
    if not rows:
        (dest / (name + ".csv")).unlink(missing_ok=True)
        return
    with (dest / (name + ".csv")).open("w", newline="") as f:
        w = csv.DictWriter(f, list(dict.fromkeys(k for r in rows for k in r)), lineterminator="\n")
        w.writeheader()
        for row in rows:
            w.writerow({k: round(v, 6) if type(v) is float else v for k, v in row.items()})


def read(path):
    return [json.loads(line) for line in gzip.open(path, "rt")] if path.exists() else []


def quant(x, p):
    x = sorted(x)
    return x[max(0, math.ceil(len(x) * p) - 1)] if x else None


def delta(a, b, key):
    return max(0, b.get(key, 0) - a.get(key, 0))


def totals(a, b, dt, hz):
    # CPU includes only same-birth survivors. Separate measurements track launches.
    matched = {k for k in b if k in a and b[k]["start"] == a[k]["start"]}

    def ram(name):
        return sum(v["mem"].get(name, 0) for v in b.values()) / 1024

    def tick(n):
        return sum(b[k]["ticks"][n] - a[k]["ticks"][n] for k in matched)

    def ctx(n):
        return sum(
            t[n] - a[k]["tasks"][tid][n]
            for k in matched
            for tid, t in b[k]["tasks"].items()
            if tid in a[k]["tasks"] and t[0] == a[k]["tasks"][tid][0]
        )

    def drm(proc):
        return {i: v for p in proc.values() for i, v in p["drm"].items()}

    dra, drb = drm(a), drm(b)

    def engine(k):
        return sum(delta(dra[i], drb[i], "drm-engine-" + k) for i in dra.keys() & drb.keys()) / 1e6

    data = dict(
        processes=len(b),
        survivors=len(matched),
        pss=ram("Pss"),
        **{
            k: ram(k)
            for k in (
                "Private_Clean",
                "Private_Dirty",
                "Shared_Clean",
                "Shared_Dirty",
                "VmSize",
                "Swap",
            )
        },
        rss_single=ram("Rss") if len(b) == 1 else None,
        anon=ram("RssAnon"),
        uss=ram("Private_Clean") + ram("Private_Dirty"),
        pss_anon=ram("Pss_Anon"),
        pss_file=ram("Pss_File"),
        pss_shmem=ram("Pss_Shmem"),
        swap_pss=ram("SwapPss"),
        cpu=100 * (tick(0) + tick(1)) / hz / dt,
        user_s=tick(0) / hz,
        kernel_s=tick(1) / hz,
        minor=tick(2),
        major=tick(3),
        voluntary=ctx(5),
        involuntary=ctx(6),
        thread_ms=ctx(7) / 1e6,
        threads=int(ram("Threads") * 1024),
        fd=sum(v["fd"] for v in b.values()),
        gfx_ms=engine("gfx"),
        compute_ms=engine("compute"),
        dma_ms=engine("dma") if any("drm-engine-dma" in d for d in drb.values()) else None,
    )
    for k in ("vram", "gtt"):
        for field in ("total", "resident", "shared"):
            data[k + "_" + field] = (
                sum(v.get("drm-" + field + "-" + k, 0) for v in drb.values()) / 1024
            )
        data[k + "_lower"] = (
            sum(
                max(0, v.get("drm-resident-" + k, 0) - v.get("drm-shared-" + k, 0))
                for v in drb.values()
            )
            / 1024
        )
    return data


def pacing(events):
    frames = [
        1000 * (b[0] - a[0]) for a, b in zip(events, events[1:]) if a[1] != b[1] and a[0] < b[0]
    ]
    return dict(
        flips=len(events),
        intervals=len(frames),
        p50=quant(frames, 0.50),
        p95=quant(frames, 0.95),
        p99=quant(frames, 0.99),
        **{"gt_" + str(t): sum(f > t for f in frames) for t in (13.33, 26.67, 40, 50, 100)},
    )


def aggregate():
    rows = []
    timings = []
    events = []
    breakdown = []
    active = []
    draws = []
    for path in sorted(raw.glob("*/samples.jsonl.gz")):
        tag = path.parent.name
        meta = read(path.parent / "hardware.json.gz")[0]
        activity = read(path.parent / "activity.jsonl.gz")
        order = {x["pid"]: x for x in activity if x["name"] == "spawn"}
        log = path.parent / "draw.txt.gz"
        draw = defaultdict(list)
        if log.exists():
            for line in gzip.open(log, "rt"):
                m = re.match(r"client-(\d+).log:draw (\d+) (\d+) (.*)", line)
                if m:
                    draw[int(m[1])].append((int(m[2]), int(m[3]), m[4]))
        seen = set()
        for it in read(path):
            dt = it["end"] - it["begin"]
            key = dict(run=tag, desktop=tag[0], scene=it["scene"])
            a, b = it["before"], it["after"]
            same = set(a) & set(b)
            clients = set(map(str, it["clients"]))
            core = set(map(str, it["core"]))
            for role, ids in [
                ("session", set(b)),
                ("core", core),
                ("client", clients),
                ("other", set(b) - clients - core),
            ]:
                if not ids:
                    continue
                row = {
                    **key,
                    "role": role,
                    "seconds": dt,
                    **totals(a, {i: b[i] for i in ids if i in b}, dt, it["hz"]),
                }
                if role == "session":
                    s = it["samples"]
                    row["ready_ms"] = meta["socket_ready_s"] * 1e3
                    row["package_w"] = it["package_j"] / dt
                    row["package_j"] = it["package_j"]
                    for j, k, scale in [
                        (1, "gpu_w", 1e6),
                        (2, "gpu_c", 1000),
                        (3, "gpu_mhz", 1e6),
                        (4, "memory_mhz", 1e6),
                        (5, "card_vram", 2**20),
                        (6, "card_gtt", 2**20),
                        (7, "busy", 1),
                        (8, "mem_busy", 1),
                        (9, "cpu_c", 1000),
                        (10, "cpu_mhz", 1e3),
                    ]:
                        v = [x[j] for x in s if x[j] != None]
                        if v:
                            row[k] = st.mean(v) / scale
                    row["gpu_j"] = sum(
                        (v[0] - u[0]) * (v[1] + u[1]) / 2e6 for u, v in zip(s, s[1:])
                    )
                    if it["wakeups"] != None:
                        row["wake_s"] = it["wakeups"] / dt
                    if it["events"] != None:
                        legacy = dt >= 59 or tag in {"lc1", "fc1"}
                        burst = it["events"]
                        row.update(pacing(burst))
                        row["delivered_hz"] = len(burst) / dt
                        row["package_mj_per_event"] = (
                            1000 * it["package_j"] / len(burst) if burst else None
                        )
                        row["gpu_mj_per_event"] = (
                            1000 * row["gpu_j"] / len(burst) if burst else None
                        )
                        row["cpu_ms_per_event"] = (
                            1000 * (row["user_s"] + row["kernel_s"]) / len(burst) if burst else None
                        )
                        for event in [] if legacy else activity:
                            t = event.get("start", event["t"])
                            if (
                                event["name"]
                                in ("spawn", "command", "search-key", "pointer", "keypress", "type")
                                and it["begin"] <= t < it["end"]
                            ):
                                flip = next((v[0] for v in burst if v[0] >= t), None)
                                timings.append(
                                    {
                                        **key,
                                        "action": event["name"],
                                        "first_event_ms": (flip - t) * 1e3 if flip else None,
                                    }
                                )
                rows.append(row)
            for pid, v in b.items():
                for tid, entry in v["tasks"].items():
                    old = a.get(pid, {}).get("tasks", {}).get(tid)
                    if not old or old[0] != entry[0] or old[7] == entry[7]:
                        continue
                    elapsed = (entry[7] - old[7]) / 1e6
                    active.append(
                        dict(
                            **key,
                            pid=pid,
                            thread=tid,
                            runtime_ms=elapsed,
                            cpu_sched=elapsed / (dt * 10),
                            user_s=(entry[1] - old[1]) / it["hz"],
                            kernel_s=(entry[2] - old[2]) / it["hz"],
                            voluntary=entry[5] - old[5],
                            involuntary=entry[6] - old[6],
                        )
                    )
                breakdown.append(
                    {**key, "pid": pid, "name": v["name"], **totals(a, {pid: v}, dt, it["hz"])}
                )
            for pid in sorted(clients):
                info = order.get(int(pid))
                if not info or pid in seen:
                    continue
                series = draw.get(info["index"])
                if series:
                    draws.append(
                        {
                            **key,
                            "pid": pid,
                            "first_draw_us": series[0][1],
                            "draws": len(series),
                            "ticks": len(set(v[0] for v in series)),
                            "size": series[-1][2],
                        }
                    )
                    seen.add(pid)
    write("active-threads", active)
    write("observations", rows)
    write("processes", breakdown)
    write("event-proxies", timings)
    write("draws", draws)
    return rows


def describe(values):
    n = len(values)
    s = st.stdev(values) if n >= 2 else None
    # Two-sided 95% Student t for five independent launches.
    return dict(
        n=n,
        mean=st.mean(values),
        median=st.median(values),
        low=min(values),
        high=max(values),
        sd=s,
        ci95_half=2.776 * s / math.sqrt(n) if n == 5 else None,
    )


def summaries(rows):
    idle = []
    scale = []
    for desktop in "lf":
        for role in ("session", "core"):
            subset = [
                r
                for r in rows
                if r["role"] == role
                and re.fullmatch(desktop + r"a[1-5]", r["run"])
                and r["scene"] == "idle0"
            ]
            if not subset:
                continue
            for name in subset[0]:
                values = [r[name] for r in subset if isinstance(r.get(name), (int, float))]
                if values:
                    idle.append(dict(desktop=desktop, role=role, metric=name, **describe(values)))
    for tag in sorted(set(r["run"] for r in rows)):
        draws = {r["scene"]: r for r in rows if r["run"] == tag and r["role"] == "session"}
        for framework in ["gpui", "tiny", "tuned"]:
            for mode in ["process", "window", "binary"]:
                key = framework + "-" + mode + "-"
                if key + "0" not in draws:
                    continue
                base = prev = draws[key + "0"]
                last = 0
                for n in [1, 2, 5, 10, 20, "closed"]:
                    if key + str(n) not in draws:
                        continue
                    r = draws[key + str(n)]
                    scale.append(
                        dict(
                            run=tag,
                            framework=framework,
                            mode=mode,
                            n=n,
                            pss=r["pss"],
                            delta=r["pss"] - base["pss"],
                            marginal_per_unit=(
                                (r["pss"] - prev["pss"]) / (n - last) if n != "closed" else None
                            ),
                            card_vram=r["card_vram"] - base["card_vram"],
                            card_gtt=r["card_gtt"] - base["card_gtt"],
                            threads=r["threads"],
                            fd=r["fd"],
                            uss=r["uss"],
                            cpu=r["cpu"],
                        )
                    )
                    prev = r
                    last = n
    write("idle", idle)
    write("scaling", scale)


if __name__ == "__main__":
    summaries(aggregate())
