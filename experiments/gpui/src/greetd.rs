//! The greetd side of the login screen. greetd runs PAM and starts the session.
//! See greetd-ipc(7). Each message is its length, in native byte order, and JSON.
use crate::field::{Secret, wipe};
use serde::Deserialize;
use std::{
    io::{self, Read, Write},
    os::unix::net::UnixStream,
};

#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// greetd starts the session as soon as this program ends.
    Ready,
    Wrong,
    /// PAM refused for another reason, in its own words.
    Refused(String),
    /// PAM asked something this screen cannot answer, such as a new password.
    Unsupported,
}
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Reply {
    Success,
    Error {
        error_type: String,
        description: String,
    },
    AuthMessage {
        auth_message_type: String,
        auth_message: String,
    },
}

pub fn log_in(name: &str, secret: &Secret, command: &str) -> io::Result<Outcome> {
    let path = std::env::var_os("GREETD_SOCK").ok_or(io::ErrorKind::NotFound)?;
    exchange(&mut UnixStream::connect(path)?, name, secret, command)
}
fn exchange(
    link: &mut (impl Read + Write),
    name: &str,
    secret: &Secret,
    command: &str,
) -> io::Result<Outcome> {
    use serde_json::json;
    let cancel = json!({"type": "cancel_session"});
    // An earlier attempt may have been interrupted.
    call(link, cancel.to_string())?;
    let mut reply = call(
        link,
        json!({"type": "create_session", "username": name}).to_string(),
    )?;
    let (mut answered, mut said) = (false, String::new());
    let outcome = loop {
        match reply {
            Reply::Success => {
                let start = json!({"type": "start_session", "cmd": [command], "env": []});
                return Ok(match call(link, start.to_string())? {
                    Reply::Success => Outcome::Ready,
                    Reply::Error { description, .. } => Outcome::Refused(description),
                    Reply::AuthMessage { .. } => Outcome::Unsupported,
                });
            }
            Reply::Error {
                error_type,
                description,
            } => {
                break match (error_type == "auth_error", said.is_empty()) {
                    (_, false) => Outcome::Refused(said),
                    (true, true) => Outcome::Wrong,
                    (false, true) => Outcome::Refused(description),
                };
            }
            Reply::AuthMessage {
                auth_message_type: kind,
                auth_message: text,
            } => match kind.as_str() {
                "secret" if !answered => {
                    answered = true;
                    reply = call(link, answer(secret))?;
                }
                "info" | "error" => {
                    if kind == "error" {
                        said = text;
                    }
                    reply = call(link, r#"{"type":"post_auth_message_response"}"#.into())?;
                }
                _ => break Outcome::Unsupported,
            },
        }
    };
    call(link, cancel.to_string())?;
    Ok(outcome)
}
/// Written by hand, so that no copy of the password stays in a JSON value.
fn answer(secret: &Secret) -> String {
    let mut out = String::with_capacity(secret.as_str().len() * 2 + 64);
    out.push_str(r#"{"type":"post_auth_message_response","response":""#);
    for c in secret.as_str().chars() {
        // Fields refuse control characters, so only these two need an escape.
        if matches!(c, '"' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push_str("\"}");
    out
}
fn call(link: &mut (impl Read + Write), message: String) -> io::Result<Reply> {
    let mut frame = Vec::with_capacity(message.len() + 4);
    frame.extend_from_slice(&(message.len() as u32).to_ne_bytes());
    frame.extend_from_slice(message.as_bytes());
    let sent = link.write_all(&frame);
    wipe(&mut frame);
    wipe(&mut message.into_bytes());
    sent?;
    let mut size = [0; 4];
    link.read_exact(&mut size)?;
    let size = u32::from_ne_bytes(size) as usize;
    if size > 65536 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut body = vec![0; size];
    link.read_exact(&mut body)?;
    Ok(serde_json::from_slice(&body)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Plays greetd with fixed replies and keeps what it receives.
    struct Fake(io::Cursor<Vec<u8>>, Vec<u8>);
    impl Read for Fake {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            self.0.read(b)
        }
    }
    impl Write for Fake {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.1.write(b)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    const OK: &str = r#"{"type":"success"}"#;
    const ASK: &str =
        r#"{"type":"auth_message","auth_message_type":"secret","auth_message":"Password:"}"#;
    const BAD: &str = r#"{"type":"error","error_type":"auth_error","description":"no"}"#;
    fn run(replies: &[&str]) -> (io::Result<Outcome>, String) {
        let mut bytes = Vec::new();
        for r in replies {
            bytes.extend((r.len() as u32).to_ne_bytes());
            bytes.extend(r.as_bytes());
        }
        let mut fake = Fake(io::Cursor::new(bytes), Vec::new());
        let mut field = crate::field::Field::new(true);
        field.insert("a\"b\\ñ");
        let result = exchange(&mut fake, "ana", &field.take(), "/usr/bin/luma-session");
        (result, String::from_utf8_lossy(&fake.1).into_owned())
    }
    #[test]
    fn conversation() {
        let (result, sent) = run(&[OK, ASK, OK, OK]);
        assert_eq!(result.unwrap(), Outcome::Ready);
        assert!(sent.contains(r#""response":"a\"b\\ñ""#) && sent.contains("start_session"));
        assert_eq!(run(&[OK, ASK, BAD, OK]).0.unwrap(), Outcome::Wrong);
        // An expired password asks for a new one. Nothing starts.
        let (result, sent) = run(&[OK, ASK, ASK, OK]);
        assert_eq!(result.unwrap(), Outcome::Unsupported);
        assert!(!sent.contains("start_session") && sent.matches("response\":").count() == 1);
        let locked = r#"{"type":"auth_message","auth_message_type":"error","auth_message":"Account locked"}"#;
        assert_eq!(
            run(&[OK, locked, BAD, OK]).0.unwrap(),
            Outcome::Refused("Account locked".into())
        );
        assert!(run(&[OK]).0.is_err());
    }
}
