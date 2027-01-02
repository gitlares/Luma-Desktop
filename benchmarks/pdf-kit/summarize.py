import json, statistics, sys
from collections import defaultdict

groups = defaultdict(list)
for file in sys.argv[1:]:
    with open(file) as f:
        for row in map(json.loads, f):
            if row["rep"]:
                groups[row["sample"],row["dpi"],row["pages"],row["engine"]].append(row)

print("sample dpi pages engine first_ms total_ms cpu_ms PSS_MiB peakRSS_MiB wall_min wall_max")
for key, rows in sorted(groups.items()):
    assert len(rows)==7
    def median(field,scale=1):
        return round(statistics.median(r[field] for r in rows)/scale,1) if field in rows[0] else "-"
    wall=[r["wall_ms"] for r in rows]
    print(*key,median("first_ms"),median("wall_ms"),median("cpu_ms"),median("pss_kib",1024),
          median("hwm_kib" if "hwm_kib" in rows[0] else "maxrss_kib",1024),round(min(wall),1),round(max(wall),1))
