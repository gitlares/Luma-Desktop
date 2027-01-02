//! Users & Groups. The layout follows the macOS pane. Every change asks for an
//! administrator through polkit when the system requires it.
use super::*;
use crate::{
    accounts::{self, Account, avatar},
    authority::{self, Ask, Change, Failure},
    field::Field,
    notifications::bus::Slot,
};
use std::path::PathBuf;

pub const PAGE: usize = 8;
pub const SYMBOL: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="black"><circle cx="9" cy="8" r="4"/><path d="M1.5 20c0-8.5 15-8.5 15 0z"/><circle cx="17" cy="9" r="3"/><path d="M17.8 20h4.7c0-4.500-3-6.400-6.200-6 1.300 1.500 1.600 3.500 1.500 6z"/></svg>"#;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    pub title: String,
    pub admin: String,
    pub administrator: String,
    pub standard: String,
    pub add: String,
    pub auto: String,
    pub off: String,
    pub new: String,
    pub full: String,
    pub account: String,
    pub password: String,
    pub old: String,
    pub new_password: String,
    pub verify: String,
    pub hint: String,
    pub required: String,
    pub recommended: String,
    pub create: String,
    pub change: String,
    pub reset: String,
    pub change_password: String,
    pub allow_admin: String,
    pub delete: String,
    pub delete_title: String,
    pub delete_files: String,
    pub keep_files: String,
    pub done: String,
    pub picture: String,
    pub no_pictures: String,
    pub auth_title: String,
    pub auth_text: String,
    pub auth_user: String,
    pub modify: String,
    pub wrong: String,
    pub weak: String,
    pub mismatch: String,
    pub exists: String,
    pub invalid: String,
    pub no_name: String,
    pub last_admin: String,
    pub logged_in: String,
    pub failed: String,
    pub login_password: String,
    pub login_wrong: String,
    pub login_hint: String,
    pub login_text: String,
    pub login_busy: String,
    pub login_open: String,
    pub login_date: String,
    pub login_clock: String,
    pub login_days: [String; 7],
}
fn t() -> &'static Text {
    &ui().users
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Info,
    New,
    Password,
    Delete,
    Picture,
}
struct Sheet {
    kind: Kind,
    uid: u32,
    fields: Vec<Field>,
    focus: usize,
    admin: bool,
    files: bool,
    /// The account name follows the full name until someone edits it.
    named: bool,
    pictures: Option<Vec<PathBuf>>,
}
impl Sheet {
    fn new(kind: Kind, uid: u32) -> Self {
        let secrets: &[bool] = match kind {
            Kind::New => &[false, false, true, true, false],
            Kind::Password if uid == accounts::me() => &[true, true, true, false],
            Kind::Password => &[true, true, false],
            _ => &[],
        };
        Self {
            kind,
            uid,
            fields: secrets.iter().map(|&s| Field::new(s)).collect(),
            focus: 0,
            admin: false,
            files: true,
            named: false,
            pictures: None,
        }
    }
}
struct Auth {
    ask: Ask,
    fields: [Field; 2],
    focus: usize,
    wrong: bool,
    checking: bool,
}
#[derive(Default)]
pub struct Users {
    people: Vec<Account>,
    autologin: Option<String>,
    sheet: Option<Sheet>,
    /// An open pop-up menu: the kind of account or the automatic login.
    menu: bool,
    auth: Option<Auth>,
    busy: bool,
    error: Option<&'static str>,
    prompts: Option<Task<()>>,
}
impl Users {
    pub fn load(&mut self) {
        self.people = accounts::list();
        // macOS shows your own account first.
        self.people.sort_by_key(|a| a.uid != accounts::me());
        self.autologin = accounts::autologin();
    }
    pub fn me(&self) -> Option<&Account> {
        self.find(accounts::me())
    }
    fn find(&self, uid: u32) -> Option<&Account> {
        self.people.iter().find(|a| a.uid == uid)
    }
    pub fn modal(&self) -> bool {
        self.sheet.is_some() || self.auth.is_some()
    }
}

