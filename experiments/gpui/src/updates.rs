//! The desktop never parses terminal prompts. The package helper owns APT and rollback.
use super::*;
use std::{io::Write, process::Stdio};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Job {
    Read,
    Check,
    Stable,
    Development,
    Install,
    Extra,
    Restore,
}
use Job::*;
impl Job {
    fn changes_packages(self) -> bool {
        matches!(self, Install | Extra | Restore)
    }
    fn flag(self) -> &'static str {
        match self {
            Read => "--status",
            Check => "--refresh",
            Stable => "--stable",
            Development => "--development",
            Install => "--install",
            Extra => "--with-dependencies",
            Restore => "--restore",
        }
    }
}
#[derive(Default)]
struct Report {
    installed: String,
    next: String,
    previous: String,
    development: bool,
    notes: String,
}
impl Report {
    fn parse(text: &str, es: bool) -> Option<Self> {
        let mut lines = text.lines();
        let development = match lines.next()? {
            "stable" => false,
            "development" => true,
            _ => return None,
        };
        let installed = lines.next()?.to_string();
        if installed.is_empty() {
            return None;
        }
        let next = lines.next()?.to_string();
        let previous = lines.next()?.to_string();
        let english = lines.next()?;
        let notes = lines
            .next()
            .filter(|s| es && !s.is_empty())
            .unwrap_or(english)
            .to_string();
        Some(Self {
            installed,
            next,
            previous,
            development,
            notes,
        })
    }
}
enum Failure {
    Password,
    Busy,
    Dependencies,
    Other,
}
fn run(job: Job, version: String, mut secret: Vec<u8>) -> Result<Report, Failure> {
    let mut cmd = if job == Read {
        Command::new(UPDATER)
    } else {
        let mut sudo = Command::new("/usr/bin/sudo");
        if secret.is_empty() {
            sudo.arg("-n");
        } else {
            sudo.args(["-k", "-S", "-p", ""]);
        }
        sudo.args(["--", UPDATER]);
        sudo
    };
    cmd.arg(job.flag());
    if job.changes_packages() {
        cmd.arg(version);
    }
    let child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .stdin(Stdio::piped())
        .spawn();
    let input = child.as_ref().is_ok() && !secret.is_empty();
    let mut child = child.map_err(|_| {
        secret.fill(0);
        Failure::Other
    })?;
    if let Some(mut stdin) = child.stdin.take()
        && input
    {
        let _ = stdin
            .write_all(&secret)
            .and_then(|_| stdin.write_all(b"\n"));
    }
    secret.fill(0);
    let out = child.wait_with_output().map_err(|_| Failure::Other)?;
    match out.status.code() {
        Some(0) => Report::parse(
            &String::from_utf8_lossy(&out.stdout),
            locale::language() == "es",
        )
        .ok_or(Failure::Other),
        Some(1) if job != Read => Err(Failure::Password),
        Some(10) => Err(Failure::Busy),
        Some(11) => Err(Failure::Dependencies),
        _ => Err(Failure::Other),
    }
}
pub(super) struct State {
    pub(super) available: bool,
    report: Report,
    busy: Option<Job>,
    confirm: Option<Job>,
    auth: Option<Job>,
    password: Vec<u8>,
    message: Option<&'static str>,
    fresh: bool,
    show_ids: bool,
}
impl Default for State {
    fn default() -> Self {
        Self {
            available: std::path::Path::new(UPDATER).is_file(),
            report: Report::default(),
            busy: None,
            confirm: None,
            auth: None,
            password: Vec::new(),
            message: None,
            fresh: false,
            show_ids: false,
        }
    }
}
impl State {
    pub(super) fn cancel(&mut self) {
        self.confirm = None;
        self.auth = None;
        self.password.fill(0);
        self.password.clear();
    }
}
impl Drop for State {
    fn drop(&mut self) {
        self.cancel()
    }
}
// Keep APT identifiers intact for transactions and diagnostics.
fn build_time(version: &str) -> Option<chrono::NaiveDateTime> {
    let (_, build) = version
        .split_once("+git")
        .or_else(|| version.split_once(".git"))?;
    let (stamp, revision) = build.split_once('.')?;
    if stamp.len() != 12 || revision.len() < 7 || !revision.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    chrono::NaiveDateTime::parse_from_str(stamp, "%Y%m%d%H%M").ok()
}

