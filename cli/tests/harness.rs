//! `tsk harness`: new, list, path, cd, sleep, wake and delete. tmux is a fake script that
//! records its arguments and answers `has-session` from a list of session names. The tests
//! pass `--no-attach`, and most pass `--no-claude`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use tempfile::TempDir;

use crate::common;

use common::templates::{self, Seed, Step};

const BRIEFING: &str = "missions/operational/M-EXAMPLE-FA-01-example.1c0de060.md";
const SESSION_VAR: &str = "CLAUDE_CODE_REMOTE_SESSION_ID";

/// The ledger that the thread tests use: one mission, M-EXAMPLE-FA-01. The template is shared.
const SEED: Seed = Seed {
    branch: "main",
    clones: &["work", "work2"],
    refs: Some("branches"),
    steps: &[
        Step::Tsk("work", &["ledger", "fetch"]),
        Step::Stdin(
            "work",
            &["ledger", "doc", "put", BRIEFING],
            "# Mission: example\n",
        ),
        Step::Tsk("work", &["ledger", "push", "Seed the ledger"]),
    ],
};

const FAKE_TMUX: &str = r#"#!/bin/sh
echo "$@" >> "$FAKE_TMUX_LOG"
case "$1" in
  has-session)
    name="${3#=}"
    if grep -qx "$name" "$FAKE_TMUX_SESSIONS" 2>/dev/null; then exit 0; else exit 1; fi
    ;;
  new-session)
    echo "$4" >> "$FAKE_TMUX_SESSIONS"
    ;;
  kill-session)
    name="${3#=}"
    grep -vx "$name" "$FAKE_TMUX_SESSIONS" > "$FAKE_TMUX_SESSIONS.tmp"
    mv "$FAKE_TMUX_SESSIONS.tmp" "$FAKE_TMUX_SESSIONS"
    ;;
esac
exit 0
"#;

struct Fixture {
    root: TempDir,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        common::stop_servers(self.root.path(), false);
    }
}

impl Fixture {
    fn new() -> Fixture {
        use std::os::unix::fs::PermissionsExt;
        let fx = Fixture {
            root: templates::instance(&SEED),
        };
        let script = fx.root.path().join("fake-tmux.sh");
        std::fs::write(&script, FAKE_TMUX).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(fx.sessions_file(), "").unwrap();
        std::fs::write(fx.tmux_log(), "").unwrap();
        fx
    }

    fn work(&self) -> PathBuf {
        self.root.path().join("work")
    }

    fn home(&self) -> PathBuf {
        self.root.path().join("home")
    }

    /// The worktrees root the tests use, under the home directory.
    fn trees(&self) -> PathBuf {
        self.home().join("trees")
    }

    fn sessions_file(&self) -> PathBuf {
        self.root.path().join("tmux-sessions")
    }

    fn tmux_log(&self) -> PathBuf {
        self.root.path().join("tmux.log")
    }

