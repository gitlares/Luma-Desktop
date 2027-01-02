//! Runs libinput against a virtual trackpad and mouse, with the preferences and the event
//! conversion of the session. Needs root for /dev/uinput, so it only runs when asked for:
//! `sudo target/release/deps/luma_compositor-HASH --ignored uinput --nocapture`.
//! Both devices are grabbed as soon as they open, so no running session sees them.
use super::*;
use ::input::event::pointer::ButtonState;
use std::{
    fs::{File, OpenOptions},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    thread::sleep,
};

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const EV_ABS: u16 = 3;
const REL_X: u16 = 0;
const REL_Y: u16 = 1;
const REL_WHEEL: u16 = 8;
const REL_WHEEL_HI_RES: u16 = 11;
const BTN_LEFT: u16 = 0x110;
const BTN_RIGHT: u16 = 0x111;
const BTN_TOUCH: u16 = 0x14a;
/// For one to four fingers.
const TOOLS: [u16; 4] = [0x145, 0x14d, 0x14e, 0x14f];
const ABS_X: u16 = 0;
const ABS_Y: u16 = 1;
const SLOT: u16 = 0x2f;
const MT_X: u16 = 0x35;
const MT_Y: u16 = 0x36;
const TRACKING: u16 = 0x39;

fn control(file: &File, request: u64, argument: u64) {
    let done = unsafe { libc::ioctl(file.as_raw_fd(), request as _, argument) };
    assert!(done >= 0, "ioctl {request:#x}: {}", std::io::Error::last_os_error());
}

struct Virtual {
    file: File,
    node: PathBuf,
}
impl Virtual {
    fn new(name: &str, bits: &[(u64, &[u16])], axes: &[(u16, i32, i32)]) -> Self {
        let file = OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open("/dev/uinput")
            .expect("/dev/uinput needs root");
        for (request, codes) in bits {
            for &code in *codes {
                control(&file, *request, code.into());
            }
        }
        // struct uinput_abs_setup: code, then value, min, max, fuzz, flat and resolution.
        for &(code, max, resolution) in axes {
            let mut setup = [0u8; 28];
            setup[..2].copy_from_slice(&code.to_ne_bytes());
            setup[12..16].copy_from_slice(&max.to_ne_bytes());
            setup[24..28].copy_from_slice(&resolution.to_ne_bytes());
            control(&file, 0x401c_5504, setup.as_ptr() as u64);
        }
        // struct uinput_setup: bus, vendor, product, version, name and effects.
        let mut setup = [0u8; 92];
        for (i, id) in [3u16, 0x1234, 0x5678, 1].into_iter().enumerate() {
            setup[i * 2..i * 2 + 2].copy_from_slice(&id.to_ne_bytes());
        }
        setup[8..8 + name.len()].copy_from_slice(name.as_bytes());
        control(&file, 0x405c_5503, setup.as_ptr() as u64);
        control(&file, 0x5501, 0);
        let mut sys = [0u8; 64];
        control(&file, 0x8040_552c, sys.as_mut_ptr() as u64);
        let sys = String::from_utf8_lossy(&sys);
        let sys = PathBuf::from("/sys/devices/virtual/input").join(sys.trim_end_matches('\0'));
        // Give udev time to describe the device.
        sleep(Duration::from_millis(700));
        let event = std::fs::read_dir(sys)
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .find(|n| n.starts_with("event"))
            .expect("no event node");
        Self {
            file,
            node: PathBuf::from("/dev/input").join(event),
        }
    }
    fn emit(&mut self, kind: u16, code: u16, value: i32) {
        let mut event = [0u8; 24];
        event[16..18].copy_from_slice(&kind.to_ne_bytes());
        event[18..20].copy_from_slice(&code.to_ne_bytes());
        event[20..].copy_from_slice(&value.to_ne_bytes());
        self.file.write_all(&event).unwrap();
    }
    fn frame(&mut self) {
        self.emit(EV_SYN, 0, 0);
        sleep(Duration::from_millis(12));
    }
    fn button(&mut self, code: u16) {
        for value in [1, 0] {
            self.emit(EV_KEY, code, value);
            self.frame();
        }
    }
    /// Puts fingers down at the given places.
    fn touch(&mut self, fingers: &[(i32, i32)]) {
        for (slot, &(x, y)) in fingers.iter().enumerate() {
            self.emit(EV_ABS, SLOT, slot as i32);
            self.emit(EV_ABS, TRACKING, 10 + slot as i32);
            self.emit(EV_ABS, MT_X, x);
            self.emit(EV_ABS, MT_Y, y);
        }
        self.emit(EV_KEY, BTN_TOUCH, 1);
        self.emit(EV_KEY, TOOLS[fingers.len() - 1], 1);
        self.emit(EV_ABS, ABS_X, fingers[0].0);
        self.emit(EV_ABS, ABS_Y, fingers[0].1);
        self.frame();
    }
    fn lift(&mut self, count: usize) {
        for slot in 0..count {
            self.emit(EV_ABS, SLOT, slot as i32);
            self.emit(EV_ABS, TRACKING, -1);
        }
        self.emit(EV_KEY, BTN_TOUCH, 0);
        self.emit(EV_KEY, TOOLS[count - 1], 0);
        self.frame();
        sleep(Duration::from_millis(400));
    }
    /// Moves each finger by its own step, many times.
    fn slide(&mut self, fingers: &[(i32, i32)], steps: &[(i32, i32)]) {
        self.touch(fingers);
        for n in 1..=30 {
            for (slot, (&(x, y), &(dx, dy))) in fingers.iter().zip(steps).enumerate() {
                self.emit(EV_ABS, SLOT, slot as i32);
                self.emit(EV_ABS, MT_X, x + dx * n);
                self.emit(EV_ABS, MT_Y, y + dy * n);
            }
            self.emit(EV_ABS, ABS_X, fingers[0].0 + steps[0].0 * n);
            self.emit(EV_ABS, ABS_Y, fingers[0].1 + steps[0].1 * n);
            self.frame();
        }
        self.lift(fingers.len());
    }
}
impl Drop for Virtual {
    fn drop(&mut self) {
        control(&self.file, 0x5502, 0);
    }
}

