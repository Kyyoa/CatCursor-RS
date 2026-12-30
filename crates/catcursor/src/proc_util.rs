use std::env;
use std::fs;
use std::path::PathBuf;

#[cfg(unix)]
unsafe extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

pub const SIGINT: i32 = 2;
pub const SIGHUP: i32 = 1;
pub const SIGUSR1: i32 = 10;
pub const SIGUSR2: i32 = 12;
pub const SIGTERM: i32 = 15;

#[cfg(target_os = "linux")]
pub fn find_other_pids() -> Vec<i32> {
    let self_pid = std::process::id() as i32;
    let mut pids = Vec::new();
    let Ok(entries) = fs::read_dir("/proc") else {
        return pids;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        let Ok(pid) = name_str.parse::<i32>() else {
            continue;
        };
        if pid <= 0 || pid == self_pid {
            continue;
        }
        if let Ok(comm) = fs::read_to_string(entry.path().join("comm")) {
            if comm.trim() == "catcursor" {
                pids.push(pid);
            }
        }
    }
    pids
}

#[cfg(not(target_os = "linux"))]
pub fn find_other_pids() -> Vec<i32> {
    if let Ok(text) = fs::read_to_string(pid_file()) {
        if let Ok(pid) = text.trim().parse::<i32>() {
            if pid > 0 && pid != std::process::id() as i32 {
                return vec![pid];
            }
        }
    }
    Vec::new()
}

pub fn pid_file() -> PathBuf {
    env::temp_dir().join("catcursor-rs.pid")
}

pub fn write_pid_file() {
    let _ = fs::write(pid_file(), std::process::id().to_string());
}

pub fn clear_pid_file() {
    let _ = fs::remove_file(pid_file());
}

#[cfg(unix)]
pub fn signal_others(sig: i32) -> bool {
    let mut sent = false;
    for pid in find_other_pids() {
        if unsafe { kill(pid, sig) } == 0 {
            sent = true;
        }
    }
    sent
}

#[cfg(not(unix))]
pub fn signal_others(_sig: i32) -> bool {
    false
}