/// Small copies, because full photographs would fill the memory. AccountsService accepts
/// at most 1 MB.
fn pictures() -> Vec<PathBuf> {
    let (Some(home), Some(runtime)) = (
        std::env::var_os("HOME").map(PathBuf::from),
        std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from),
    ) else {
        return Vec::new();
    };
    let mut found: Vec<_> = ["Pictures", "Imágenes"]
        .iter()
        .filter_map(|d| fs::read_dir(home.join(d)).ok())
        .flatten()
        .flatten()
        .filter(|e| {
            let path = e.path();
            let kind = path.extension().and_then(|x| x.to_str()).unwrap_or_default();
            ["png", "jpg", "jpeg", "webp"].contains(&kind.to_lowercase().as_str())
        })
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    found.sort_by(|a, b| b.cmp(a));
    let small = |(i, (_, path)): (usize, (_, PathBuf))| {
        let out = runtime.join(format!("luma-picture-{}-{i}.png", std::process::id()));
        let mut source = path.into_os_string();
        source.push("[0]");
        Command::new("magick")
            .arg(source)
            .args(["-auto-orient", "-thumbnail", "256x256^", "-gravity", "center"])
            .args(["-extent", "256x256", "-strip"])
            .arg(&out)
            .status()
            .is_ok_and(|s| s.success())
            .then_some(out)
    };
    found.into_iter().take(12).enumerate().filter_map(small).collect()
}

