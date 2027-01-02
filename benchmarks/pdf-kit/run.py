"""Linux process measurements for synthetic PDFs only. Output is JSON Lines."""
from pathlib import Path
import json, os, random, subprocess, tempfile, time

engines = ["poppler", "pdfium", "mupdf", "hayro"]
samples = ["text", "vector", "scan"]
rng = random.Random(20270102)

def kb(pid, file, field):
    rows = Path(f"/proc/{pid}/{file}").read_text().splitlines()
    return int(next(r for r in rows if r.startswith(field + ":")).split()[1])

def run(engine, sample, n, z, rep):
    path = str(Path(sample+".pdf").resolve())
    out = dict(engine=engine, sample=sample, pages=n, dpi=72*z, rep=rep)
    with tempfile.TemporaryDirectory(dir=".") as d:
        cli = engine == "archivos"
        cmd = (["pdftoppm","-png","-r","72","-f","1","-l",str(n),path,d+"/page"] if cli
               else ["./"+engine,path,str(n),str(z)])
        t = time.perf_counter()
        p = subprocess.Popen(cmd,stdin=subprocess.PIPE,stdout=subprocess.PIPE,
                             env=dict(os.environ,HOLD="1"))
        if not cli:
            first = float(p.stdout.readline())
            out["first_ms"] = (time.perf_counter()-t)*1000
            out["inner_first_ms"] = first
            out["inner_ms"] = float(p.stdout.readline())
            out["wall_ms"] = (time.perf_counter()-t)*1000
            out["pss_kib"] = kb(p.pid,"smaps_rollup","Pss")
            out["hwm_kib"] = kb(p.pid,"status","VmHWM")
            p.stdin.close()
        _, status, usage = os.wait4(p.pid,0)
        p.returncode = os.waitstatus_to_exitcode(status)
        assert p.returncode == 0
        if cli:
            out["wall_ms"] = (time.perf_counter()-t)*1000
            files = list(Path(d).glob("*.png"))
            assert len(files)==n
            out["bytes"] = sum(f.stat().st_size for f in files)
        out["cpu_ms"] = 1000*(usage.ru_utime+usage.ru_stime)
        out["maxrss_kib"] = usage.ru_maxrss
        print(json.dumps(out),flush=True)

jobs = [(e,k,n,z) for e in engines for k in samples for n,z in [(1,1),(10,1),(1,2)]]
jobs.extend(("archivos",k,n,1) for k in samples for n in (1,10))
for rep in range(8):
    rng.shuffle(jobs)
    for job in jobs:
        run(*job,rep)
