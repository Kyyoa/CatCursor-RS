use std::fs;
use std::process;

unsafe extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

pub const SIGINT: i32 = 2;
pub const SIGHUP: i32 = 1;
pub const SIGUSR1: i32 = 10;
pub const SIGUSR2: i32 = 12;
pub const SIGTERM: i32 = 15;

pub fn find_other_pids() -> Vec<i32> {
    let self_pid = process::id() as i32;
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
        let comm_path = entry.path().join("comm");
        if let Ok(comm) = fs::read_to_string(comm_path) {
            if comm.trim() == "catcursor" {
                pids.push(pid);
            }
        }
    }
    pids
}

pub fn signal_others(sig: i32) -> bool {
    let pids = find_other_pids();
    let mut sent = false;
    for pid in pids {
        // SAFETY: kill sends a standard POSIX signal to an existing PID owned by the user.
        if unsafe { kill(pid, sig) } == 0 {
            sent = true;
        }
    }
    sent
}
