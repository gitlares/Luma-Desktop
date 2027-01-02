//! Changes to accounts, and the password prompt that authorizes them. Everything here runs
//! on demand and ends with the change. Passwords travel through pipes and local sockets,
//! never through arguments, the environment, files or logs.
use crate::{
    accounts,
    field::{Secret, wipe},
    notifications::bus::Slot,
};
use std::{
    collections::HashMap,
    ffi::{CStr, CString, c_char, c_int, c_ulong, c_void},
    io::{self, BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    process::{Command, Stdio},
    sync::Arc,
    time::Duration,
};
use zbus::{Connection, OwnedVariant, Proxy, fdo, proxy::MethodFlags, wire::OwnedObjectPath};

pub enum Change {
    Create {
        name: String,
        full: String,
        admin: bool,
        password: Secret,
        hint: String,
    },
    /// An administrator sets the password of somebody else.
    Reset {
        uid: u32,
        password: Secret,
        hint: String,
    },
    /// People change their own password with the one they have.
    Own {
        old: Secret,
        new: Secret,
        hint: String,
    },
    /// The visible name. The account name, its number and its folder stay.
    Rename {
        uid: u32,
        full: String,
    },
    Admin {
        uid: u32,
        on: bool,
    },
    Delete {
        uid: u32,
        files: bool,
    },
    Photo {
        uid: u32,
        file: PathBuf,
    },
    Autologin(Option<String>),
}
#[derive(Debug, PartialEq)]
pub enum Failure {
    Cancelled,
    Exists,
    WrongPassword,
    WeakPassword,
    LastAdmin,
    LoggedIn,
    Other,
}
/// A question from polkit. The reply says whether someone was authenticated.
pub struct Ask {
    pub users: Vec<String>,
    pub cookie: String,
    pub reply: Arc<Slot<bool>>,
}
pub type Inbox = Arc<Slot<Ask>>;

struct Agent(Inbox);
#[zbus::interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl Agent {
    #[allow(clippy::too_many_arguments)]
    async fn begin_authentication(
        &self,
        _action_id: &str,
        _message: &str,
        _icon_name: &str,
        _details: HashMap<String, String>,
        cookie: &str,
        identities: Vec<(String, HashMap<String, OwnedVariant>)>,
    ) -> fdo::Result<()> {
        let all = accounts::list();
        let users: Vec<_> = identities
            .iter()
            .filter(|(kind, _)| kind == "unix-user")
            .filter_map(|(_, details)| u32::try_from(details.get("uid")?).ok())
            .filter_map(|uid| all.iter().find(|a| a.uid == uid))
            .map(|a| a.name.clone())
            .collect();
        let reply = Slot::new();
        self.0.send(Ask {
            users,
            cookie: cookie.into(),
            reply: reply.clone(),
        })?;
        if reply.take().await {
            Ok(())
        } else {
            Err(fdo::Error::AuthFailed("Cancelled".into()))
        }
    }
    fn cancel_authentication(&self, _cookie: &str) {}
}

/// Check a password through polkit's own helper, which runs PAM and tells polkit the result.
pub fn authenticate(user: &str, cookie: &str, secret: &Secret) -> io::Result<bool> {
    let stream = UnixStream::connect("/run/polkit/agent-helper.socket")?;
    stream.set_read_timeout(Some(Duration::from_secs(60)))?;
    converse(
        BufReader::new(stream.try_clone()?),
        stream,
        user,
        cookie,
        secret,
    )
}
fn converse(
    mut from: impl BufRead,
    mut to: impl Write,
    user: &str,
    cookie: &str,
    secret: &Secret,
) -> io::Result<bool> {
    if user.contains('\n') || cookie.contains('\n') {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    to.write_all(format!("{user}\n{cookie}\n").as_bytes())?;
    let (mut line, mut answered) = (String::new(), false);
    loop {
        line.clear();
        if from.read_line(&mut line)? == 0 {
            return Ok(false);
        }
        match line.split_whitespace().next() {
            Some("SUCCESS") => return Ok(true),
            Some("PAM_TEXT_INFO" | "PAM_ERROR_MSG") => (),
            // A second question would need another answer than the password.
            Some("PAM_PROMPT_ECHO_OFF") if !answered => {
                answered = true;
                send(&mut to, &[secret])?;
            }
            _ => return Ok(false),
        }
    }
}
/// One line for each secret, in a single write.
fn send(to: &mut impl Write, secrets: &[&Secret]) -> io::Result<()> {
    let mut lines = Vec::with_capacity(secrets.iter().map(|s| s.as_str().len() + 1).sum());
    for s in secrets {
        lines.extend_from_slice(s.as_str().as_bytes());
        lines.push(b'\n');
    }
    let sent = to.write_all(&lines).and_then(|()| to.flush());
    wipe(&mut lines);
    sent
}

/// The system's `passwd` applies its own rules. In the C locale the second question shows
/// that the current password was right.
fn own_password(old: &Secret, new: &Secret) -> Result<(), Failure> {
    let mut child = Command::new("/usr/bin/passwd")
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| Failure::Other)?;
    // It may stop before reading everything.
    let _ = send(&mut child.stdin.take().unwrap(), &[old, new, new]);
    let out = child.wait_with_output().map_err(|_| Failure::Other)?;
    match out.status.success() {
        true => Ok(()),
        false => Err(
            if String::from_utf8_lossy(&out.stderr).contains("New password:") {
                Failure::WeakPassword
            } else {
                Failure::WrongPassword
            },
        ),
    }
}

