# Linux process samples

sample.py reads /proc once per second including both endpoints. Pass the duration and process IDs. It reports CPU as a percentage of one core, median PSS and median per-process graphics memory in MiB. CPU includes reaped children. DRM client identifiers are deduplicated within each process. Buffers can be shared across processes. PSS apportions shared pages.

Only use move.py with SWAYSOCK pointing to the isolated Sway lab. It moves one 844 × 514 Notes window on a 1280 × 800 output for 30 seconds.

```sh
python3 sample.py 60 "$PID_LUMA" "$PID_SWAY" "$PID_BACKGROUND"
python3 sample.py 30 "$PID_LUMA" "$PID_SWAY" "$PID_BACKGROUND" &
meter=$!
python3 move.py
wait "$meter"
```

The IPC client requests 75 moves per second. Measure presented frames separately. Keep the build profile fixed and avoid additional instances sharing memory.
