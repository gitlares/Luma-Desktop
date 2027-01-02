//! Query just the selected local scheduler queue, without opening a printer
//! connection. IPP/1.1 Get-Printer-Attributes, RFC 8010 and RFC 8011.
use super::options::{LAYOUT, Options};
use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Caps {
    pub copies: u8,
    pub ranges: bool,
    pub paper: u8,
    pub orientation: u8,
    pub sides: u8,
    pub color: u8,
    pub layout: u8,
    pub default_paper: usize,
    pub default_sides: usize,
    pub default_color: usize,
    pub default_orientation: usize,
}
impl Caps {
    pub fn defaults(self) -> Options {
        let supported = |mask: u8, i: usize| if mask & (1 << i) != 0 { i } else { 0 };
        Options {
            copies: 1,
            paper: supported(self.paper, self.default_paper),
            sides: supported(self.sides, self.default_sides),
            orientation: supported(self.orientation, self.default_orientation),
            color: supported(self.color, self.default_color),
            ..Default::default()
        }
    }
    pub fn detect(queue: &str) -> Option<Self> {
        if queue.is_empty()
            || queue.len() > 127
            || !queue
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        {
            return None;
        }
        let socket = std::env::var("CUPS_SERVER").unwrap_or_else(|_| "/run/cups/cups.sock".into());
        if !socket.starts_with('/') {
            return None;
        }
        Self::query(queue, UnixStream::connect(socket).ok()?)
    }
    fn query(queue: &str, mut stream: UnixStream) -> Option<Self> {
        let timeout = Duration::from_secs(2);
        stream.set_write_timeout(Some(timeout)).ok()?;
        let uri = format!("/printers/{queue}");
        let mut body = vec![1, 1, 0, 11, 0, 0, 0, 1, 1];
        let mut attr = |tag: u8, name: &str, value: &str| {
            body.push(tag);
            for text in [name, value] {
                body.extend_from_slice(&(text.len() as u16).to_be_bytes());
                body.extend_from_slice(text.as_bytes());
            }
        };
        attr(71, "attributes-charset", "utf-8");
        attr(72, "attributes-natural-language", "en");
        attr(69, "printer-uri", &format!("ipp://localhost{uri}"));
        for (i, key) in [
            "media-supported",
            "media-default",
            "sides-supported",
            "sides-default",
            "print-color-mode-supported",
            "print-color-mode-default",
            "orientation-requested-supported",
            "orientation-requested-default",
            "copies-supported",
            "number-up-supported",
            "page-ranges-supported",
        ]
        .iter()
        .enumerate()
        {
            attr(68, if i == 0 { "requested-attributes" } else { "" }, key);
        }
        body.push(3);
        write!(stream,"POST {uri} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/ipp\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",body.len()).ok()?;
        stream.write_all(&body).ok()?;
        let start = Instant::now();
        let mut response = Vec::new();
        let mut buf = [0; 4096];
        while response.len() < 262144 {
            stream
                .set_read_timeout(Some(timeout.checked_sub(start.elapsed())?))
                .ok()?;
            let n = stream.read(&mut buf).ok()?;
            if n == 0 {
                break;
            }
            response.extend_from_slice(&buf[..n]);
            if let Some(end) = response.windows(4).position(|s| s == b"\r\n\r\n") {
                let head = std::str::from_utf8(&response[..end]).ok()?;
                if head.split_whitespace().nth(1) != Some("200") {
                    return None;
                }
                let len = head
                    .lines()
                    .filter_map(|l| l.split_once(':'))
                    .find(|(key, _)| key.eq_ignore_ascii_case("content-length"))?
                    .1
                    .trim()
                    .parse::<usize>()
                    .ok()?;
                if len > 250000 {
                    return None;
                }
                if response.len() >= end + 4 + len {
                    return parse(&response[end + 4..end + 4 + len]);
                }
            }
        }
        None
    }
}

