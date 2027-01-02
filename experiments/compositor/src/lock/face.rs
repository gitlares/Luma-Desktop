//! A small, transparent 2x atlas. Only the clock changes once a minute.
//! The worker receives neither password text nor key events.
use super::*;
const SIZE: (i32, i32) = (800, 1040);
type Texture = TextureRenderBuffer<GlesTexture>;

#[derive(Default)]
pub(super) struct Face {
    texture: Option<Texture>,
    worker: Option<std::thread::JoinHandle<Option<Vec<u8>>>>,
    next: Option<Instant>,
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

fn raster() -> Option<Vec<u8>> {
    let user = auth::user()?
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        libc::localtime_r(&t, &mut tm);
    }
    let spanish = ["LUMA_LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|key| std::env::var(key).ok().filter(|v| !v.is_empty()))
        .is_some_and(|s| s.starts_with("es"));
    let (days, months, password, checking, error) = if spanish {
        (
            [
                "Domingo",
                "Lunes",
                "Martes",
                "Miércoles",
                "Jueves",
                "Viernes",
                "Sábado",
            ],
            [
                "enero",
                "febrero",
                "marzo",
                "abril",
                "mayo",
                "junio",
                "julio",
                "agosto",
                "septiembre",
                "octubre",
                "noviembre",
                "diciembre",
            ],
            "Introduce tu contraseña",
            "Verificando…",
            "No se pudo desbloquear. Inténtalo de nuevo.",
        )
    } else {
        (
            [
                "Sunday",
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
            ],
            [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ],
            "Enter Password",
            "Checking…",
            "Could not unlock. Try again.",
        )
    };
    let date = if spanish {
        format!(
            "{}, {} de {}",
            days[tm.tm_wday as usize], tm.tm_mday, months[tm.tm_mon as usize]
        )
    } else {
        format!(
            "{}, {} {}",
            days[tm.tm_wday as usize], months[tm.tm_mon as usize], tm.tm_mday
        )
    };
    let clock = format!("{:02}:{:02}", tm.tm_hour, tm.tm_min);
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="800" height="1040" viewBox="0 0 400 520">
    <defs><linearGradient id="a" x2=".6" y2="1"><stop stop-color="#b0daff"/><stop offset="1" stop-color="#4556a3"/></linearGradient></defs>
    <g text-anchor="middle" fill="white" font-family="Inter, sans-serif" font-weight="600">
    <text x="200" y="30" font-size="22">{date}</text>
    <text x="200" y="131" letter-spacing="-5" font-size="112" font-weight="700">{clock}</text>
    <circle cx="200" cy="214" r="39" fill="url(#a)" stroke="white" stroke-opacity=".5"/>
    <circle cx="200" cy="205" r="13"/><path d="M175 239 C178 216 222 216 225 239 Q200 260 175 239"/>
    <text x="200" y="282" font-size="18">{user}</text>
    <rect x="93" y="302" width="214" height="34" rx="17" fill="white" fill-opacity=".2" stroke="white" stroke-opacity=".45"/>
    <g font-size="13" font-weight="500"><text x="200" y="365">{password}</text>
    <text x="200" y="405">{checking}</text>
    <text x="200" y="445">{error}</text></g>
    <circle cx="200" cy="480" r="3"/>
    </g></svg>"##
    );
    let mut svg_process = Command::new("/usr/bin/rsvg-convert")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    svg_process.stdin.take()?.write_all(svg.as_bytes()).ok()?;
    let image = Command::new("/usr/bin/magick")
        .args(["png:-", "-depth", "8", "rgba:-"])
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
            let base = (h - 240 - h / 14).max(0);
            if base >= 150 {
                part(0, 0, 400, 150, center - 200, (h / 10).min(base - 150));
            }
            if self.status == Status::Checking || self.count == 0 {
                part(
                    0,
                    346 + if self.status == Status::Checking {
                        40
                    } else {
                        0
                    },
                    400,
                    30,
                    center - 200,
                    base + 134,
                );
            } else {
                let count = i32::from(self.count);
                for i in 0..count {
                    part(
                        196,
                        476,
                        8,
                        8,
                        center - 4 + i * 9 - (count - 1) * 9 / 2,
                        base + 145,
                    );
                }
            }
            if self.status == Status::Failed {
                part(0, 426, 400, 30, center - 200, base + 178);
            }
            part(0, 170, 400, 174, center - 200, base);
        }
        if let Some(bg) = papers.best(size) {
            let [x, y, a, b] = wallpaper::cover(bg.size, size);
            extra.push(
                TextureRenderElement::from_texture_render_buffer(
                    (0., 0.),
                    &bg.texture,
                    Some(0.48),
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
