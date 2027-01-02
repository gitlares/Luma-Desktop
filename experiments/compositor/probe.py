import socket,struct,sys,time,os
s=socket.socket(socket.AF_UNIX)
s.settimeout(4)
s.connect(os.path.join(os.environ['XDG_RUNTIME_DIR'], 'preview.sock'))
stream=s.makefile("rb")
def get(n):
    data=stream.read(n)
    assert len(data)==n,(n,len(data))
    return data
s.sendall(get(12));assert get(2)==b'\x01\x01'
s.sendall(b'\1'); get(4); s.sendall(b'\1')
w,h=struct.unpack('!HH',get(4));get(16);get(int.from_bytes(get(4),'big'))
def screen(name):
    time.sleep(.45)
    s.sendall(struct.pack('!BBHHHH',3,0,0,0,w,h))
    type_,_,count=struct.unpack('!BBH',get(4))
    assert type_==0 and count==1
    x,y,sw,sh,fmt=struct.unpack('!HHHHI',get(12))
    assert x==y==fmt==0 and sw==w and sh==h
    pixels=get(w*h*4)
    if os.environ.get('LUMA_SAVE_FRAMES') == '1':
        with open(name+'.rgba','xb') as f:
            f.write(pixels)
    return pixels
if sys.argv[1:] == ["--capture"]:
    sys.stdout.buffer.write(screen('capture'))
    s.close()
    sys.exit(0)

def chord(*keys):
    for down in (1,0):
        for key in (keys if down else reversed(keys)):
            s.sendall(struct.pack('!BBHI',4,down,0,key))
    time.sleep(.15)
def click(x,y):
    for down in (0,1,0):
        s.sendall(struct.pack('!BBHH',5,down,int(x),int(y)))
        time.sleep(.08)
def move(x, y):
    s.sendall(struct.pack('!BBHH', 5, 0, x, y))

if sys.argv[1:] == ["--external"]:
    import subprocess
    assert (w,h)==(1920,1080)
    def center(name):
        move(400,500)
        return screen(name)[w*40*4:w*590*4]
    click(w-48,18)
    empty=center("initial")
    def send(*args):
        return subprocess.check_output(["notify-send","-p","-a","Calendar",*args],timeout=4)
    first=send("-t","1600","Team review","Today at 10")
    assert center("posted")!=empty
    assert send("-t","0","-r",first.strip(),"Team review","Today at 11") == first
    time.sleep(1.5)
    assert center("replaced")!=empty
    click(w-66,80)
    assert center("cleared")==empty
    print("External notice survived the replaced timeout and was cleared")
    s.close()
    sys.exit(0)

if sys.argv[1:] == ["--notifications"]:
    # Simulated connection outcomes exercise the panel only. No network changes.
    assert (w,h)==(1920,1080)
    def content(name):
        return screen(name)[w*40*4:w*690*4]
    def toggle():
        click(w-48,18)
        move(400,500)
    before=content("closed")
    toggle()
    empty=content("empty-center")
    assert empty!=before
    chord(0xff1b)
    assert content("dismissed")==before
    with socket.socket(socket.AF_UNIX,socket.SOCK_DGRAM) as control:
        control.connect(os.environ["XDG_RUNTIME_DIR"]+"/luma-control")
        control.send(b"network-failed")
        control.send(b"network-connected")
    time.sleep(.6)
    toggle()
    two=content("two-alerts")
    assert two!=empty
    click(w-45,135)
    move(400,500)
    one=content("one-alert")
    assert one!=two and one!=empty
    click(w-66,80)
    move(400,500)
    assert content("cleared")==empty
    click(496,375)
    assert content("outside")==before
    print("Clock, notifications, clear, Escape and outside dismissal verified")
    s.close()
    sys.exit(0)

