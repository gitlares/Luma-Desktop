import time,os,sys,statistics,pathlib
processes = {int(i):pathlib.Path('/proc')/i for i in sys.argv[2:]}
def sample(p):
    stats=(p/'stat').read_text().rsplit(')',1)[1].split()
    mem=next(int(line.split()[1]) for line in (p/'smaps_rollup').read_text().splitlines() if line.startswith('Pss:'))
    vram={}
    gfx={}
    for f in (p/'fdinfo').iterdir():
        try:
            drm=dict(line.split(':',1) for line in f.read_text().splitlines() if line.startswith('drm-'))
            if 'drm-engine-gfx' in drm: gfx[drm['drm-client-id']]=int(drm['drm-engine-gfx'].split()[0])
            if 'drm-memory-vram' in drm: vram[drm['drm-client-id']]=int(drm['drm-memory-vram'].split()[0])
        except FileNotFoundError: pass
    # Include CPU time of waited-for worker children.
    return (sum(map(int,stats[11:15])),mem/1024,sum(vram.values())/1024,sum(gfx.values()) if gfx else None)
n=int(sys.argv[1])
start=time.monotonic()
rows=[]
for k in range(n+1):
    time.sleep(max(0,start+k-time.monotonic()))
    rows.append({i:sample(p) for i,p in processes.items()})
dt=time.monotonic()-start
for i,p in processes.items():
    cpu=100*(rows[-1][i][0]-rows[0][i][0])/dt/os.sysconf("SC_CLK_TCK")
    begin,end=rows[0][i][3],rows[-1][i][3]
    gfx=round((end-begin)/1e6,2) if None not in (begin,end) and end>=begin else "unavailable"
    print((p/'comm').read_text().strip(),i,"CPU",round(cpu,3),"PSS",round(statistics.median(r[i][1] for r in rows),2),"VRAM",round(statistics.median(r[i][2] for r in rows),2),"gfx_ms",gfx)
print("seconds",dt)