/// Hash with the system's default method. AccountsService accepts only hashes. Loaded on
/// demand, so the panel and the other windows do not carry the library.
fn hash(secret: &Secret) -> Option<String> {
    unsafe extern "C" {
        fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
        fn free(pointer: *mut c_void);
    }
    type Salt = unsafe extern "C" fn(*const c_char, c_ulong, *const c_char, c_int) -> *mut c_char;
    type Crypt =
        unsafe extern "C" fn(*const c_char, *const c_char, *mut *mut c_void, *mut c_int) -> *mut c_char;
    let phrase = CString::new(secret.as_str()).ok()?;
    // SAFETY: both functions have had these signatures since libxcrypt 4.0. The salt is a new
    // allocation, and the hash points into `data`, copied before it is freed.
    let result = unsafe {
        let library = dlopen(c"libcrypt.so.1".as_ptr(), 2);
        if library.is_null() {
            return None;
        }
        let salt = dlsym(library, c"crypt_gensalt_ra".as_ptr());
        let crypt = dlsym(library, c"crypt_ra".as_ptr());
        if salt.is_null() || crypt.is_null() {
            return None;
        }
        let salt: Salt = std::mem::transmute(salt);
        let crypt: Crypt = std::mem::transmute(crypt);
        let setting = salt(std::ptr::null(), 0, std::ptr::null(), 0);
        if setting.is_null() {
            return None;
        }
        let (mut data, mut size) = (std::ptr::null_mut(), 0);
        let out = crypt(phrase.as_ptr(), setting, &mut data, &mut size);
        let text = (!out.is_null()).then(|| CStr::from_ptr(out).to_string_lossy().into_owned());
        free(setting.cast());
        if !data.is_null() {
            std::slice::from_raw_parts_mut(data.cast::<u8>(), size as usize).fill(0);
            free(data);
        }
        text
    };
    wipe(&mut phrase.into_bytes());
    result.filter(|h| h.starts_with('$'))
}

const ACCOUNTS: &str = "org.freedesktop.Accounts";
async fn user(bus: &Connection, uid: u32) -> zbus::Result<Proxy<'static>> {
    let manager = Proxy::new(bus, ACCOUNTS, "/org/freedesktop/Accounts", ACCOUNTS).await?;
    let path: OwnedObjectPath = manager.call("FindUserById", &(uid as i64)).await?;
    Proxy::new_owned(
        bus.clone(),
        ACCOUNTS.to_owned(),
        path,
        "org.freedesktop.Accounts.User".to_owned(),
    )
    .await
}
fn explain(e: zbus::Error) -> Failure {
    if let zbus::Error::MethodError(name, ..) = &e {
        let name = name.as_str();
        if name.ends_with("PermissionDenied")
            || name.ends_with("AccessDenied")
            || name.ends_with("InteractiveAuthorizationRequired")
        {
            return Failure::Cancelled;
        }
        if name.ends_with("UserExists") {
            return Failure::Exists;
        }
    }
    eprintln!("Luma: account change failed: {e}");
    Failure::Other
}
/// polkit identifies this process by its number and start time.
fn subject() -> Option<(&'static str, HashMap<&'static str, OwnedVariant>)> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    let start: u64 = stat.rsplit_once(')')?.1.split_whitespace().nth(19)?.parse().ok()?;
    Some((
        "unix-process",
        HashMap::from([
            ("pid", OwnedVariant::from(std::process::id())),
            ("start-time", OwnedVariant::from(start)),
            ("uid", OwnedVariant::from(accounts::me() as i32)),
        ]),
    ))
}