if sys.argv[1:] == ["--applications"]:
    # Disposable preview with at least two visible desktop entries. Do not launch them.
    scale=float(os.environ.get("LUMA_SCALE", "1"))
    assert w >= 900*scale and h >= 620*scale
    control=socket.socket(socket.AF_UNIX,socket.SOCK_DGRAM)
    control.sendto(b"finder",os.environ["XDG_RUNTIME_DIR"]+"/luma-control")
    control.close()
    time.sleep(1)
    def first_row(name):
        y=h//2-int(205*scale)
        return screen(name)[w*y*4:w*(y+int(105*scale))*4]
    home=first_row("finder-home")
    click(w//2-330*scale,h//2-112*scale)
    time.sleep(1)
    grid=first_row("applications")
    assert grid!=home
    chord(0xff53)
    assert first_row("next-app")!=grid
    chord(0xff51)
    assert first_row("first-app")==grid
    chord(0xff1b)
    assert first_row("back-home")==home
    cmd=0xffeb
    chord(cmd,0xffe1,ord("a"))
    time.sleep(1)
    assert first_row("keyboard-apps")==grid
    print("Finder Applications selection, return and shortcut verified")
    s.close()
    sys.exit(0)

if sys.argv[1:] == ["--finder"]:
    # Run with an isolated empty home containing only Documents/Example.txt.
    assert (w,h)==(1920,1080)
    click(795,1025)
    time.sleep(1)
    move(10,10)
    def pane(name):
        return screen(name)[w*100*4:-w*120*4]
    home=pane("home")
    chord(0xff0d)
    folder=pane("folder")
    chord(32)
    preview=pane("preview")
    assert home!=folder and folder!=preview
    chord(32)
    assert pane("return")==folder
    print("Finder navigation and Space preview verified")
    s.close()
    sys.exit(0)

if sys.argv[1:] == ["--network"]:
    control=socket.socket(socket.AF_UNIX,socket.SOCK_DGRAM)
    control.connect(os.environ["XDG_RUNTIME_DIR"]+"/luma-control")
    control.send(b"settings")
    time.sleep(1)
    before=screen("settings")
    control.send(b"settings-network")
    time.sleep(1)
    after=screen("network")
    assert before[200*w*4:-200*w*4]!=after[200*w*4:-200*w*4]
    print("Network page opened in existing Settings window")
    s.close()
    sys.exit(0)

if sys.argv[1:] == ["--running"]:
    # English 1x disposable preview, PC profile, one fresh GTK Text Editor.
    from pathlib import Path
    rt = Path(os.environ["XDG_RUNTIME_DIR"])
    pins = rt / "config/luma/dock-pins"
    assert (w,h)==(1920,1080) and (rt / "config").is_dir() and not pins.exists()

    def header(name):
        move(350,650)
        frame = screen(name)
        return b"".join(frame[y*w*4:(y*w+280)*4] for y in range(1,34))

    def pin():
        move(1158,1027)
        time.sleep(.5)
        for b in (4,0):
            s.sendall(struct.pack("!BBHH",5,b,1158,1027))
            time.sleep(.15)
        click(1158,940)
        move(350,650)
        time.sleep(.6)

    initial = header("editor")
    pin()
    assert pins.read_text() == "org.gnome.TextEditor"
    chord(0xffeb,ord("m"))
    minimized = header("minimized")
    assert minimized != initial
    click(1158,1025)
    assert header("restored") == initial
    pin()
    assert not pins.read_text()
    pin()
    assert pins.read_text() == "org.gnome.TextEditor"
    chord(0xffeb,ord("w"))
    assert header("closed") == minimized
    print("External pin, focus, minimize, restore, unpin and close verified")
    s.close()
    sys.exit(0)

if sys.argv[1:] == ["--resize"]:
    # Notes starts centered in its 844 x 556 placement slot.
    scale = float(os.environ.get("LUMA_SCALE", "1"))
    x = (int(w / scale) - 844) // 2
    y = (int(h / scale) - 556) // 2

    def drag_corner(a, b, dx, dy, cancel=False):
        for i in range(6):
            s.sendall(struct.pack('!BBHH', 5, 1, round((a + dx*i/5)*scale), round((b + dy*i/5)*scale)))
            time.sleep(.05)
        if cancel:
            chord(0xff1b)
        move(round((a+dx)*scale), round((b+dy)*scale))
        move(15, 300)

    def white_at(frame, a, b):
        i = (round(b*scale)*w + round(a*scale))*4
        return min(frame[i:i+3]) > 245

    before = screen('original')
    assert not white_at(before, x+880, y+545)
    drag_corner(x+842, y+512, 88, 64)
    after = screen('resized')
    assert white_at(after, x+880, y+545)
    drag_corner(x+2, y+2, -46, -40)
    anchored = screen('anchored')
    assert white_at(anchored, x+880, y+545)
    assert white_at(anchored, x+500, y-10)
    assert not white_at(anchored, x+940, y+545)
    drag_corner(x+930, y+576, -110, -86, True)
    assert white_at(screen('cancelled'), x+880, y+545)
    print("Notes resized, opposite corner anchored and Escape restored size", scale)
    s.close()
    sys.exit(0)

if sys.argv[1:] == ["--drag"]:
    # Control + Command on the PC profile. The client must not receive a click.
    assert (w,h)==(1920,1080)
    def sample(label,x,y):
        frame=screen(label)
        return b"".join(frame[(j*w+x)*4:(j*w+x+220)*4] for j in range(y,y+55))
    move(950,620)
    original=sample("before-move",755,335)
    for down in (1,0):
        for key in ((0xffe3,0xffeb) if down else (0xffeb,0xffe3)):
            s.sendall(struct.pack("!BBHI",4,down,0,key))
        if down:
            for i in range(11):
                s.sendall(struct.pack("!BBHH",5,1,950+i*17,620+i*9))
                time.sleep(.03)
            move(1120,710)
    move(430,610)
    assert sample("after-move",925,425)==original
    assert sample("old-position",755,335)!=original
    print("Window moved by the pointer delta and stopped on release")
    s.close()
    sys.exit(0)

if sys.argv[1:] == ["--launcher"]:
    # Use a uniquely named, harmless desktop entry inside the disposable preview.
    from pathlib import Path
    rt = Path(os.environ["XDG_RUNTIME_DIR"])
    assert (w,h) == (1920,1080) and (rt / "config").is_dir()
    apps = rt / "data/applications"
    apps.mkdir(exist_ok=True)
    marker = rt / "launcher-ok"
    assert not marker.exists()
    entry = apps / "org.luma.TestLaunch.desktop"
    with entry.open("x") as f:
        print("[Desktop Entry]", "Type=Application", "Name=LumaTestLaunch", "Categories=Development;",
              f"Exec=/usr/bin/touch {marker}", sep=chr(10), file=f)

    def body(label):
        move(200,200)
        data = screen(label)
        return b"".join(data[(w*y+600)*4:(w*y+1260)*4] for y in range(255,760))
    def type_text(text):
        for c in text:
            chord(ord(c))

    cmd = 0xffeb
    initial = body("notes")
    click(861,1025)
    time.sleep(1.5)
    grid = body("apps")
    assert grid != initial
    chord(0xff53)
    assert body("next") != grid
    chord(0xff09)
    assert body("development") != grid
    chord(0xff1b)
    assert body("dismissed") == initial
    chord(cmd,32)
    time.sleep(1)
    small = body("compact")
    assert small != initial and small != grid
    chord(cmd,ord("1"))
    time.sleep(.5)
    expanded = body("expanded")
    assert expanded != small
    click(1350,278)
    assert body("folded") == small
    click(1201,278)
    assert body("reopened") == expanded
    type_text("sys")
    assert body("filtered") != grid
    chord(cmd,ord("a"))
    type_text("lumatestlaunch")
    body("fixture")
    assert not marker.exists()
    chord(0xff0d)
    for _ in range(30):
        if marker.is_file():
            break
        time.sleep(.1)
    assert marker.is_file(), "GIO did not activate the test entry"
    assert body("returned") == initial
    entry.unlink()
    marker.unlink()
    # Verify the English native match separately from external GIO launchers.
    assert not (rt / "luma-settings").exists()
    chord(cmd,32)
    time.sleep(1)
    type_text("sys")
    chord(0xff0d)
    for _ in range(30):
        if (rt / "luma-settings").is_socket():
            break
        time.sleep(.1)
    assert (rt / "luma-settings").is_socket(), "Expected System Settings"
    assert body("settings") != initial
    chord(cmd,ord("w"))
    assert body("after-settings") == initial
    chord(cmd,ord("n"))
    chord(ord("z"))
    assert body("editing") != initial, "Notes did not regain keyboard focus"
    print("Dock, categories, search, GIO, native activation and Notes focus verified")
    s.close()
    sys.exit(0)

if sys.argv[1:] == ["--window-controls"]:
    # Default Notes geometry in an isolated preview. Test all three targets
    # and the sidebar toggle with the actual client and compositor.
    from pathlib import Path
    assert (w, h) == (1920, 1080)
    assert (Path(os.environ["XDG_RUNTIME_DIR"]) / "config").is_dir()
    def region(name, x, y, width, height):
        image = screen(name)
        return b"".join(image[(w*i+x)*4:(w*i+x+width)*4] for i in range(y, y+height))
    def page(name):
        move(350, 400)
        return region(name, 555, 332, 764, 426)
    before = page("initial")
    idle = region("buttons", 555, 277, 68, 22)
    move(565, 289)
    assert region("hover", 555, 277, 68, 22) != idle
    move(565, 270)
    assert region("exit-up", 555, 277, 68, 22) == idle
    move(565, 289)
    assert region("hover-again", 555, 277, 68, 22) != idle
    move(565, 235)
    assert region("exit-window", 555, 277, 68, 22) == idle
    click(725, 289)
    assert page("expanded") != before
    click(725, 289)
    assert page("sidebar") == before
    click(588, 289)
    assert page("minimized") != before
    cmd = 0xffeb
    chord(cmd, 0xff09)
    assert page("restored") == before
    click(611, 289)
    assert page("fullscreen") != before
    chord(0xffe3, cmd, ord("f"))
    assert page("windowed") == before
    click(565, 289)
    assert page("closed") != before
    print("Window hover, sidebar, minimize, restore, fullscreen and close verified")
    s.close()
    sys.exit(0)

if sys.argv[1:] == ["--appearance"]:
    import tomllib
    from pathlib import Path

    # Exercise real hit targets and the persisted values in a disposable profile.
    rt = Path(os.environ["XDG_RUNTIME_DIR"])
    config = rt / "config/luma/settings.toml"
    assert (w, h) == (1920, 1080) and (rt / "config").is_dir() and not config.exists()
    def prefs():
        return tomllib.loads(config.read_text())
    def content(name):
        move(300, 200)
        # Only the Settings detail pane. Exclude underlying windows and shadows.
        pixels = screen(name)
        return b"".join(pixels[(w*y+825)*4:(w*y+1320)*4] for y in range(230, 770))

    # Open Settings from the part of its magnified icon above the shelf.
    move(1125, 1025)
    time.sleep(.5)
    click(1125, 982)
    time.sleep(1)
    light = content("appearance")
    click(1180, 265)
    assert content("dark") != light and prefs()["theme"] == "Dark"
    click(1100, 265)
    assert content("light") == light and prefs()["theme"] == "Light"
    click(1052, 634)
    assert content("accent") != light and prefs()["accent"] == 1
    click(1235, 534)
    tinted = content("tinted")
    assert prefs()["tint"] > 60
    click(675, 420)
    dock_page = content("dock-options")
    assert dock_page != tinted
    click(841, 192)
    assert content("back") == tinted
    click(875, 192)
    assert content("forward") == dock_page
    print("Raised Dock hit target, theme, tint, accent and Settings history verified")
    s.close()
    sys.exit(0)

if sys.argv[1:] == ["--wallpapers"]:
    # Only the disposable lab places its config inside the preview runtime.
    from pathlib import Path
    rt=Path(os.environ["XDG_RUNTIME_DIR"])
    saved=rt/"config/luma/wallpaper"
    assert (w,h)==(1920,1080) and (rt/"config").is_dir() and not saved.exists()
    assert (rt/"wall-active").read_text().strip()=="default"
    click(1125,1025)
    time.sleep(1)
    click(672,485)
    for _ in range(60):
        if (rt/"preview-indigo.png").is_file():
            break
        time.sleep(.1)
    assert len(list(rt.glob("preview-*.png")))==4, "Install the three local wallpaper samples first"
    def sky(name):
        return screen(name)[w*100*4:w*120*4]
    original=sky("original")
    previous=original
    for name,arrow in [("magnolia",None),("indigo",0xff54),("eclipse",0xff51),("default",0xff52)]:
        if arrow:
            chord(arrow)
            chord(0xff0d)
        else:
            click(1196,290)
        for _ in range(50):
            if saved.is_file() and saved.read_text().strip()==name:
                break
            time.sleep(.1)
        assert saved.read_text().strip()==name
        assert (rt/"wall-active").read_text().strip()==name
        current=sky(name)
        assert previous!=current and not list(rt.glob("*.rgba"))
        previous=current
    assert current==original
    print("Four wallpaper changes, saved selection and identical original pixels verified")
    s.close()
    sys.exit(0)

if sys.argv[1:] == ["--dock-edges"]:
    # Isolated configuration only. Do not modify a user's saved preferences.
    from pathlib import Path
    rt=Path(os.environ['XDG_RUNTIME_DIR'])
    config=rt/"config/luma/settings.toml"
    assert (w,h)==(1920,1080) and (rt/"config").is_dir() and not config.exists()
    config.parent.mkdir(exist_ok=True)
    control=socket.socket(socket.AF_UNIX,socket.SOCK_DGRAM)
    control.connect(str(rt/"luma-control"))
    def preferences(edge,hide):
        config.write_text(f'edge="{edge}"\ncustom_size=35\npeak=80\nautohide={hide}\n')
        control.send(b"preferences")
        time.sleep(1)
    preferences("Left","false")
    move(40,540)
    left=screen("left")
    move(960,540)
    preferences("Right","false")
    move(1880,540)
    right=screen("right")
    assert left[w*120*4:-w*120*4]!=right[w*120*4:-w*120*4]
    move(960,540)
    preferences("Bottom","true")
    off=screen("off")[-w*180*4:]
    move(960,1079)
    time.sleep(.3)
    move(960,1025)
    assert off!=screen("shown")[-w*180*4:]
    move(960,540)
    time.sleep(.5)
    assert off==screen("hidden")[-w*180*4:]
    print("Dock placement and automatic hiding verified")
    s.close()
    sys.exit(0)

if sys.argv[1:] == ["--dock"]:
    assert (w,h)==(1920,1080)
    def dock(name):
        return screen(name)[-180*w*4:]
    before=dock("before")
    for x in (795,861,927,993,1059,1125):
        move(x,1025)
        time.sleep(.13)
    assert dock("magnified")!=before
    move(960,540)
    assert dock("restored")==before
    print("Dock hover and pointer exit verified")
    s.close()
    sys.exit(0)

if sys.argv[1:] == ["--workspaces"]:
    # Disposable lab only. Compare the window area, excluding clock and Dock.
    assert (w,h)==(1920,1080)
    def center(name):
        return screen(name)[120*w*4:-120*w*4:16]
    ctrl,left,right,shift=0xffe3,0xff51,0xff53,0xffe1
    chord(0xffeb,ord('n'))
    chord(ord('z'))
    original=center('edited')
    chord(ctrl,right)
    empty=center('empty')
    assert original!=empty
    chord(ctrl,left)
    assert center('restored')==original
    chord(ctrl,shift,right)
    assert center('moved')==original
    chord(ctrl,left)
    assert center('previous')==empty
    click(w//2+99,h-55)
    # Move off the Dock so the tooltip does not cover the comparison area.
    move(120,200)
    time.sleep(2)
    assert center('calculator')!=empty
    chord(ctrl,right)
    assert center('notes')==original
    print("Desktop switching, movement and window contents verified")
    s.close()
    sys.exit(0)
cmd=0xffeb
start=screen('start')
chord(cmd,ord('m'))
hidden=screen('hidden')
def diff(a,b):
    return sum(x!=y for x,y in zip(a[::32],b[::32]))
delta=diff(start,hidden)
print(sys.argv[1],w,h,'minimized',delta,flush=True)
assert delta>w*h//160
chord(cmd,0xff09)
back=screen('restored')
print('restored',diff(start,back),flush=True)
assert diff(start,back)<delta//3
if sys.argv[1]=='mac':
    chord(0xffe3,cmd,ord('f'))
    full=screen('full')
    print('full',diff(start,full))
    chord(0xff1b)
    chord(cmd,ord('n'))
    chord(ord('a'))
    screen('new')
    chord(cmd,ord('w'))
    closed=screen('closed')
    print('closed',diff(hidden,closed))
    assert diff(hidden,closed)<delta//3
s.close()
