//! On-demand application browser. Discard the catalog and decoded icons on exit.
use super::*;
use std::time::Instant;

pub const GRID:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><rect x="1" y="1" width="8" height="8" rx="2"/><rect x="11" y="1" width="8" height="8" rx="2"/><rect x="1" y="11" width="8" height="8" rx="2"/><rect x="11" y="11" width="8" height="8" rx="2"/></svg>"#;
const SEARCH:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><circle cx="10" cy="10" r="7.5"/><path d="m16 16 6 6"/></svg>"#;
const COLUMNS: usize = 7;
const NATIVE: [(char, &str, usize); 3] =
    [('F', "finder", 4), ('N', "show", 3), ('S', "settings", 4)];

/// The desktop entry of a Luma application, empty when it is not installed.
fn installed(id: &str) -> std::path::PathBuf {
    let shared = std::env::var_os("XDG_DATA_DIRS")
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let home = std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".local/share"));
    home.into_iter()
        .chain(std::env::split_paths(&shared))
        .map(|dir| dir.join("applications").join(format!("{id}.desktop")))
        .find(|file| file.exists())
        .unwrap_or_default()
}

struct Browser {
    focus: FocusHandle,
    prefs: settings::Preferences,
    catalog: Vec<applications::Entry>,
    shown: Vec<usize>,
    loaded: bool,
    query: String,
    replace: bool,
    category: usize,
    selected: usize,
    scroll: UniformListScrollHandle,
    expanded: bool,
    progress: f32,
    last: Instant,
    busy: bool,
    failed: bool,
    /// The tile under a held button.
    held: Option<usize>,
}

pub fn run(expanded: bool) {
    let request = if expanded {
        vec!["grid".into()]
    } else {
        vec![]
    };
    let owner = match luma_app::activate("org.luma.Applications", &request) {
        Ok(Some(owner)) => owner,
        Ok(None) => return,
        Err(e) => {
            eprintln!("Applications: {e}");
            return;
        }
    };
    gpui_platform::application().run(move |cx: &mut App| {
        finish_startup(cx);
        owner.listen(cx, |args, cx| {
            if let Some(h) = cx.windows().first().and_then(|h| h.downcast::<Browser>()) {
                let _ = h.update(cx, |s, w, cx| {
                    s.expanded = !args.is_empty();
                    s.filter();
                    w.activate_window();
                    cx.notify();
                });
            }
        });
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let display = cx
            .primary_display()
            .map(|d| f32::from(d.bounds().size.height) as i32)
            .unwrap_or(800);
        let dimensions = size(
            px(surfaces::APP_WIDTH as f32),
            px(surfaces::app_height(display) as f32),
        );
        cx.open_window(
            WindowOptions {
                app_id: Some("org.luma.Applications".into()),
                titlebar: None,
                window_background: WindowBackgroundAppearance::Transparent,
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None, dimensions, cx,
                ))),
                ..Default::default()
            },
            move |w, cx| {
                w.set_window_title(&ui().applications);
                cx.new(|cx| {
                    let focus = cx.focus_handle();
                    w.focus(&focus, cx);
                    cx.observe_window_activation(w, |s: &mut Browser, w, cx| {
                        if !w.is_window_active() && !s.busy {
                            cx.quit();
                        }
                    })
                    .detach();
                    let mut browser = Browser {
                        focus,
                        prefs: settings::Preferences::load(),
                        catalog: vec![],
                        shown: vec![],
                        loaded: false,
                        query: String::new(),
                        replace: false,
                        category: 0,
                        selected: 0,
                        scroll: Default::default(),
                        expanded,
                        progress: 0.,
                        last: Instant::now(),
                        busy: false,
                        failed: false,
                        held: None,
                    };
                    browser.filter();
                    cx.spawn(async move |view, cx| {
                        let catalog = cx
                            .background_executor()
                            .spawn(async { applications::installed() })
                            .await;
                        let _ = view.update(cx, |s, cx| {
                            s.catalog = catalog;
                            s.loaded = true;
                            s.filter();
                            cx.notify()
                        });
                    })
                    .detach();
                    browser
                })
            },
        )
        .detach_and_log_err(cx);
    });
}

fn next_frame(progress: f32, open: bool, dt: f32, reduced: bool) -> f32 {
    let target = if open { 1. } else { 0. };
    if reduced {
        return target;
    }
    let next = target + (progress - target) * (-dt * 24.).exp();
    if (target - next).abs() < 0.01 {
        target
    } else {
        next
    }
}