fn version_label(version: &str, ids: bool) -> String {
    use chrono::Datelike;
    let Some(time) = build_time(version).filter(|_| !ids) else {
        return version.to_owned();
    };
    let t = ui();
    let date = t
        .date_format
        .replace("{month}", &t.short_months[time.month0() as usize])
        .replace("{day}", &time.day().to_string());
    format!("{date} {} · {} UTC", time.year(), time.format("%H:%M"))
}

impl Settings {
    pub(super) fn read_updates(&mut self, cx: &mut Context<Self>) {
        self.start_update(Read, cx)
    }
    fn start_update(&mut self, job: Job, cx: &mut Context<Self>) {
        let u = &mut self.updates;
        if u.busy.is_some() || !u.available {
            return;
        }
        let version = if job == Restore {
            &u.report.previous
        } else {
            &u.report.next
        }
        .clone();
        let password = std::mem::take(&mut u.password);
        u.cancel();
        u.busy = Some(job);
        u.message = None;
        u.fresh = false;
        cx.notify();
        cx.spawn(async move |view, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { run(job, version, password) })
                .await;
            let _ = view.update(cx, |s, cx| {
                let u = &mut s.updates;
                u.busy = None;
                let t = ui();
                match result {
                    Ok(report) => {
                        u.report = report;
                        u.fresh = job != Read;
                        if job.changes_packages() {
                            u.message = Some(&t.update_done)
                        }
                    }
                    Err(Failure::Password) if s.page == Self::update_page() => {
                        u.password = Vec::with_capacity(512);
                        u.auth = Some(job);
                    }
                    Err(Failure::Dependencies) if s.page == Self::update_page() => {
                        u.confirm = Some(Extra)
                    }
                    Err(Failure::Busy) => u.message = Some(&t.update_busy),
                    _ => u.message = Some(&t.update_error),
                }
                cx.notify()
            });
        })
        .detach();
    }
    pub(super) fn update_key(&mut self, k: &Keystroke, cx: &mut Context<Self>) -> bool {
        let Some(job) = self.updates.auth else {
            return false;
        };
        let pass = &mut self.updates.password;
        match k.key.as_str() {
            "escape" => self.updates.cancel(),
            "enter" if !pass.is_empty() => self.start_update(job, cx),
            "backspace" => {
                if let Ok(s) = std::str::from_utf8(pass)
                    && let Some((n, _)) = s.char_indices().next_back()
                {
                    pass[n..].fill(0);
                    pass.truncate(n)
                }
            }
            _ if !k.modifiers.platform && !k.modifiers.control => {
                let ch = if k.key == "space" {
                    " "
                } else {
                    k.key_char.as_deref().unwrap_or("")
                };
                if !ch.chars().any(char::is_control) && pass.len() + ch.len() <= 512 {
                    pass.extend_from_slice(ch.as_bytes())
                }
            }
            _ => {}
        }
        cx.notify();
        true
    }
    pub(super) fn update_view(&self, cx: &mut Context<Self>) -> Div {
        let u = &self.updates;
        let r = &u.report;
        let t = ui();
        let c = &self.colors;
        let button = |id: &'static str, label: String, primary: bool, job: Option<Job>| {
            div()
                .id(id)
                .rounded(px(9.))
                .px(px(12.))
                .py(px(6.))
                .bg(if primary { c.accent } else { c.selection })
                .text_color(if primary { white() } else { c.ink.into() })
                .child(label)
                .cursor_pointer()
                .on_click(cx.listener(move |s, _, _, cx| {
                    if s.updates.busy.is_some() {
                        return;
                    }
                    match job {
                        None => s.updates.cancel(),
                        Some(j) if j.changes_packages() && s.updates.confirm != Some(j) => {
                            s.updates.confirm = Some(j)
                        }
                        Some(j) => s.start_update(j, cx),
                    }
                    cx.notify()
                }))
        };
        let mut body = div().w_full().flex().flex_col().gap(px(12.));
        let mut card = self
            .group()
            .py(px(14.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                row()
                    .justify_between()
                    .child(strong().child("Luma Desktop"))
                    .child(div().text_color(c.muted).child(format!(
                        "{}  {}",
                        t.update_installed,
                        version_label(&r.installed, u.show_ids)
                    ))),
            );
        let actions = || row().gap(px(8.)).justify_end();
        if let Some(job) = u.busy {
            return body.child(card.child(if job.changes_packages() {
                t.update_working.as_str()
            } else {
                t.loading.as_str()
            }));
        }
        if u.auth.is_some() {
            return body.child(
                card.child(t.update_auth.as_str())
                    .child(
                        div().rounded(px(8.)).bg(c.paper).p(px(8.)).child(
                            "•".repeat(
                                std::str::from_utf8(&u.password)
                                    .unwrap_or("")
                                    .chars()
                                    .count(),
                            ),
                        ),
                    )
                    .child(actions().child(button("cancel", t.net_cancel.clone(), false, None))),
            );
        }
        if let Some(job) = u.confirm {
            let target = if job == Restore {
                format!(
                    "{}  {}",
                    t.update_back,
                    version_label(&r.previous, u.show_ids)
                )
            } else {
                format!(
                    "{}  {}",
                    t.update_install,
                    version_label(&r.next, u.show_ids)
                )
            };
            return body.child(
                card.child(target)
                    .child(if job == Extra {
                        t.update_extra.as_str()
                    } else {
                        t.update_detail.as_str()
                    })
                    .child(
                        actions()
                            .child(button("cancel", t.net_cancel.clone(), false, None))
                            .child(button("confirm", t.update_confirm.clone(), true, Some(job))),
                    ),
            );
        }
        if let Some(message) = u.message {
            card = card.child(message)
        }
        let status = if !r.next.is_empty() {
            format!("{}  {}", t.update_ready, version_label(&r.next, u.show_ids))
        } else if u.fresh {
            t.update_current.clone()
        } else {
            t.update_cached.clone()
        };
        card = card.child(row().justify_between().child(status).child(button(
            "check",
            t.update_check.clone(),
            false,
            Some(Check),
        )));
        if !r.notes.is_empty() {
            card = card.child(strong().child(t.update_notes.as_str()));
            for line in r.notes.split(" | ") {
                card = card.child(div().w_full().text_color(c.muted).child(line.to_owned()));
            }
        }
        if !r.next.is_empty() {
            card = card.child(actions().child(button(
                "install",
                t.update_install.clone(),
                true,
                Some(Install),
            )))
        }
        body = body.child(card);
        let channel = self
            .group()
            .py(px(12.))
            .child(
                row()
                    .justify_between()
                    .child(t.update_channel.as_str())
                    .child(
                        actions()
                            .child(button(
                                "stable",
                                "Stable".into(),
                                !r.development,
                                Some(Stable),
                            ))
                            .child(button(
                                "dev",
                                "Development".into(),
                                r.development,
                                Some(Development),
                            )),
                    ),
            )
            .when(r.development, |d| {
                d.child(
                    div()
                        .mt(px(8.))
                        .text_color(c.muted)
                        .child(t.update_warning.as_str()),
                )
            });
        body = body.child(channel);
        if !r.previous.is_empty() {
            body = body.child(
                self.group().py(px(12.)).child(
                    row()
                        .justify_between()
                        .child(version_label(&r.previous, u.show_ids))
                        .child(button("back", t.update_back.clone(), false, Some(Restore))),
                ),
            )
        }
        body.child(
            row().justify_end().child(
                div()
                    .id("update-ids")
                    .cursor_pointer()
                    .py(px(4.))
                    .text_color(c.ink)
                    .child(format!(
                        "{} {}",
                        if u.show_ids { "✓" } else { "+" },
                        t.update_ids
                    ))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.updates.show_ids = !s.updates.show_ids;
                        cx.notify();
                    })),
            ),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn build_dates() {
        for separator in ["+git", ".git"] {
            let raw = format!("0.1.0{separator}202701020632.0b798ed");
            assert_eq!(build_time(&raw).unwrap().to_string(), "2027-01-02 06:32:00");
            assert_eq!(version_label(&raw, true), raw);
        }
        for raw in [
            "",
            "1.0",
            "1+git202702300632.abcdef0",
            "1+git202701020632.x",
        ] {
            assert_eq!(version_label(raw, false), raw);
        }
    }
    #[::core::prelude::v1::test]
    fn reports() {
        let raw = "development\n1\n2\n0\nChanges\nCambios\n";
        assert_eq!(Report::parse(raw, true).unwrap().notes, "Cambios");
        assert_eq!(Report::parse(raw, false).unwrap().notes, "Changes");
        assert!(Report::parse("other\n1", false).is_none());
        assert!(
            Report::parse("stable\n1\n\n\n\n\n", false)
                .unwrap()
                .next
                .is_empty()
        );
    }
}