struct Grab;
impl LibinputInterface for Grab {
    fn open_restricted(&mut self, path: &Path, flags: i32) -> std::result::Result<OwnedFd, i32> {
        let file = OpenOptions::new()
            .read(true)
            .write(flags & libc::O_ACCMODE != libc::O_RDONLY)
            .custom_flags(flags)
            .open(path)
            .map_err(|e| e.raw_os_error().unwrap_or(libc::EIO))?;
        // EVIOCGRAB
        control(&file, 0x4004_4590, 1);
        Ok(file.into())
    }
    fn close_restricted(&mut self, fd: OwnedFd) {
        drop(fd);
    }
}

#[derive(Default, Debug)]
struct Seen {
    scroll: Vec<gestures::Scroll>,
    buttons: Vec<u32>,
    gestures: Vec<gestures::Gesture>,
    motion: f64,
}
fn read(input: &mut Libinput) -> Seen {
    sleep(Duration::from_millis(250));
    input.dispatch().unwrap();
    let mut seen = Seen::default();
    for event in input {
        match event {
            Event::Gesture(g) => seen.gestures.extend(gesture(g)),
            Event::Pointer(PointerEvent::Motion(m)) => seen.motion += m.dx().abs(),
            Event::Pointer(PointerEvent::Button(b)) => {
                if b.button_state() == ButtonState::Pressed {
                    seen.buttons.push(b.button());
                }
            }
            Event::Pointer(PointerEvent::ScrollFinger(a)) => {
                seen.scroll.push(scroll(&a, AxisSource::Finger));
            }
            Event::Pointer(PointerEvent::ScrollWheel(a)) => {
                let mut s = scroll(&a, AxisSource::Wheel);
                s.v120 = a
                    .has_axis(Axis::Vertical)
                    .then(|| (0, a.scroll_value_v120(Axis::Vertical) as i32));
                seen.scroll.push(s);
            }
            _ => (),
        }
    }
    seen
}

