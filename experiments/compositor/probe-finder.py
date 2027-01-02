#!/usr/bin/env python3
"""Drive Finder in a private virtual session and archive what it shows.

Run through probe-finder.sh: it needs a disposable HOME and LUMA_PREVIEW=1.
Every step checks a result on disk or a change on screen.
"""
import os, socket, struct, subprocess, sys, time

out = sys.argv[1]
home = os.environ["HOME"]
s = socket.socket(socket.AF_UNIX)
s.settimeout(8)
s.connect(os.path.join(os.environ["XDG_RUNTIME_DIR"], "preview.sock"))
stream = s.makefile("rb")

def get(n):
    data = stream.read(n)
    assert len(data) == n, (n, len(data))
    return data

s.sendall(get(12)); assert get(2) == b"\x01\x01"
s.sendall(b"\1"); get(4); s.sendall(b"\1")
w, h = struct.unpack("!HH", get(4)); get(16); get(int.from_bytes(get(4), "big"))
last = None

def screen(name=None):
    global last
    time.sleep(0.9)
    s.sendall(struct.pack("!BBHHHH", 3, 0, 0, 0, w, h))
    get(4); get(12)
    pixels = get(w * h * 4)
    if name:
        subprocess.run(["magick", "-size", f"{w}x{h}", "-depth", "8", "rgba:-", "-alpha", "off",
                        "-strip", f"{out}/{name}.png"], input=pixels, check=True)
    changed, last = pixels != last, pixels
    return changed

SUPER, SHIFT, ALT, ENTER, ESC, UP, DOWN, BACKSPACE = 0xffeb, 0xffe1, 0xffe9, 0xff0d, 0xff1b, 0xff52, 0xff54, 0xff08

def chord(*keys):
    for down in (1, 0):
        for key in keys if down else reversed(keys):
            s.sendall(struct.pack("!BBHI", 4, down, 0, key))
    time.sleep(0.5)

def text(value):
    for c in value:
        chord(ord(c))

def click(x, y, button=1):
    for down in (0, button, 0):
        s.sendall(struct.pack("!BBHH", 5, down, int(x), int(y)))
        time.sleep(0.1)
    time.sleep(0.4)

def command(key, *extra):
    chord(SUPER, *extra, ord(key) if isinstance(key, str) else key)

def check(condition, what):
    print(("ok   " if condition else "FAIL ") + what, flush=True)
    if not condition:
        screen("failure")
        sys.exit(1)

def path(*parts):
    return os.path.join(home, *parts)

