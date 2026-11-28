use std::ffi::OsStr;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::Value;

use crate::ledger::store::mysql::{Conn, Error as SqlError};
use crate::ledger::store::server::{self, Failure};
use crate::ledger::transport::{self, Transport};

pub const BRANCH: &str = "main";
pub const REMOTE: &str = "origin";

pub const NO_BATCH_VAR: &str = "TSK_NO_BATCH";

pub fn batching() -> bool {
    std::env::var_os(NO_BATCH_VAR).is_none_or(|value| value.is_empty() || value == "0")
}

pub const REMOTE_BRANCH_NAME: &str = "remotes/origin/main";

pub const NOT_INSTALLED: &str = "error: dolt is not installed.\n       \
     The SessionStart hook (ops/local/claude-session-start.sh) installs it; \
     otherwise download a release from https://github.com/dolthub/dolt/releases";

pub const SCHEMA: &[&str] = &[
    "create table manifest (k varchar(64) primary key, v text)",
    "create table threads (thread_id varchar(64) primary key, briefing_path varchar(1024) null, mission_id varchar(64) null)",
    "create table continuation_entries (thread_id varchar(64), seq int, entry longtext not null, primary key (thread_id, seq))",
    "create table thread_bindings (instance varchar(255) primary key, kind enum('cloud','worktree') not null, thread_id varchar(64) not null, registered_at varchar(32) not null)",
    "create table actors (name varchar(200) primary key, kind enum('human','robot') not null, registered_at varchar(32) not null, uid varchar(36) null, unique key actors_uid_unique (uid))",
    "create table instances (instance varchar(255) primary key, kind enum('cloud','worktree') not null, actor_name varchar(200) not null, registered_at varchar(32) not null)",
    "create table external_events (position bigint primary key, envelope longtext not null)",
    "create table watermark (id int primary key, processed_through bigint not null, updated_at varchar(32) not null)",
    "create table sessions (session varchar(255) primary key, instance varchar(255) not null, kind enum('cloud','worktree') not null, started_at varchar(32) not null)",
    "create table actor_names (actor_uid varchar(36) not null, name varchar(200) not null, from_at varchar(32) not null, until_at varchar(32) null, primary key (actor_uid, from_at))",
    "create table session_actors (session varchar(255) not null, actor_uid varchar(36) not null, role enum('primary','supporting') not null, joined_at varchar(32) not null, primary key (session, actor_uid))",
];

pub const MISSION_SCHEMA: &[&str] = &[
    "create table missions (\
     id varchar(64) not null primary key, \
     code varchar(64) null, \
     name varchar(255) not null, \
     category enum('operational','administrative') not null, \
     status enum('todo','in-progress','done') not null default 'todo', \
     parent varchar(64) null, \
     purpose longtext null, \
     decision_authority longtext null, \
     next_objective int not null default 1, \
     next_task int not null default 1, \
     next_question int not null default 1, \
     next_constraint int not null default 1, \
     next_out_of_scope int not null default 1, \
     unique key missions_code_unique (code), \
     constraint missions_parent_fk foreign key (parent) references missions (id))",
    "create table objective_outcomes (\
     mission_id varchar(64) not null, \
     seq int not null, \
     outcome longtext not null, \
     met boolean not null default false, \
     primary key (mission_id, seq), \
     constraint objective_outcomes_mission_fk foreign key (mission_id) references missions (id))",
    "create table mission_blocks (\
     mission_id varchar(64) not null, \
     blocked_by_id varchar(64) not null, \
     primary key (mission_id, blocked_by_id), \
     constraint mission_blocks_mission_fk foreign key (mission_id) references missions (id), \
     constraint mission_blocks_by_fk foreign key (blocked_by_id) references missions (id))",
    "create table mission_documents (\
     mission_id varchar(64) not null, \
     path varchar(1024) not null, \
     doc_id varchar(8) null, \
     role enum('intelligence','report','design') not null, \
     primary key (mission_id, path), \
     unique key mission_documents_doc_unique (mission_id, doc_id), \
     constraint mission_documents_mission_fk foreign key (mission_id) references missions (id))",
];