/// AccountsService asks for a password only if the caller says that someone can answer.
trait Interactive {
    async fn ask<B, R>(&self, method: &str, body: &B) -> zbus::Result<R>
    where
        B: serde::Serialize + zbus::wire::DynamicType,
        R: for<'d> zbus::wire::DynamicDeserialize<'d>;
}
impl Interactive for Proxy<'_> {
    async fn ask<B, R>(&self, method: &str, body: &B) -> zbus::Result<R>
    where
        B: serde::Serialize + zbus::wire::DynamicType,
        R: for<'d> zbus::wire::DynamicDeserialize<'d>,
    {
        self.call_with_flags(method, MethodFlags::ALLOW_INTERACTIVE_AUTH, body)
            .await?
            .ok_or(zbus::Error::InvalidReply)
    }
}

/// Blocks until the change ends. Ubuntu's policy lets one password cover the changes that this
/// window makes in the next five minutes. Other programs have to ask again. Call from a background task.
pub fn apply(change: Change, inbox: Inbox) -> Result<(), Failure> {
    if let Change::Own { old, new, .. } = &change {
        own_password(old, new)?;
        // The password is already in use, so a hint that fails is not an error.
        let _ = zbus::block_on(run(change, inbox));
        return Ok(());
    }
    zbus::block_on(run(change, inbox))
}
async fn run(change: Change, inbox: Inbox) -> Result<(), Failure> {
    const AGENT: &str = "/org/luma/Settings/Agent";
    let bus = zbus::connection::Builder::system()
        .serve_at(AGENT, Agent(inbox))
        .build()
        .await
        .map_err(explain)?;
    let polkit = Proxy::new(
        &bus,
        "org.freedesktop.PolicyKit1",
        "/org/freedesktop/PolicyKit1/Authority",
        "org.freedesktop.PolicyKit1.Authority",
    )
    .await
    .map_err(explain)?;
    let who = subject().ok_or(Failure::Other)?;
    let locale = std::env::var("LANG").unwrap_or_else(|_| "C".into());
    let _: () = polkit
        .call("RegisterAuthenticationAgent", &(&who, locale, AGENT))
        .await
        .map_err(explain)?;
    let result = perform(&bus, &polkit, change).await;
    let _: zbus::Result<()> = polkit.call("UnregisterAuthenticationAgent", &(&who, AGENT)).await;
    // A question without an answer would keep the connection open.
    let _ = bus.close().await;
    result
}
async fn perform(bus: &Connection, polkit: &Proxy<'_>, change: Change) -> Result<(), Failure> {
    let manager = Proxy::new(bus, ACCOUNTS, "/org/freedesktop/Accounts", ACCOUNTS)
        .await
        .map_err(explain)?;
    match change {
        Change::Create {
            name,
            full,
            admin,
            password,
            hint,
        } => {
            let secret = hash(&password).ok_or(Failure::Other)?;
            drop(password);
            let _: OwnedObjectPath = manager.ask("CreateUser", &(&name, &full, admin as i32))
                .await
                .map_err(explain)?;
            let uid = accounts::list()
                .iter()
                .find(|a| a.name == name)
                .map(|a| a.uid)
                .ok_or(Failure::Other)?;
            let set: zbus::Result<()> = async {
                user(bus, uid).await?.ask("SetPassword", &(secret, hint)).await
            }
            .await;
            if let Err(e) = set {
                // Never leave half an account behind. This one has existed for an instant.
                let _: zbus::Result<()> = manager.ask("DeleteUser", &(uid as i64, true)).await;
                return Err(explain(e));
            }
        }
        Change::Reset {
            uid,
            password,
            hint,
        } => {
            let secret = hash(&password).ok_or(Failure::Other)?;
            drop(password);
            let _: () = user(bus, uid)
                .await
                .map_err(explain)?.ask("SetPassword", &(secret, hint))
                .await
                .map_err(explain)?;
        }
        Change::Own { hint, .. } => {
            // Replace it even when empty. The old one would only confuse.
            let _: () = user(bus, accounts::me())
                .await
                .map_err(explain)?.ask("SetPasswordHint", &hint)
                .await
                .map_err(explain)?;
        }
        Change::Rename { uid, full } => {
            let _: () = user(bus, uid)
                .await
                .map_err(explain)?
                .ask("SetRealName", &full)
                .await
                .map_err(explain)?;
        }
        Change::Admin { uid, on } => {
            if !on && accounts::last_admin(&accounts::list(), uid) {
                return Err(Failure::LastAdmin);
            }
            let _: () = user(bus, uid)
                .await
                .map_err(explain)?.ask("SetAccountType", &(on as i32))
                .await
                .map_err(explain)?;
        }
        Change::Delete { uid, files } => {
            let all = accounts::list();
            if uid == accounts::me() || accounts::last_admin(&all, uid) {
                return Err(Failure::LastAdmin);
            }
            // The programs of a deleted user would keep running, and a new account could get
            // the same number. The system keeps this folder for as long as someone is logged in.
            if std::path::Path::new(&format!("/run/user/{uid}")).exists() {
                return Err(Failure::LoggedIn);
            }
            let _: () = manager.ask("DeleteUser", &(uid as i64, files))
                .await
                .map_err(explain)?;
            let name = all.into_iter().find(|a| a.uid == uid).map(|a| a.name);
            if name.is_some() && accounts::autologin() == name {
                autologin(bus, polkit, None).await?;
            }
        }
        Change::Photo { uid, file } => {
            let _: () = user(bus, uid)
                .await
                .map_err(explain)?.ask("SetIconFile", &file.to_str().unwrap_or_default())
                .await
                .map_err(explain)?;
        }
        Change::Autologin(name) => autologin(bus, polkit, name).await?,
    }
    Ok(())
}
/// A root service writes the choice. Its instance is the account, or "-" for none.
async fn autologin(
    bus: &Connection,
    polkit: &Proxy<'_>,
    name: Option<String>,
) -> Result<(), Failure> {
    let instance = name.as_deref().unwrap_or("-");
    if name.is_some() && !accounts::list().iter().any(|a| a.name == instance) {
        return Err(Failure::Other);
    }
    // systemd waits only 25 seconds for an answer, too little to type a password twice. Ask
    // first, without a limit. systemd then finds the answer.
    let (allowed, _, _): (bool, bool, HashMap<String, String>) = polkit
        .call(
            "CheckAuthorization",
            &(
                subject().ok_or(Failure::Other)?,
                "org.freedesktop.systemd1.manage-units",
                HashMap::<&str, &str>::new(),
                1u32,
                "",
            ),
        )
        .await
        .map_err(explain)?;
    if !allowed {
        return Err(Failure::Cancelled);
    }
    let manager = Proxy::new(
        bus,
        "org.freedesktop.systemd1",
        "/org/freedesktop/systemd1",
        "org.freedesktop.systemd1.Manager",
    )
    .await
    .map_err(explain)?;
    let _: Option<OwnedObjectPath> = manager
        .call_with_flags(
            "StartUnit",
            MethodFlags::ALLOW_INTERACTIVE_AUTH,
            &(format!("luma-autologin@{instance}.service"), "replace"),
        )
        .await
        .map_err(explain)?;
    for _ in 0..50 {
        if accounts::autologin() == name {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(Failure::Other)
}

/// The reminder someone wrote for their password.
pub fn hint(uid: u32) -> Option<String> {
    zbus::block_on(async {
        let bus = zbus::connection::Builder::system().build().await?;
        user(&bus, uid).await?.get_property::<String>("PasswordHint").await
    })
    .ok()
    .filter(|h| !h.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn secret(text: &str) -> Secret {
        let mut f = crate::field::Field::new(true);
        f.insert(text);
        f.take()
    }
    fn talk(script: &str) -> (bool, String) {
        let mut sent = Vec::new();
        let ok = converse(script.as_bytes(), &mut sent, "ana", "c-1", &secret("pässword")).unwrap();
        (ok, String::from_utf8(sent).unwrap())
    }
    #[test]
    fn polkit_helper_conversation() {
        let (ok, sent) = talk("PAM_PROMPT_ECHO_OFF Password: \nSUCCESS\n");
        assert!(ok);
        assert_eq!(sent, "ana\nc-1\npässword\n");
        assert!(!talk("PAM_PROMPT_ECHO_OFF Password: \nFAILURE\n").0);
        let (ok, sent) = talk("PAM_PROMPT_ECHO_OFF Password: \nPAM_PROMPT_ECHO_OFF New: \nSUCCESS\n");
        assert!(!ok && sent.matches("pässword").count() == 1);
        assert_eq!(talk("SUCCESS\n").1, "ana\nc-1\n");
        assert!(!talk("").0);
        assert!(converse(&b""[..], Vec::new(), "a\nb", "c", &secret("x")).is_err());
    }
    #[test]
    fn system_hash() {
        let (a, b) = (hash(&secret("luma")).unwrap(), hash(&secret("luma")).unwrap());
        assert!(a.starts_with('$') && a != b && !a.contains("luma"));
    }
}
