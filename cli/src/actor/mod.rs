//! The `tsk actor` commands. An actor is a human or a robot, with a name and a kind, and
//! its identity persists outside any harness instance: a row of `actors`. A harness
//! instance is the running harness, a cloud session or a code worktree of a clone, keyed
//! as `bindings.actor` is. It registers as an actor, which is a row of `instances`, and
//! that is separate from binding to a thread.

use clap::Subcommand;
use serde::Serialize;

use crate::ledger::store::{
    ActorKind, ActorNameRow, ActorRole, ActorRow, BindingKind, InstanceRow, LedgerStore,
    SessionActorRow,
};
use crate::mission::table::print_lines;
use crate::thread::binding::no_clone_id;
use crate::thread::clock::utc_now;
use crate::thread::session::Session;

/// The longest name `tsk actor register` accepts, in characters: the width of
/// `actors.name`.
pub const NAME_MAX_CHARS: usize = 200;

/// Said on stderr after a registration: a local write (ADR 0019).
const NOT_PUBLISHED_NOTE: &str = "note: the registration is a local write; it goes out with the next push (thread start, pause or stop, or tsk ledger push)";

#[derive(Subcommand)]
pub enum ActorCommands {
    #[command(
        about = "Register this session or worktree as an actor, by name and kind. A new name makes the actor and prints registered <name> (<kind>). A name already registered must have the same kind, and then this session or worktree joins it: <name> (<kind>) is now this session's actor, or this worktree's actor. A name registered with the other kind is refused with exit status 1. Needs no thread binding. The change is a local write: it goes out with the next push (thread start, pause or stop, or tsk ledger push)"
    )]
    Register {
        #[arg(help = "The actor's name: 1 to 200 characters, not starting with /")]
        name: String,
        #[arg(
            long,
            value_parser = ["human", "robot"],
            help = "What the actor is: a person, or a program such as a coding agent"
        )]
        kind: String,
    },
    #[command(
        about = "Attach this session or worktree to an existing robot, by name. Creates no actor, and exits with status 1 when no robot has the name. Prints attached existing robot <name> (uid <uid>)",
        long_about = "Attach this session or worktree to a robot that is already registered, by name. The robot becomes the primary actor of this session and the actor of this worktree. The command creates no actor: it exits with status 1 when no robot has the name, or when the name belongs to a human. Run tsk actor list to see the registered actors. Needs no thread binding. The change is a local write: it goes out with the next push (thread start, pause or stop, or tsk ledger push)"
    )]
    Attach {
        #[arg(help = "The name of an existing robot, as tsk actor list prints it")]
        name: String,
    },
    #[command(
        about = "Add an actor, by uid, to the current session as a supporting actor, or as its primary actor with --primary (the earlier primary becomes supporting). --session names another session by its URN. Refuses an unknown uid. A human who supervises a robot's session joins it this way, and a human joining the current session sets tsk.supervised in the worktree git config, which tsk thread session-start removes. A local write"
    )]
    Join {
        #[arg(
            help = "The actor's uid, as tsk actor list prints it, or its URN urn:tsk:actor:<uid>"
        )]
        uid: String,
        #[arg(long, help = "Make the actor the session's primary actor")]
        primary: bool,
        #[arg(
            long,
            value_name = "URN",
            help = "The session to join, by URN; the current session when omitted"
        )]
        session: Option<String>,
    },
    #[command(
        about = "Print the name of the primary actor of this session, or no actor registered. The actor is read from the session, else from the latest session of this harness instance, else from the instance's own registration (a ledger below layout 12)"
    )]
    Name,
    #[command(
        name = "git-identity",
        about = "Write the registered robot's git identity to the repo's local git config, when [attribution] identity is robot: user.name, user.email, gpg.format, user.signingkey and commit.gpgsign. The key comes from TSK_ROBOT_SIGNING_KEY. With the default identity, or a human actor, nothing is written. tsk actor register runs it after a registration"
    )]
    GitIdentity,
    #[command(
        name = "commit-msg",
        hide = true,
        about = "The commit-msg hook that tsk thread session-start writes when [attribution] identity is robot: replace the Claude-Session and Co-Authored-By: Claude trailers of the message in <FILE> with Agent-Session: <session URN>. When [attribution] co_author is set and the session is supervised (tsk.supervised in the worktree git config), add Co-authored-by: <co_author> after it, once. Exit 0 whatever happens"
    )]
    CommitMsg {
        #[arg(help = "The commit message file git passes to the hook")]
        file: std::path::PathBuf,
    },
    #[command(
        about = "List the actors, one per line: name, kind, state, missions, uid, and the harness instances that ran as it. The state of a robot is free, or busy (holds <thread id> <mission>) while it holds a thread (ADR 0032), read from the ledger alone; a human has -. The missions are those of the robot's threads, the held thread's mission first, at most 3 and then +N. The aligned columns are for a person; --porcelain prints name, kind, state, uid and the instances (- for none, comma-separated otherwise) tab-separated, for scripts; --json prints the full records with the URN, the name history, the state and the missions"
    )]
    #[command(
        about = "Remove an actor, by name: its record, its name history, the harness instances registered as it and its links to sessions. Threads and pause entries stay, and a pause it wrote keeps its writer. Prints removed <name> (<kind>). Exit status 1 when no actor has the name. A local write: it goes out with the next push"
    )]
    Remove {
        #[arg(help = "The actor's name")]
        name: String,
    },
    List {
        #[arg(long, help = "Print the full records as JSON")]
        json: bool,
        #[arg(
            long,
            hide = true,
            value_delimiter = ',',
            value_name = "SESSION_ID",
            help = "Accepted and ignored since 0.65.0: a robot is busy while it holds a thread (ADR 0032)"
        )]
        open: Option<Vec<String>>,
        #[arg(
            long,
            help = "Print tab-separated columns, the stable form for scripts, instead of aligned columns"
        )]
        porcelain: bool,
    },
}