impl Browser {
    fn item(&self, id: usize) -> (&str, usize) {
        if let Some(&(code, _, group)) = NATIVE.get(id) {
            return (dock::label(code), group);
        }
        let app = &self.catalog[id - NATIVE.len()];
        (&app.name, app.category)
    }
    fn filter(&mut self) {
        let needle = self.query.trim().to_lowercase();
        self.shown.clear();
        for id in 0..NATIVE.len() + self.catalog.len() {
            let (name, category) = self.item(id);
            if (self.category == 0 || self.category == category)
                && (needle.is_empty() || name.to_lowercase().contains(&needle))
            {
                self.shown.push(id);
            }
        }
        self.selected = 0;
        self.scroll = Default::default();
        self.failed = false;
    }
    fn launch(&mut self, i: usize, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(&id) = self.shown.get(i) else {
            return;
        };
        if let Some(&(_, verb, _)) = NATIVE.get(id) {
            window_command(verb, "");
            cx.quit();
            return;
        }
        let file = self.catalog[id - NATIVE.len()].file.clone();
        self.busy = true;
        cx.spawn(async move |view, cx| {
            let ok = cx
                .background_executor()
                .spawn(async move { applications::launch(file) })
                .await;
            let _ = view.update(cx, |s, cx| {
                if ok {
                    cx.quit()
                } else {
                    s.failed = true;
                    s.busy = false;
                    cx.notify()
                }
            });
        })
        .detach();
    }
    fn key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if k.modifiers.platform {
            match k.key.as_str() {
                "a" => self.replace = true,
                "1" => {
                    self.expanded = true;
                    self.category = 0;
                    self.filter()
                }
                "w" | "q" => cx.quit(),
                _ => return,
            }
        } else if !k.modifiers.control {
            match k.key.as_str() {
                "escape" => cx.quit(),
                "enter" => self.launch(self.selected, cx),
                "tab" => {
                    self.category = (self.category
                        + if k.modifiers.shift {
                            applications::GROUPS
                        } else {
                            1
                        })
                        % (applications::GROUPS + 1);
                    self.expanded = true;
                    self.filter()
                }
                "left" | "right" | "up" | "down" => {
                    self.expanded = true;
                    let step = match k.key.as_str() {
                        "left" => -1,
                        "right" => 1,
                        "up" => -(COLUMNS as isize),
                        _ => COLUMNS as isize,
                    };
                    if let Some(i) = self
                        .selected
                        .checked_add_signed(step)
                        .filter(|i| *i < self.shown.len())
                    {
                        self.selected = i;
                        self.scroll
                            .scroll_to_item(i / COLUMNS, ScrollStrategy::Center);
                    }
                }
                _ => {
                    let text = match k.key.as_str() {
                        "backspace" | "delete" => "",
                        "space" => " ",
                        _ => match &k.key_char {
                            Some(c) if !c.chars().any(char::is_control) => c.as_str(),
                            _ => return,
                        },
                    };
                    if self.replace {
                        self.query.clear();
                        self.replace = false;
                    }
                    if text.is_empty() {
                        self.query.pop();
                    } else if self.query.len() + text.len() <= 128 {
                        self.query.push_str(text);
                    }
                    self.expanded = true;
                    self.filter();
                }
            }
        }
        cx.notify();
    }
    fn strip(&self, r: usize, cx: &Context<Self>) -> Div {
        let mut strip = row().h(px(106.)).w_full();
        for i in r * COLUMNS..((r + 1) * COLUMNS).min(self.shown.len()) {
            let id = self.shown[i];
            let face = if let Some(&(code, _, _)) = NATIVE.get(id) {
                dock::icon_for(code, 60.)
            } else {
                self.catalog[id - NATIVE.len()].face(62.)
            };
            strip = strip.child(
                div()
                    .id(("launch", i))
                    .w(px(115.))
                    .h(px(102.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(6.))
                    .rounded(px(14.))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgba(0x8c8c991e)))
                    .child(face)
                    .child(
                        div()
                            .max_w(px(113.))
                            .px(px(4.))
                            .rounded(px(5.))
                            .truncate()
                            .text_size(px(13.))
                            .when(self.selected == i, |d| {
                                d.bg(rgb(0x0775ed)).text_color(white())
                            })
                            .child(self.item(id).0.to_owned()),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, _, _, _| s.held = Some(id)),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| s.launch(i, cx))),
            );
        }
        strip
    }
}
impl Render for Browser {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        self.progress = next_frame(
            self.progress,
            self.expanded,
            now.duration_since(self.last).as_secs_f32().min(0.032),
            self.prefs.reduce_motion,
        );
        self.last = now;
        let t = self.progress;
        if t > 0. && t < 1. {
            w.request_animation_frame();
        }
        let c = self.prefs.colors(w);
        let width = surfaces::APP_WIDTH as f32;
        let height = f32::from(w.viewport_size().height);
        let size_y = (58. + (height - 58.) * t).round();
        let size_x = (560. + (width - 560.) * t).round();
        let left = (width - size_x) * 0.5;
        w.set_input_region(Some(&[Bounds::new(
            point(px(left), px(0.)),
            size(px(size_x), px(size_y)),
        )]));
        let mut view = div()
            .w(px(size_x))
            .h(px(size_y))
            .ml(px(left))
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(29. - 5. * t))
            .border_1()
            .border_color(rgba(0xffffffb8))
            .bg(if t == 1. { c.side } else { c.paper })
            .child(
                row()
                    .flex_none()
                    .h(px(56.))
                    .mx(px(20.))
                    .gap(px(15.))
                    .child(
                        svg()
                            .data(if self.expanded { GRID } else { SEARCH })
                            .size(px(22.))
                            .text_color(c.muted),
                    )
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .text_size(px(24.))
                            .line_height(px(32.))
                            .text_color(if self.query.is_empty() {
                                c.muted
                            } else {
                                c.ink
                            })
                            .child(div().when(self.replace, |d| d.bg(c.selection)).child(
                                if self.query.is_empty() {
                                    if self.expanded {
                                        ui().applications.clone()
                                    } else {
                                        ui().search.clone()
                                    }
                                } else {
                                    self.query.clone()
                                },
                            )),
                    )
                    .child(
                        row()
                            .id("browse")
                            .size(px(36.))
                            .justify_center()
                            .rounded_full()
                            .cursor_pointer()
                            .hover(|d| d.bg(c.selection))
                            .child(
                                svg()
                                    .data(if self.expanded { SEARCH } else { GRID })
                                    .size(px(20.))
                                    .text_color(c.muted),
                            )
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.expanded = !s.expanded;
                                cx.notify()
                            })),
                    ),
            );
        if t > 0. {
            let mut categories = row()
                .h(px(49.))
                .flex_none()
                .gap(px(5.))
                .border_t_1()
                .border_color(c.line);
            for (i, title) in ui().categories.iter().enumerate() {
                categories = categories.child(
                    div()
                        .id(("category", i))
                        .rounded(px(8.))
                        .py(px(3.))
                        .px(px(7.))
                        .text_size(px(12.))
                        .cursor_pointer()
                        .bg(c.paper)
                        .when(i == self.category, |d| d.bg(c.accent).text_color(white()))
                        .child(title.as_str())
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.category = i;
                            s.filter();
                            cx.notify()
                        })),
                );
            }
            let list = uniform_list(
                "launcher",
                self.shown.len().div_ceil(COLUMNS),
                cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                    range.map(|r| s.strip(r, cx)).collect()
                }),
            )
            .track_scroll(&self.scroll)
            .flex_1();
            let status = if self.failed {
                Some(&ui().launch_failed)
            } else if !self.loaded {
                Some(&ui().loading)
            } else if self.shown.is_empty() {
                Some(&ui().no_results)
            } else {
                None
            };
            view = view.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .mx(px(19.))
                    .opacity(t * t)
                    .child(categories)
                    .when_some(status, |d, text| {
                        d.child(
                            row()
                                .justify_center()
                                .text_color(c.muted)
                                .child(text.as_str()),
                        )
                    })
                    .child(list),
            );
        }
        base()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            // A press inside and a release outside drags the application out.
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    if let Some(id) = s.held.take() {
                        match NATIVE.get(id) {
                            Some(&(code, ..)) => {
                                let id = dock_layout::PINS
                                    .iter()
                                    .find(|p| p.0 == code)
                                    .map_or("", |p| p.1);
                                drop_outside(id, &installed(id));
                            }
                            None => {
                                let app = &s.catalog[id - NATIVE.len()];
                                drop_outside(&app.id, &app.file);
                            }
                        }
                        cx.quit();
                    }
                }),
            )
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, _| s.held = None))
            .text_color(c.ink)
            .child(view)
    }
}
#[::core::prelude::v1::test]
fn motion_settles_reverses_and_respects_accessibility() {
    let first = next_frame(0., true, 0.016, false);
    assert!(first > 0. && first < 1.);
    assert!(next_frame(first, false, 0.016, false) < first);
    assert_eq!(next_frame(first, true, 0., true), 1.);
    assert_eq!(next_frame(0.999, true, 0.016, false), 1.);
}