impl Settings {
    fn open_sheet(&mut self, kind: Kind, uid: u32, cx: &mut Context<Self>) {
        self.close_sheet();
        self.searching = false;
        let mut sheet = Sheet::new(kind, uid);
        if kind == Kind::Info {
            sheet.fields = self.users.find(uid).map(|a| Field::with(&a.full)).into_iter().collect();
        }
        self.users.sheet = Some(sheet);
        if kind == Kind::Picture {
            cx.spawn(async move |view, cx| {
                let found = cx.background_executor().spawn(async { pictures() }).await;
                let _ = view.update(cx, |s, cx| {
                    match &mut s.users.sheet {
                        Some(sheet) if sheet.kind == Kind::Picture => sheet.pictures = Some(found),
                        _ => found.iter().for_each(|p| drop(fs::remove_file(p))),
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }
    pub(super) fn close_sheet(&mut self) {
        let old = self.users.sheet.take();
        for path in old.and_then(|s| s.pictures).unwrap_or_default() {
            let _ = fs::remove_file(path);
        }
        self.users.menu = false;
        self.users.error = None;
    }
    fn perform(&mut self, change: Change, next: Option<Kind>, cx: &mut Context<Self>) {
        if self.users.busy {
            return;
        }
        self.users.busy = true;
        self.users.menu = false;
        self.users.error = None;
        let inbox = Slot::new();
        let asked = inbox.clone();
        self.users.prompts = Some(cx.spawn(async move |view, cx| {
            loop {
                let ask: Ask = asked.take().await;
                let shown = view.update(cx, |s, cx| {
                    let me = s.users.me().map(|a| a.name.clone());
                    let user = me
                        .filter(|m| ask.users.contains(m))
                        .or_else(|| ask.users.first().cloned())
                        .unwrap_or_default();
                    s.users.auth = Some(Auth {
                        fields: [Field::with(&user), Field::new(true)],
                        focus: if user.is_empty() { 0 } else { 1 },
                        ask,
                        wrong: false,
                        checking: false,
                    });
                    cx.notify();
                });
                if shown.is_err() {
                    return;
                }
            }
        }));
        cx.notify();
        cx.spawn(async move |view, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { authority::apply(change, inbox) })
                .await;
            let _ = view.update(cx, |s, cx| {
                let photo = s.users.sheet.as_ref().and_then(|v| s.users.find(v.uid)?.photo.clone());
                s.users.busy = false;
                s.users.prompts = None;
                s.users.auth = None;
                s.users.load();
                match result {
                    Ok(()) => {
                        // The menu bar lists the same people.
                        window_command("preferences", "");
                        // The picture keeps its path, so drop the decoded copy.
                        if let Some(path) = photo {
                            ImageSource::from(path).remove_asset(cx);
                        }
                        let uid = s.users.sheet.as_ref().map(|v| v.uid);
                        s.close_sheet();
                        if let (Some(kind), Some(uid)) = (next, uid) {
                            s.open_sheet(kind, uid, cx);
                        }
                    }
                    Err(e) => {
                        s.users.error = match e {
                            Failure::Cancelled => None,
                            Failure::Exists => Some(&t().exists),
                            Failure::WrongPassword => Some(&t().wrong),
                            Failure::WeakPassword => Some(&t().weak),
                            Failure::LastAdmin => Some(&t().last_admin),
                            Failure::LoggedIn => Some(&t().logged_in),
                            Failure::Other => Some(&t().failed),
                        };
                        if let Some(sheet) = &mut s.users.sheet {
                            sheet.focus = sheet.fields.iter().position(Field::is_empty).unwrap_or(0);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn submit_sheet(&mut self, cx: &mut Context<Self>) {
        if self.users.busy {
            return;
        }
        let Some(sheet) = &mut self.users.sheet else {
            return;
        };
        let f = &mut sheet.fields;
        let uid = sheet.uid;
        match sheet.kind {
            Kind::New => {
                let (full, name) = (f[0].as_str().trim().to_owned(), f[1].as_str().to_owned());
                let problem = if !accounts::valid_full(&full) || !accounts::valid_name(&name) {
                    Some(&t().invalid)
                } else if self.users.people.iter().any(|a| a.name == name) {
                    Some(&t().exists)
                } else {
                    unusable(&f[2], &f[3])
                };
                if let Some(problem) = problem {
                    self.users.error = Some(problem);
                    return cx.notify();
                }
                let (password, hint) = (f[2].take(), f[4].as_str().to_owned());
                f[3].clear();
                let admin = sheet.admin;
                self.perform(
                    Change::Create {
                        name,
                        full,
                        admin,
                        password,
                        hint,
                    },
                    None,
                    cx,
                );
            }
            Kind::Password => {
                let own = uid == accounts::me();
                let at = own as usize;
                if let Some(problem) = unusable(&f[at], &f[at + 1]) {
                    self.users.error = Some(problem);
                    return cx.notify();
                }
                let (new, hint) = (f[at].take(), f[at + 2].as_str().to_owned());
                f[at + 1].clear();
                let change = if own {
                    let old = f[0].take();
                    Change::Own { old, new, hint }
                } else {
                    Change::Reset {
                        uid,
                        password: new,
                        hint,
                    }
                };
                self.perform(change, Some(Kind::Info), cx);
            }
            Kind::Delete => {
                let files = sheet.files;
                self.perform(Change::Delete { uid, files }, None, cx)
            }
            Kind::Info => {
                let full = f[0].as_str().trim().to_owned();
                if self.users.find(uid).is_none_or(|a| a.full == full) {
                    self.close_sheet();
                } else if accounts::valid_full(&full) {
                    self.perform(Change::Rename { uid, full }, None, cx);
                } else {
                    self.users.error = Some(&t().no_name);
                }
                cx.notify()
            }
            Kind::Picture => (),
        }
    }
    fn allow(&mut self, cx: &mut Context<Self>) {
        let Some(auth) = &mut self.users.auth else {
            return;
        };
        if auth.checking || auth.fields[1].is_empty() {
            return;
        }
        auth.checking = true;
        auth.wrong = false;
        let user = auth.fields[0].as_str().trim().to_owned();
        let secret = auth.fields[1].take();
        let (cookie, reply) = (auth.ask.cookie.clone(), auth.ask.reply.clone());
        // polkit would reject anyone else after checking their password.
        let allowed = auth.ask.users.contains(&user);
        cx.notify();
        cx.spawn(async move |view, cx| {
            let ok = cx
                .background_executor()
                .spawn(async move {
                    allowed
                        && authority::authenticate(&user, &cookie, &secret).unwrap_or_else(|e| {
                            eprintln!("Luma: authorization: {e}");
                            false
                        })
                })
                .await;
            let _ = view.update(cx, |s, cx| {
                if ok {
                    s.users.auth = None;
                    let _ = reply.send(true);
                } else if let Some(auth) = &mut s.users.auth {
                    auth.checking = false;
                    auth.wrong = true;
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn refuse(&mut self, cx: &mut Context<Self>) {
        if self.users.auth.as_ref().is_some_and(|a| !a.checking)
            && let Some(auth) = self.users.auth.take()
        {
            let _ = auth.ask.reply.send(false);
            cx.notify();
        }
    }
    pub(super) fn users_key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let back = k.modifiers.shift;
        if let Some(auth) = &mut self.users.auth {
            match k.key.as_str() {
                "escape" => self.refuse(cx),
                "enter" if !e.is_held => self.allow(cx),
                "tab" => auth.focus = 1 - auth.focus,
                _ if auth.checking => (),
                _ => {
                    auth.fields[auth.focus].key(k, cx);
                }
            }
            return cx.notify();
        }
        if self.users.busy {
            return;
        }
        let Some(sheet) = &mut self.users.sheet else {
            return;
        };
        let n = sheet.fields.len();
        match k.key.as_str() {
            "escape" if self.users.menu => self.users.menu = false,
            "escape" => self.close_sheet(),
            "enter" if !e.is_held => self.submit_sheet(cx),
            "tab" if n > 0 => sheet.focus = (sheet.focus + if back { n - 1 } else { 1 }) % n,
            _ if n > 0 => {
                if sheet.fields[sheet.focus].key(k, cx) && sheet.kind == Kind::New {
                    if sheet.focus == 1 {
                        sheet.named = true;
                    } else if sheet.focus == 0 && !sheet.named {
                        sheet.fields[1] = Field::with(&accounts::suggest(sheet.fields[0].as_str()));
                    }
                }
            }
            _ => (),
        }
        cx.notify();
    }

    fn pill(&self, id: &'static str, label: &str, main: bool) -> Stateful<Div> {
        let c = self.colors;
        row()
            .id(id)
            .flex_none()
            .h(px(26.))
            .px(px(13.))
            .rounded_full()
            .bg(if main { c.accent } else { c.selection })
            .text_color(if main { rgb(0xffffff) } else { c.ink })
            .when(self.users.busy, |d| d.opacity(0.5))
            .active(|s| s.opacity(0.75))
            .cursor_pointer()
            .child(label.to_owned())
    }
    fn separator(&self) -> Div {
        div().h(px(1.)).bg(self.colors.line)
    }
    /// The value of a pop-up button with its menu below.
    fn choices(
        &self,
        value: String,
        options: Vec<String>,
        cx: &Context<Self>,
        pick: impl Fn(&mut Self, usize, &mut Context<Self>) + Clone + 'static,
    ) -> Div {
        const ARROWS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 16"><path d="m3 6 3-3 3 3M3 10l3 3 3-3" stroke="black" fill="none" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;
        let c = self.colors;
        let chosen = value.clone();
        let mut place = div().relative().child(
            row()
                .id("popup")
                .gap(px(5.))
                .cursor_pointer()
                .child(value)
                .child(svg().data(ARROWS).size(px(13.)).text_color(c.muted))
                .on_click(cx.listener(|s, _, _, cx| {
                    if !s.users.busy {
                        s.users.menu = !s.users.menu;
                        cx.notify();
                    }
                })),
        );
        if self.users.menu {
            let mut list = div()
                .absolute()
                .top(px(23.))
                .right(px(-8.))
                .min_w(px(168.))
                .p(px(5.))
                .rounded(px(10.))
                .bg(c.paper)
                .border_1()
                .border_color(c.line)
                .shadow_lg()
                .occlude();
            for (i, label) in options.into_iter().enumerate() {
                let pick = pick.clone();
                list = list.child(
                    row()
                        .id(("option", i))
                        .h(px(25.))
                        .px(px(7.))
                        .gap(px(6.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .hover(|s| s.bg(c.accent).text_color(white()))
                        .child(
                            div()
                                .w(px(12.))
                                .child(if label == chosen { "✓" } else { "" }),
                        )
                        .child(div().truncate().child(label))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.users.menu = false;
                            pick(s, i, cx);
                            cx.notify();
                        })),
                );
            }
            place = place.child(deferred(list).with_priority(2));
        }
        place
    }

    pub(super) fn users_view(&self, cx: &Context<Self>) -> Div {
        let c = self.colors;
        let u = &self.users;
        let mut people = self.group();
        for (i, account) in u.people.iter().enumerate() {
            let uid = account.uid;
            if i > 0 {
                people = people.child(self.separator());
            }
            people = people.child(
                row()
                    .h(px(56.))
                    .gap(px(11.))
                    .child(avatar(account, 36.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().child(account.full.clone()))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .line_height(px(15.))
                                    .text_color(c.muted)
                                    .child(if account.admin { &t().admin } else { &t().standard }.as_str()),
                            ),
                    )
                    .child(
                        row()
                            .id(("info", i))
                            .flex_none()
                            .size(px(18.))
                            .justify_center()
                            .rounded_full()
                            .border_1()
                            .border_color(c.muted)
                            .text_color(c.muted)
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .cursor_pointer()
                            .child("i")
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.open_sheet(Kind::Info, uid, cx)
                            })),
                    ),
            );
        }
        let mut view = div().child(people).child(
            row().mt(px(12.)).mb(px(22.)).justify_end().child(
                self.pill("add-user", &t().add, false)
                    .on_click(cx.listener(|s, _, _, cx| s.open_sheet(Kind::New, 0, cx))),
            ),
        );
        if accounts::autologin_available() {
            let name = |a: &Account| a.full.clone();
            let value = u
                .autologin
                .as_ref()
                .and_then(|n| u.people.iter().find(|a| a.name == *n))
                .map_or(t().off.clone(), name);
            let mut options = vec![t().off.clone()];
            options.extend(u.people.iter().map(name));
            let control = if self.users.sheet.is_some() {
                div().child(value)
            } else {
                self.choices(value, options, cx, |s, i, cx| {
                    let name = i
                        .checked_sub(1)
                        .and_then(|i| s.users.people.get(i))
                        .map(|a| a.name.clone());
                    if name != s.users.autologin {
                        s.perform(Change::Autologin(name), None, cx);
                    }
                })
            };
            view = view.child(
                self.group()
                    .child(line(&t().auto).h(px(46.)).child(control)),
            );
        }
        view.when(u.sheet.is_none(), |d| d.children(self.problem()))
    }
    fn problem(&self) -> Option<Div> {
        self.users.error.map(|e| {
            div()
                .mt(px(12.))
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(rgb(0xd0342c))
                .child(e)
        })
    }
    fn form(&self, labels: &[(&'static str, &'static str)], cx: &Context<Self>) -> Div {
        let c = self.colors;
        let sheet = self.users.sheet.as_ref().unwrap();
        let mut card = self.group();
        for (i, (label, hint)) in labels.iter().enumerate() {
            if i > 0 {
                card = card.child(self.separator());
            }
            let focused = i == sheet.focus && self.users.auth.is_none();
            card = card.child(
                row()
                    .id(("field", i))
                    .h(px(40.))
                    .gap(px(14.))
                    .cursor_text()
                    .child(div().flex_none().w(px(128.)).child(*label))
                    .child(sheet.fields[i].view(focused, hint, c.ink, c.muted))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if let Some(sheet) = &mut s.users.sheet {
                            sheet.focus = i;
                        }
                        s.users.menu = false;
                        cx.notify();
                    })),
            );
        }
        card
    }
    fn actions(&self, verb: &str, back: Option<Kind>, cx: &Context<Self>) -> Div {
        row()
            .mt(px(17.))
            .gap(px(9.))
            .justify_end()
            .child(
                self.pill("cancel-sheet", &ui().net_cancel, false)
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if s.users.busy {
                            return;
                        }
                        let uid = s.users.sheet.as_ref().map_or(0, |v| v.uid);
                        s.close_sheet();
                        if let Some(kind) = back {
                            s.open_sheet(kind, uid, cx);
                        }
                        cx.notify();
                    })),
            )
            .child(
                self.pill("accept-sheet", verb, true)
                    .on_click(cx.listener(|s, _, _, cx| s.submit_sheet(cx))),
            )
    }
    fn sheet_view(&self, cx: &Context<Self>) -> Option<Div> {
        let c = self.colors;
        let sheet = self.users.sheet.as_ref()?;
        let account = self.users.find(sheet.uid);
        let own = sheet.uid == accounts::me();
        let uid = sheet.uid;
        let body = match sheet.kind {
            Kind::New => {
                let kinds = vec![t().administrator.clone(), t().standard.clone()];
                let value = kinds[!sheet.admin as usize].clone();
                div()
                    .child(
                        self.group().mb(px(12.)).child(line(&t().new).h(px(40.)).child(self.choices(
                            value,
                            kinds,
                            cx,
                            |s, i, _| {
                                if let Some(sheet) = &mut s.users.sheet {
                                    sheet.admin = i == 0;
                                }
                            },
                        ))),
                    )
                    .child(self.form(
                        &[
                            (&t().full, &t().full),
                            (&t().account, &t().account),
                            (&t().password, &t().required),
                            (&t().verify, &t().required),
                            (&t().hint, &t().recommended),
                        ],
                        cx,
                    ))
                    .children(self.problem())
                    .child(self.actions(&t().create, None, cx))
            }
            Kind::Password => {
                let mut labels: Vec<(&'static str, &'static str)> = vec![
                    (&t().new_password, &t().required),
                    (&t().verify, &t().required),
                    (&t().hint, &t().recommended),
                ];
                if own {
                    labels.insert(0, (&t().old, &t().required));
                }
                div()
                    .child(self.form(&labels, cx))
                    .children(self.problem())
                    .child(self.actions(&t().change_password, Some(Kind::Info), cx))
            }
            Kind::Info => {
                let account = account?;
                let stuck = account.admin && accounts::last_admin(&self.users.people, uid);
                let on = account.admin;
                let toggle = row()
                    .id("administer")
                    .flex_none()
                    .w(px(38.))
                    .h(px(23.))
                    .p(px(2.))
                    .rounded_full()
                    .bg(if on { c.accent } else { rgb(0xc8c8cf) })
                    .when(on, |s| s.justify_end())
                    .child(div().size(px(19.)).rounded_full().bg(white()).shadow_sm())
                    .when(stuck || self.users.busy, |d| d.opacity(0.45))
                    .when(!stuck, |d| {
                        d.cursor_pointer().on_click(cx.listener(move |s, _, _, cx| {
                            s.perform(Change::Admin { uid, on: !on }, Some(Kind::Info), cx)
                        }))
                    });
                div()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(8.))
                            .mb(px(16.))
                            .child(
                                div()
                                    .id("picture")
                                    .cursor_pointer()
                                    .child(avatar(account, 72.))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.open_sheet(Kind::Picture, uid, cx)
                                    })),
                            )
                            .child(strong().text_size(px(15.)).child(account.full.clone())),
                    )
                    .child(
                        self.form(&[(&t().full, &t().full)], cx)
                            .child(self.separator())
                            .child(
                                line(&t().account).h(px(44.)).child(
                                    div().text_color(c.muted).child(account.name.clone()),
                                ),
                            )
                            .child(self.separator())
                            .child(line(&t().password).h(px(44.)).child(
                                self.pill(
                                    "password",
                                    if own { &t().change } else { &t().reset },
                                    false,
                                )
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.open_sheet(Kind::Password, uid, cx)
                                })),
                            ))
                            .child(self.separator())
                            .child(line(&t().allow_admin).h(px(44.)).child(toggle)),
                    )
                    .when(stuck, |d| {
                        d.child(
                            div()
                                .mt(px(8.))
                                .px(px(11.))
                                .text_size(px(12.))
                                .text_color(c.muted)
                                .child(t().last_admin.as_str()),
                        )
                    })
                    .children(self.problem())
                    .child(
                        row()
                            .mt(px(17.))
                            .justify_between()
                            .child(div().when(!own && !stuck, |d| {
                                d.child(self.pill("delete", &t().delete, false).on_click(
                                    cx.listener(move |s, _, _, cx| {
                                        s.open_sheet(Kind::Delete, uid, cx)
                                    }),
                                ))
                            }))
                            .child(self.pill("done", &t().done, true).on_click(cx.listener(
                                |s, _, _, cx| s.submit_sheet(cx),
                            ))),
                    )
            }
            Kind::Delete => {
                let account = account?;
                let choice = |id: &'static str, label: &'static str, files: bool| {
                    let on = sheet.files == files;
                    row()
                        .id(id)
                        .h(px(36.))
                        .gap(px(9.))
                        .cursor_pointer()
                        .child(
                            row()
                                .size(px(16.))
                                .justify_center()
                                .rounded_full()
                                .border_1()
                                .border_color(if on { c.accent } else { c.muted })
                                .when(on, |d| {
                                    d.bg(c.accent)
                                        .child(div().size(px(6.)).rounded_full().bg(white()))
                                }),
                        )
                        .child(label)
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if let Some(sheet) = &mut s.users.sheet {
                                sheet.files = files;
                            }
                            cx.notify();
                        }))
                };
                div()
                    .child(
                        strong()
                            .mb(px(12.))
                            .child(t().delete_title.replace("{name}", &account.full)),
                    )
                    .child(
                        self.group()
                            .child(choice("delete-files", &t().delete_files, true))
                            .child(self.separator())
                            .child(choice("keep-files", &t().keep_files, false)),
                    )
                    .children(self.problem())
                    .child(self.actions(
                        t().delete.trim_end_matches('…'),
                        Some(Kind::Info),
                        cx,
                    ))
            }
            Kind::Picture => {
                let mut grid = row().flex_wrap().gap(px(12.)).justify_center();
                for (i, path) in sheet.pictures.iter().flatten().enumerate() {
                    let file = path.clone();
                    grid = grid.child(
                        div()
                            .id(("choice", i))
                            .rounded_full()
                            .cursor_pointer()
                            .hover(|s| s.opacity(0.8))
                            .child(
                                img(path.clone())
                                    .size(px(76.))
                                    .rounded_full()
                                    .object_fit(ObjectFit::Cover),
                            )
                            .on_click(cx.listener(move |s, _, _, cx| {
                                let file = file.clone();
                                s.perform(Change::Photo { uid, file }, Some(Kind::Info), cx)
                            })),
                    );
                }
                let note = match &sheet.pictures {
                    None => Some(&ui().loading),
                    Some(p) if p.is_empty() => Some(&t().no_pictures),
                    _ => None,
                };
                div()
                    .child(strong().mb(px(14.)).child(t().picture.as_str()))
                    .child(grid)
                    .children(note.map(|n| div().text_color(c.muted).child(n.as_str())))
                    .children(self.problem())
                    .child(
                        row().mt(px(17.)).justify_end().child(
                            self.pill("cancel-picture", &ui().net_cancel, false)
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    if !s.users.busy {
                                        s.open_sheet(Kind::Info, uid, cx)
                                    }
                                })),
                        ),
                    )
            }
        };
        Some(self.panel(430.).child(body))
    }
    fn panel(&self, width: f32) -> Div {
        div()
            .w(px(width))
            .p(px(20.))
            .rounded(px(20.))
            .bg(self.colors.paper)
            .border_1()
            .border_color(self.colors.line)
            .shadow_lg()
            .occlude()
    }
    fn auth_view(&self, cx: &Context<Self>) -> Option<Div> {
        let c = self.colors;
        let auth = self.users.auth.as_ref()?;
        let field = |i: usize, hint: &'static str| {
            row()
                .id(("auth", i))
                .mt(px(8.))
                .h(px(30.))
                .px(px(9.))
                .rounded(px(8.))
                .bg(c.card)
                .border_1()
                .border_color(if auth.focus == i { c.accent } else { c.line })
                .cursor_text()
                .child(auth.fields[i].view(auth.focus == i, hint, c.ink, c.muted))
                .on_click(cx.listener(move |s, _, _, cx| {
                    if let Some(a) = &mut s.users.auth {
                        a.focus = i
                    }
                    cx.notify();
                }))
        };
        let wide = |b: Stateful<Div>| b.flex_1().justify_center().opacity(1.);
        Some(
            self.panel(272.)
                .text_center()
                .child(
                    row().justify_center().mb(px(12.)).child(
                        row()
                            .size(px(48.))
                            .justify_center()
                            .rounded(px(12.))
                            .bg(rgb(0x3f8cf4))
                            .child(mark(SYMBOL, 30.)),
                    ),
                )
                .child(strong().line_height(px(17.)).child(t().auth_title.as_str()))
                .child(
                    div()
                        .mt(px(7.))
                        .mb(px(6.))
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(if auth.wrong { rgb(0xd0342c) } else { c.muted })
                        .child(if auth.wrong { &t().wrong } else { &t().auth_text }.as_str()),
                )
                .child(field(0, &t().auth_user))
                .child(field(1, &t().password))
                .child(
                    row()
                        .mt(px(15.))
                        .gap(px(8.))
                        .when(auth.checking, |d| d.opacity(0.5))
                        .child(
                            wide(self.pill("refuse", &ui().net_cancel, false))
                                .on_click(cx.listener(|s, _, _, cx| s.refuse(cx))),
                        )
                        .child(
                            wide(self.pill("modify", &t().modify, true))
                                .on_click(cx.listener(|s, _, _, cx| s.allow(cx))),
                        ),
                ),
        )
    }
    /// Sheets cover the whole window, like the modal sheets of macOS.
    pub(super) fn users_overlay(&self, cx: &Context<Self>) -> Option<Div> {
        let shade = |top: Div| {
            div()
                .absolute()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(17.))
                .bg(rgba(0x00000033))
                .occlude()
                .child(top)
        };
        let sheet = self.sheet_view(cx).map(shade);
        let auth = self.auth_view(cx).map(shade);
        (sheet.is_some() || auth.is_some())
            .then(|| div().absolute().size_full().children(sheet).children(auth))
    }
}
fn unusable(password: &Field, again: &Field) -> Option<&'static String> {
    if password.is_empty() {
        Some(&t().weak)
    } else if password.as_str() != again.as_str() {
        Some(&t().mismatch)
    } else {
        None
    }
}
