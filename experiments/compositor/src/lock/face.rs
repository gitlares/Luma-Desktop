//! A small, transparent 2x atlas. Only the clock changes once a minute.
//! The worker receives neither password text nor key events.
use super::*;
const SIZE: (i32, i32) = (800, 1280);
const SWITCH: &str = "/usr/lib/systemd/system/luma-switch@.service";
type Texture = TextureRenderBuffer<GlesTexture>;

#[derive(Default)]
pub(super) struct Face {
    texture: Option<Texture>,
    worker: Option<std::thread::JoinHandle<Option<Vec<u8>>>>,
    next: Option<Instant>,
    /// Whether there is someone else to change to.
    pub switch: bool,
    message: bool,
}
/// Where the login screen has its own buttons.
#[cfg(feature = "monitor")]
pub(super) fn button(view: outputs::Rect) -> outputs::Rect {
    let at = (view.loc.x + view.size.w / 2 - 50, view.loc.y + view.size.h - 90);
    Rectangle::new(at.into(), (100, 64).into())
}
impl Face {
    pub fn wake(&self) -> Option<Instant> {
        self.next
    }
    pub fn update(&mut self, renderer: &mut GlesRenderer) -> bool {
        let now = Instant::now();
        if self.next.is_some_and(|t| now < t) {
            return false;
        }
        if self.worker.as_ref().is_some_and(|w| w.is_finished()) {
            let pixels = self.worker.take().unwrap().join().ok().flatten();
            self.next = Some(
                now + Duration::from_secs(
                    60 - unsafe { libc::time(std::ptr::null_mut()) as u64 } % 60,
                ),
            );
            if let Some(bytes) = pixels
                && let Ok(texture) = wallpaper::upload(renderer, &bytes, SIZE, false)
            {
                self.texture = Some(texture);
                return true;
            }
            eprintln!("Lock artwork unavailable");
            return false;
        }
        if self.worker.is_none() {
            let people = people::list();
            self.switch = people.len() > 1 && std::path::Path::new(SWITCH).exists();
            self.message = !lock_rules::Rules::load().message.is_empty();
            self.worker = std::thread::Builder::new().spawn(raster).ok();
        }
        self.next = Some(
            now + if self.worker.is_some() {
                Duration::from_millis(16)
            } else {
                Duration::from_secs(5)
            },
        );
        false
    }
}

