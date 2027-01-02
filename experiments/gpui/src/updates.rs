//! The desktop never parses terminal prompts. The package helper owns APT and rollback.
use super::*;
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdout, Stdio},
};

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
    Download,
    Other,
}
/// How much of the job is done, and whether it already installs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Progress {
    percent: u8,
    installing: bool,
}
impl Progress {
    fn parse(line: &str) -> Option<Self> {
        let (percent, stage) = line.strip_prefix("progress ")?.split_once(' ')?;
        Some(Self {
            percent: percent.parse::<u8>().ok()?.min(100),
            installing: stage == "install",
        })
    }
}
/// A helper at work. Each step waits off the render thread for the next line that matters.
struct Running {
    job: Job,
    child: Child,
    out: BufReader<ChildStdout>,
    text: String,
}
enum Step {
    At(Progress, Running),
    End(Result<Report, Failure>),
}
impl Running {
    fn step(mut self) -> Step {
        loop {
            let mut line = String::new();
            match self.out.read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => match Progress::parse(line.trim_end()) {
                    Some(at) => return Step::At(at, self),
                    None => self.text.push_str(&line),
                },
            }
        }
        Step::End(self.finish())
    }
    fn finish(mut self) -> Result<Report, Failure> {
        let status = self.child.wait().map_err(|_| Failure::Other)?;
        match status.code() {
            Some(0) => Report::parse(&self.text, locale::language() == "es").ok_or(Failure::Other),
            Some(1) if self.job != Read => Err(Failure::Password),
            Some(10) => Err(Failure::Busy),
            Some(11) => Err(Failure::Dependencies),
            Some(12) => Err(Failure::Download),
            _ => Err(Failure::Other),
        }
    }
}
/// Open the new desktop. Only a live drive can log in again by itself, so anywhere else this
/// returns to the login screen.
fn restart() {
    let restarted = Command::new("/usr/bin/sudo")
        .args(["-n", "--", UPDATER, "--restart"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !restarted {
        about::Power::LogOut.run();
    }
}
fn run(job: Job, version: String, mut secret: Vec<u8>) -> Result<Running, Failure> {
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
        cmd.args([version.as_str(), "--progress"]);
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
    let out = BufReader::new(child.stdout.take().ok_or(Failure::Other)?);
    Ok(Running {
        job,
        child,
        out,
        text: String::new(),
    })
}
pub(super) struct State {
    pub(super) available: bool,
    report: Report,
    busy: Option<Job>,
    confirm: Option<Job>,
    auth: Option<Job>,
    password: Vec<u8>,
    progress: Option<Progress>,
    /// A change finished and the desktop still runs the version before it.
    restart: bool,
    message: Option<&'static str>,
    fresh: bool,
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
            progress: None,
            restart: false,
            message: None,
            fresh: false,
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
// The package helper still receives the exact identifier for install and rollback.
fn version_label(raw: &str) -> String {
    let Some((base, build)) = raw.split_once("+git").or_else(|| raw.split_once(".git")) else {
        return raw.to_owned();
    };
    let series = base.strip_suffix(".0").unwrap_or(base);
    let (stamp, suffix) = build.split_once('.').unwrap_or((build, ""));
    let alpha = match stamp {
        "202701020506" => Some("1"),
        "202701020611" => Some("2"),
        "202701020632" => Some("3"),
        _ => suffix.strip_prefix("alpha"),
    };
    if let Some(n) = alpha.and_then(|n| n.parse::<u32>().ok()).filter(|n| *n > 0) {
        return format!("{series} Alpha {n}");
    }
    match chrono::NaiveDateTime::parse_from_str(stamp, "%Y%m%d%H%M") {
        Ok(date) => format!("{series} · {}", date.format("%Y-%m-%d %H:%M UTC")),
        Err(_) => series.to_owned(),
    }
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
        u.progress = None;
        u.fresh = false;
        cx.notify();
        cx.spawn(async move |view, cx| {
            let work = cx.background_executor().clone();
            let mut step = work
                .spawn(async move {
                    match run(job, version, password) {
                        Ok(running) => running.step(),
                        Err(failure) => Step::End(Err(failure)),
                    }
                })
                .await;
            let result = loop {
                match step {
                    Step::End(result) => break result,
                    Step::At(at, running) => {
                        let _ = view.update(cx, |s, cx| {
                            s.updates.progress = Some(at);
                            cx.notify()
                        });
                        step = work.spawn(async move { running.step() }).await;
                    }
                }
            };
            let _ = view.update(cx, |s, cx| {
                let u = &mut s.updates;
                u.busy = None;
                let t = ui();
                match result {
                    Ok(report) => {
                        u.report = report;
                        u.fresh = job != Read;
                        if job.changes_packages() {
                            u.message = Some(&t.update_done);
                            u.restart = true;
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
                    Err(Failure::Download) => u.message = Some(&t.update_error),
                    _ => u.message = Some(&t.update_failed),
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
                        version_label(&r.installed)
                    ))),
            );
        let actions = || row().gap(px(8.)).justify_end();
        if let Some(job) = u.busy {
            if !job.changes_packages() {
                return body.child(card.child(t.loading.as_str()));
            }
            let at = u.progress.unwrap_or(Progress {
                percent: 0,
                installing: job == Restore,
            });
            let stage = if at.installing {
                &t.update_working
            } else {
                &t.update_downloading
            };
            return body.child(
                card.child(
                    row()
                        .justify_between()
                        .child(stage.as_str())
                        .child(div().text_color(c.muted).child(format!("{} %", at.percent))),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(6.))
                        .rounded_full()
                        .bg(c.selection)
                        .child(
                            div()
                                .h_full()
                                .w(relative(f32::from(at.percent) / 100.))
                                .rounded_full()
                                .bg(c.accent),
                        ),
                ),
            );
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
                format!("{}  {}", t.update_back, version_label(&r.previous))
            } else {
                format!("{}  {}", t.update_install, version_label(&r.next))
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
        let status = if !r.next.is_empty() {
            format!("{}  {}", t.update_ready, version_label(&r.next))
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
        // Beside the button. Long notes can push the top of the card out of view.
        if let Some(message) = u.message {
            card = card.child(strong().child(message))
        }
        if u.restart {
            card = card.child(
                actions().child(
                    div()
                        .id("restart")
                        .rounded(px(9.))
                        .px(px(12.))
                        .py(px(6.))
                        .bg(c.accent)
                        .text_color(white())
                        .cursor_pointer()
                        .child(t.update_restart.as_str())
                        .on_click(cx.listener(|_, _, _, cx| {
                            cx.background_executor().spawn(async { restart() }).detach()
                        })),
                ),
            )
        } else if !r.next.is_empty() {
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
                        .child(version_label(&r.previous))
                        .child(button("back", t.update_back.clone(), false, Some(Restore))),
                ),
            )
        }
        body
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn alpha_labels() {
        assert_eq!(
            version_label("0.1.0+git202701020632.0b798ed"),
            "0.1 Alpha 3"
        );
        assert_eq!(version_label("0.1.0.git202701020718.alpha4"), "0.1 Alpha 4");
        assert_eq!(
            version_label("0.1.0+git202701030812.alpha12"),
            "0.1 Alpha 12"
        );
        assert_eq!(
            version_label("0.1.0+git202701010001.abcdef0"),
            "0.1 · 2027-01-01 00:01 UTC"
        );
        assert_eq!(version_label("1.0"), "1.0");
        assert_eq!(version_label(""), "");
    }
    #[::core::prelude::v1::test]
    fn progress_lines() {
        let at = |percent, installing| {
            Some(Progress {
                percent,
                installing,
            })
        };
        assert_eq!(Progress::parse("progress 7 download"), at(7, false));
        assert_eq!(Progress::parse("progress 100 install"), at(100, true));
        assert_eq!(Progress::parse("development"), None);
        assert_eq!(Progress::parse("progress x install"), None);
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