/// The actor a harness instance is registered as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Current {
    pub name: String,
    /// The kind from the `actors` row. `None` when the instance names an actor that has
    /// no row, which no `tsk` command writes.
    pub kind: Option<ActorKind>,
    /// The uid of the actor (ADR 0030). `None` on a ledger below layout 12.
    pub uid: Option<String>,
}

impl Current {
    /// `<name> (<kind>)`, or the name alone with no kind.
    pub fn label(&self) -> String {
        match self.kind {
            Some(kind) => format!("{} ({})", self.name, kind.as_str()),
            None => self.name.clone(),
        }
    }
}

/// The primary actor of this session, from the local ledger store as it is: no fetch. Read
/// from the session's own actors; else from the latest recorded session of the same harness
/// instance that has a primary; else from the instance's own registration, the link a
/// ledger below layout 12 holds (ADR 0030). `None` when none of them names an actor, when
/// there is no ledger store yet, and when the clone has no clone ID.
pub fn current(session: &Session) -> Result<Option<Current>, String> {
    if !session.store.exists_locally()? {
        return Ok(None);
    }
    let Some((instance, _)) = session.actor_key()? else {
        return Ok(None);
    };
    let store = session.store.as_ref();
    let actors = store.actors_list()?;
    let by_uid = |uid: &str| -> Option<Current> {
        actors
            .iter()
            .find(|actor| actor.uid.as_deref() == Some(uid))
            .map(|actor| Current {
                name: actor.name.clone(),
                kind: Some(actor.kind),
                uid: actor.uid.clone(),
            })
    };
    let session_actors = store.session_actors_list()?;
    let primary_of = |urn: &str| -> Option<Current> {
        session_actors
            .iter()
            .find(|row| row.session == urn && row.role == ActorRole::Primary)
            .and_then(|row| by_uid(&row.actor_uid))
    };
    if let Some(urn) = session.session_urn() {
        if let Some(current) = primary_of(&urn) {
            return Ok(Some(current));
        }
    }
    // The latest session of this instance that has a primary actor.
    let mut sessions: Vec<_> = store
        .sessions_list()?
        .into_iter()
        .filter(|row| row.instance == instance)
        .collect();
    sessions.sort_by(|a, b| a.started_at.cmp(&b.started_at));
    if let Some(current) = sessions
        .iter()
        .rev()
        .find_map(|row| primary_of(&row.session))
    {
        return Ok(Some(current));
    }
    let Some(row) = store
        .instances_list()?
        .into_iter()
        .find(|row| row.instance == instance)
    else {
        return Ok(None);
    };
    let actor = actors.iter().find(|actor| actor.name == row.actor_name);
    Ok(Some(Current {
        name: row.actor_name,
        kind: actor.map(|actor| actor.kind),
        uid: actor.and_then(|actor| actor.uid.clone()),
    }))
}

