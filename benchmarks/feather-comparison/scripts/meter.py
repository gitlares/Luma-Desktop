"""Collect resident memory (KiB), per-thread counters and unique DRM clients."""

from pathlib import Path as P
import os, time, json, subprocess as sp, re, concurrent.futures

clock = time.monotonic
gpu = P("/sys/class/drm/card1/device")
hw = next((gpu / "hwmon").glob("hwmon*"))
cpu = next(
    p.parent for p in P("/sys/class/hwmon").glob("*/name") if p.read_text().strip() == "k10temp"
)


def number(p):
    try:
        return int(p.read_text())
    except (OSError, ValueError):
        return None


def sensors():
    return [
        clock(),
        *[number(hw / k) for k in ("power1_average", "temp1_input", "freq1_input", "freq2_input")],
        *[
            number(gpu / k)
            for k in (
                "mem_info_vram_used",
                "mem_info_gtt_used",
                "gpu_busy_percent",
                "mem_busy_percent",
            )
        ],
        number(cpu / "temp1_input"),
        number(P("/sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq")),
    ]


def package():
    return int(sp.check_output(["sudo", "-n", "cat", "/sys/class/powercap/intel-rapl:0/energy_uj"]))


def fields(p):
    return (p / "stat").read_text().rsplit(")", 1)[1].split()


def numeric(f):
    return {
        k: int(v.split()[0])
        for k, _, v in (s.partition(":") for s in f.read_text().splitlines())
        if v.split() and v.split()[0].isdigit()
    }


def collect(ids):
    rows = {}
    for pid in ids:
        p = P("/proc", str(pid))
        try:
            stat = fields(p)
            mem = numeric(p / "smaps_rollup")
            m = {
                k: mem[k]
                for k in (
                    "Rss",
                    "Pss",
                    "Pss_Anon",
                    "Pss_File",
                    "Pss_Shmem",
                    "Private_Clean",
                    "Private_Dirty",
                    "Shared_Clean",
                    "Shared_Dirty",
                    "Swap",
                    "SwapPss",
                )
                if k in mem
            }
            status = numeric(p / "status")
            m.update({k: status[k] for k in ["RssAnon", "VmSize", "Threads"]})
            threads = {}
            for t in (p / "task").iterdir():
                try:
                    f = fields(t)
                    s = numeric(t / "status")
                    threads[t.name] = [int(f[i]) for i in (19, 11, 12, 7, 9)] + [
                        s["voluntary_ctxt_switches"],
                        s["nonvoluntary_ctxt_switches"],
                        int((t / "schedstat").read_text().split()[0]),
                    ]
                except (FileNotFoundError, ProcessLookupError):
                    pass
            drm = {}
            files = list((p / "fdinfo").iterdir())
            for f in files:
                try:
                    info = numeric(f)
                    if "drm-client-id" in info:
                        for line in f.read_text().splitlines():
                            k, _, v = line.partition(":")
                            if (
                                k.startswith(
                                    (
                                        "drm-total-",
                                        "drm-resident-",
                                        "drm-shared-",
                                        "drm-active-",
                                        "drm-memory-",
                                    )
                                )
                                and k in info
                            ):
                                info[k] *= {"B": 1 / 1024, "KiB": 1, "MiB": 1024}.get(
                                    v.split()[-1], 1
                                )
                        drm[str(info["drm-client-id"])] = {
                            k: v
                            for k, v in info.items()
                            if k.startswith(
                                (
                                    "drm-engine-",
                                    "drm-memory-",
                                    "drm-resident-",
                                    "drm-total-",
                                    "drm-shared-",
                                    "drm-active-",
                                )
                            )
                        }
                except (FileNotFoundError, ProcessLookupError):
                    pass
            rows[pid] = dict(
                name=(p / "comm").read_text().strip(),
                start=int(stat[19]),
                mem=m,
                tasks=threads,
                drm=drm,
                fd=len(files),
                ticks=[int(stat[i]) for i in (11, 12, 7, 9)],
            )
        except (FileNotFoundError, ProcessLookupError):
            continue
    return rows