pub const LIST_SCHEMA: &[&str] = &[
    "create table mission_constraints (\
     mission_id varchar(64) not null, \
     seq int not null, \
     text longtext not null, \
     primary key (mission_id, seq), \
     constraint mission_constraints_mission_fk foreign key (mission_id) references missions (id))",
    "create table mission_out_of_scope (\
     mission_id varchar(64) not null, \
     seq int not null, \
     text longtext not null, \
     primary key (mission_id, seq), \
     constraint mission_out_of_scope_mission_fk foreign key (mission_id) references missions (id))",
];

pub const TASK_SCHEMA: &[&str] = &[
    "create table tasks (\
     mission_id varchar(64) not null, \
     seq int not null, \
     description longtext not null, \
     status enum('todo','in-progress','done') not null default 'todo', \
     uid varchar(36) null, \
     ext_tracking_id varchar(255) null, \
     primary key (mission_id, seq), \
     constraint tasks_mission_fk foreign key (mission_id) references missions (id))",
    "create table task_blocks (\
     mission_id varchar(64) not null, \
     task_seq int not null, \
     blocked_by_seq int not null, \
     primary key (mission_id, task_seq, blocked_by_seq), \
     constraint task_blocks_task_fk foreign key (mission_id, task_seq) references tasks (mission_id, seq), \
     constraint task_blocks_by_fk foreign key (mission_id, blocked_by_seq) references tasks (mission_id, seq))",
    "create table decisions (\
     mission_id varchar(64) not null, \
     seq int not null, \
     text longtext not null, \
     decided_by varchar(255) not null, \
     decided_on date not null, \
     task_seq int null, \
     adr_path varchar(1024) null, \
     uid varchar(36) null, \
     primary key (mission_id, seq), \
     constraint decisions_mission_fk foreign key (mission_id) references missions (id), \
     constraint decisions_task_fk foreign key (mission_id, task_seq) references tasks (mission_id, seq))",
    "create table questions (\
     mission_id varchar(64) not null, \
     seq int not null, \
     text longtext not null, \
     status enum('open','answered') not null default 'open', \
     answer longtext null, \
     answered_by varchar(255) null, \
     answered_on date null, \
     asked_on date not null, \
     uid varchar(36) null, \
     primary key (mission_id, seq), \
     constraint questions_mission_fk foreign key (mission_id) references missions (id))",
];

pub const LAYOUT_VERSION: i64 = 15;

pub fn init_sql(repo_id: Option<&str>, ledger_id: &str) -> String {
    let mut sql = String::new();
    for statement in SCHEMA
        .iter()
        .chain(MISSION_SCHEMA)
        .chain(LIST_SCHEMA)
        .chain(TASK_SCHEMA)
    {
        sql.push_str(statement);
        sql.push_str(";\n");
    }
    sql.push_str(&format!(
        "insert into manifest (k, v) values ('version', '{}');\n",
        LAYOUT_VERSION
    ));
    if let Some(id) = repo_id {
        sql.push_str(&format!(
            "insert into manifest (k, v) values ('repo_id', {});\n",
            lit(id)
        ));
    }
    sql.push_str(&format!(
        "insert into manifest (k, v) values ('ledger_id', {});\n",
        lit(ledger_id)
    ));
    sql
}