/// The actors of a session, as `tsk session actor` prints them: the primary first, then the
/// supporting actors in the order they joined. Empty when the session has none recorded.
pub fn actors_of_session(
    store: &dyn LedgerStore,
    urn: &str,
) -> Result<Vec<(ActorRole, ActorRow)>, String> {
    let actors = store.actors_list()?;
    let mut rows: Vec<(ActorRole, ActorRow)> = store
        .session_actors_list()?
        .into_iter()
        .filter(|row| row.session == urn)
        .filter_map(|row| {
            actors
                .iter()
                .find(|actor| actor.uid.as_deref() == Some(row.actor_uid.as_str()))
                .map(|actor| (row.role, actor.clone()))
        })
        .collect();
    rows.sort_by_key(|(role, _)| *role != ActorRole::Primary);
    Ok(rows)
}

/// The start of every actor URN (ADR 0030).
pub const URN_PREFIX: &str = "urn:tsk:actor:";

/// `urn:tsk:actor:<uid>`.
pub fn actor_urn(uid: &str) -> String {
    format!("{}{}", URN_PREFIX, uid)
}

/// The uid in a `tsk actor join` argument: the uid itself, or the URN.
pub fn uid_of_argument(text: &str) -> &str {
    text.trim().strip_prefix(URN_PREFIX).unwrap_or(text.trim())
}

/// Join a session: the actor `uid` becomes its primary or a supporting actor. Refuses an
/// unknown uid.
pub fn join(
    store: &dyn LedgerStore,
    session_urn: &str,
    uid: &str,
    role: ActorRole,
    now: &str,
) -> Result<ActorRow, String> {
    let actor = store
        .actors_list()?
        .into_iter()
        .find(|actor| actor.uid.as_deref() == Some(uid))
        .ok_or_else(|| {
            format!(
                "error: no actor has the uid {}; tsk actor list prints the uids",
                uid
            )
        })?;
    store.session_actor_set(&SessionActorRow {
        session: session_urn.to_string(),
        actor_uid: uid.to_string(),
        role,
        joined_at: now.to_string(),
    })?;
    Ok(actor)
}

/// The check a name passes before it is registered: not empty, at most
/// [`NAME_MAX_CHARS`] characters, and not starting with `/`.
pub fn check_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("error: the name is empty".to_string());
    }
    let length = name.chars().count();
    if length > NAME_MAX_CHARS {
        return Err(format!(
            "error: the name is {} characters long; the limit is {}",
            length, NAME_MAX_CHARS
        ));
    }
    if name.starts_with('/') {
        return Err("error: a name cannot start with /".to_string());
    }
    Ok(())
}

/// What `tsk actor register` did.
#[derive(Debug, PartialEq, Eq)]
pub enum Registered {
    /// The name was new: the actor was made, and this session registered as it.
    New,
    /// The name existed with the same kind: this session registered as it.
    Joined,
}

/// Register as the actor `name` of kind `kind`: see [`ActorCommands::Register`]. The actor
/// becomes the primary actor of the session `session_urn` when one is known (ADR 0030). The
/// instance row is written too, for a reader of the older link. Returns what happened and
/// the actor's uid, which is `None` only on a ledger that has no uids yet.
pub fn register(
    store: &dyn LedgerStore,
    instance: &str,
    instance_kind: BindingKind,
    session_urn: Option<&str>,
    name: &str,
    kind: ActorKind,
    now: &str,
) -> Result<(Registered, Option<String>), String> {
    check_name(name)?;
    let existing = store
        .actors_list()?
        .into_iter()
        .find(|actor| actor.name == name);
    let (outcome, uid) = match existing {
        Some(actor) if actor.kind != kind => {
            return Err(format!(
                "error: {} is registered as a {}",
                name,
                actor.kind.as_str()
            ))
        }
        Some(actor) => (Registered::Joined, actor.uid),
        None => {
            let uid = crate::ledger::dolt::mint_uuid();
            store.actor_add(&ActorRow {
                name: name.to_string(),
                kind,
                registered_at: now.to_string(),
                uid: Some(uid.clone()),
            })?;
            (Registered::New, Some(uid))
        }
    };
    store.instance_set(&InstanceRow {
        instance: instance.to_string(),
        kind: instance_kind,
        actor_name: name.to_string(),
        registered_at: now.to_string(),
    })?;
    // An actor that joined an existing name on a ledger upgraded by this write has a uid
    // now: read it back.
    let uid = match uid {
        Some(uid) => Some(uid),
        None => store
            .actors_list()?
            .into_iter()
            .find(|actor| actor.name == name)
            .and_then(|actor| actor.uid),
    };
    if let (Some(urn), Some(uid)) = (session_urn, uid.as_deref()) {
        store.session_actor_set(&SessionActorRow {
            session: urn.to_string(),
            actor_uid: uid.to_string(),
            role: ActorRole::Primary,
            joined_at: now.to_string(),
        })?;
    }
    Ok((outcome, uid))
}

