"""Compute medians per desktop from the three process samples of each phase."""
from pathlib import Path
from statistics import median
import sys

for directory in map(Path,sys.argv[1:]):
    for phase in ('idle','active'):
        readings=[]
        for i in (1,2,3):
            rows=[line.split() for line in (directory/f'{phase}-{i}.txt').read_text().splitlines()]
            shell=[r for r in rows if r[0] in ('luma-gpui','luma-compositor','gnome-shell')]
            if not shell or len(rows)<len(shell)+2 or rows[-1][0]!='seconds':
                raise ValueError('Incomplete sample')
            readings.append([sum(float(r[j]) for r in shell) for j in (3,5,7)])
        print(directory,phase,'CPU%, PSS MiB, VRAM reported MiB',
              [round(median(v),3) for v in zip(*readings)])