#[test]
#[ignore = "needs root and creates input devices"]
fn uinput_devices_follow_the_preferences() {
    use gestures::Gesture;
    // UI_SET_EVBIT, KEYBIT, RELBIT, ABSBIT and PROPBIT.
    let (ev, key, rel, abs, prop) = (0x4004_5564, 0x4004_5565, 0x4004_5566, 0x4004_5567, 0x4004_556e);
    let mut keys = vec![BTN_LEFT, BTN_TOUCH];
    keys.extend(TOOLS);
    let mut pad = Virtual::new(
        "Luma test trackpad",
        &[
            (ev, &[EV_KEY, EV_ABS]),
            (key, &keys),
            (abs, &[ABS_X, ABS_Y, SLOT, MT_X, MT_Y, TRACKING]),
            // Pointer, and the whole surface is the button.
            (prop, &[0, 2]),
        ],
        // 100 by 70 millimeters.
        &[
            (ABS_X, 4000, 40),
            (ABS_Y, 2800, 40),
            (SLOT, 4, 0),
            (MT_X, 4000, 40),
            (MT_Y, 2800, 40),
            (TRACKING, 65535, 0),
        ],
    );
    let mut mouse = Virtual::new(
        "Luma test mouse",
        &[
            (ev, &[EV_KEY, EV_REL]),
            (key, &[BTN_LEFT, BTN_RIGHT]),
            (rel, &[REL_X, REL_Y, REL_WHEEL, REL_WHEEL_HI_RES]),
        ],
        &[],
    );
    let mut input = Libinput::new_from_path(Grab);
    let mut devices = vec![];
    for node in [&pad.node, &mouse.node] {
        input
            .path_add_device(node.to_str().unwrap())
            .expect("libinput refused the device");
    }
    input.dispatch().unwrap();
    for event in &mut input {
        if let Event::Device(e) = event {
            follow_device(&mut devices, e);
        }
    }
    assert_eq!(devices.len(), 2);
    assert!(devices::is_trackpad(&devices[0]) && devices::is_mouse(&devices[1]));

    let mut config = devices::Config::default();
    let mut apply = |config: &devices::Config| {
        devices.iter_mut().for_each(|d| devices::apply(config, d));
    };
    apply(&config);

    let two = [(1500, 900), (2500, 900)];
    let down = [(0, 30), (0, 30)];
    pad.slide(&two, &down);
    let seen = read(&mut input);
    let moved: f64 = seen.scroll.iter().map(|s| s.amount.1).sum();
    assert!(moved < 0., "natural scrolling follows the fingers: {seen:?}");
    assert!(
        seen.scroll.last().is_some_and(|s| s.stop.1),
        "lifting ends the scroll: {seen:?}"
    );
    pad.slide(&two, &[(30, 0), (30, 0)]);
    let seen = read(&mut input);
    assert!(
        seen.scroll.iter().map(|s| s.amount.0).sum::<f64>() < 0.,
        "horizontal: {seen:?}"
    );
    config.set("natural-scroll", "0");
    apply(&config);
    pad.slide(&two, &down);
    let seen = read(&mut input);
    assert!(
        seen.scroll.iter().map(|s| s.amount.1).sum::<f64>() > 0.,
        "not natural: {seen:?}"
    );
    println!("ok   two finger scrolling and its direction");

    let tap = |pad: &mut Virtual, places: &[(i32, i32)]| {
        pad.touch(places);
        sleep(Duration::from_millis(40));
        pad.lift(places.len());
    };
    tap(&mut pad, &[(2000, 1200)]);
    let seen = read(&mut input);
    assert!(seen.buttons.is_empty(), "tapping starts off: {seen:?}");
    config.set("tap-to-click", "1");
    apply(&config);
    tap(&mut pad, &[(2000, 1200)]);
    assert_eq!(read(&mut input).buttons, [u32::from(BTN_LEFT)]);
    tap(&mut pad, &two);
    assert_eq!(read(&mut input).buttons, [u32::from(BTN_RIGHT)]);
    println!("ok   tap to click and two finger secondary tap");

    let press = |pad: &mut Virtual, places: &[(i32, i32)]| {
        pad.touch(places);
        sleep(Duration::from_millis(250));
        pad.button(BTN_LEFT);
        pad.lift(places.len());
    };
    press(&mut pad, &two);
    assert_eq!(read(&mut input).buttons, [u32::from(BTN_RIGHT)]);
    press(&mut pad, &[(3700, 2650)]);
    assert_eq!(read(&mut input).buttons, [u32::from(BTN_LEFT)]);
    config.set("secondary-click", "bottom-right");
    apply(&config);
    press(&mut pad, &[(3700, 2650)]);
    assert_eq!(read(&mut input).buttons, [u32::from(BTN_RIGHT)]);
    println!("ok   secondary click with two fingers or in the corner");

    for fingers in [3, 4] {
        let places: Vec<_> = (0..fingers).map(|i| (1800 + 450 * i, 1300)).collect();
        pad.slide(&places, &vec![(-30, 0); places.len()]);
        let seen = read(&mut input);
        let first = seen.gestures.iter().find_map(|g| match g {
            Gesture::SwipeBegin(n) => Some(*n),
            _ => None,
        });
        let dx: f64 = seen
            .gestures
            .iter()
            .filter_map(|g| match g {
                Gesture::SwipeUpdate(x, _) => Some(*x),
                _ => None,
            })
            .sum();
        assert_eq!(first, Some(fingers as u32), "{seen:?}");
        assert!(dx < -100., "leftward travel {dx}");
        assert!(matches!(seen.gestures.last(), Some(Gesture::SwipeEnd(false))));
        println!("ok   {fingers} finger swipe, travel {dx:.0}");
    }
    pad.slide(&[(1700, 1400), (2300, 1400)], &[(-40, 0), (40, 0)]);
    let seen = read(&mut input);
    let scale = seen.gestures.iter().filter_map(|g| match g {
        Gesture::PinchUpdate { scale, .. } => Some(*scale),
        _ => None,
    });
    assert!(scale.fold(0., f64::max) > 1.5, "pinch: {seen:?}");
    println!("ok   pinch");

    let run = |pad: &mut Virtual| pad.slide(&[(1000, 1400)], &[(60, 0)]);
    run(&mut pad);
    let plain = read(&mut input).motion;
    config.set("trackpad-speed", "5");
    apply(&config);
    run(&mut pad);
    let fast = read(&mut input).motion;
    assert!(fast > plain * 1.2, "tracking speed: {plain} then {fast}");
    println!("ok   tracking speed, {plain:.0} then {fast:.0}");

    for (code, value) in [(REL_WHEEL, -1), (REL_WHEEL_HI_RES, -120)] {
        mouse.emit(EV_REL, code, value);
    }
    mouse.frame();
    let seen = read(&mut input);
    // The config was left without natural scrolling. A notch towards the user goes down.
    assert_eq!(seen.scroll[0].v120, Some((0, 120)), "{seen:?}");
    config.set("natural-scroll", "1");
    config.set("mouse-secondary", "left");
    apply(&config);
    mouse.emit(EV_REL, REL_WHEEL_HI_RES, -30);
    mouse.frame();
    assert_eq!(read(&mut input).scroll[0].v120, Some((0, -30)));
    mouse.button(BTN_LEFT);
    assert_eq!(read(&mut input).buttons, [u32::from(BTN_RIGHT)]);
    println!("ok   wheel direction, high resolution and mouse buttons");
}
