//! On-demand wallpaper picker. Resizing and file I/O stay off the UI thread.
use super::*;
use crate::wallpapers::WALLPAPERS;
use std::{
    fs, io,
    os::unix::net::UnixDatagram,
    path::{Path, PathBuf},
};

pub const SYMBOL:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.7" stroke-linejoin="round"><rect x="2" y="4" width="20" height="16" rx="3"/><circle cx="15.7" cy="9" r="1.8"/><path d="m2 17 6-6 6 6 4-4 4 4"/></svg>"#;
const CHECK:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="black" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="m4 10 4 4 8-9"/></svg>"#;
pub const PAGE: usize = 3;
const BLUE: u32 = 0x0878ea;
type Entry = (&'static str, PathBuf);

#[derive(Default)]
pub struct Picker {
    items: Option<Vec<Entry>>,
    active: String,
    cursor: Option<usize>,
    loading: bool,
    applying: bool,
    error: Option<&'static str>,
}

impl Picker {
    pub(super) fn selected(&self) -> Option<(&'static str, PathBuf)> {
        self.items
            .as_ref()?
            .iter()
            .find(|(id, _)| *id == self.active)
            .cloned()
    }
    pub(super) fn choices(&self) -> Vec<(String, bool)> {
        self.items
            .iter()
            .flatten()
            .map(|(id, _)| (label(id).to_owned(), *id == self.active))
            .collect()
    }
    pub(super) fn status(&self) -> Option<&'static str> {
        if self.loading {
            Some(&ui().wall_loading)
        } else if self.applying {
            Some(&ui().wall_applying)
        } else {
            self.error
        }
    }
}
fn runtime() -> io::Result<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or(io::ErrorKind::NotFound.into())
}
fn convert(action: &str, id: &str) -> io::Result<()> {
    let tool = std::env::var_os("LUMA_WALLPAPER_TOOL").ok_or(io::ErrorKind::NotFound)?;
    if !WALLPAPERS.contains(&id)
        || !Command::new("sh")
            .arg(tool)
            .arg(action)
            .arg(id)
            .status()?
            .success()
    {
        return Err(io::Error::other("Wallpaper conversion failed"));
    }
    Ok(())
}
fn gallery() -> io::Result<(Vec<Entry>, String)> {
    let dir = runtime()?;
    let active = fs::read_to_string(dir.join("wall-active"))?
        .trim()
        .to_owned();
    let mut items = Vec::new();
    for id in WALLPAPERS {
        let path = dir.join(format!("preview-{id}.png"));
        if path.is_file() || convert("--luma-preview", id).is_ok() {
            items.push((id, path));
        }
    }
    Ok((items, active))
}
fn apply(id: &str) -> io::Result<()> {
    let dir = runtime()?;
    let reply = dir.join("wall-reply");
    // An interrupted Settings process can leave its bound socket on disk.
    if reply.exists()
        && UnixDatagram::unbound()?
            .connect(&reply)
            .is_err_and(|e| e.kind() == io::ErrorKind::ConnectionRefused)
    {
        fs::remove_file(&reply)?;
    }
    let socket = UnixDatagram::bind(&reply)?;
    let result = (|| {
        socket.set_read_timeout(Some(Duration::from_secs(3)))?;
        socket.set_write_timeout(Some(Duration::from_secs(1)))?;
        convert("--luma-prepare", id)?;
        socket.send_to(
            format!("wallpaper {id}").as_bytes(),
            dir.join("luma-control"),
        )?;
        let mut answer = [0; 8];
        let n = socket.recv(&mut answer)?;
        if &answer[..n] != b"ok" {
            return Err(io::Error::other("Wallpaper rejected"));
        }
        // The menu bar picks dark or light text from the pixels behind it.
        window_command("preferences", "");
        Ok(())
    })();
    let _ = fs::remove_file(reply);
    let _ = fs::remove_file(dir.join(format!("next-{id}.rgba")));
    result
}
fn remember(path: &Path, id: &str) -> io::Result<()> {
    fs::create_dir_all(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, format!("{id}\n"))?;
    fs::rename(tmp, path)
}

pub(super) fn label(id: &str) -> &'static str {
    match id {
        "magnolia" => &ui().magnolia,
        "eclipse" => &ui().eclipse,
        "indigo" => &ui().indigo,
        "hello-grey" => "Hello Grey",
        _ => &ui().original,
    }
}

fn navigate(position: usize, count: usize, key: &str) -> Option<usize> {
    let step = match key {
        "left" if position % 2 == 1 => -1,
        "right" if position % 2 == 0 => 1,
        "up" => -2,
        "down" => 2,
        _ => return None,
    };
    position.checked_add_signed(step).filter(|&v| v < count)
}

