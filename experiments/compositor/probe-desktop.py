#!/usr/bin/env python3
"""Desktop icons in a private virtual session. Run through probe-finder.sh."""
import os, subprocess, sys, time

exec(open(os.path.join(os.path.dirname(__file__), "probe-finder.py")).read().split('screen("icons")')[0])

def double(x, y):
    for down in (0, 1, 0, 1, 0):
        s.sendall(struct.pack("!BBHH", 5, down, x, y))
        time.sleep(0.06)
    time.sleep(1.5)

# Sorted by name: ideas.txt, then Projects, in the top right column at 1920x1080.
notes, folder = (1866, 66), (1866, 162)
screen("desktop")
open(path("Desktop", "todo.txt"), "w").write("demo")
time.sleep(1)
time.sleep(3)
check(screen("desktop-added"), "a new file appears on its own")
click(*notes); check(screen("desktop-selected"), "a click selects")
click(*notes, 4); screen("desktop-menu")
click(notes[0] - 60, notes[1] + 41); time.sleep(1); screen("desktop-trashed")
check(not os.path.exists(path("Desktop", "ideas.txt")), "the menu moves an item to the Trash")
double(*notes); time.sleep(2); screen("desktop-opened")
check(subprocess.run(["pgrep", "-f", "luma-gpui --finder " + path("Desktop", "Projects")],
                     capture_output=True).returncode == 0, "a double click opens the folder in Files")
subprocess.Popen(["../gpui/target/release/luma-gpui", "--applications"],
                 stdout=subprocess.DEVNULL, stderr=open(out + "/launcher.log", "w"))
time.sleep(3); screen("launcher")
subprocess.Popen(["../gpui/target/release/luma-gpui", "--notes"],
                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(4); screen("dock-separator")
import os
config = os.environ["XDG_CONFIG_HOME"] + "/luma/dock-pins"
def drag(start, end):
    s.sendall(struct.pack("!BBHH", 5, 1, *start)); time.sleep(0.15)
    for i in range(1, 9):
        x, y = (int(a + (b - a) * i / 8) for a, b in zip(start, end))
        s.sendall(struct.pack("!BBHH", 5, 1, x, y)); time.sleep(0.05)
    s.sendall(struct.pack("!BBHH", 5, 0, *end)); time.sleep(0.5)
def applications():
    subprocess.Popen(["../gpui/target/release/luma-gpui", "--applications"],
                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(3)
# The violet Calculator tile, out of the panel onto empty desktop.
applications(); drag((958, 500), (300, 500)); time.sleep(3); screen("desktop-dropped")
entries = [f for f in os.listdir(os.environ["HOME"] + "/Desktop") if f.endswith(".desktop")]
check(len(entries) == 1, "dragging a tile to the desktop leaves its shortcut")
# The Notes tile onto the Dock keeps it there.
applications(); drag((728, 395), (1030, 1040)); time.sleep(3); screen("dock-pinned")
check("org.luma.Notes" in open(config).read(), "dragging a tile to the Dock keeps it")
# Downloads and the Trash sit at the end of the Dock and open in Files.
# The capture shows the window they open.
click(1137, 1040); time.sleep(4); screen("dock-trash")
print("Desktop probe finished")