pub fn find_robot(actors: Vec<ActorRow>, name: &str) -> Result<ActorRow, String> {
    actors
        .into_iter()
        .find(|actor| actor.name == name && actor.kind == ActorKind::Robot)
        .ok_or_else(|| {
            format!(
                "error: no robot is named {}: run tsk actor list to see the registered actors",
                name
            )
        })
}

pub fn attach(
    store: &dyn LedgerStore,
    instance: &str,
    instance_kind: BindingKind,
    session_urn: Option<&str>,
    name: &str,
    now: &str,
) -> Result<Option<String>, String> {
    find_robot(store.actors_list()?, name)?;
    let (_, uid) = register(
        store,
        instance,
        instance_kind,
        session_urn,
        name,
        ActorKind::Robot,
        now,
    )?;
    Ok(uid)
}

pub fn render_attached(name: &str, uid: Option<&str>) -> String {
    format!(
        "attached existing robot {} (uid {})",
        name,
        uid.unwrap_or("-")
    )
}

/// The line `tsk actor register` prints.
pub fn render_registered(
    outcome: &Registered,
    name: &str,
    kind: ActorKind,
    instance_kind: BindingKind,
) -> String {
    match outcome {
        Registered::New => format!("registered {} ({})", name, kind.as_str()),
        Registered::Joined => format!(
            "{} ({}) is now this {}'s actor",
            name,
            kind.as_str(),
            match instance_kind {
                BindingKind::Cloud => "session",
                BindingKind::Worktree => "worktree",
            }
        ),
    }
}