fn field<'a>(b: &mut &'a [u8]) -> Option<&'a [u8]> {
    let len = u16::from_be_bytes(b.get(..2)?.try_into().ok()?) as usize;
    let value = b.get(2..2 + len)?;
    *b = &b[2 + len..];
    Some(value)
}
fn parse(data: &[u8]) -> Option<Caps> {
    if data.get(2..8)? != [0, 0, 0, 0, 0, 1] {
        return None;
    }
    let mut b = &data[8..];
    let mut caps = Caps::default();
    let mut key = "";
    let mut group = 0;
    let mut found = false;
    loop {
        let tag = *b.first()?;
        b = &b[1..];
        if tag == 3 {
            return found.then_some(caps);
        }
        if tag < 16 {
            group = tag;
            key = "";
            continue;
        }
        let name = field(&mut b)?;
        let v = field(&mut b)?;
        if group != 4 {
            continue;
        }
        if !name.is_empty() {
            key = std::str::from_utf8(name).ok()?;
        }
        let n = u32::from_be_bytes(v.try_into().unwrap_or([0; 4]));
        let index = match key {
            "media-supported" | "media-default" => match v {
                b"iso_a4_210x297mm" | b"A4" => 1,
                b"na_letter_8.5x11in" | b"Letter" => 2,
                b"na_legal_8.5x14in" | b"Legal" => 3,
                _ => continue,
            },
            "sides-supported" | "sides-default" => match v {
                b"one-sided" => 1,
                b"two-sided-long-edge" => 2,
                b"two-sided-short-edge" => 3,
                _ => continue,
            },
            "print-color-mode-supported" | "print-color-mode-default" => match v {
                b"color" => 1,
                b"monochrome" => 2,
                _ => continue,
            },
            "orientation-requested-supported" | "orientation-requested-default" => match n {
                3 => 1,
                4 => 2,
                _ => continue,
            },
            "number-up-supported" => match LAYOUT.iter().position(|&a| a as u32 == n && n != 0) {
                Some(i) => i,
                _ => continue,
            },
            "copies-supported" if tag == 0x33 && v.len() == 8 => {
                caps.copies = u32::from_be_bytes(v[4..].try_into().ok()?).min(99) as u8;
                found = true;
                continue;
            }
            "page-ranges-supported" if tag == 0x22 => {
                caps.ranges = v == [1];
                found = true;
                continue;
            }
            _ => continue,
        };
        found = true;
        match key {
            "media-supported" => caps.paper |= 1 << index,
            "media-default" => caps.default_paper = index,
            "sides-supported" => caps.sides |= 1 << index,
            "sides-default" => caps.default_sides = index,
            "print-color-mode-supported" => caps.color |= 1 << index,
            "print-color-mode-default" => caps.default_color = index,
            "orientation-requested-supported" => caps.orientation |= 1 << index,
            "orientation-requested-default" => caps.default_orientation = index,
            "number-up-supported" => caps.layout |= 1 << index,
            _ => (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_scheduler_response() {
        for truncate in [false, true] {
            let (client, mut server) = UnixStream::pair().unwrap();
            let mock = std::thread::spawn(move || {
                use std::io::{BufRead, BufReader};
                let mut request = BufReader::new(&mut server);
                let mut length = 0;
                for line in request.by_ref().lines() {
                    let line = line.unwrap();
                    if line.is_empty() {
                        break;
                    }
                    if let Some(len) = line.strip_prefix("Content-Length: ") {
                        length = len.parse().unwrap()
                    }
                }
                let mut body = vec![0; length];
                request.read_exact(&mut body).unwrap();
                assert_eq!(body[..4], [1, 1, 0, 11]);
                assert!(String::from_utf8_lossy(&body).contains("ipp://localhost/printers/Proof"));
                let mut reply = vec![1, 1, 0, 0, 0, 0, 0, 1, 4, 0x33, 0, 16];
                reply.extend_from_slice(b"copies-supported");
                reply.extend_from_slice(&[0, 8, 0, 0, 0, 1, 0, 0, 0, 7, 3]);
                write!(
                    server,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
                    reply.len()
                )
                .unwrap();
                if truncate {
                    reply.pop();
                }
                server.write_all(&reply).unwrap()
            });
            assert_eq!(
                Caps::query("Proof", client).map(|c| c.copies),
                if truncate { None } else { Some(7) }
            );
            mock.join().unwrap()
        }
    }
    #[test]
    fn honors_supported_defaults_and_repeated_attributes() {
        let mut raw = vec![1, 1, 0, 0, 0, 0, 0, 1, 4];
        for (key, value) in [
            ("media-supported", "A4"),
            ("", "Letter"),
            ("media-default", "Letter"),
            ("sides-supported", "one-sided"),
            ("sides-default", "two-sided-long-edge"),
            ("print-color-mode-supported", "monochrome"),
        ] {
            raw.push(68);
            for field in [key, value] {
                raw.extend_from_slice(&(field.len() as u16).to_be_bytes());
                raw.extend_from_slice(field.as_bytes());
            }
        }
        raw.push(3);
        let c = parse(&raw).unwrap();
        assert_eq!((c.paper, c.sides, c.color), (6, 2, 4));
        assert_eq!((c.defaults().paper, c.defaults().sides), (2, 0));
        for i in 0..raw.len() {
            assert!(parse(&raw[..i]).is_none());
        }
        raw[2] = 4;
        assert!(parse(&raw).is_none());
    }
}
