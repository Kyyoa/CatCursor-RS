#[cfg(unix)]
fn main() {
    use std::env;
    use std::os::unix::net::UnixDatagram;
    use std::path::PathBuf;

    let Some(arg) = env::args().nth(1) else {
        return;
    };
    let Some(first_byte) = arg.as_bytes().first().copied() else {
        return;
    };
    let Some(xdg) = env::var_os("XDG_RUNTIME_DIR") else {
        return;
    };
    let sock_path: PathBuf = PathBuf::from(xdg).join("catcursor.sock");
    if !sock_path.exists() {
        return;
    }
    if let Ok(sock) = UnixDatagram::unbound() {
        let _ = sock.set_nonblocking(true);
        let _ = sock.send_to(&[first_byte], &sock_path);
    }
}

#[cfg(not(unix))]
fn main() {}
