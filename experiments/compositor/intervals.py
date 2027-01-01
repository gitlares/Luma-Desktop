"""Arrival intervals observed by weston-simple-shm, not scanout timestamps."""
from pathlib import Path
import re, statistics, sys

events = []
for line in Path(sys.argv[1]).read_text().splitlines():
    match = re.match(r'\[\s*([\d.]+)\].*wl_callback[#@]\d+\.done\(([1-9]\d*)\)',line)
    if match:
        events.append(float(match[1]))
if len(events)<2:
    raise SystemExit('No frame callbacks')
start=events[0]+3000
for i in range(3):
    t=start+i*30000
    samples=[v for v in events if t<=v<t+30000]
    gaps=[y-x for x,y in zip(samples,samples[1:])]
    print(i+1,len(samples),round(len(samples)/30,2),round(statistics.median(gaps),3),round(statistics.quantiles(gaps,n=100)[94],3))