fn safe(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
fn raster() -> Option<Vec<u8>> {
    let login = auth::user()?;
    let person = people::list().into_iter().find(|a| a.name == login);
    let full = safe(person.as_ref().map_or(&login, |p| &p.full));
    let photo = person.as_ref().and_then(|p| p.photo.clone());
    let (top, bottom) = person.as_ref().map_or((0x8fa3bd, 0x4b5b78), |p| p.colors());
    let initial = safe(&person.map_or_else(String::new, |p| p.initial()));
    let message = safe(&lock_rules::Rules::load().message);
    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        libc::localtime_r(&t, &mut tm);
    }
    let spanish = ["LUMA_LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|key| std::env::var(key).ok().filter(|v| !v.is_empty()))
        .is_some_and(|s| s.starts_with("es"));
    // The same words and formats as the login screen.
    let (days, months, [password, checking, error, switch]) = if spanish {
        (
            "domingo lunes martes miércoles jueves viernes sábado",
            "enero febrero marzo abril mayo junio julio agosto septiembre octubre noviembre \
             diciembre",
            [
                "Contraseña",
                "Verificando…",
                "No se pudo desbloquear. Inténtalo de nuevo.",
                "Cambiar de usuario",
            ],
        )
    } else {
        (
            "Sunday Monday Tuesday Wednesday Thursday Friday Saturday",
            "January February March April May June July August September October November December",
            [
                "Enter Password",
                "Checking…",
                "Could not unlock. Try again.",
                "Switch User",
            ],
        )
    };
    let day = days.split(' ').nth(tm.tm_wday as usize)?;
    let month = months.split(' ').nth(tm.tm_mon as usize)?;
    let (date, hour) = if spanish {
        (format!("{day}, {} de {month}", tm.tm_mday), tm.tm_hour)
    } else {
        (format!("{day}, {month} {}", tm.tm_mday), (tm.tm_hour + 11) % 12 + 1)
    };
    let clock = format!("{hour}:{:02}", tm.tm_min);
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="800" height="1280" viewBox="0 0 400 640">
    <defs><linearGradient id="a" x1=".2" x2=".8" y2="1"><stop stop-color="#{top:06x}"/><stop offset="1" stop-color="#{bottom:06x}"/></linearGradient></defs>
    <g text-anchor="middle" fill="white" font-family="Inter, sans-serif" font-weight="600">
    <text x="200" y="22" font-size="22">{date}</text>
    <text x="200" y="126" font-size="108" opacity=".93">{clock}</text>
    <circle cx="200" cy="212" r="42" fill="url(#a)"/>
    <text x="200" y="224.700" font-size="35.300">{initial}</text>
    <text x="200" y="281" font-size="15">{full}</text>
    <rect x="100.500" y="296.500" width="199" height="29" rx="14.500" fill="white" fill-opacity=".22" stroke="white" stroke-opacity=".33"/>
    <g font-weight="400" font-size="13"><g text-anchor="start" opacity=".8"><text x="113" y="366">{password}</text>
    <text x="113" y="406">{checking}</text></g>
    <g font-size="12"><text x="200" y="445">{error}</text>
    <text x="200" y="585" font-size="13">{message}</text>
    <circle cx="200" cy="517" r="17" fill-opacity=".19"/>
    <text x="200" y="551">{switch}</text></g></g>
    <circle cx="200" cy="513" r="3.800"/><path d="M192.500 525.500c0-9 15-9 15 0z"/>
    <circle cx="200" cy="480" r="3"/>
    </g></svg>"##
    );
    let mut svg_process = Command::new("/usr/bin/rsvg-convert")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    svg_process.stdin.take()?.write_all(svg.as_bytes()).ok()?;
    let mut magick = Command::new("/usr/bin/magick");
    magick.arg("png:-");
    if let Some(path) = photo {
        // A round copy over the initial.
        let mut first = path.into_os_string();
        first.push("[0]");
        magick
            .arg("(")
            .arg(first)
            .args("-auto-orient -thumbnail 168x168^ -gravity center -extent 168x168".split(' '))
            .args(["(", "-size", "168x168", "xc:black", "-fill", "white"])
            .args(["-draw", "circle 83.5,83.5 83.5,0", ")"])
            .args("-alpha off -compose CopyOpacity -composite )".split(' '))
            .args("-gravity NorthWest -geometry +316+340 -compose over -composite".split(' '));
    }
    let image = magick
        .args(["-depth", "8", "rgba:-"])
        .stdin(svg_process.stdout.take()?)
        .output();
    if !svg_process.wait().ok()?.success() {
        return None;
    }
    let image = image.ok()?;
    let mut bytes = image.stdout;
    if !image.status.success() || bytes.len() != (SIZE.0 * SIZE.1 * 4) as usize {
        return None;
    }
    for pixel in bytes.chunks_exact_mut(4) {
        let alpha = pixel[3] as u16;
        for c in &mut pixel[..3] {
            *c = ((*c as u16 * alpha + 127) / 255) as u8;
        }
    }
    Some(bytes)
}
impl Lock {
    pub(crate) fn scene(
        &self,
        size: (i32, i32),
        scale: f64,
        papers: &wallpaper::Papers,
    ) -> Vec<Draw<'static>> {
        let mut extra = Vec::new();
        let w = (size.0 as f64 / scale).round() as i32;
        let h = (size.1 as f64 / scale).round() as i32;
        if let Some(tex) = &self.face.texture {
            let mut part = |sx: i32, sy: i32, width: i32, height: i32, x: i32, y: i32| {
                let src = Rectangle::new(
                    ((sx * 2) as f64, (sy * 2) as f64).into(),
                    ((width * 2) as f64, (height * 2) as f64).into(),
                );
                extra.push(
                    TextureRenderElement::from_texture_render_buffer(
                        (x as f64 * scale, y as f64 * scale),
                        tex,
                        None,
                        Some(src),
                        Some((width, height).into()),
                        Kind::Unspecified,
                    )
                    .into(),
                );
            };
            let center = w / 2;
            // The same places as on the login screen.
            let base = (h - 311).max(0);
            if base >= 150 {
                part(0, 0, 400, 150, center - 200, 66.min(base - 150));
            }
            let checking = self.status == Status::Checking;
            if checking || self.count == 0 {
                let row = if checking { 386 } else { 346 };
                part(0, row, 400, 30, center - 200, base + 126);
            } else {
                for i in 0..i32::from(self.count) {
                    part(196, 476, 8, 8, center - 88 + i * 9, base + 137);
                }
            }
            if self.status == Status::Failed {
                part(0, 428, 400, 30, center - 200, base + 163);
            }
            if self.face.switch {
                part(100, 496, 200, 64, center - 100, h - 90);
            }
            if self.face.message {
                part(0, 568, 400, 26, center - 200, base - 40);
            }
            part(0, 170, 400, 158, center - 200, base);
        }
        if let Some(bg) = papers.best(size) {
            let [x, y, a, b] = wallpaper::cover(bg.size, size);
            extra.push(
                TextureRenderElement::from_texture_render_buffer(
                    (0., 0.),
                    &bg.texture,
                    None,
                    Some(Rectangle::new((x, y).into(), (a, b).into())),
                    Some((w, h).into()),
                    Kind::Unspecified,
                )
                .into(),
            );
        }
        extra
    }
}
