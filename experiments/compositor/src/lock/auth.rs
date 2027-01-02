//! The helper runs as the seat owner. Only this process handles password text.
use smithay::input::keyboard::xkb::{self, compose, keysyms::*};
use std::{
    ffi::{CStr, c_char, c_int, c_void},
    io::{Read, Write},
    ptr,
};

#[repr(C)]
struct Message {
    style: c_int,
    text: *const c_char,
}
#[repr(C)]
struct Response {
    text: *mut c_char,
    code: c_int,
}
#[repr(C)]
struct Conversation {
    answer: unsafe extern "C" fn(
        c_int,
        *const *const Message,
        *mut *mut Response,
        *mut c_void,
    ) -> c_int,
    data: *mut c_void,
}
#[link(name = "libpam.so.0", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
    fn pam_start(
        service: *const c_char,
        user: *const c_char,
        conv: *const Conversation,
        handle: *mut *mut c_void,
    ) -> c_int;
    fn pam_authenticate(handle: *mut c_void, flags: c_int) -> c_int;
    fn pam_acct_mgmt(handle: *mut c_void, flags: c_int) -> c_int;
    fn pam_end(handle: *mut c_void, status: c_int) -> c_int;
}
const PAM_CONV_ERR: i32 = 19;
struct Secret {
    bytes: [u8; 512],
    len: usize,
    answered: bool,
}
impl Secret {
    fn cut(&mut self, n: usize) {
        unsafe {
            libc::explicit_bzero(self.bytes[n..].as_mut_ptr().cast(), self.bytes.len() - n);
        }
        self.len = n;
    }
    fn text(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len]).unwrap()
    }
    fn append(&mut self, s: &str) {
        if s.chars().any(char::is_control) {
            return;
        }
        if self.len + s.len() >= self.bytes.len() {
            self.cut(0);
            self.answered = true;
            return;
        }
        self.bytes[self.len..self.len + s.len()].copy_from_slice(s.as_bytes());
        self.len += s.len();
    }
}
impl Drop for Secret {
    fn drop(&mut self) {
        self.cut(0)
    }
}

// Linux-PAM owns the allocated reply. Never answer echo-on or additional prompts.
unsafe extern "C" fn answer(
    n: i32,
    msg: *const *const Message,
    out: *mut *mut Response,
    data: *mut c_void,
) -> i32 {
    unsafe {
        if n != 1 || msg.is_null() || (*msg).is_null() || out.is_null() || data.is_null() {
            return PAM_CONV_ERR;
        }
        let secret = &mut *data.cast::<Secret>();
        let style = (**msg).style;
        if !matches!(style, 3 | 4) && (style != 1 || secret.answered) {
            return PAM_CONV_ERR;
        }
        let response = libc::calloc(1, size_of::<Response>()).cast::<Response>();
        if response.is_null() {
            return PAM_CONV_ERR;
        }
        if style == 1 {
            secret.answered = true;
            (*response).text = libc::strdup(secret.bytes.as_ptr().cast());
            if (*response).text.is_null() {
                libc::free(response.cast());
                return PAM_CONV_ERR;
            }
        }
        *out = response;
        0
    }
}

pub(super) fn user() -> Option<String> {
    let mut pwd = std::mem::MaybeUninit::uninit();
    let mut result = ptr::null_mut();
    let mut buf = [0u8; 16384];
    unsafe {
        let uid = libc::getuid();
        if uid == 0
            || uid != libc::geteuid()
            || libc::getpwuid_r(
                uid,
                pwd.as_mut_ptr(),
                buf.as_mut_ptr().cast(),
                buf.len(),
                &mut result,
            ) != 0
            || result.is_null()
        {
            return None;
        }
        Some(CStr::from_ptr((*result).pw_name).to_str().ok()?.to_owned())
    }
}
fn verify(secret: &mut Secret) -> bool {
    let Some(name) = user().and_then(|n| std::ffi::CString::new(n).ok()) else {
        return false;
    };
    if secret.answered || secret.len == 0 || !std::path::Path::new("/etc/pam.d/luma-lock").is_file()
    {
        return false;
    }
    let conv = Conversation {
        answer,
        data: ptr::from_mut(secret).cast(),
    };
    let mut handle = ptr::null_mut();
    unsafe {
        if pam_start(c"luma-lock".as_ptr(), name.as_ptr(), &conv, &mut handle) != 0 {
            return false;
        }
        let mut status = pam_authenticate(handle, 1); // PAM_DISALLOW_NULL_AUTHTOK
        secret.cut(0);
        if status == 0 {
            status = pam_acct_mgmt(handle, 0);
        }
        pam_end(handle, status) == 0 && status == 0 && secret.answered
    }
}

// Private socket. Input is XKB code and direction, output is masked length or status.
#[allow(non_upper_case_globals)]
pub fn run() -> Option<()> {
    unsafe {
        if libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0) != 0 {
            return None;
        }
    }
    let cx = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    let map = xkb::Keymap::new_from_names(&cx, "", "", "", "", None, 0).or_else(|| {
        xkb::Keymap::new_from_names(&cx, "evdev", "pc105", "us", "", Some(String::new()), 0)
    })?;
    let mut state = xkb::State::new(&map);
    let locale = std::env::var_os("LC_ALL")
        .or_else(|| std::env::var_os("LC_CTYPE"))
        .or_else(|| std::env::var_os("LANG"))
        .unwrap_or("C.UTF-8".into());
    let table = compose::Table::new_from_locale(&cx, &locale, 0).ok()?;
    let mut compose = compose::State::new(&table, 0);
    let mut secret = Secret {
        bytes: [0; 512],
        len: 0,
        answered: false,
    };
    let mut input = std::io::stdin().lock();
    let mut out = std::io::stdout().lock();
    let mut send = |v| {
        out.write_all(&[v]).ok()?;
        out.flush().ok()
    };
    loop {
        let mut event = [0; 2];
        input.read_exact(&mut event).ok()?;
        let key = xkb::Keycode::new(event[0] as u32);
        if event[1] == 0 {
            state.update_key(key, xkb::KeyDirection::Up);
            continue;
        }
        let sym = state.key_get_one_sym(key);
        state.update_key(key, xkb::KeyDirection::Down);
        match sym.raw() {
            KEY_Escape => {
                secret.cut(0);
                compose.reset();
            }
            KEY_BackSpace => {
                let n = secret
                    .text()
                    .char_indices()
                    .next_back()
                    .map_or(0, |(i, _)| i);
                secret.cut(n);
                compose.reset();
            }
            KEY_Return | KEY_KP_Enter => {
                if secret.len == 0 {
                    continue;
                }
                send(super::BUSY)?;
                if !verify(&mut secret) {
                    return None;
                }
                return send(super::SUCCESS);
            }
            _ => {
                compose.feed(sym);
                match compose.status() {
                    compose::Status::Composing => continue,
                    compose::Status::Cancelled => {
                        compose.reset();
                        continue;
                    }
                    compose::Status::Composed => {
                        if let Some(s) = compose.utf8() {
                            secret.append(&s);
                        }
                        compose.reset();
                    }
                    compose::Status::Nothing => {
                        if let Some(c) = char::from_u32(xkb::keysym_to_utf32(sym)) {
                            secret.append(c.encode_utf8(&mut [0; 4]));
                        }
                    }
                }
            }
        }
        send(secret.text().chars().count().min(20) as u8)?;
    }
}