screen("icons")
command("2"); check(screen("list"), "list view")
command("3"); check(screen("columns"), "column view")
command("4"); check(screen("gallery"), "gallery view")
command("1"); screen()
command("n", SHIFT); screen("new-folder")
check(os.path.isdir(path("untitled folder")), "Shift-Command-N creates a folder")
text("projects"); chord(ENTER); screen()
check(os.path.isdir(path("projects")), "typing and Return rename it")
command("z"); screen()
check(os.path.isdir(path("untitled folder")), "Command-Z reverts the rename")
command("z", SHIFT); screen()
check(os.path.isdir(path("projects")), "Shift-Command-Z repeats it")
chord(ESC); text("not"); screen("type-select")
command("d"); screen()
check(os.path.exists(path("notes copy.txt")), "Command-D duplicates")
command(BACKSPACE); screen()
check(not os.path.exists(path("notes copy.txt")), "Command-Delete moves to the Trash")
command("z"); screen()
check(os.path.exists(path("notes copy.txt")), "undo brings it back")
command("c"); chord(ESC); text("pro"); command("o"); screen("inside")
command("v"); screen("pasted")
check(os.path.exists(path("projects", "notes copy.txt")), "Command-C and Command-V copy into a folder")
command("["); screen()
command("a"); screen("select-all")
chord(ESC); text("not"); chord(32); check(screen("quick-look"), "Space opens Quick Look")
chord(32); screen()
command("i"); screen("get-info"); chord(ESC)
command("f"); text("rep"); check(screen("search"), "search finds nested files")
command("2"); check(screen("search-list"), "view changes while searching")
command("1"); screen()
chord(ESC); screen()
command("j"); screen("view-options"); command("j")
click(w // 2, h // 2 + 120, 4); screen("context-menu"); chord(ESC)
command("a", SHIFT); screen("applications")
command("h", SHIFT); screen()
command("f", SHIFT); screen("recents")
command("h", SHIFT); command("t"); screen("tabs")
command("w"); screen("tab-closed")

def drag(start, end):
    s.sendall(struct.pack("!BBHH", 5, 1, *start)); time.sleep(0.15)
    for i in range(1, 9):
        x, y = (int(a + (b - a) * i / 8) for a, b in zip(start, end))
        s.sendall(struct.pack("!BBHH", 5, 1, x, y)); time.sleep(0.05)
    s.sendall(struct.pack("!BBHH", 5, 0, *end)); time.sleep(0.8)

# Window coordinates assume 1920x1080 at scale 1.
command("1"); command("h", SHIFT); screen()
drag((908, 506), (908, 380)); screen("dragged")
check(os.path.exists(path("Desktop", "notes.txt")), "dragging onto a folder moves the file")
command("z"); screen()
check(os.path.exists(path("notes.txt")), "undo reverts the drag")
chord(ESC); text("arc"); command(BACKSPACE); screen()
click(600, 633); screen("trash")
check(not os.path.exists(path("archive.zip")), "the archive is in the Trash")
command("a"); click(900, 380, 4); screen("trash-menu"); chord(ESC)
command("z"); screen()
check(os.path.exists(path("archive.zip")), "undo restores it from the Trash view")
command("h", SHIFT); command("2"); screen()
click(737, 406); check(screen("disclosure"), "a disclosure triangle opens a folder")
command("1"); command("j"); screen(); click(1247, 582); screen("grouped"); command("j")
CTRL = 0xffe3
def lab(*parts):
    return path(".lab", *parts)

command("g", SHIFT); text(".lab"); chord(ENTER); screen("lab")
command("a"); chord(ENTER); screen("batch-sheet")
text("img"); chord(0xff09); text("trip"); screen("batch-typed"); chord(ENTER); screen("batch-done")
check(os.path.exists(lab("trip1.txt")) and os.path.exists(lab("trip2.txt")), "batch rename replaces text")
command("z"); screen()
check(os.path.exists(lab("img1.txt")) and os.path.exists(lab("img2.txt")), "one undo reverts the batch")
chord(ESC); text("img1"); command("a", CTRL); screen()
check(os.path.islink(lab("img1 alias.txt")), "Control-Command-A makes an alias")
command("z"); screen()
command("a"); command("n", CTRL); screen("with-selection")
check(os.path.exists(lab("New Folder With Items", "img2.txt")), "Control-Command-N gathers the selection")
command("z"); screen(); command("z"); screen()
check(os.path.exists(lab("img2.txt")), "undo puts the files back")
chord(ESC); click(792, 380, 4); screen("item-menu"); click(847, 559); screen("compressed")
check(os.path.exists(lab("img1.txt.zip")), "Compress makes a zip archive")
command("z"); screen()
click(792, 380, 4); screen(); click(824, 687); screen("tagged")
tags = subprocess.check_output(["gio", "info", "-a", "xattr::xdg.tags", lab("img1.txt")], text=True)
check("Red" in tags, "a color dot tags the file")
command(","); screen("settings"); chord(ESC)
command("n", ALT); text("rep"); screen("smart-new")
click(1110, 363); screen("smart-name"); chord(ENTER); screen("smart-saved")
saved = open(os.path.join(os.environ["XDG_CONFIG_HOME"], "luma", "finder.toml")).read()
check("[[saved]]" in saved, "a Smart Folder is saved")
command("h", SHIFT); command("1"); screen()
command("g", SHIFT); text(".media"); chord(ENTER); screen("media")
chord(ESC); text("a.t"); command("c"); chord(ESC); text("sub"); command("o"); screen()
command("v"); screen("conflict"); chord(ENTER); screen()
check(os.path.exists(path(".media", "sub", "a 2.txt")), "a taken name asks, and Return keeps both")
command("["); screen()
chord(ESC); text("page"); chord(32); time.sleep(2); screen("quick-look-pdf"); chord(32); screen()
chord(ESC); text("clip"); chord(32); time.sleep(3); screen("quick-look-video"); chord(32); screen()
chord(ESC); text("a.t"); command("i"); screen("info-editable")
text("shared with the team"); chord(ENTER); screen()
note = subprocess.check_output(["gio", "info", "-a", "xattr::xdg.comment", path(".media", "a.txt")], text=True)
check("shared with the team" in note, "a comment typed in Get Info is saved")
command("k"); screen("connect-server"); chord(ESC)
command("j"); screen("view-own"); command("j")
command("q")
print("Finder probe finished")