pub fn mint_uuid() -> String {
    let hex = crate::ledger::location::mint_token(32, "uuid");
    let mut chars: Vec<char> = hex.chars().collect();
    chars[12] = '4';
    chars[16] = ['8', '9', 'a', 'b'][(chars[16] as usize) % 4];
    let h: String = chars.into_iter().collect();
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

pub fn lit(text: &str) -> String {
    if text.is_empty() {
        return "''".to_string();
    }
    let mut hex = String::with_capacity(text.len() * 2);
    for byte in text.as_bytes() {
        hex.push_str(&format!("{:02x}", byte));
    }
    format!("CONVERT(X'{}' USING utf8mb4)", hex)
}

#[derive(Clone)]
pub struct Dolt {
    dir: PathBuf,
    served: bool,
}

enum Served<T> {
    Done(Result<T, String>),
    Fallback,
}

struct Procedure {
    before: Vec<String>,
    call: String,
    after: Vec<String>,
}

impl Procedure {
    fn call(call: String) -> Option<Procedure> {
        Some(Procedure {
            before: Vec::new(),
            call,
            after: Vec::new(),
        })
    }

    fn merge(call: String) -> Option<Procedure> {
        Some(Procedure {
            before: vec![
                "set @@session.dolt_allow_commit_conflicts = 1, @@session.dolt_force_transaction_commit = 1"
                    .to_string(),
            ],
            call,
            after: vec![
                "set @@session.dolt_allow_commit_conflicts = 0, @@session.dolt_force_transaction_commit = 0"
                    .to_string(),
            ],
        })
    }
}

fn procedure_call(args: &[String]) -> Option<Procedure> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["fetch", remote] => Procedure::call(format!("call dolt_fetch({})", lit(remote))),
        ["push", remote, branch] => {
            Procedure::call(format!("call dolt_push({}, {})", lit(remote), lit(branch)))
        }
        ["reset", "--hard", target] => {
            Procedure::call(format!("call dolt_reset('--hard', {})", lit(target)))
        }
        ["clean"] => Procedure::call("call dolt_clean()".to_string()),
        ["add", "-A"] => Procedure::call("call dolt_add('-A')".to_string()),
        ["commit", "-m", message] => {
            Procedure::call(format!("call dolt_commit('-m', {})", lit(message)))
        }
        ["merge", "--abort"] => Procedure::call("call dolt_merge('--abort')".to_string()),
        ["merge", "--no-commit", target] => {
            Procedure::merge(format!("call dolt_merge('--no-commit', {})", lit(target)))
        }
        ["merge", target] => Procedure::merge(format!("call dolt_merge({})", lit(target))),
        _ => None,
    }
}

pub const SERIALIZATION_ATTEMPTS: usize = 5;

pub fn is_serialization_failure(error: &str) -> bool {
    error.contains("serialization failure")
}

fn is_read_only_refusal(stderr: &str) -> bool {
    stderr.to_lowercase().contains("read only")
}

pub(crate) fn is_file_remote_store(dir: &Path) -> bool {
    dir.join(".dolt").is_dir()
        && transport::store_url(dir)
            .is_some_and(|url| Transport::of_url(&url) == Transport::FileRemote)
}

