use std::env;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

pub struct HyprIpc {
    sock1: PathBuf,
    ev_stream: Option<UnixStream>,
    ev_buf: String,
}

impl HyprIpc {
    pub fn connect() -> Option<Self> {
        let xdg = env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty())?;
        let sig = env::var_os("HYPRLAND_INSTANCE_SIGNATURE").filter(|v| !v.is_empty())?;
        let base = PathBuf::from(xdg).join("hypr").join(sig);
        let sock1 = base.join(".socket.sock");
        let sock2 = base.join(".socket2.sock");
        let ev_stream = UnixStream::connect(&sock2).ok().and_then(|s| {
            let _ = s.set_nonblocking(true);
            Some(s)
        });
        Some(Self { sock1, ev_stream, ev_buf: String::new() })
    }

    pub fn request(&self, cmd: &str) -> Option<String> {
        let mut stream = UnixStream::connect(&self.sock1).ok()?;
        stream.write_all(cmd.as_bytes()).ok()?;
        let mut out = String::new();
        let _ = stream.read_to_string(&mut out);
        Some(out)
    }

    pub fn cursor_pos(&self) -> Option<(f64, f64)> {
        let raw = self.request("cursorpos")?;
        parse_cursor_pos(&raw)
    }

    pub fn query_monitor(&self) -> (i32, i32, i32) {
        let Some(raw) = self.request("j/monitors") else {
            return (1920, 1080, 0);
        };
        parse_monitor_json(&raw)
    }

    pub fn query_fullscreen(&self) -> bool {
        let Some(raw) = self.request("j/activewindow") else {
            return false;
        };
        parse_fullscreen_json(&raw)
    }

    pub fn poll_events(&mut self, fullscreen: &mut bool, monitor_changed: &mut bool) {
        let Some(stream) = self.ev_stream.as_mut() else {
            return;
        };
        let mut chunk = [0u8; 4096];
        loop {
            match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => self.ev_buf.push_str(&String::from_utf8_lossy(&chunk[..n])),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }
        let mut requery_fs = false;
        while let Some(idx) = self.ev_buf.find('\n') {
            let line = self.ev_buf[..idx].to_string();
            self.ev_buf.drain(..=idx);
            if let Some(rest) = line.strip_prefix("fullscreen>>") {
                *fullscreen = rest.starts_with(|c: char| c != '0' && c != '\r');
            } else if line.starts_with("activewindow>>") || line.starts_with("workspace>>") {
                requery_fs = true;
            } else if line.starts_with("monitoradded>>") || line.starts_with("monitorremoved>>") {
                *monitor_changed = true;
            }
        }
        if requery_fs {
            *fullscreen = self.query_fullscreen();
        }
    }
}

fn parse_cursor_pos(raw: &str) -> Option<(f64, f64)> {
    let (x, y) = raw.trim().split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

fn find_json_int(raw: &str, key: &str) -> Option<i32> {
    let pos = raw.find(key)?;
    let rest = raw[pos + key.len()..].split_once(':')?.1.trim_start();
    let num: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    num.parse().ok()
}

fn parse_monitor_json(raw: &str) -> (i32, i32, i32) {
    let w = find_json_int(raw, "\"width\"").filter(|&v| v > 0).unwrap_or(1920);
    let h = find_json_int(raw, "\"height\"").filter(|&v| v > 0).unwrap_or(1080);
    let reserved_bottom = raw
        .find("\"reserved\"")
        .and_then(|pos| raw[pos..].split_once('['))
        .and_then(|(_, rest)| rest.split_once(']'))
        .and_then(|(arr, _)| {
            let parts: Vec<&str> = arr.split(',').map(str::trim).collect();
            if parts.len() == 4 { parts[3].parse::<i32>().ok() } else { None }
        })
        .unwrap_or(0);
    (w, h, reserved_bottom)
}

fn parse_fullscreen_json(raw: &str) -> bool {
    find_json_int(raw, "\"fullscreen\"").unwrap_or(0) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsers_handle_hyprland_payloads() {
        assert_eq!(parse_cursor_pos("1188, 765\n"), Some((1188.0, 765.0)));
        let mon = r#"[{"width": 1920, "height": 1080, "reserved": [0, 68, 0, 24]}]"#;
        assert_eq!(parse_monitor_json(mon), (1920, 1080, 24));
        assert!(!parse_fullscreen_json(r#"{"fullscreen": 0}"#));
        assert!(parse_fullscreen_json(r#"{"fullscreen": 2}"#));
    }
}
