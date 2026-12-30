use std::env;
use std::fs;
use std::os::unix::net::UnixDatagram;
use std::path::PathBuf;

pub struct EventSocket {
    sock: UnixDatagram,
    path: PathBuf,
}

impl EventSocket {
    pub fn bind() -> Option<Self> {
        let xdg = env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty())?;
        let path = PathBuf::from(xdg).join("catcursor.sock");
        let _ = fs::remove_file(&path);
        let sock = UnixDatagram::bind(&path).ok()?;
        let _ = sock.set_nonblocking(true);
        Some(Self { sock, path })
    }

    pub fn drain(&self, buf: &mut [u8]) -> usize {
        let mut total = 0;
        while total < buf.len() {
            match self.sock.recv(&mut buf[total..]) {
                Ok(0) => break,
                Ok(n) => total += n,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }
        total
    }
}

impl Drop for EventSocket {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