impl Dolt {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Dolt {
            dir: dir.into(),
            served: false,
        }
    }

    pub fn store(dir: impl Into<PathBuf>) -> Self {
        let dir = dir.into();
        let served = server::enabled() && is_file_remote_store(&dir);
        Dolt { dir, served }
    }

    fn serve<T>(
        &self,
        read_only: bool,
        run: impl FnMut(&mut Conn) -> Result<T, SqlError>,
    ) -> Served<T> {
        match server::with_connection(&self.dir, read_only, run) {
            Ok(value) => Served::Done(Ok(value)),
            Err(Failure::Unavailable) => Served::Fallback,
            Err(Failure::Failed(e)) => Served::Done(Err(server::failure_text(&e))),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn command(&self) -> Command {
        let mut command = Command::new("dolt");
        command
            .current_dir(&self.dir)
            .env("DOLT_DISABLE_EVENT_FLUSH", "1")
            .env("DOLT_REMOTE_INFO_BRANCH", "");
        crate::gitenv::apply(&mut command);
        if let Ok(Some(identity)) = crate::attribution::ledger_identity() {
            command.envs(identity.dolt_env());
        }
        command
    }

    fn spawn_error(e: std::io::Error) -> String {
        if e.kind() == std::io::ErrorKind::NotFound {
            NOT_INSTALLED.to_string()
        } else {
            format!("error: could not run dolt: {}", e)
        }
    }

    pub fn output<I, S>(&self, args: I) -> Result<(Vec<String>, Output), String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let args: Vec<String> = args
            .into_iter()
            .map(|a| a.as_ref().to_string_lossy().into_owned())
            .collect();
        if args.first().map(String::as_str) == Some("commit") {
            crate::attribution::ledger_identity()?;
        }
        if self.served {
            if let Some(procedure) = procedure_call(&args) {
                if let Some(output) = self.serve_procedure(&procedure) {
                    return Ok((args, output));
                }
            }
        }
        let mut output = self
            .command()
            .args(&args)
            .output()
            .map_err(Self::spawn_error)?;
        if !output.status.success()
            && is_read_only_refusal(&String::from_utf8_lossy(&output.stderr))
            && server::stop_if_running(&self.dir)
        {
            output = self
                .command()
                .args(&args)
                .output()
                .map_err(Self::spawn_error)?;
        }
        Ok((args, output))
    }

    fn serve_procedure(&self, procedure: &Procedure) -> Option<Output> {
        let outcome = server::with_connection(&self.dir, false, |conn| {
            for statement in &procedure.before {
                conn.query(statement)?;
            }
            conn.set_timeout(Some(server::network_timeout()))?;
            let result = conn.query(&procedure.call);
            conn.set_timeout(Some(server::query_timeout()))?;
            for statement in &procedure.after {
                conn.query(statement)?;
            }
            result
        });
        let (code, stderr) = match outcome {
            Ok(_) => (0, String::new()),
            Err(Failure::Unavailable) => return None,
            Err(Failure::Failed(SqlError::Server { message, .. })) => (1, message),
            Err(Failure::Failed(other)) => (1, other.to_string()),
        };
        Some(Output {
            status: std::os::unix::process::ExitStatusExt::from_raw(code << 8),
            stdout: Vec::new(),
            stderr: stderr.into_bytes(),
        })
    }

    pub fn run<I, S>(&self, args: I) -> Result<String, String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let (args, output) = self.output(args)?;
        if !output.status.success() {
            return Err(failure_message(&args, &output));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    pub fn rows(&self, sql: &str) -> Result<Vec<Value>, String> {
        if self.served {
            if let Served::Done(result) =
                self.serve(server::is_read_only(sql), |conn| conn.query(sql))
            {
                return result.map(server::flatten);
            }
        }
        let args = vec!["sql".to_string(), "-r".to_string(), "json".to_string()];
        let stdout = self.pipe(&args, sql)?;
        parse_rows(&stdout)
    }

    pub fn rows_each(&self, queries: &[String]) -> Result<Vec<Vec<Value>>, String> {
        if queries.is_empty() {
            return Ok(Vec::new());
        }
        if !batching() {
            return Err(format!(
                "error: batched reads are off ({} is set)",
                NO_BATCH_VAR
            ));
        }
        if self.served {
            let read_only = queries.iter().all(|q| server::is_read_only(q));
            let served = self.serve(read_only, |conn| {
                let mut results = Vec::with_capacity(queries.len());
                for query in queries {
                    results.push(server::flatten(conn.query(query)?));
                }
                Ok(results)
            });
            if let Served::Done(result) = served {
                return result;
            }
        }
        let script: String = queries.iter().map(|q| format!("{};\n", q)).collect();
        let args = vec!["sql".to_string(), "-r".to_string(), "json".to_string()];
        let stdout = self.pipe(&args, &script)?;
        let results = parse_result_sets(&stdout)?;
        if results.len() != queries.len() {
            return Err(format!(
                "error: dolt printed {} result sets for {} queries",
                results.len(),
                queries.len()
            ));
        }
        Ok(results)
    }

    pub fn rows_each_after(
        &self,
        writes: &[String],
        queries: &[String],
    ) -> Result<Vec<Vec<Value>>, String> {
        if writes.is_empty() {
            return self.rows_each(queries);
        }
        if queries.is_empty() {
            return Ok(Vec::new());
        }
        if !batching() {
            return Err(format!(
                "error: batched reads are off ({} is set)",
                NO_BATCH_VAR
            ));
        }
        if self.served {
            let served = self.serve(false, |conn| {
                for write in writes {
                    conn.query(write.trim_end().trim_end_matches(';'))?;
                }
                let mut results = Vec::with_capacity(queries.len());
                for query in queries {
                    results.push(server::flatten(conn.query(query)?));
                }
                Ok(results)
            });
            if let Served::Done(result) = served {
                return result;
            }
        }
        let script: String = writes
            .iter()
            .chain(queries.iter())
            .map(|q| format!("{};\n", q.trim_end().trim_end_matches(';')))
            .collect();
        let args = vec!["sql".to_string(), "-r".to_string(), "json".to_string()];
        let stdout = self.pipe(&args, &script)?;
        let mut results = parse_result_sets(&stdout)?;
        if results.len() < queries.len() {
            return Err(format!(
                "error: dolt printed {} result sets for {} queries",
                results.len(),
                queries.len()
            ));
        }
        Ok(results.split_off(results.len() - queries.len()))
    }

    pub fn exec(&self, sql: &str) -> Result<(), String> {
        let mut attempt = 1;
        loop {
            match self.exec_once(sql) {
                Err(e) if is_serialization_failure(&e) && attempt < SERIALIZATION_ATTEMPTS => {
                    eprintln!(
                        "note: another writer changed the ledger store at the same time; writing again (attempt {} of {})",
                        attempt + 1,
                        SERIALIZATION_ATTEMPTS
                    );
                    std::thread::sleep(transport::retry_wait());
                    attempt += 1;
                }
                other => return other,
            }
        }
    }

    fn exec_once(&self, sql: &str) -> Result<(), String> {
        if self.served {
            let script = format!("start transaction;\n{}\ncommit;\n", sql);
            if let Served::Done(result) = self.serve(false, |conn| conn.query(&script).map(|_| ()))
            {
                return result;
            }
        }
        let script = format!("start transaction;\n{}\ncommit;\n", sql);
        let args = vec!["sql".to_string()];
        self.pipe(&args, &script).map(|_| ())
    }

    fn pipe(&self, args: &[String], input: &str) -> Result<String, String> {
        let mut child = self
            .command()
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(Self::spawn_error)?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(input.as_bytes())
                .map_err(|e| format!("error: could not write to dolt {}: {}", args.join(" "), e))?;
        }
        let output = child
            .wait_with_output()
            .map_err(|e| format!("error: could not run dolt: {}", e))?;
        if !output.status.success() {
            if is_read_only_refusal(&String::from_utf8_lossy(&output.stderr))
                && server::stop_if_running(&self.dir)
            {
                return self.pipe(args, input);
            }
            return Err(failure_message(args, &output));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    pub fn count(&self, sql: &str) -> Result<i64, String> {
        Ok(first_count(&self.rows(sql)?))
    }

    pub fn head_hash(&self) -> Result<String, String> {
        self.hash_of("HEAD")
    }

    pub fn hash_of(&self, revision: &str) -> Result<String, String> {
        let rows = self.rows(&format!("select hashof({}) as h", lit(revision)))?;
        rows.first()
            .and_then(|row| text(row, "h"))
            .ok_or_else(|| format!("error: dolt could not resolve {}", revision))
    }
}

pub fn first_count(rows: &[Value]) -> i64 {
    rows.first()
        .and_then(|row| row.as_object())
        .and_then(|map| map.values().next())
        .and_then(number)
        .unwrap_or(0)
}

fn number(value: &Value) -> Option<i64> {
    match value {
        Value::Number(n) => n.as_i64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

pub fn ensure_identity() -> Result<(), String> {
    static ENSURED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if ENSURED.load(std::sync::atomic::Ordering::Relaxed) {
        return Ok(());
    }
    ensure_identity_once()?;
    ENSURED.store(true, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

fn identity_in_global_config() -> bool {
    let root = ["DOLT_ROOT_PATH", "HOME"]
        .iter()
        .find_map(|name| std::env::var_os(name).filter(|value| !value.is_empty()));
    match root {
        Some(root) => identity_in_global_config_at(Path::new(&root)),
        None => false,
    }
}

fn identity_in_global_config_at(root: &Path) -> bool {
    let file = root.join(".dolt").join("config_global.json");
    std::fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|config| {
            config
                .get("user.name")
                .and_then(Value::as_str)
                .map(|name| !name.trim().is_empty())
        })
        .unwrap_or(false)
}

fn ensure_identity_once() -> Result<(), String> {
    if identity_in_global_config() {
        return Ok(());
    }
    let here = Dolt::new(".");
    let (_, output) = here.output(["config", "--global", "--get", "user.name"])?;
    let name = String::from_utf8_lossy(&output.stdout);
    if output.status.success() && !name.trim().is_empty() {
        return Ok(());
    }
    here.run(["config", "--global", "--add", "user.name", "tsk"])?;
    here.run(["config", "--global", "--add", "user.email", "tsk@localhost"])?;
    Ok(())
}

pub fn text(row: &Value, column: &str) -> Option<String> {
    row.get(column).and_then(Value::as_str).map(str::to_string)
}

pub fn integer(row: &Value, column: &str) -> Option<i64> {
    row.get(column).and_then(number)
}

pub fn flag(row: &Value, column: &str) -> bool {
    match row.get(column) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_i64() == Some(1),
        Some(Value::String(text)) => matches!(text.trim(), "1" | "true"),
        _ => false,
    }
}

fn parse_result_sets(stdout: &str) -> Result<Vec<Vec<Value>>, String> {
    let mut sets = Vec::new();
    for result in serde_json::Deserializer::from_str(stdout).into_iter::<Value>() {
        let result =
            result.map_err(|e| format!("error: dolt printed output that is not JSON: {}", e))?;
        sets.push(match result.get("rows") {
            Some(Value::Array(found)) => found.clone(),
            _ => Vec::new(),
        });
    }
    Ok(sets)
}

fn parse_rows(stdout: &str) -> Result<Vec<Value>, String> {
    let mut rows = Vec::new();
    for result in serde_json::Deserializer::from_str(stdout).into_iter::<Value>() {
        let result =
            result.map_err(|e| format!("error: dolt printed output that is not JSON: {}", e))?;
        if let Some(Value::Array(found)) = result.get("rows") {
            rows.extend(found.iter().cloned());
        }
    }
    Ok(rows)
}

pub fn failure_message(args: &[String], output: &Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let detail = if stderr.trim().is_empty() {
        stdout.trim().to_string()
    } else {
        stderr.trim().to_string()
    };
    let status = match output.status.code() {
        Some(code) => format!("exit status {}", code),
        None => "terminated by a signal".to_string(),
    };
    let shown = args.join(" ");
    let shown: String = shown.chars().take(200).collect();
    if detail.is_empty() {
        format!("error: dolt {} failed ({})", shown, status)
    } else {
        format!("error: dolt {} failed ({}):\n{}", shown, status, detail)
    }
}

#[allow(dead_code)]
pub fn available() -> bool {
    Command::new("dolt")
        .arg("version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_serialization_failure_is_recognised_in_the_server_and_command_line_forms() {
        let message = "serialization failure: this transaction conflicts with a committed transaction from another client, try restarting transaction.";
        assert!(is_serialization_failure(&format!(
            "error: dolt sql failed:\n{}",
            message
        )));
        assert!(is_serialization_failure(message));
        assert!(!is_serialization_failure(
            "error: dolt sql failed:\nduplicate primary key given: [1]"
        ));
    }

    #[test]
    fn lit_hex_encodes_so_quotes_and_semicolons_stay_data() {
        assert_eq!(lit(""), "''");
        assert_eq!(lit("a"), "CONVERT(X'61' USING utf8mb4)");
        let hostile = lit("x'); drop table threads; --");
        assert!(!hostile.contains("drop"));
        assert!(hostile.starts_with("CONVERT(X'"));
    }

    #[test]
    fn writes_run_before_the_queries_in_one_process_and_are_not_counted() {
        if !available() {
            eprintln!("note: dolt is not installed; skipping");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let db = Dolt::new(dir.path());
        db.run(["init", "--name", "t", "--email", "t@t"]).unwrap();
        db.exec("create table t (a int primary key);").unwrap();

        let sets = db
            .rows_each_after(
                &["insert into t values (1);".to_string()],
                &[
                    "select count(*) as c from t".to_string(),
                    "select a from t".to_string(),
                ],
            )
            .unwrap();
        assert_eq!(sets.len(), 2);
        assert_eq!(first_count(&sets[0]), 1);
        assert_eq!(integer(&sets[1][0], "a"), Some(1));

        let sets = db
            .rows_each_after(&[], &["select count(*) as c from t".to_string()])
            .unwrap();
        assert_eq!(first_count(&sets[0]), 1);

        assert!(db
            .rows_each_after(
                &["insert into t values (1)".to_string()],
                &["select 1".to_string()],
            )
            .is_err());
    }

    #[test]
    fn rows_are_read_from_every_result_set() {
        let rows =
            parse_rows("{\"rows\": [{\"a\":1}]}\n{}\n{\"rows\": [{\"b\":\"x\"}]}\n").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(integer(&rows[0], "a"), Some(1));
        assert_eq!(text(&rows[1], "b").as_deref(), Some("x"));
        assert!(parse_rows("{}\n").unwrap().is_empty());
        assert!(parse_rows("").unwrap().is_empty());
    }

    #[test]
    fn init_sql_creates_every_table_and_the_manifest_rows() {
        let sql = init_sql(Some("work-api"), "11111111-2222-4333-8444-555555555555");
        for table in [
            "manifest",
            "threads",
            "continuation_entries",
            "thread_bindings",
            "actor_names",
            "session_actors",
            "external_events",
            "watermark",
            "missions",
            "objective_outcomes",
            "mission_blocks",
            "mission_documents",
            "tasks",
            "task_blocks",
            "decisions",
            "questions",
        ] {
            assert!(
                sql.contains(&format!("create table {} ", table)),
                "{}",
                table
            );
        }
        assert!(!sql.contains("create table documents"));
        assert!(!sql.contains("cloud_session_bindings"));
        assert!(sql.contains("kind enum('cloud','worktree') not null"));
        assert!(sql.contains("create table actors (name varchar(200) primary key, kind enum('human','robot') not null, registered_at varchar(32) not null, uid varchar(36) null, unique key actors_uid_unique (uid))"));
        assert!(!sql.contains("create table bindings "));
        assert!(sql.contains("create table instances (instance varchar(255) primary key, kind enum('cloud','worktree') not null, actor_name varchar(200) not null"));
        assert!(sql.contains("create table sessions (session varchar(255) primary key, instance varchar(255) not null, kind enum('cloud','worktree') not null, started_at varchar(32) not null)"));
        assert!(sql.contains("('version', '15')"));
        assert!(sql.contains("id varchar(64) not null primary key, code varchar(64) null, name"));
        assert!(sql.contains("unique key missions_code_unique (code)"));
        assert!(sql.contains("mission_id varchar(64) null"));
        assert!(sql.contains("briefing_path varchar(1024) null"));
        assert!(sql.contains("'repo_id'"));
        assert!(!init_sql(None, "11111111-2222-4333-8444-555555555555").contains("repo_id"));
        assert!(init_sql(None, "11111111-2222-4333-8444-555555555555").contains("ledger_id"));
    }

    #[test]
    fn a_user_in_the_global_config_file_is_found_without_dolt() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join(".dolt");
        std::fs::create_dir_all(&config).unwrap();
        let file = config.join("config_global.json");
        let check = |text: Option<&str>| {
            match text {
                Some(text) => std::fs::write(&file, text).unwrap(),
                None => {
                    let _ = std::fs::remove_file(&file);
                }
            }
            identity_in_global_config_at(dir.path())
        };
        assert!(!check(None));
        assert!(!check(Some("not json")));
        assert!(!check(Some("{\"user.email\":\"a@b\"}")));
        assert!(!check(Some("{\"user.name\":\" \"}")));
        assert!(check(Some(
            "{\"user.email\":\"a@b\",\"user.name\":\"tsk\"}"
        )));
    }

    #[test]
    fn flag_reads_booleans_and_ones() {
        let row: Value = serde_json::from_str("{\"a\":true,\"b\":1,\"c\":0}").unwrap();
        assert!(flag(&row, "a"));
        assert!(flag(&row, "b"));
        assert!(!flag(&row, "c"));
        assert!(!flag(&row, "missing"));
    }
}

#[cfg(test)]
mod uuid_tests {
    use super::*;

    #[test]
    fn a_minted_uuid_has_the_version_4_form() {
        let uuid = mint_uuid();
        assert_eq!(uuid.len(), 36);
        let parts: Vec<&str> = uuid.split('-').collect();
        assert_eq!(
            parts.iter().map(|p| p.len()).collect::<Vec<_>>(),
            vec![8, 4, 4, 4, 12]
        );
        assert!(parts[2].starts_with('4'));
        assert!("89ab".contains(&parts[3][..1]));
        assert_ne!(mint_uuid(), uuid);
    }
}