    fn tmux_lines(&self) -> Vec<String> {
        std::fs::read_to_string(self.tmux_log())
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn sessions(&self) -> Vec<String> {
        std::fs::read_to_string(self.sessions_file())
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn clone_id(&self) -> String {
        std::fs::read_to_string(self.work().join(".git").join("tsk-clone-id"))
            .unwrap()
            .trim()
            .to_string()
    }

    fn state_file(&self, name: &str) -> PathBuf {
        self.root
            .path()
            .join("state")
            .join("tsk")
            .join("harnesses")
            .join(self.clone_id())
            .join(format!("{}.json", name))
    }

    fn write_transcript(&self, worktree: &Path, session_id: &str) {
        let real = std::fs::canonicalize(worktree).unwrap();
        let project: String = real
            .to_string_lossy()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let dir = self.home().join(".claude").join("projects").join(project);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{}.jsonl", session_id)), "{}\n").unwrap();
    }

    fn record_session(&self, worktree: &Path, id: &str) {
        use std::io::Write;
        let mut child = self
            .command_in(worktree, &["thread", "session-start"], Some(&self.trees()))
            .env_remove("CLAUDE_ENV_FILE")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(format!("{{\"session_id\":\"{}\",\"source\":\"startup\"}}", id).as_bytes())
            .unwrap();
        assert_success(&child.wait_with_output().unwrap());
    }

    fn claude_lines(&self) -> Vec<String> {
        self.tmux_lines()
            .into_iter()
            .filter(|l| l.starts_with("send-keys") && l.contains("-l TSK_UNATTENDED=1 claude"))
            .collect()
    }

    fn names_file(&self) -> PathBuf {
        self.root
            .path()
            .join("state")
            .join("tsk")
            .join("repos")
            .join(self.clone_id())
            .join("harness-names")
    }

    fn state(&self, name: &str) -> serde_json::Value {
        json(&std::fs::read_to_string(self.state_file(name)).unwrap())
    }

    /// A tsk command in `dir`. `root` is the value of GIT_WORKTREES_ROOT, when there is one.
    fn command_in(&self, dir: &Path, args: &[&str], root: Option<&Path>) -> Command {
        let mut command = crate::common::cmd(env!("CARGO_BIN_EXE_tsk"));
        command
            .args(args)
            .current_dir(dir)
            .envs(git_env())
            .env("HOME", self.home())
            .env("XDG_STATE_HOME", self.root.path().join("state"))
            .env("XDG_CONFIG_HOME", self.home().join("config"))
            .env("TSK_HOME", self.home().join(".tsk"))
            .env_remove("CLAUDE_CONFIG_DIR")
            .env("TSK_DOLT_SERVER_IDLE_SECS", "3")
            .env("TSK_BACKGROUND_PUBLISH", "off")
            .env("TSK_NO_UPDATE_CHECK", "1")
            .env("TSK_NO_PLUGIN_UPDATE", "1")
            .env("TSK_LEDGER_REFS", "branches")
            .env("GIT_CEILING_DIRECTORIES", self.root.path())
            .env("TSK_TMUX_BIN", self.root.path().join("fake-tmux.sh"))
            .env("FAKE_TMUX_LOG", self.tmux_log())
            .env("FAKE_TMUX_SESSIONS", self.sessions_file())
            .env_remove("TMUX")
            .env_remove("CLAUDE_CODE_REMOTE")
            .env_remove(SESSION_VAR)
            .env_remove("GIT_WORKTREES_ROOT")
            .stdin(Stdio::null());
        if let Some(root) = root {
            command.env("GIT_WORKTREES_ROOT", root);
        }
        command
    }

    fn tsk(&self, args: &[&str]) -> Output {
        let trees = self.trees();
        self.command_in(&self.work(), args, Some(&trees))
            .output()
            .expect("failed to run tsk")
    }

    fn tsk_no_root(&self, args: &[&str]) -> Output {
        self.command_in(&self.work(), args, None)
            .output()
            .expect("failed to run tsk")
    }

    fn tsk_at(&self, dir: &Path, args: &[&str]) -> Output {
        let trees = self.trees();
        self.command_in(dir, args, Some(&trees))
            .output()
            .expect("failed to run tsk")
    }

    /// `tsk harness new --robot Marvin --mission <mission> --name <name> --no-claude
    /// --no-attach`, which must succeed.
    fn new_harness(&self, name: &str, mission: &str) -> PathBuf {
        let output = self.tsk(&[
            "harness",
            "new",
            "--robot",
            "Marvin",
            "--mission",
            mission,
            "--name",
            name,
            "--no-claude",
            "--no-attach",
        ]);
        assert_success(&output);
        self.trees().join("work").join(name)
    }
}

fn git_env() -> Vec<(&'static str, &'static str)> {
    vec![
        ("GIT_CONFIG_GLOBAL", "/dev/null"),
        ("GIT_CONFIG_NOSYSTEM", "1"),
        ("GIT_AUTHOR_NAME", "Test"),
        ("GIT_AUTHOR_EMAIL", "test@example.com"),
        ("GIT_COMMITTER_NAME", "Test"),
        ("GIT_COMMITTER_EMAIL", "test@example.com"),
    ]
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = crate::common::cmd("git")
        .args(args)
        .current_dir(dir)
        .envs(git_env())
        .output()
        .expect("failed to run git");
    assert!(
        output.status.success(),
        "git {:?} failed in {}: {}",
        args,
        dir.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .unwrap()
        .trim_end()
        .to_string()
}

fn json(text: &str) -> serde_json::Value {
    serde_json::from_str(text.trim_end()).unwrap_or_else(|e| panic!("{}: {}", e, text))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "tsk failed: status {:?}\nstdout: {}\nstderr: {}",
        output.status,
        stdout(output),
        stderr(output)
    );
}

fn assert_failure(output: &Output) -> String {
    assert_eq!(
        output.status.code(),
        Some(1),
        "expected exit 1\nstdout: {}\nstderr: {}",
        stdout(output),
        stderr(output)
    );
    stderr(output)
}

#[test]
fn the_worktrees_root_is_the_environment_then_the_config_and_new_fails_with_neither() {
    let fx = Fixture::new();
    let new = [
        "harness",
        "new",
        "--robot",
        "Marvin",
        "--mission",
        "M-EXAMPLE-FA-01",
        "--name",
        "fox",
        "--no-claude",
        "--no-attach",
    ];

    // Neither: the command fails and names both.
    let err = assert_failure(&fx.tsk_no_root(&new));
    assert!(err.contains("GIT_WORKTREES_ROOT"), "{}", err);
    assert!(err.contains("tsk config worktrees-root"), "{}", err);
    let shown = stdout(&fx.tsk_no_root(&["config", "worktrees-root"]));
    assert!(shown.contains("not set"), "{}", shown);

    // The config alone.
    let from_config = fx.root.path().join("config-trees");
    let written = fx.tsk_no_root(&["config", "worktrees-root", from_config.to_str().unwrap()]);
    assert_success(&written);
    let shown = stdout(&fx.tsk_no_root(&["config", "worktrees-root"]));
    assert!(
        shown.contains(&format!("worktrees root: {}", from_config.display())),
        "{}",
        shown
    );
    assert!(shown.contains("source: user config"), "{}", shown);
    assert_success(&fx.tsk_no_root(&new));
    assert!(from_config.join("work").join("fox").is_dir());

    // The environment wins over the config.
    let from_env = fx.root.path().join("env-trees");
    let shown = stdout(
        &fx.command_in(&fx.work(), &["config", "worktrees-root"], Some(&from_env))
            .output()
            .unwrap(),
    );
    assert!(
        shown.contains("source: environment (GIT_WORKTREES_ROOT)"),
        "{}",
        shown
    );
    let mut second = new.to_vec();
    second[7] = "owl";
    let output = fx
        .command_in(&fx.work(), &second, Some(&from_env))
        .output()
        .unwrap();
    assert_success(&output);
    assert!(from_env.join("work").join("owl").is_dir());

    // An empty environment value counts as unset, so the config applies again.
    let mut third = new.to_vec();
    third[7] = "elk";
    let output = fx
        .command_in(&fx.work(), &third, Some(Path::new("")))
        .output()
        .unwrap();
    assert_success(&output);
    assert!(from_config.join("work").join("elk").is_dir());
}

#[test]
fn new_with_detach_makes_a_detached_worktree_the_state_and_the_tmux_session() {
    let fx = Fixture::new();
    // An ignored env file is copied. A file that is not ignored is not.
    std::fs::write(fx.work().join(".gitignore"), ".env\n").unwrap();
    std::fs::write(fx.work().join(".env"), "KEY=1\n").unwrap();
    std::fs::write(fx.work().join(".env.local"), "KEY=2\n").unwrap();

    let output = fx.tsk(&[
        "harness",
        "new",
        "--robot",
        "Marvin",
        "--mission",
        "M-EXAMPLE-FA-01",
        "--name",
        "otter",
        "--detach",
        "--no-claude",
        "--no-attach",
    ]);
    assert_success(&output);
    let out = stdout(&output);
    let path = fx.trees().join("work").join("otter");
    assert!(out.contains("branch: detached HEAD"), "{}", out);
    assert!(out.contains("harness: otter"), "{}", out);
    assert!(
        out.contains(&format!("path: {}", path.display())),
        "{}",
        out
    );
    assert!(out.contains("tmux session: M-EXAMPLE-FA-01"), "{}", out);

    // The worktree has a detached HEAD at origin's default branch.
    assert!(path.join("README.md").is_file());
    assert_eq!(git(&path, &["rev-parse", "--abbrev-ref", "HEAD"]), "HEAD");
    assert_eq!(
        git(&path, &["rev-parse", "HEAD"]),
        git(&fx.work(), &["rev-parse", "origin/main"])
    );
    assert_eq!(
        std::fs::read_to_string(path.join(".env")).unwrap(),
        "KEY=1\n"
    );
    assert!(!path.join(".env.local").exists());
    // The worktree has the terminal instance key <clone-id>/<name>.
    let git_dir = git(&path, &["rev-parse", "--git-dir"]);
    assert!(git_dir.ends_with("/worktrees/otter"), "{}", git_dir);

    // The state file and the used names.
    let state = fx.state("otter");
    assert_eq!(state["name"], "otter");
    assert_eq!(state["worktree"], path.to_str().unwrap());
    assert_eq!(state["branch"], "");
    assert_eq!(
        state["main_worktree"],
        fx.work().canonicalize().unwrap().to_str().unwrap()
    );
    assert_eq!(state["tmux_session"], "M-EXAMPLE-FA-01");
    assert_eq!(state["robot"], "Marvin");
    assert_eq!(state["mission"], "M-EXAMPLE-FA-01");
    assert!(state["thread_id"].is_null());
    assert!(state["created_at"].as_str().unwrap().ends_with('Z'));
    assert_eq!(std::fs::read_to_string(fx.names_file()).unwrap(), "otter\n");

    // tmux: a detached session in the worktree, the harness option, and no claude.
    let log = fx.tmux_lines();
    assert!(
        log.contains(&format!(
            "new-session -d -s M-EXAMPLE-FA-01 -c {}",
            path.display()
        )),
        "{:?}",
        log
    );
    assert!(
        log.contains(&"set-option -t =M-EXAMPLE-FA-01: @tsk_harness otter".to_string()),
        "{:?}",
        log
    );
    assert!(!log.iter().any(|l| l.starts_with("send-keys")), "{:?}", log);
}

#[test]
fn new_starts_claude_with_a_first_prompt_and_names_the_session_after_the_harness_without_a_mission_code(
) {
    let fx = Fixture::new();
    let output = fx.tsk(&[
        "harness",
        "new",
        "--robot",
        "Marvin",
        "--mission",
        "M-EXAMPLE-FA-01",
        "--name",
        "fox",
        "--no-attach",
    ]);
    assert_success(&output);
    let log = fx.tmux_lines();
    let keys: Vec<&String> = log.iter().filter(|l| l.starts_with("send-keys")).collect();
    assert_eq!(keys.len(), 2, "{:?}", log);
    assert!(
        keys[0].contains("-l TSK_UNATTENDED=1 claude --session-id "),
        "{}",
        keys[0]
    );
    assert!(keys[0].contains(" 'Run tsk actor attach \"Marvin\". Then run /tsk:start-thread M-EXAMPLE-FA-01. This worktree is on branch m-example-fa-01/fox. Ask me whether to push to main or to open a pull request before you push."), "{}", keys[0]);
    assert!(keys[1].ends_with("Enter"), "{}", keys[1]);

    // A new mission gives no code, so the session has the harness name.
    let output = fx.tsk(&[
        "harness",
        "new",
        "--new-robot",
        "--new-mission",
        "--name",
        "owl",
        "--detach",
        "--no-attach",
    ]);
    assert_success(&output);
    assert!(
        stdout(&output).contains("tmux session: owl"),
        "{}",
        stdout(&output)
    );
    let log = fx.tmux_lines();
    assert!(
        log.iter()
            .any(|l| l.contains(" 'Run /tsk:construct-robot. Then ask me what the new mission is")),
        "{:?}",
        log
    );
    assert!(fx.state("owl")["robot"].is_null());
    assert!(fx.state("owl")["mission"].is_null());
    assert!(
        log.iter()
            .any(|l| l.contains("This worktree has no branch")),
        "{:?}",
        log
    );

    // A mission code that a tmux session has already gives way to the harness name.
    let output = fx.tsk(&[
        "harness",
        "new",
        "--robot",
        "Marvin",
        "--mission",
        "M-EXAMPLE-FA-01",
        "--name",
        "elk",
        "--no-claude",
        "--no-attach",
    ]);
    assert_success(&output);
    assert!(
        stdout(&output).contains("tmux session: elk"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn new_picks_unused_words_and_refuses_a_used_or_invalid_name() {
    let fx = Fixture::new();
    let mut seen = Vec::new();
    for _ in 0..3 {
        let output = fx.tsk(&[
            "harness",
            "new",
            "--robot",
            "Marvin",
            "--mission",
            "M-EXAMPLE-FL",
            "--no-claude",
            "--no-attach",
        ]);
        assert_success(&output);
        let name = stdout(&output)
            .lines()
            .find_map(|l| l.strip_prefix("harness: "))
            .unwrap()
            .to_string();
        assert!(!seen.contains(&name), "{} was picked twice", name);
        assert!(
            (3..=9).contains(&name.len()) && name.chars().all(|c| c.is_ascii_lowercase()),
            "{}",
            name
        );
        assert!(fx.trees().join("work").join(&name).is_dir());
        seen.push(name);
    }
    let used = fx.names_file();
    assert_eq!(std::fs::read_to_string(used).unwrap().lines().count(), 3);

    let refuse = |name: &str| {
        let args = [
            "harness",
            "new",
            "--robot",
            "Marvin",
            "--mission",
            "M-EXAMPLE-FL",
            "--name",
            name,
            "--no-claude",
            "--no-attach",
        ];
        assert_failure(&fx.tsk(&args))
    };
    let err = refuse(&seen[0]);
    assert!(err.contains("is used"), "{}", err);
    let err = refuse("Not A Name");
    assert!(err.contains("not a harness name"), "{}", err);
}

#[test]
fn new_with_a_new_branch_name_creates_it_from_the_default_branch_of_origin() {
    let fx = Fixture::new();
    let output = fx.tsk(&[
        "harness",
        "new",
        "--robot",
        "Marvin",
        "--mission",
        "M-EXAMPLE-FA-01",
        "--name",
        "otter",
        "--branch",
        "TEAM1-546",
        "--no-claude",
        "--no-attach",
    ]);
    assert_success(&output);
    assert!(
        stdout(&output).contains("branch: TEAM1-546"),
        "{}",
        stdout(&output)
    );
    let path = fx.trees().join("work").join("otter");
    assert_eq!(
        git(&path, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "TEAM1-546"
    );
    assert_eq!(
        git(&path, &["rev-parse", "HEAD"]),
        git(&fx.work(), &["rev-parse", "origin/main"])
    );
    assert_eq!(fx.state("otter")["branch"], "TEAM1-546");

    // A branch that exists and is free is checked out as it is.
    git(&fx.work(), &["branch", "old-work"]);
    assert_success(&fx.tsk(&[
        "harness",
        "new",
        "--robot",
        "Marvin",
        "--mission",
        "M-EXAMPLE-FA-01",
        "--name",
        "owl",
        "--branch",
        "old-work",
        "--no-claude",
        "--no-attach",
    ]));
    let owl = fx.trees().join("work").join("owl");
    assert_eq!(
        git(&owl, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "old-work"
    );
}

#[test]
fn new_refuses_a_branch_that_is_checked_out_elsewhere_or_is_not_a_branch_name() {
    let fx = Fixture::new();
    let args = |branch: &'static str| {
        vec![
            "harness",
            "new",
            "--robot",
            "Marvin",
            "--mission",
            "M-EXAMPLE-FA-01",
            "--name",
            "otter",
            "--branch",
            branch,
            "--no-claude",
            "--no-attach",
        ]
    };
    // main is checked out in the main worktree.
    let err = assert_failure(&fx.tsk(&args("main")));
    assert!(err.contains("the branch main is checked out in"), "{}", err);
    assert!(err.contains(fx.work().to_str().unwrap()), "{}", err);
    let err = assert_failure(&fx.tsk(&args("bad..name")));
    assert!(err.contains("is not a branch name"), "{}", err);
    // Another harness has a branch checked out.
    assert_success(&fx.tsk(&args("one")));
    let mut again = args("one");
    again[7] = "owl";
    let err = assert_failure(&fx.tsk(&again));
    assert!(err.contains("the branch one is checked out in"), "{}", err);
    assert!(err.contains("otter"), "{}", err);
    // The flags exclude each other.
    let mut both = args("x");
    both.push("--detach");
    let output = fx.tsk(&both);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("cannot be used with"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn new_with_no_terminal_and_no_flag_uses_the_first_suggestion() {
    let fx = Fixture::new();
    // A mission and no thread: the mission and the harness name.
    let output = fx.tsk(&[
        "harness",
        "new",
        "--robot",
        "Marvin",
        "--mission",
        "M-EXAMPLE-FA-01",
        "--name",
        "kudu",
        "--no-claude",
        "--no-attach",
    ]);
    assert_success(&output);
    assert!(
        stdout(&output).contains("using the first suggestion"),
        "{}",
        stdout(&output)
    );
    assert!(
        stdout(&output).contains("branch: m-example-fa-01/kudu"),
        "{}",
        stdout(&output)
    );
    let path = fx.trees().join("work").join("kudu");
    assert_eq!(
        git(&path, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "m-example-fa-01/kudu"
    );

    // A new mission has no code, so the first suggestion is the harness name.
    let output = fx.tsk(&[
        "harness",
        "new",
        "--robot",
        "Marvin",
        "--new-mission",
        "--name",
        "ibis",
        "--no-claude",
        "--no-attach",
    ]);
    assert_success(&output);
    assert!(
        stdout(&output).contains("branch: ibis"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn new_without_a_terminal_names_the_flag_that_is_missing() {
    let fx = Fixture::new();
    let err = assert_failure(&fx.tsk(&["harness", "new", "--no-attach"]));
    assert!(err.contains("--thread"), "{}", err);
    let err = assert_failure(&fx.tsk(&["harness", "new", "--robot", "Marvin", "--no-attach"]));
    assert!(err.contains("--mission <id> or --new-mission"), "{}", err);
    let err = assert_failure(&fx.tsk(&["harness", "new", "--mission", "M-EXAMPLE-FL", "--no-attach"]));
    assert!(err.contains("--robot <name> or --new-robot"), "{}", err);
    // Nothing was made.
    assert!(!fx.trees().join("work").exists());
}

#[test]
fn list_shows_awake_and_asleep_from_tmux_in_a_table_a_porcelain_and_json() {
    let fx = Fixture::new();
    fx.new_harness("fox", "M-EXAMPLE-FA-01");
    fx.new_harness("owl", "M-EXAMPLE-EC");
    assert_eq!(fx.sessions(), vec!["M-EXAMPLE-FA-01", "M-EXAMPLE-EC"]);
    // The owl session goes away.
    std::fs::write(fx.sessions_file(), "M-EXAMPLE-FA-01\n").unwrap();

    let output = fx.tsk(&["harness", "list"]);
    assert_success(&output);
    let table = stdout(&output);
    println!("{}", table);
    let lines: Vec<&str> = table.lines().collect();
    assert_eq!(lines.len(), 3, "{}", table);
    assert_eq!(
        lines[0].split_whitespace().collect::<Vec<_>>(),
        ["NAME", "ROBOT", "MISSION", "THREAD", "STATE", "DIRECTORY"]
    );
    assert_eq!(
        lines[1].split_whitespace().collect::<Vec<_>>(),
        [
            "fox",
            "Marvin",
            "M-EXAMPLE-FA-01",
            "-",
            "awake",
            "~/trees/work/fox"
        ]
    );
    assert_eq!(
        lines[2].split_whitespace().collect::<Vec<_>>(),
        [
            "owl",
            "Marvin",
            "M-EXAMPLE-EC",
            "-",
            "asleep",
            "~/trees/work/owl"
        ]
    );

    let porcelain = stdout(&fx.tsk(&["harness", "list", "--porcelain"]));
    let rows: Vec<Vec<&str>> = porcelain.lines().map(|l| l.split('\t').collect()).collect();
    assert_eq!(
        rows[0],
        [
            "fox",
            "Marvin",
            "M-EXAMPLE-FA-01",
            "-",
            "awake",
            fx.trees().join("work").join("fox").to_str().unwrap()
        ]
    );
    assert_eq!(rows[1][4], "asleep");

    let listed = json(&stdout(&fx.tsk(&["harness", "list", "--json"])));
    assert_eq!(listed[0]["name"], "fox");
    assert_eq!(listed[0]["state"], "awake");
    assert_eq!(listed[1]["state"], "asleep");
    assert_eq!(listed[1]["mission"], "M-EXAMPLE-EC");

    // Another clone's harnesses are not listed, and an empty list says so.
    let other = fx.tsk_at(
        &fx.root.path().join("work2"),
        &["harness", "list", "--porcelain"],
    );
    assert_success(&other);
    assert_eq!(stdout(&other), "");
}

#[test]
fn path_takes_a_unique_prefix_and_cd_explains_the_shell_function() {
    let fx = Fixture::new();
    let fox = fx.new_harness("fox", "M-EXAMPLE-BA");
    fx.new_harness("fox2", "M-EXAMPLE-BJ");
    let owl = fx.new_harness("owl", "M-EXAMPLE-BP");

    let path = |name: &str| fx.tsk(&["harness", "path", name]);
    assert_eq!(stdout(&path("ow")).trim(), owl.to_str().unwrap());
    // An exact name wins over a longer name that it starts.
    assert_eq!(stdout(&path("fox")).trim(), fox.to_str().unwrap());
    // It works from inside a worktree too.
    let inside = fx.tsk_at(&owl, &["harness", "path", "fox"]);
    assert_eq!(stdout(&inside).trim(), fox.to_str().unwrap());

    let err = assert_failure(&path("fo"));
    assert!(err.contains("fox") && err.contains("fox2"), "{}", err);
    assert!(!err.contains("owl"), "{}", err);
    let err = assert_failure(&path("zz"));
    assert!(err.contains("fox") && err.contains("owl"), "{}", err);

    let cd = fx.tsk(&["harness", "cd", "owl"]);
    let err = assert_failure(&cd);
    assert!(
        err.contains("tsk harness cd needs the shell function: run tsk install zshrc, or use: cd \"$(tsk harness path <name>)\""),
        "{}",
        err
    );
    assert_eq!(stdout(&cd), "");
}

fn start_thread(fx: &Fixture, worktree: &Path) -> String {
    let output = fx.tsk_at(worktree, &["thread", "start", "M-EXAMPLE-FA-01"]);
    assert_success(&output);
    stdout(&output)
        .trim_end()
        .strip_prefix("started:")
        .unwrap_or_else(|| panic!("unexpected start output: {}", stdout(&output)))
        .to_string()
}

fn thread_row(fx: &Fixture, id: &str) -> serde_json::Value {
    let output = fx.tsk(&["thread", "list"]);
    assert_success(&output);
    stdout(&output)
        .lines()
        .map(json)
        .find(|row| row["id"] == id)
        .unwrap_or_else(|| panic!("no thread {}", id))
}

#[test]
fn sleep_pauses_a_held_thread_and_stops_the_session_and_wake_resumes_it() {
    if !common::dolt_installed() {
        eprintln!("skipped: dolt is not installed");
        return;
    }
    let fx = Fixture::new();
    let fox = fx.new_harness("fox", "M-EXAMPLE-FA-01");
    let thread = start_thread(&fx, &fox);
    assert_eq!(thread_row(&fx, &thread)["state"], "held");
    assert_eq!(fx.sessions(), vec!["M-EXAMPLE-FA-01"]);

    let output = fx.tsk(&["harness", "sleep", "fo"]);
    assert_success(&output);
    assert!(
        stdout(&output).contains(&format!("paused thread {}", thread)),
        "{}",
        stdout(&output)
    );
    let row = thread_row(&fx, &thread);
    assert_eq!(row["state"], "paused");
    let note = row["latest_whats_next"].as_str().unwrap();
    assert!(
        note.starts_with("Harness fox put to sleep at ")
            && note.contains("the previous pause entry holds the hand-over"),
        "{}",
        note
    );
    assert!(fx
        .tmux_lines()
        .contains(&"kill-session -t =M-EXAMPLE-FA-01".to_string()));
    assert!(fx.sessions().is_empty());
    // The worktree and the state stay, and the state knows the thread now.
    assert!(fox.is_dir());
    assert_eq!(fx.state("fox")["thread_id"], thread.as_str());
    let listed = stdout(&fx.tsk(&["harness", "list", "--porcelain"]));
    assert!(
        listed.contains(&format!("\t{}\tasleep\t", thread)),
        "{}",
        listed
    );

    // A harness that holds no thread sleeps with no pause entry.
    let again = fx.tsk(&["harness", "sleep", "fox"]);
    assert_success(&again);
    assert!(
        !stdout(&again).contains("paused thread"),
        "{}",
        stdout(&again)
    );

    // Wake: the tmux session starts again in the worktree and claude resumes the thread.
    let output = fx.tsk(&["harness", "wake", "fox", "--no-attach"]);
    assert_success(&output);
    assert_eq!(fx.sessions(), vec!["M-EXAMPLE-FA-01"]);
    let log = fx.tmux_lines();
    let wake_keys = log
        .iter()
        .rfind(|l| l.starts_with("send-keys") && l.contains("-l TSK_UNATTENDED=1 claude"))
        .unwrap();
    assert!(
        wake_keys.contains(&format!(
            " 'Run tsk actor attach \"Marvin\". Then run /tsk:resume-thread {}. This worktree is on branch ",
            thread
        )),
        "{}",
        wake_keys
    );
    // A second wake finds it awake.
    let output = fx.tsk(&["harness", "wake", "fox", "--no-attach"]);
    assert!(
        stdout(&output).contains("awake already"),
        "{}",
        stdout(&output)
    );

    // A new harness can pick up the paused thread by its ID.
    fx.tsk(&["harness", "sleep", "fox"]);
    let _ = std::fs::write(fx.sessions_file(), "");
    let output = fx.tsk(&[
        "harness",
        "new",
        "--thread",
        &thread,
        "--name",
        "owl",
        "--no-attach",
    ]);
    assert_success(&output);
    assert_eq!(fx.state("owl")["thread_id"], thread.as_str());
    assert_eq!(fx.state("owl")["mission"], "M-EXAMPLE-FA-01");
    assert!(
        fx.tmux_lines()
            .iter()
            .any(|l| l.contains(&format!(" 'Run /tsk:resume-thread {}. ", thread))),
        "{:?}",
        fx.tmux_lines()
    );
    let err = assert_failure(&fx.tsk(&["harness", "new", "--thread", "nope0000", "--no-attach"]));
    assert!(err.contains("no such thread"), "{}", err);
}

#[test]
fn new_starts_claude_with_a_session_id_and_no_state_field() {
    let fx = Fixture::new();
    assert_success(&fx.tsk(&[
        "harness",
        "new",
        "--robot",
        "Marvin",
        "--mission",
        "M-EXAMPLE-FA-01",
        "--name",
        "fox",
        "--no-attach",
    ]));
    let lines = fx.claude_lines();
    assert_eq!(lines.len(), 1, "{:?}", lines);
    assert!(
        lines[0].contains("-l TSK_UNATTENDED=1 claude --session-id ")
            && lines[0].contains("'Run tsk actor"),
        "{:?}",
        lines
    );
    assert!(fx.state("fox").get("session_id").is_none());
}

#[test]
fn wake_resumes_the_latest_ledger_session_of_the_worktree_when_its_transcript_exists() {
    if !common::dolt_installed() {
        eprintln!("skipped: dolt is not installed");
        return;
    }
    let fx = Fixture::new();
    let fox = fx.new_harness("fox", "M-EXAMPLE-FA-01");
    let earlier = "11111111-1111-4111-8111-111111111111";
    let latest = "22222222-2222-4222-8222-222222222222";
    fx.record_session(&fox, earlier);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    fx.record_session(&fox, latest);
    fx.write_transcript(&fox, earlier);
    fx.write_transcript(&fox, latest);

    assert_success(&fx.tsk(&["harness", "sleep", "fox"]));
    assert_success(&fx.tsk(&["harness", "wake", "fox", "--no-attach"]));
    let lines = fx.claude_lines();
    assert_eq!(lines.len(), 1, "{:?}", lines);
    assert!(
        lines[0].contains(&format!("-l TSK_UNATTENDED=1 claude --resume {}", latest)),
        "{:?}",
        lines
    );
    assert!(!lines[0].contains("--session-id"), "{}", lines[0]);
    assert!(fx.state("fox").get("session_id").is_none());
}

fn drop_state_push(fx: &Fixture, name: &str) {
    let mut state = fx.state(name);
    state.as_object_mut().unwrap().remove("push");
    std::fs::write(
        fx.state_file(name),
        serde_json::to_string_pretty(&state).unwrap(),
    )
    .unwrap();
}

fn write_repo_workflow(fx: &Fixture, workflow: &str) {
    std::fs::create_dir_all(fx.work().join(".tsk")).unwrap();
    std::fs::write(
        fx.work().join(".tsk").join("config.toml"),
        format!("[harness]\nworkflow = \"{}\"\n", workflow),
    )
    .unwrap();
}

#[test]
fn wake_takes_the_repo_workflow_when_the_state_has_no_push_and_records_it() {
    if !common::dolt_installed() {
        eprintln!("skipped: dolt is not installed");
        return;
    }
    let fx = Fixture::new();
    let fox = fx.new_harness("fox", "M-EXAMPLE-FA-01");
    start_thread(&fx, &fox);
    write_repo_workflow(&fx, "main");
    drop_state_push(&fx, "fox");
    assert_success(&fx.tsk(&["harness", "sleep", "fox"]));
    assert_success(&fx.tsk(&["harness", "wake", "fox", "--no-attach"]));
    let lines = fx.claude_lines();
    assert!(
        lines[0].contains("This repo works on main: before you push"),
        "{:?}",
        lines
    );
    assert!(!lines[0].contains("Ask me whether to push"), "{:?}", lines);
    assert_eq!(fx.state("fox")["push"], "main");
}

fn attach_nexus_with_entry(fx: &Fixture, extra: &str) {
    let root = fx.root.path();
    git(
        root,
        &["init", "--quiet", "--bare", "-b", "main", "nexus.git"],
    );
    git(root, &["init", "--quiet", "-b", "main", "nexus-seed"]);
    let seed = root.join("nexus-seed");
    std::fs::write(
        seed.join("nexus.json"),
        format!(
            r#"{{"version":1,"territories":[{{"id":"t","name":"T","repos":[{{"id":"work","url":"https://example.test/acme/work"{}}}]}}]}}"#,
            extra
        ),
    )
    .unwrap();
    git(&seed, &["add", "-A"]);
    git(&seed, &["commit", "--quiet", "-m", "nexus.json"]);
    let nexus = root.join("nexus.git");
    git(
        &seed,
        &[
            "push",
            "--quiet",
            nexus.to_str().unwrap(),
            "HEAD:refs/heads/main",
        ],
    );
    let config = fx.home().join("config").join("tsk");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("config.toml"),
        format!("[nexus]\nurl = \"{}\"\n", nexus.display()),
    )
    .unwrap();
    std::fs::write(fx.work().join(".git").join("tsk-repo-id"), "work\n").unwrap();
}

#[test]
fn wake_follows_the_repo_workflow_over_the_state() {
    if !common::dolt_installed() {
        eprintln!("skipped: dolt is not installed");
        return;
    }
    let fx = Fixture::new();
    let fox = fx.new_harness("fox", "M-EXAMPLE-FA-01");
    start_thread(&fx, &fox);
    let mut state = fx.state("fox");
    state["push"] = serde_json::json!("pull-request");
    std::fs::write(
        fx.state_file("fox"),
        serde_json::to_string_pretty(&state).unwrap(),
    )
    .unwrap();
    write_repo_workflow(&fx, "main");
    assert_success(&fx.tsk(&["harness", "sleep", "fox"]));
    assert_success(&fx.tsk(&["harness", "wake", "fox", "--no-attach"]));
    let lines = fx.claude_lines();
    assert!(
        lines[0].contains("This repo works on main: before you push"),
        "{:?}",
        lines
    );
    assert_eq!(fx.state("fox")["push"], "main");
}

#[test]
fn wake_keeps_the_push_workflow_of_the_state_when_no_setting_has_one() {
    if !common::dolt_installed() {
        eprintln!("skipped: dolt is not installed");
        return;
    }
    let fx = Fixture::new();
    let fox = fx.new_harness("fox", "M-EXAMPLE-FA-01");
    start_thread(&fx, &fox);
    let mut state = fx.state("fox");
    state["push"] = serde_json::json!("pull-request");
    std::fs::write(
        fx.state_file("fox"),
        serde_json::to_string_pretty(&state).unwrap(),
    )
    .unwrap();
    assert_success(&fx.tsk(&["harness", "sleep", "fox"]));
    assert_success(&fx.tsk(&["harness", "wake", "fox", "--no-attach"]));
    let lines = fx.claude_lines();
    assert!(lines[0].contains(PR_SENTENCE), "{:?}", lines);
    assert_eq!(fx.state("fox")["push"], "pull-request");
}

#[test]
fn wake_follows_a_workflow_set_in_the_nexus_after_a_harness_made_with_push_pr() {
    if !common::dolt_installed() {
        eprintln!("skipped: dolt is not installed");
        return;
    }
    let fx = Fixture::new();
    attach_nexus_with_entry(&fx, "");
    let output = new_fox(&fx, &["--push", "pr", "--no-claude"]);
    assert_success(&output);
    assert_eq!(fx.state("fox")["push"], "pull-request");
    assert_success(&fx.tsk(&["nexus", "set-repo", "work", "--workflow", "main"]));
    let fox = fx.trees().join("work").join("fox");
    start_thread(&fx, &fox);
    assert_success(&fx.tsk(&["harness", "sleep", "fox"]));
    assert_success(&fx.tsk(&["harness", "wake", "fox", "--no-attach"]));
    let lines = fx.claude_lines();
    assert!(
        lines[0].contains("This repo works on main: before you push"),
        "{:?}",
        lines
    );
    assert_eq!(fx.state("fox")["push"], "main");
}

#[test]
fn wake_with_no_workflow_anywhere_asks_the_agent_to_ask() {
    if !common::dolt_installed() {
        eprintln!("skipped: dolt is not installed");
        return;
    }
    let fx = Fixture::new();
    let fox = fx.new_harness("fox", "M-EXAMPLE-FA-01");
    start_thread(&fx, &fox);
    drop_state_push(&fx, "fox");
    assert_success(&fx.tsk(&["harness", "sleep", "fox"]));
    assert_success(&fx.tsk(&["harness", "wake", "fox", "--no-attach"]));
    let lines = fx.claude_lines();
    assert!(
        lines[0].contains("Ask me whether to push to main or to open a pull request"),
        "{:?}",
        lines
    );
    assert!(fx.state("fox")["push"].is_null());
}

#[test]
fn wake_starts_claude_unattended_and_leaves_the_confirmation_to_the_hook() {
    if !common::dolt_installed() {
        eprintln!("skipped: dolt is not installed");
        return;
    }
    let fx = Fixture::new();
    let fox = fx.new_harness("fox", "M-EXAMPLE-FA-01");
    let thread = start_thread(&fx, &fox);
    assert_success(&fx.tsk(&["harness", "sleep", "fox"]));
    assert_success(&fx.tsk(&["harness", "wake", "fox", "--no-attach"]));
    let lines = fx.claude_lines();
    assert!(
        lines[0].contains("-l TSK_UNATTENDED=1 claude --session-id "),
        "{:?}",
        lines
    );
    assert!(
        lines[0].contains(&format!("/tsk:resume-thread {}.", thread)),
        "{:?}",
        lines
    );
    assert!(
        !lines[0].contains("has confirmed this thread"),
        "{:?}",
        lines
    );

    let id = "44444444-4444-4444-8444-444444444444";
    fx.record_session(&fox, id);
    fx.write_transcript(&fox, id);
    assert_success(&fx.tsk(&["harness", "sleep", "fox"]));
    assert_success(&fx.tsk(&["harness", "wake", "fox", "--no-attach"]));
    let lines = fx.claude_lines();
    assert!(
        lines[1].contains(&format!("-l TSK_UNATTENDED=1 claude --resume {}", id)),
        "{:?}",
        lines
    );
    assert!(
        lines[1].contains(&format!("/tsk:resume-thread {}.", thread)),
        "{:?}",
        lines
    );
    assert!(
        !lines[1].contains("has confirmed this thread"),
        "{:?}",
        lines
    );
}

#[test]
fn wake_ignores_an_earlier_session_when_the_latest_has_no_transcript() {
    if !common::dolt_installed() {
        eprintln!("skipped: dolt is not installed");
        return;
    }
    let fx = Fixture::new();
    let fox = fx.new_harness("fox", "M-EXAMPLE-FA-01");
    let earlier = "11111111-1111-4111-8111-111111111111";
    let latest = "22222222-2222-4222-8222-222222222222";
    fx.record_session(&fox, earlier);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    fx.record_session(&fox, latest);
    fx.write_transcript(&fox, earlier);

    assert_success(&fx.tsk(&["harness", "sleep", "fox"]));
    assert_success(&fx.tsk(&["harness", "wake", "fox", "--no-attach"]));
    let lines = fx.claude_lines();
    assert_eq!(lines.len(), 1, "{:?}", lines);
    assert!(
        lines[0].contains("-l TSK_UNATTENDED=1 claude --session-id "),
        "{:?}",
        lines
    );
    assert!(!lines[0].contains("--resume"), "{}", lines[0]);
    assert!(!lines[0].contains(earlier), "{}", lines[0]);
}

#[test]
fn wake_finds_the_session_of_a_worktree_whose_admin_directory_has_another_name() {
    if !common::dolt_installed() {
        eprintln!("skipped: dolt is not installed");
        return;
    }
    let fx = Fixture::new();
    let fox = fx.new_harness("fox", "M-EXAMPLE-FA-01");
    let admin = fx.work().join(".git").join("worktrees");
    std::fs::rename(admin.join("fox"), admin.join("fox1")).unwrap();
    std::fs::write(
        fox.join(".git"),
        format!("gitdir: {}\n", admin.join("fox1").display()),
    )
    .unwrap();
    let id = "33333333-3333-4333-8333-333333333333";
    fx.record_session(&fox, id);
    fx.write_transcript(&fox, id);
    assert_success(&fx.tsk(&["harness", "sleep", "fox"]));
    assert_success(&fx.tsk(&["harness", "wake", "fox", "--no-attach"]));
    let lines = fx.claude_lines();
    assert!(
        lines[0].contains(&format!("-l TSK_UNATTENDED=1 claude --resume {}", id)),
        "{:?}",
        lines
    );
}

#[test]
fn wake_with_no_ledger_session_for_the_worktree_starts_fresh() {
    let fx = Fixture::new();
    fx.new_harness("fox", "M-EXAMPLE-FA-01");
    assert_success(&fx.tsk(&["harness", "sleep", "fox"]));
    assert_success(&fx.tsk(&["harness", "wake", "fox", "--no-attach"]));
    let lines = fx.claude_lines();
    assert_eq!(lines.len(), 1, "{:?}", lines);
    assert!(
        lines[0].contains("-l TSK_UNATTENDED=1 claude --session-id "),
        "{:?}",
        lines
    );
    assert!(!lines[0].contains("--resume"), "{}", lines[0]);
}

#[test]
fn a_state_file_with_a_session_id_still_wakes() {
    let fx = Fixture::new();
    fx.new_harness("fox", "M-EXAMPLE-FA-01");
    let mut state = fx.state("fox");
    state["session_id"] = serde_json::Value::String("stale".to_string());
    std::fs::write(fx.state_file("fox"), state.to_string()).unwrap();
    assert_success(&fx.tsk(&["harness", "sleep", "fox"]));
    assert_success(&fx.tsk(&["harness", "wake", "fox", "--no-attach"]));
    let lines = fx.claude_lines();
    assert!(!lines[0].contains("stale"), "{:?}", lines);
}

#[test]
fn new_with_a_paused_thread_and_no_flag_uses_the_mission_and_the_harness_name() {
    if !common::dolt_installed() {
        eprintln!("skipped: dolt is not installed");
        return;
    }
    let fx = Fixture::new();
    let fox = fx.new_harness("fox", "M-EXAMPLE-FA-01");
    let thread = start_thread(&fx, &fox);
    assert_success(&fx.tsk(&["harness", "sleep", "fox"]));

    let output = fx.tsk(&[
        "harness",
        "new",
        "--thread",
        &thread,
        "--name",
        "owl",
        "--no-claude",
        "--no-attach",
    ]);
    assert_success(&output);
    let expected = "m-example-fa-01/owl".to_string();
    assert!(
        stdout(&output).contains(&format!("branch: {}", expected)),
        "{}",
        stdout(&output)
    );
    let owl = fx.trees().join("work").join("owl");
    assert_eq!(git(&owl, &["rev-parse", "--abbrev-ref", "HEAD"]), expected);
    assert_eq!(fx.state("owl")["branch"], expected.as_str());
}

#[test]
fn delete_refuses_changes_and_unpushed_commits_and_force_removes_and_retires_the_name() {
    let fx = Fixture::new();
    let fox = fx.new_harness("fox", "M-EXAMPLE-FA-01");

    // A dirty worktree.
    std::fs::write(fox.join("notes.txt"), "work in progress\n").unwrap();
    let err = assert_failure(&fx.tsk(&["harness", "delete", "fox"]));
    assert!(err.contains("uncommitted changes"), "{}", err);
    assert!(fox.is_dir());
    assert!(fx.state_file("fox").is_file());

    // A commit on no remote branch.
    git(&fox, &["add", "-A"]);
    git(&fox, &["commit", "--quiet", "-m", "Work"]);
    let err = assert_failure(&fx.tsk(&["harness", "delete", "fox"]));
    assert!(err.contains("on no remote branch"), "{}", err);
    assert!(fox.is_dir());

    // --force removes the worktree, keeps the branch that holds unpushed commits, says so.
    let output = fx.tsk(&["harness", "delete", "fox", "--force"]);
    assert_success(&output);
    let out = stdout(&output);
    assert!(out.contains("branch m-example-fa-01/fox kept"), "{}", out);
    assert!(!fox.exists());
    assert!(!fx.state_file("fox").exists());
    assert!(fx
        .tmux_lines()
        .contains(&"kill-session -t =M-EXAMPLE-FA-01".to_string()));
    assert!(fx.sessions().is_empty());
    git(
        &fx.work(),
        &["rev-parse", "--verify", "refs/heads/m-example-fa-01/fox"],
    );
    assert!(!stdout(&fx.tsk(&["harness", "list", "--porcelain"])).contains("fox"));

    // The name stays retired.
    assert_eq!(std::fs::read_to_string(fx.names_file()).unwrap(), "fox\n");
    let err = assert_failure(&fx.tsk(&[
        "harness",
        "new",
        "--robot",
        "Marvin",
        "--mission",
        "M-EXAMPLE-FL",
        "--name",
        "fox",
        "--no-claude",
        "--no-attach",
    ]));
    assert!(err.contains("is used"), "{}", err);

    // A clean harness with nothing unpushed is deleted without --force, branch and all.
    let owl = fx.new_harness("owl", "M-EXAMPLE-FA-01");
    let output = fx.tsk(&["harness", "delete", "owl"]);
    assert_success(&output);
    assert!(
        stdout(&output).contains("branch m-example-fa-01/owl deleted"),
        "{}",
        stdout(&output)
    );
    assert!(!owl.exists());
    let branches = git(&fx.work(), &["branch", "--list", "m-example-fa-01/owl"]);
    assert_eq!(branches, "");
    assert_eq!(
        std::fs::read_to_string(fx.names_file()).unwrap(),
        "fox\nowl\n"
    );
}

#[test]
fn delete_pauses_the_thread_that_the_harness_holds() {
    if !common::dolt_installed() {
        eprintln!("skipped: dolt is not installed");
        return;
    }
    let fx = Fixture::new();
    let fox = fx.new_harness("fox", "M-EXAMPLE-FA-01");
    let thread = start_thread(&fx, &fox);
    assert_eq!(thread_row(&fx, &thread)["state"], "held");
    let output = fx.tsk(&["harness", "delete", "fox"]);
    assert_success(&output);
    let row = thread_row(&fx, &thread);
    assert_eq!(row["state"], "paused");
    assert!(
        row["latest_whats_next"]
            .as_str()
            .unwrap()
            .starts_with("Harness fox deleted at "),
        "{}",
        row["latest_whats_next"]
    );
    assert!(!fox.exists());
}

#[test]
fn the_harness_commands_are_in_the_help() {
    let fx = Fixture::new();
    let top = stdout(&fx.tsk(&["--help"]));
    assert!(top.contains("harness"), "{}", top);
    for sub in ["new", "list", "path", "cd", "sleep", "wake", "delete"] {
        let output = fx.tsk(&["harness", sub, "--help"]);
        assert_success(&output);
        assert!(!stdout(&output).contains('\u{2014}'), "{}", sub);
    }
}

#[test]
fn new_with_a_paused_thread_whose_task_has_a_ticket_uses_the_ticket_as_the_branch() {
    if !common::dolt_installed() {
        eprintln!("skipped: dolt is not installed");
        return;
    }
    let fx = Fixture::new();
    let fox = fx.new_harness("fox", "M-EXAMPLE-FA-01");
    assert_success(&fx.tsk_at(&fox, &["mission", "create", "M-EXAMPLE-FE", "Tickets"]));
    let started = fx.tsk_at(&fox, &["thread", "start", "M-EXAMPLE-FE"]);
    assert_success(&started);
    let thread = stdout(&started)
        .trim_end()
        .strip_prefix("started:")
        .unwrap()
        .to_string();
    let added = fx.tsk_at(&fox, &["task", "add", "M-EXAMPLE-FE", "Fix the wait"]);
    assert_success(&added);
    let task = stdout(&added).trim().to_string();
    assert_success(&fx.tsk_at(
        &fox,
        &[
            "task",
            "set",
            "M-EXAMPLE-FE",
            &task,
            "ext-tracking-id",
            "linear:TEAM1-546",
        ],
    ));
    assert_success(&fx.tsk_at(&fox, &["thread", "pause", "--bound", &task, "Hand over"]));

    let output = fx.tsk(&[
        "harness",
        "new",
        "--thread",
        &thread,
        "--name",
        "owl",
        "--no-claude",
        "--no-attach",
    ]);
    assert_success(&output);
    assert!(
        stdout(&output).contains("branch: TEAM1-546"),
        "{}",
        stdout(&output)
    );
    let owl = fx.trees().join("work").join("owl");
    assert_eq!(
        git(&owl, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "TEAM1-546"
    );
}

const MAIN_SENTENCE: &str = "This repo works on main: before you push, rebase on origin's main with `git rebase origin/main`, then push with `git push origin HEAD:main`. Open no pull request.";
const PR_SENTENCE: &str = "This repo uses pull requests: push m-example-fa-01/fox with `git push origin m-example-fa-01/fox` and open a pull request from it. Push nothing to main.";

fn new_fox(fx: &Fixture, extra: &[&str]) -> Output {
    let mut args = vec![
        "harness",
        "new",
        "--robot",
        "Marvin",
        "--mission",
        "M-EXAMPLE-FA-01",
        "--name",
        "fox",
        "--no-attach",
    ];
    args.extend_from_slice(extra);
    fx.tsk(&args)
}

fn claude_keys(fx: &Fixture) -> String {
    fx.tmux_lines()
        .into_iter()
        .find(|l| l.starts_with("send-keys") && l.contains("-l TSK_UNATTENDED=1 claude"))
        .unwrap_or_default()
        .replace("'\\''", "'")
}

#[test]
fn new_with_push_main_or_pr_states_the_workflow_and_records_it() {
    let fx = Fixture::new();
    let output = new_fox(&fx, &["--push", "main"]);
    assert_success(&output);
    assert!(
        stdout(&output).contains("push workflow: main, from the --push flag"),
        "{}",
        stdout(&output)
    );
    assert!(
        claude_keys(&fx).contains(MAIN_SENTENCE),
        "{}",
        claude_keys(&fx)
    );
    assert_eq!(fx.state("fox")["push"], "main");

    let fx = Fixture::new();
    assert_success(&new_fox(&fx, &["--push", "pr"]));
    assert!(
        claude_keys(&fx).contains(PR_SENTENCE),
        "{}",
        claude_keys(&fx)
    );
    assert_eq!(fx.state("fox")["push"], "pull-request");

    let output = fx.tsk(&["harness", "new", "--push", "sideways"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("not a push workflow"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn new_with_no_terminal_no_flag_and_no_stored_value_asks_the_agent_to_ask() {
    let fx = Fixture::new();
    let output = new_fox(&fx, &[]);
    assert_success(&output);
    assert!(
        stdout(&output).contains("There is no terminal, no --push and no stored push workflow"),
        "{}",
        stdout(&output)
    );
    assert!(
        claude_keys(&fx)
            .contains("Ask me whether to push to main or to open a pull request before you push."),
        "{}",
        claude_keys(&fx)
    );
    assert!(fx.state("fox")["push"].is_null());
}

#[test]
fn new_uses_the_workflow_in_the_config_file_asks_nothing_and_the_flag_overrides_it() {
    let fx = Fixture::new();
    std::fs::create_dir_all(fx.work().join(".tsk")).unwrap();
    std::fs::write(
        fx.work().join(".tsk").join("config.toml"),
        "[harness]\nworkflow = \"pull-request\"\n",
    )
    .unwrap();
    let output = new_fox(&fx, &[]);
    assert_success(&output);
    assert!(
        stdout(&output).contains("push workflow: pull-request, from .tsk/config.toml"),
        "{}",
        stdout(&output)
    );
    assert!(!stdout(&output).contains("Push to main or open"));
    assert!(
        claude_keys(&fx).contains(PR_SENTENCE),
        "{}",
        claude_keys(&fx)
    );
    assert_eq!(fx.state("fox")["push"], "pull-request");

    let fx = Fixture::new();
    std::fs::create_dir_all(fx.work().join(".tsk")).unwrap();
    std::fs::write(
        fx.work().join(".tsk").join("config.toml"),
        "[harness]\nworkflow = \"pull-request\"\n",
    )
    .unwrap();
    assert_success(&new_fox(&fx, &["--push", "main"]));
    assert!(
        claude_keys(&fx).contains(MAIN_SENTENCE),
        "{}",
        claude_keys(&fx)
    );
    let config = std::fs::read_to_string(fx.work().join(".tsk").join("config.toml")).unwrap();
    assert!(config.contains("pull-request"), "{}", config);

    std::fs::write(
        fx.work().join(".tsk").join("config.toml"),
        "[harness]\nworkflow = \"direct\"\n",
    )
    .unwrap();
    let err = assert_failure(&fx.tsk(&[
        "harness",
        "new",
        "--robot",
        "Marvin",
        "--mission",
        "M-EXAMPLE-FA-01",
        "--name",
        "owl",
        "--no-attach",
    ]));
    assert!(err.contains("harness.workflow"), "{}", err);
}

#[test]
fn new_reads_the_workflow_of_the_nexus_entry_before_the_config_file() {
    let fx = Fixture::new();
    attach_nexus_with_entry(&fx, r#","workflow":"main""#);
    std::fs::create_dir_all(fx.work().join(".tsk")).unwrap();
    std::fs::write(
        fx.work().join(".tsk").join("config.toml"),
        "[harness]\nworkflow = \"pull-request\"\n",
    )
    .unwrap();

    let output = new_fox(&fx, &[]);
    assert_success(&output);
    assert!(
        stdout(&output).contains("push workflow: main, from the nexus entry of this repo"),
        "{}",
        stdout(&output)
    );
    assert!(
        claude_keys(&fx).contains(MAIN_SENTENCE),
        "{}",
        claude_keys(&fx)
    );
    assert_eq!(fx.state("fox")["push"], "main");
}