impl settings::Settings {
    pub(super) fn load_gallery(&mut self, cx: &mut Context<Self>) {
        if self.picker.items.is_some() || self.picker.loading {
            return;
        }
        self.picker.loading = true;
        cx.spawn(async move |view, cx| {
            let result = cx.background_executor().spawn(async { gallery() }).await;
            let _ = view.update(cx, |s, cx| {
                let (items, id) = result.unwrap_or_default();
                s.picker.loading = false;
                s.picker.active = id;
                s.picker.items = Some(items);
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn choose(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(&(id, _)) = self.picker.items.as_ref().and_then(|list| list.get(i)) else {
            return;
        };
        if self.picker.applying || (self.picker.active == id && self.picker.error.is_none()) {
            return;
        }
        self.picker.applying = true;
        self.picker.error = None;
        cx.notify();
        cx.spawn(async move |view, cx| {
            let (applied, saved) = cx
                .background_executor()
                .spawn(async move {
                    let applied = apply(id).is_ok();
                    let saved = applied
                        && settings::Preferences::path()
                            .and_then(|p| remember(&p.with_file_name("wallpaper"), id))
                            .is_ok();
                    (applied, saved)
                })
                .await;
            let _ = view.update(cx, |s, cx| {
                s.picker.applying = false;
                if applied {
                    s.picker.active = id.to_owned();
                }
                s.picker.error = if !applied {
                    Some(&ui().wall_error)
                } else if !saved {
                    Some(&ui().failed)
                } else {
                    None
                };
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn gallery_key(&mut self, k: &str, cx: &mut Context<Self>) {
        let p = &mut self.picker;
        let Some(items) = &p.items else {
            return;
        };
        let i = p
            .cursor
            .or_else(|| items.iter().position(|(id, _)| *id == p.active))
            .unwrap_or(0);
        match k {
            "enter" | "space" => {
                self.choose(i, cx);
                return;
            }
            "escape" => p.cursor = None,
            _ => {
                if let Some(next) = navigate(i, items.len(), k) {
                    p.cursor = Some(next)
                } else {
                    return;
                }
            }
        }
        cx.notify()
    }
    pub(super) fn gallery_view(&self, cx: &Context<Self>) -> Div {
        let p = &self.picker;
        let Some(items) = &p.items else {
            return div()
                .text_color(rgb(MUTED))
                .child(ui().wall_loading.as_str());
        };
        if items.is_empty() {
            return div()
                .text_color(rgb(MUTED))
                .child(ui().wall_unavailable.as_str());
        }
        let mut view = div().flex().flex_col().gap(px(12.));
        for (r, pair) in items.chunks(2).enumerate() {
            let mut strip = row().gap(px(14.));
            for (c, (id, path)) in pair.iter().enumerate() {
                let i = 2 * r + c;
                let active = *id == p.active;
                let focus = p.cursor == Some(i);
                let picture = div()
                    .size_full()
                    .relative()
                    .rounded(px(10.))
                    .overflow_hidden()
                    .bg(rgb(0xe3e4eb))
                    .child(
                        img(path.clone())
                            .size_full()
                            .rounded(px(10.))
                            .object_fit(ObjectFit::Cover),
                    )
                    .when(active, |img| {
                        img.child(
                            row()
                                .absolute()
                                .bottom(px(9.))
                                .right(px(9.))
                                .size(px(23.))
                                .rounded_full()
                                .bg(rgb(BLUE))
                                .border_2()
                                .border_color(white())
                                .justify_center()
                                .shadow_sm()
                                .child(mark(CHECK, 14.)),
                        )
                    });
                strip = strip.child(
                    div()
                        .id(("wall", i))
                        .w(px(230.))
                        .cursor_pointer()
                        .flex()
                        .flex_col()
                        .gap(px(5.))
                        .child(
                            div()
                                .h(px(132.))
                                .w_full()
                                .rounded(px(15.))
                                .border_2()
                                .p(px(3.))
                                .border_color(if active {
                                    rgb(BLUE)
                                } else if focus {
                                    rgb(0x5b94eb)
                                } else {
                                    rgba(0x00000000)
                                })
                                .when(!active && !focus, |el| {
                                    el.hover(|s| s.border_color(rgb(0xc7cddd)))
                                })
                                .child(picture),
                        )
                        .child(
                            row()
                                .justify_center()
                                .text_size(px(14.))
                                .when(active, |t| t.font_weight(FontWeight::SEMIBOLD))
                                .when(focus, |t| t.text_color(rgb(BLUE)))
                                .child(label(id)),
                        )
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.picker.cursor = None;
                            s.choose(i, cx)
                        })),
                );
            }
            view = view.child(strip)
        }
        if let Some(error) = p.error {
            view = view.child(div().text_color(rgb(0xb02a25)).child(error));
        } else if p.applying {
            view = view.child(
                div()
                    .text_color(rgb(MUTED))
                    .child(ui().wall_applying.as_str()),
            );
        } else {
            view = view.child(
                div()
                    .mt(px(4.))
                    .pl(px(5.))
                    .text_size(px(13.))
                    .text_color(rgb(MUTED))
                    .child(ui().wall_scope.as_str()),
            );
        }
        view
    }
}

#[::core::prelude::v1::test]
fn keyboard_stays_inside_visible_tiles() {
    assert_eq!(navigate(0, 4, "right"), Some(1));
    assert_eq!(navigate(1, 4, "down"), Some(3));
    assert_eq!(navigate(1, 3, "down"), None);
    assert_eq!(navigate(2, 4, "left"), None);
    assert_eq!(navigate(0, 1, "up"), None);
}
