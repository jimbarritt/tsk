#![allow(dead_code)]

pub mod legacy;
pub mod templates;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub fn dolt_installed() -> bool {
    static INSTALLED: OnceLock<bool> = OnceLock::new();
    *INSTALLED.get_or_init(|| {
        Command::new("dolt")
            .arg("version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    })
}

pub fn seed_dolt_home(home: &Path) {
    write_dolt_identity(home, "tsk", "tsk@localhost");
}

pub fn write_dolt_identity(home: &Path, name: &str, email: &str) {
    let dir = home.join(".dolt");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("config_global.json"),
        format!(
            "{{\"user.email\":\"{}\",\"user.name\":\"{}\"}}",
            email, name
        ),
    )
    .unwrap();
}

fn pids_of(pid_file: &Path) -> Vec<i32> {
    let text = std::fs::read_to_string(pid_file).unwrap_or_default();
    let mut pids = Vec::new();
    for key in ["supervisor", "pid"] {
        for line in text.lines() {
            if let Some(value) = line.strip_prefix(&format!("{}=", key)) {
                if let Ok(pid) = value.trim().parse::<i32>() {
                    pids.push(pid);
                }
            }
        }
    }
    pids
}

pub fn ledger_home(state: &Path, work: &Path) -> PathBuf {
    let git = work.join(".git");
    let named = std::fs::read_to_string(git.join("tsk-ledger-home"))
        .ok()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());
    let name = named.unwrap_or_else(|| {
        let id = std::fs::read_to_string(git.join("tsk-clone-id")).unwrap_or_default();
        format!("_{}", id.trim())
    });
    state.join("tsk").join("ledgers").join(name)
}

pub fn clone_state_dir(state: &Path, work: &Path) -> PathBuf {
    let id = std::fs::read_to_string(work.join(".git").join("tsk-clone-id")).unwrap_or_default();
    state.join("tsk").join("repos").join(id.trim())
}

pub fn pid_files(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.file_name().is_some_and(|n| n == "dolt-server.pid") {
                found.push(path);
            } else if depth < 6 && entry.file_type().is_ok_and(|t| t.is_dir()) {
                let name = entry.file_name();
                if name != ".git"
                    && name != "ledger-db"
                    && name != "ledger-remote"
                    && name != "git"
                    && name != "ledger"
                    && name != "docs"
                {
                    stack.push((path, depth + 1));
                }
            }
        }
    }
    found
}

fn alive(pid: i32) -> bool {
    if unsafe { libc::kill(pid, 0) } != 0 {
        return false;
    }
    match std::fs::read_to_string(format!("/proc/{}/stat", pid)) {
        Ok(stat) => {
            stat.rsplit_once(')')
                .and_then(|(_, rest)| rest.trim_start().chars().next())
                != Some('Z')
        }
        Err(_) => true,
    }
}

pub fn stop_servers(root: &Path, graceful: bool) {
    for file in pid_files(root) {
        let pids = pids_of(&file);
        if graceful {
            if let Some(&supervisor) = pids.first() {
                unsafe {
                    libc::kill(supervisor, libc::SIGTERM);
                }
                let end = Instant::now() + Duration::from_secs(15);
                while alive(supervisor) && Instant::now() < end {
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        }
        for pid in pids {
            if alive(pid) {
                unsafe {
                    libc::kill(pid, libc::SIGKILL);
                }
            }
        }
    }
}

pub fn servers_running(needle: &str) -> usize {
    let Ok(listing) = Command::new("ps").args(["-axo", "command="]).output() else {
        return 0;
    };
    String::from_utf8_lossy(&listing.stdout)
        .lines()
        .filter(|line| line.contains("sql-server") && line.contains(needle))
        .count()
}

pub fn install_git_shim(root: &Path, prelude: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let real = String::from_utf8(
        Command::new("sh")
            .args(["-c", "command -v git"])
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    let dir = root.join("git-shim");
    std::fs::create_dir_all(&dir).unwrap();
    let shim = dir.join("git");
    std::fs::write(
        &shim,
        format!(
            "#!/bin/sh\nREAL_GIT='{real}'\n{prelude}\nexec \"$REAL_GIT\" \"$@\"\n",
            real = real.trim(),
            prelude = prelude
        ),
    )
    .unwrap();
    std::fs::set_permissions(&shim, std::fs::Permissions::from_mode(0o755)).unwrap();
    dir
}

pub fn with_git_shim(command: &mut Command, root: &Path) {
    let dir = root.join("git-shim");
    if dir.is_dir() {
        let mut dirs = vec![dir];
        dirs.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        command.env("PATH", std::env::join_paths(dirs).unwrap());
    }
}

pub fn cmd<S: AsRef<std::ffi::OsStr>>(program: S) -> Command {
    let mut command = Command::new(program);
    command
        .env_remove("TMUX")
        .env_remove("TMUX_PANE")
        .env_remove("TSK_TMUX_BIN")
        .env_remove("TSK_UNATTENDED")
        .env_remove("TSK_SESSION")
        .env_remove("TSK_LEDGER_WT");
    command
}