/// One actor as `tsk actor list --json` prints it.
#[derive(Debug, PartialEq, Serialize)]
pub struct JsonActor {
    pub name: String,
    pub kind: &'static str,
    pub registered_at: String,
    /// The uid (ADR 0030), and the URN `urn:tsk:actor:<uid>`. Null on a ledger below layout 12.
    pub uid: Option<String>,
    pub urn: Option<String>,
    /// The names the actor has held, oldest first; the last has no `until`.
    pub names: Vec<JsonName>,
    /// The harness instances registered as the actor, oldest registration first.
    pub instances: Vec<JsonInstance>,
    /// For a robot: free, or `busy (holds <thread id> <mission>)`. Null for a human.
    pub state: Option<String>,
    /// For a robot: the missions of its threads, the held thread's mission first, then the
    /// others latest first, each once. Empty for a human.
    pub missions: Vec<String>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct JsonName {
    pub name: String,
    pub from: String,
    pub until: Option<String>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct JsonInstance {
    pub instance: String,
    pub kind: &'static str,
    pub registered_at: String,
}

/// The actors with their name history and instances, in the order of `actors`.
pub fn listed(
    actors: &[ActorRow],
    instances: &[InstanceRow],
    names: &[ActorNameRow],
) -> Vec<JsonActor> {
    actors
        .iter()
        .map(|actor| JsonActor {
            name: actor.name.clone(),
            kind: actor.kind.as_str(),
            registered_at: actor.registered_at.clone(),
            uid: actor.uid.clone(),
            urn: actor.uid.as_deref().map(actor_urn),
            names: names
                .iter()
                .filter(|row| Some(row.actor_uid.as_str()) == actor.uid.as_deref())
                .map(|row| JsonName {
                    name: row.name.clone(),
                    from: row.from_at.clone(),
                    until: row.until_at.clone(),
                })
                .collect(),
            instances: instances
                .iter()
                .filter(|row| row.actor_name == actor.name)
                .map(|row| JsonInstance {
                    instance: row.instance.clone(),
                    kind: row.kind.as_str(),
                    registered_at: row.registered_at.clone(),
                })
                .collect(),
            state: None,
            missions: Vec::new(),
        })
        .collect()
}

/// The tab-separated line of one actor: name, kind, uid (`-` with none), and its instances
/// joined by commas, or `-` with none.
pub fn list_line(actor: &JsonActor) -> String {
    let instances = if actor.instances.is_empty() {
        "-".to_string()
    } else {
        actor
            .instances
            .iter()
            .map(|row| row.instance.as_str())
            .collect::<Vec<_>>()
            .join(",")
    };
    format!(
        "{}\t{}\t{}\t{}\t{}",
        actor.name,
        actor.kind,
        actor.state.as_deref().unwrap_or("-"),
        actor.uid.as_deref().unwrap_or("-"),
        instances
    )
}

/// The column headings of the aligned `tsk actor list`.
pub const LIST_HEADER: &str = "NAME\tKIND\tSTATE\tMISSIONS\tUID\tSESSIONS";

/// Shorten one session or instance key for the aligned list. A cloud key
/// (`cse_...`) loses its prefix and keeps its last 8 characters, since cloud ids share a
/// long common prefix. Another key of 20 characters or fewer stays whole, a longer one
/// keeps its last 8.
pub fn short_key(key: &str) -> String {
    let (body, cloud) = match key.strip_prefix("cse_") {
        Some(rest) => (rest, true),
        None => (key, false),
    };
    let count = body.chars().count();
    if (cloud && count > 8) || (!cloud && count > 20) {
        body.chars().skip(count - 8).collect()
    } else {
        body.to_string()
    }
}

/// The missions for the aligned list: the first three, then `+N` for the rest. `-` with none.
fn short_missions(missions: &[String]) -> String {
    if missions.is_empty() {
        return "-".to_string();
    }
    let mut parts: Vec<String> = missions.iter().take(3).cloned().collect();
    if missions.len() > 3 {
        parts.push(format!("+{}", missions.len() - 3));
    }
    parts.join(" ")
}

/// The keys for the aligned list: the last three, latest last, with `+N` ahead of them
/// when N earlier keys are left out. `-` with none.
fn short_keys(keys: &[&str]) -> String {
    if keys.is_empty() {
        return "-".to_string();
    }
    let shown = keys.len().min(3);
    let mut parts: Vec<String> = Vec::new();
    if keys.len() > shown {
        parts.push(format!("+{}", keys.len() - shown));
    }
    parts.extend(keys[keys.len() - shown..].iter().map(|k| short_key(k)));
    parts.join(" ")
}

/// The tab-separated line of one actor for the aligned list: the uid cut to 8 characters,
/// the keys shortened and the missions cut to three. `--porcelain` and `--json` keep the full values.
pub fn display_line(actor: &JsonActor) -> String {
    let keys: Vec<&str> = actor
        .instances
        .iter()
        .map(|i| i.instance.as_str())
        .collect();
    let uid: String = actor
        .uid
        .as_deref()
        .map(|u| u.chars().take(8).collect())
        .unwrap_or_else(|| "-".to_string());
    format!(
        "{}\t{}\t{}\t{}\t{}\t{}",
        actor.name,
        actor.kind,
        actor.state.as_deref().unwrap_or("-"),
        short_missions(&actor.missions),
        uid,
        short_keys(&keys)
    )
}

/// The lines of the aligned list: a header row, then one row per actor. No actors, no
/// lines.
pub fn display_lines(actors: &[JsonActor]) -> Vec<String> {
    if actors.is_empty() {
        return Vec::new();
    }
    std::iter::once(LIST_HEADER.to_string())
        .chain(actors.iter().map(display_line))
        .collect()
}

fn finish_registration(session: &Session, no_urn: bool, instance_kind: BindingKind) {
    if let Some(line) = crate::thread::title_line(session) {
        println!("{}", line);
    }
    // The tmux pane shows the robot: update it now, not at the next thread command.
    crate::tmux::sync_if_in_tmux(session);
    if no_urn && instance_kind == BindingKind::Worktree {
        eprintln!("note: this session has no recorded URN (the session start did not run), so the actor is recorded on the harness instance only");
    }
    // The session start writes the signing set-up, so the registration writes only
    // user.name. A session whose start did not run gets the whole set-up here.
    let identity = if crate::attribution::signing_is_set_up(session) {
        crate::attribution::write_name(session)
    } else {
        crate::attribution::apply(session)
    };
    if let Err(error) = identity {
        eprintln!(
            "warning: the registration stands, and the git identity is not set: {}",
            error.trim_start_matches("error: ")
        );
    }
}

pub fn run(action: ActorCommands) -> Result<i32, String> {
    match action {
        ActorCommands::Register { name, kind } => {
            check_name(&name)?;
            let kind = ActorKind::parse(&kind)
                .ok_or_else(|| format!("error: unknown actor kind: {}", kind))?;
            let session = Session::discover()?;
            let (instance, instance_kind) = session.actor_key()?.ok_or_else(no_clone_id)?;
            let urn = session.session_urn();
            let (outcome, uid) = register(
                session.store.as_ref(),
                &instance,
                instance_kind,
                urn.as_deref(),
                &name,
                kind,
                &utc_now(),
            )?;
            eprintln!("{}", NOT_PUBLISHED_NOTE);
            println!(
                "{}",
                render_registered(&outcome, &name, kind, instance_kind)
            );
            if let Some(uid) = uid {
                println!("{}", actor_urn(&uid));
            }
            finish_registration(&session, urn.is_none(), instance_kind);
            Ok(0)
        }
        ActorCommands::Attach { name } => {
            check_name(&name)?;
            let session = Session::discover()?;
            let (instance, instance_kind) = session.actor_key()?.ok_or_else(no_clone_id)?;
            let urn = session.session_urn();
            let uid = attach(
                session.store.as_ref(),
                &instance,
                instance_kind,
                urn.as_deref(),
                &name,
                &utc_now(),
            )?;
            eprintln!("{}", NOT_PUBLISHED_NOTE);
            println!("{}", render_attached(&name, uid.as_deref()));
            finish_registration(&session, urn.is_none(), instance_kind);
            Ok(0)
        }
        ActorCommands::Join {
            uid,
            primary,
            session: target,
        } => {
            let session = Session::discover()?;
            let urn = match target {
                Some(urn) => urn,
                None => session.session_urn().ok_or_else(|| {
                    "error: this session has no recorded URN; pass --session <urn>, or run tsk thread session-start first".to_string()
                })?,
            };
            if !urn.starts_with(crate::sessions::URN_PREFIX) {
                return Err(format!(
                    "error: {} is not a session URN (urn:tsk:session:<harness>:<id>)",
                    urn
                ));
            }
            let role = if primary {
                ActorRole::Primary
            } else {
                ActorRole::Supporting
            };
            let actor = join(
                session.store.as_ref(),
                &urn,
                uid_of_argument(&uid),
                role,
                &utc_now(),
            )?;
            if actor.kind == ActorKind::Human
                && session.session_urn().as_deref() == Some(urn.as_str())
            {
                if let Err(error) = crate::attribution::set_supervised(&session.repo.git) {
                    eprintln!(
                        "warning: the join stands, and the session is not marked supervised: {}",
                        error.trim_start_matches("error: ")
                    );
                }
            }
            eprintln!("{}", NOT_PUBLISHED_NOTE);
            println!(
                "{} ({}) joined {} as {}",
                actor.name,
                actor.kind.as_str(),
                urn,
                role.as_str()
            );
            Ok(0)
        }
        ActorCommands::GitIdentity => crate::attribution::run_git_identity(),
        ActorCommands::CommitMsg { file } => crate::attribution::run_commit_msg(&file),
        ActorCommands::Name => {
            let session = Session::discover()?;
            match current(&session)? {
                Some(actor) => println!("{}", actor.name),
                None => println!("no actor registered"),
            }
            Ok(0)
        }
        ActorCommands::Remove { name } => {
            let session = Session::discover()?;
            let store = session.store.as_ref();
            let Some(actor) = store.actors_list()?.into_iter().find(|a| a.name == name) else {
                eprintln!("error: no actor is named {}", name);
                return Ok(1);
            };
            store.actor_remove(&actor.name, actor.uid.as_deref())?;
            crate::tmux::sync_if_in_tmux(&session);
            eprintln!("{}", NOT_PUBLISHED_NOTE);
            println!("removed {} ({})", actor.name, actor.kind.as_str());
            Ok(0)
        }
        ActorCommands::List {
            json, porcelain, ..
        } => {
            let session = Session::discover()?;
            let store = session.store.as_ref();
            let mut actors = listed(
                &store.actors_list()?,
                &store.instances_list()?,
                &store.actor_names_list()?,
            );
            let states = crate::thread::binding::robot_states(store)?;
            for actor in actors.iter_mut() {
                if let Some(status) = states.iter().find(|status| status.name == actor.name) {
                    actor.state = Some(status.state.render());
                    actor.missions = status.missions.clone();
                }
            }
            if json {
                println!(
                    "{}",
                    serde_json::to_string(&actors)
                        .map_err(|e| format!("error: could not print JSON: {}", e))?
                );
            } else {
                let lines = if porcelain {
                    actors.iter().map(list_line).collect()
                } else {
                    display_lines(&actors)
                };
                print_lines(lines, porcelain);
            }
            Ok(0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_not_empty_not_too_long_and_not_a_path() {
        assert_eq!(check_name("alice"), Ok(()));
        assert_eq!(check_name(&"x".repeat(200)), Ok(()));
        assert_eq!(check_name("é".repeat(200).as_str()), Ok(()));
        assert!(check_name("").unwrap_err().contains("empty"));
        assert!(check_name("  ").unwrap_err().contains("empty"));
        let long = check_name(&"x".repeat(201)).unwrap_err();
        assert!(long.contains("201 characters"), "{}", long);
        assert!(long.contains("limit is 200"), "{}", long);
        assert!(check_name("/tmp").unwrap_err().contains("start with /"));
        assert_eq!(check_name("a/b"), Ok(()));
    }

    #[test]
    fn the_label_names_the_kind_when_it_is_known() {
        let known = Current {
            name: "alice".to_string(),
            kind: Some(ActorKind::Robot),
            uid: None,
        };
        assert_eq!(known.label(), "alice (robot)");
        let unknown = Current {
            name: "alice".to_string(),
            kind: None,
            uid: None,
        };
        assert_eq!(unknown.label(), "alice");
    }

    #[test]
    fn register_prints_the_new_or_joined_line_for_the_instance_kind() {
        assert_eq!(
            render_registered(
                &Registered::New,
                "alice",
                ActorKind::Robot,
                BindingKind::Cloud
            ),
            "registered alice (robot)"
        );
        assert_eq!(
            render_registered(
                &Registered::Joined,
                "alice",
                ActorKind::Human,
                BindingKind::Cloud
            ),
            "alice (human) is now this session's actor"
        );
        assert_eq!(
            render_registered(
                &Registered::Joined,
                "alice",
                ActorKind::Robot,
                BindingKind::Worktree
            ),
            "alice (robot) is now this worktree's actor"
        );
    }

    #[test]
    fn attach_finds_an_existing_robot_by_name() {
        let found = find_robot(
            vec![
                actor("alice", ActorKind::Human),
                actor("Marvin", ActorKind::Robot),
            ],
            "Marvin",
        )
        .unwrap();
        assert_eq!(found.name, "Marvin");
    }

    #[test]
    fn attach_to_an_unknown_name_names_the_name_and_actor_list() {
        let error = find_robot(vec![actor("Marvin", ActorKind::Robot)], "Eddie").unwrap_err();
        assert!(error.contains("Eddie"), "{}", error);
        assert!(error.contains("tsk actor list"), "{}", error);
    }

    #[test]
    fn attach_to_a_human_name_is_refused() {
        let error = find_robot(vec![actor("alice", ActorKind::Human)], "alice").unwrap_err();
        assert!(error.contains("no robot is named alice"), "{}", error);
    }

    #[test]
    fn attach_prints_one_line_with_the_uid() {
        assert_eq!(
            render_attached("Marvin", Some("u-1")),
            "attached existing robot Marvin (uid u-1)"
        );
    }

    fn actor(name: &str, kind: ActorKind) -> ActorRow {
        ActorRow {
            name: name.to_string(),
            kind,
            registered_at: "2026-10-24T00:00:00Z".to_string(),
            uid: Some(format!("uid-{}", name)),
        }
    }

    fn instance(key: &str, name: &str) -> InstanceRow {
        InstanceRow {
            instance: key.to_string(),
            kind: BindingKind::Cloud,
            actor_name: name.to_string(),
            registered_at: "2026-10-24T00:00:01Z".to_string(),
        }
    }

    #[test]
    fn the_list_groups_the_instances_under_their_actor_in_actor_order() {
        let actors = [
            actor("bob", ActorKind::Human),
            actor("alice", ActorKind::Robot),
        ];
        let instances = [
            instance("cse_1", "alice"),
            instance("c1/main", "alice"),
            instance("cse_9", "nobody"),
        ];
        let names = [ActorNameRow {
            actor_uid: "uid-alice".to_string(),
            name: "alice".to_string(),
            from_at: "2026-10-24T00:00:00Z".to_string(),
            until_at: None,
        }];
        let listed = listed(&actors, &instances, &names);
        assert_eq!(
            listed.iter().map(list_line).collect::<Vec<_>>(),
            vec![
                "bob\thuman\t-\tuid-bob\t-",
                "alice\trobot\t-\tuid-alice\tcse_1,c1/main"
            ]
        );
        assert_eq!(
            serde_json::to_string(&listed[1]).unwrap(),
            "{\"name\":\"alice\",\"kind\":\"robot\",\"registered_at\":\"2026-10-24T00:00:00Z\",\
             \"uid\":\"uid-alice\",\"urn\":\"urn:tsk:actor:uid-alice\",\
             \"names\":[{\"name\":\"alice\",\"from\":\"2026-10-24T00:00:00Z\",\"until\":null}],\
             \"instances\":[{\"instance\":\"cse_1\",\"kind\":\"cloud\",\"registered_at\":\"2026-10-24T00:00:01Z\"},\
             {\"instance\":\"c1/main\",\"kind\":\"cloud\",\"registered_at\":\"2026-10-24T00:00:01Z\"}],\
             \"state\":null,\"missions\":[]}"
        );
    }
}

#[cfg(test)]
mod display_tests {
    use super::*;

    fn robot(name: &str, state: &str, missions: &[&str], keys: &[&str]) -> JsonActor {
        JsonActor {
            name: name.to_string(),
            kind: "robot",
            registered_at: String::new(),
            uid: Some("9209a799-5d0d-b998-e7c6-c4ce029f41a2".to_string()),
            urn: None,
            names: Vec::new(),
            instances: keys
                .iter()
                .map(|k| JsonInstance {
                    instance: k.to_string(),
                    kind: "cloud",
                    registered_at: String::new(),
                })
                .collect(),
            state: Some(state.to_string()),
            missions: missions.iter().map(|m| m.to_string()).collect(),
        }
    }

    #[test]
    fn a_key_keeps_its_last_eight_characters_unless_it_is_a_short_worktree_key() {
        assert_eq!(short_key("cse_01AAAAAAAAAAAAAAAAAAAAAAA1"), "iZGrJ48L");
        assert_eq!(short_key("cse_abc"), "abc");
        assert_eq!(short_key("tsk-180ae86e/main"), "tsk-180ae86e/main");
        assert_eq!(short_key(&"x".repeat(30)), "xxxxxxxx");
    }

    #[test]
    fn the_aligned_list_has_a_header_and_short_values() {
        let actors = [
            robot("Free One", "free", &[], &["cse_01AAAAAAAAAAAAAAAAAAAAAAA1"]),
            robot(
                "Credit Where It's Due",
                "busy (holds aaaaaaaa M-EXAMPLE-AA)",
                &["M-EXAMPLE-AA", "M-EXAMPLE-AA", "M-EXAMPLE-AA", "M-EXAMPLE-AA", "M-EXAMPLE-FL"],
                &[
                    "cse_01AAAAAAAAAAAAAAAAAAAAAAA1",
                    "cse_01AAAAAAAAAAAAAAAAAAAAAAA1",
                    "cse_01AAAAAAAAAAAAAAAAAAAAAAA1",
                    "cse_01AAAAAAAAAAAAAAAAAAAAAAA1",
                    "tsk-180ae86e/main",
                ],
            ),
        ];
        let table = crate::mission::table::align(&display_lines(&actors));
        println!("{}", table.join("\n"));
        assert_eq!(
            table,
            vec![
                "NAME                   KIND   STATE                        MISSIONS                       UID       SESSIONS",
                "Free One               robot  free                         -                              9209a799  VRRVLazY",
                "Credit Where It's Due  robot  busy (holds aaaaaaaa M-EXAMPLE-AA)  M-EXAMPLE-AA M-EXAMPLE-AA M-EXAMPLE-AA +2  9209a799  +2 eQHiiXy8 xQ7FyJq2 tsk-180ae86e/main",
            ]
        );
        assert!(display_lines(&[]).is_empty());
    }
}

#[cfg(test)]
mod urn_tests {
    use super::*;

    #[test]
    fn an_actor_urn_names_the_uid_and_a_join_argument_may_be_either() {
        assert_eq!(actor_urn("ab-1"), "urn:tsk:actor:ab-1");
        assert_eq!(uid_of_argument("urn:tsk:actor:ab-1"), "ab-1");
        assert_eq!(uid_of_argument(" ab-1 "), "ab-1");
    }
}