def snapshot(ids):
    source = P(__file__).read_text().split("def snapshot(")[0]
    output = sp.check_output(
        [
            "sudo",
            "-n",
            "python3",
            "-I",
            "-S",
            "-c",
            source + "\nprint(json.dumps(collect(" + repr(ids) + ")))",
        ]
    )
    return {int(k): v for k, v in json.loads(output).items()}


def perf(args):
    return sp.Popen(["sudo", "-n", "perf", *args], stdout=sp.PIPE, stderr=sp.PIPE)


def measure(out, scene, pids, check, seconds, core, clients=(), action=None, trace=True):
    check()
    a = snapshot(pids())
    assert set(core) <= set(a)
    ids = [t for row in a.values() for t in row["tasks"]]
    if trace:
        flips = perf(
            [
                "record",
                "-q",
                "--no-buildid",
                *(["--synth=no", "--clockid=mono"] if seconds < 60 else []),
                "-a",
                "-e",
                "drm:drm_vblank_event_delivered",
                "-o",
                "-",
                "--",
                "sleep",
                str(seconds + (0.75 if action else 0)),
            ]
        )
        decode = sp.Popen(
            ["perf", "script", "-i", "-", "-F", "time,trace"],
            stdin=flips.stdout,
            stdout=sp.PIPE,
            stderr=sp.PIPE,
        )
        flips.stdout.close()
        # perf may take hundreds of milliseconds to enumerate mappings on a busy seat.
        if action:
            time.sleep(0.75)
    wake = None
    if trace and len(ids) < 180:
        wake = perf(
            [
                "stat",
                "-x,",
                "-a",
                "-e",
                "sched:sched_wakeup",
                "--filter",
                " || ".join("pid == " + t for t in ids),
                "--",
                "sleep",
                str(seconds),
            ]
        )
    energy = package()
    start = clock()
    samples = [sensors()]
    executor = concurrent.futures.ThreadPoolExecutor(max_workers=1) if action else None
    if action:
        job = executor.submit(action, start)
    while clock() - start < seconds:
        time.sleep(min(0.5, max(0, start + seconds - clock())))
        samples.append(sensors())
    if action:
        job.result(timeout=30)
        executor.shutdown()
    end = clock()
    joules = ((package() - energy) % 65532610987) / 1e6
    b = snapshot(pids())
    assert set(core) <= set(b)
    check()
    events = None
    if trace:
        buf, err = decode.communicate(timeout=10)
        if decode.returncode or flips.wait(timeout=5):
            print("trace error", err[-250:], flips.stderr.read()[-250:], flush=True)
        else:
            events = [
                [float(ts), int(seq)] for ts, seq in re.findall(rb"(\d+\.\d+):.*?seq=(\d+)", buf)
            ]
    if action and events is not None:
        events = [v for v in events if start <= v[0] <= end]
    count = None
    if wake:
        msg = wake.communicate(timeout=5)[1].split(b",")[0].strip()
        if msg.isdigit():
            count = int(msg)
        else:
            print("wakeup counter unavailable", msg[:80])
    item = dict(
        scene=scene,
        begin=start,
        end=end,
        hz=os.sysconf("SC_CLK_TCK"),
        before=a,
        after=b,
        core=sorted(set(core)),
        clients=list(clients),
        package_j=joules,
        samples=samples,
        wakeups=count,
        events=events,
    )
    with (out / "samples.jsonl").open("a") as f:
        f.write(json.dumps(item, separators=(",", ":")) + "\n")
    print(
        scene,
        round(end - start, 2),
        round(sum(p["mem"]["Pss"] for p in b.values()) / 1024, 2),
        "MiB",
        count,
        "wakeups",
        len(events) if events is not None else "unknown",
        "events",
        flush=True,
    )
    return item
