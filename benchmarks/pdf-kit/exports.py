"""Same pre-broken lines and baseline positions. Intentionally includes process startup."""
from pathlib import Path
import json, os, random, subprocess, time

jobs = [(e,n) for e in ("pango","krilla") for n in (1,10,100)]
rng = random.Random(20270102)
for rep in range(8):
    rng.shuffle(jobs)
    for engine,n in jobs:
        path = Path(engine+".pdf")
        path.unlink(missing_ok=True)
        t=time.perf_counter()
        p = subprocess.Popen(["./"+engine,str(n)])
        _,status,u=os.wait4(p.pid,0)
        wall=1000*(time.perf_counter()-t)
        p.returncode=os.waitstatus_to_exitcode(status)
        assert not p.returncode
        if not rep:
            text=subprocess.check_output(["pdftotext","-layout",path,"-"]).decode()
            expected=" ".join(f"{p:03} / {i:02} Luma Desktop Información y edición Águila Αθήνα 123,45 €"
                              for p in range(1,n+1) for i in range(1,49))
            assert text.count("\f")==n and " ".join(text.split())==expected,repr(text[:110])
            path.with_name(f"{engine}-{n}.pdf").write_bytes(path.read_bytes())
        # A second pass through a small parent avoids inheriting Python's RSS high-water mark.
        size = path.stat().st_size
        rss = int(subprocess.check_output(["/usr/bin/time", "-f", "%M", "./"+engine, str(n)],
                                          stderr=subprocess.STDOUT))
        print(json.dumps(dict(engine=engine, sample="export",pages=n,dpi=0,rep=rep,
                              wall_ms=wall,cpu_ms=(u.ru_stime+u.ru_utime)*1000,
                              maxrss_kib=rss,bytes=size)),flush=True)
