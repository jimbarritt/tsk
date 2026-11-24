pub mod binding;
pub mod clock;
pub mod entry;
pub mod no_ledger;
pub mod ops;
pub mod session;
pub mod session_start;
pub mod writers;

use std::io::Read;

use clap::Subcommand;
use serde::Serialize;

use binding::{
    is_skipped, open_mission_lines, resolve, resolve_local, session_unbound_prompt, write_skip,
    UNBOUND_PROMPT,
};
use ops::StartOutcome;
use session::Session;

#[derive(Subcommand)]
pub enum ThreadCommands {
    #[command(
        about = "Mint a thread, bind this session or worktree to it, and push; prints started:<thread-id>, or resume-required:<thread-id> with exit status 2 when a binding exists. With a mission ID the thread works that mission, which must have a record, or a briefing document at missions/<category>/<ID>-<slug>.md; an unknown ID is refused. With no mission ID the thread has no mission and no tasks; tsk thread set mission attaches one later. Clears tsk thread skip"
    )]
    Start {
        #[arg(
            help = "Mission ID, for example M-XXX-EXAMPLE-DE; omit it to start a thread with no mission"
        )]
        mission_id: Option<String>,
        #[arg(
            hide = true,
            help = "No longer needed. Accepted and ignored, so older plugin skills keep working"
        )]
        briefing_path: Option<String>,
    },
    #[command(
        about = "Append a continuation state entry to a thread and push; prints paused:<thread-id>, then three lines that verify the hand-off: code: clean or code: dirty (N files), code pushed: yes or no, and ledger: pushed or ledger: N changes not pushed. With --bound the thread is the one this session or worktree is bound to: tsk thread pause --bound <task-id> <whats-next>. The mission comes from the thread. When the mission has a record, a task ID must name one of its tasks. A thread with no mission has no tasks: its task ID must be empty"
    )]
    Pause {
        #[arg(
            long,
            help = "Pause the thread this session or worktree is bound to, read from the ledger store with no network call. Then pass two arguments only: <task-id> <whats-next>"
        )]
        bound: bool,
        #[arg(help = "Thread ID (with --bound: the task ID)")]
        thread_id: String,
        #[arg(
            help = "Task in progress, for example T-05 or T-5; can be empty (with --bound: what's next)",
            allow_hyphen_values = true
        )]
        task_id: String,
        #[arg(
            help = "A short account of where things stand",
            allow_hyphen_values = true,
            required_unless_present = "bound"
        )]
        whats_next: Option<String>,
        #[arg(
            hide = true,
            allow_hyphen_values = true,
            help = "The old form is pause <thread-id> <mission-link> <task-id> <whats-next>. The mission link is ignored"
        )]
        legacy_whats_next: Option<String>,
    },
    #[command(
        about = "Bind this session or worktree to a thread, replacing its earlier binding, and print its latest continuation state entry as JSON with a warning when another actor wrote to it. A thread has one open session at a time (ADR 0032): a thread that another session holds is refused with exit status 1 and a message that names the holder, unless --take-over is given. A paused thread resumes at once, whichever robot worked it. Every resume writes the binding again, which makes this session the holder. The binding is a local write: it prints a note on stderr and goes out with the next push (thread start, pause or stop, or tsk ledger push)"
    )]
    Resume {
        #[arg(help = "Thread ID")]
        thread_id: String,
        #[arg(
            long,
            help = "Resume a thread that another session holds, and become its holder. Use it when that session no longer runs. The warning about other actors stays"
        )]
        take_over: bool,
    },
    #[command(about = "Change a field of a thread; the one field today is the mission")]
    Set {
        #[command(subcommand)]
        field: SetCommands,
    },
    #[command(
        about = "Remove this session's or worktree's binding without deleting the thread; prints detached:<thread-id>. Every binding is a row in the ledger. The change is a local write: it prints a note on stderr and goes out with the next push (thread start, pause or stop, or tsk ledger push)"
    )]
    Detach,
    #[command(
        about = "Record that this session or worktree works without a thread, so the Stop hook check stops asking for one; prints skipped. The record is local to this clone and is never pushed. tsk thread start and tsk thread resume clear it"
    )]
    Skip,
    #[command(
        about = "Delete a thread, its continuation state and every binding to it, cloud or worktree, and push; prints stopped:<thread-id>"
    )]
    Stop {
        #[arg(help = "Thread ID; defaults to the thread this session or worktree is bound to")]
        thread_id: Option<String>,
    },
    #[command(
        about = "List every thread on the ledger as one JSON object per line, most recently paused first. Each row has actors: the sessions and worktrees bound to the thread, as {\"actor\", \"kind\"} objects, empty when none is. It also has state, paused or held, and holder: null when the thread is paused, else {\"instance\", \"robot\", \"since\"} for the session that holds it. A thread is held when its latest binding is later than its latest pause"
    )]
    List,
    #[command(
        name = "prune-bindings",
        about = "Remove the bindings of cloud sessions that have ended: cloud rows registered more than --older-than days ago (30 by default), except this session's own. A worktree binding is never removed. Prints removed <actor> <thread-id> per row, then a count. The change is local: tsk ledger push publishes it. With --dry-run it prints would remove ... and changes nothing"
    )]
    PruneBindings {
        #[arg(
            long,
            value_name = "DAYS",
            default_value_t = ops::DEFAULT_PRUNE_DAYS,
            help = "Remove cloud bindings registered more than this many days ago"
        )]
        older_than: u64,
        #[arg(long, help = "Print what would be removed and change nothing")]
        dry_run: bool,
    },
    #[command(
        about = "Print this session's or worktree's binding as cloud:<thread-id> or worktree:<thread-id>, then actor: <name> (<kind>) on a second line when the session has a primary actor (tsk actor register); exit status 1 and no output with no binding. A worktree that still has a tsk-thread-id marker file gets a binding row from it, and the file is removed (not with --no-fetch)"
    )]
    Binding {
        #[arg(long, help = "Read the existing ledger worktree without fetching")]
        no_fetch: bool,
    },
    #[command(
        about = "Print the session title for this session or worktree: <mission ID>: <actor name> when it is registered as an actor and bound to a thread with a mission, NO-MISSION: <actor name> when the thread has no mission or there is no binding, and the mission ID alone when no actor is registered. Exit status 1 and no output with neither. Reads the ledger store as it is and never fetches, so it shows a local write such as tsk thread set mission at once. The skills pass the title to set_session_title in a cloud session"
    )]
    Title,
    #[command(
        about = "Stop hook check: when this session or worktree is unbound, has not skipped a thread and the ledger holds missions, print a block decision as JSON that asks for a thread. Otherwise, when the ledger store holds changes that are not pushed (no network), start a background publish (tsk ledger push --background; TSK_BACKGROUND_PUBLISH=off switches it off) and print nothing. With --format copilot, a hook input with stop_hook_active true prints no block, so an unbound session is blocked once. Exit 0 whatever happens. Reads stdin; never fetches"
    )]
    Guard {
        #[arg(
            long,
            value_enum,
            default_value = "claude",
            help = "Hook format: claude (stop_hook_active is ignored) or copilot (stop_hook_active true prints no block)"
        )]
        format: session_start::HookFormat,
    },
    #[command(
        about = "Print what this session does next about threads, from the local ledger store with no fetch: bound:<thread-id> and a line naming the thread and its mission when it is bound; otherwise the question the Stop hook asks, robot first: the registered robots and their threads, then the missions. Run it on the first turn, once the ledger is fetched, so the robot is chosen before other work. Exit 0; exit 1 when there is no ledger store"
    )]
    Next {
        #[arg(
            long,
            hide = true,
            value_delimiter = ',',
            value_name = "SESSION_ID",
            help = "Accepted and ignored since 0.65.0: a robot is busy while it holds a thread (ADR 0032)"
        )]
        open: Option<Vec<String>>,
    },
    #[command(
        about = "SessionStart hook: reads the session ID and source from stdin, exits with no output when another run already claimed that event, fetches the ledger, exports TSK_LEDGER_WT to CLAUDE_ENV_FILE when set, and prints the hook JSON with the session context in the --format shape (claude by default, or copilot); accepts session_id or sessionId on stdin; with [attribution] identity robot, writes the signing set-up to the worktree git config: a key file from TSK_ROBOT_SIGNING_KEY, or, when [attribution] signing_key is set, the public key of an SSH agent and no key file; exits 0 even when the fetch fails"
    )]
    SessionStart {
        #[arg(
            long,
            value_enum,
            default_value = "claude",
            help = "Hook output format: claude (hookSpecificOutput JSON) or copilot (additionalContext JSON)"
        )]
        format: session_start::HookFormat,
        #[arg(
            long,
            value_enum,
            value_name = "TARGET",
            help = "In a Claude Code cloud session (CLAUDE_CODE_REMOTE=true), install the tsk plugin first, as tsk install-plugin does; only claude-cli is accepted. Step lines go to stderr. A failure adds a warning to the context"
        )]
        install_plugin: Option<crate::install_plugin::Target>,
        #[arg(
            long,
            value_name = "SEMVER",
            help = "The version of the tsk plugin loaded in this session. When it is lower than the plugin version this tsk expects, the context asks for a plugin update; an absent or unparseable value adds nothing"
        )]
        plugin_version: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum SetCommands {
    #[command(
        about = "Attach a mission to a thread, or change or remove its mission; prints mission-set:<thread-id>:<mission-id>, or mission-cleared:<thread-id> with --none. The mission must have a record, or a briefing document at missions/<category>/<ID>-<slug>.md; an unknown ID is refused. Earlier continuation entries keep the mission they were written with. The change is a local write: it prints a note on stderr and goes out with the next push (thread start, pause or stop, or tsk ledger push)"
    )]
    Mission {
        #[arg(
            help = "Mission ID, for example M-XXX-EXAMPLE-DE; with --none, the thread ID instead",
            required_unless_present = "none"
        )]
        mission_id: Option<String>,
        #[arg(help = "Thread ID; defaults to the thread this session or worktree is bound to")]
        thread_id: Option<String>,
        #[arg(
            long,
            help = "Remove the thread's mission instead of setting one; takes the thread ID alone"
        )]
        none: bool,
    },
}

#[derive(Serialize)]
struct BlockDecision<'a> {
    decision: &'a str,
    reason: &'a str,
}

pub fn block_decision(reason: &str) -> String {
    serde_json::to_string(&BlockDecision {
        decision: "block",
        reason,
    })
    .unwrap_or_default()
}

/// The Stop hook check. Prints a block decision when this session or worktree is unbound,
/// has not skipped a thread and the ledger holds missions. Otherwise, when the ledger
/// store holds changes that are not pushed, it starts a background publish and prints
/// nothing (ADR 0020). It reads the local store and never fetches. It never fails.
fn guard(suppress_block: bool) -> Option<String> {
    let blocked = guard_reason();
    if suppress_block {
        return None;
    }
    blocked
}

fn guard_reason() -> Option<String> {
    if std::env::current_dir()
        .ok()
        .and_then(|cwd| crate::ledger::location::Repo::discover(&cwd).ok())
        .is_some_and(|repo| crate::ledger::nexus::marked_not_used(&repo))
    {
        return None;
    }
    let Ok(session) = Session::discover() else {
        return Some(UNBOUND_PROMPT.to_string());
    };
    if let Some(reason) = unbound_reason(&session) {
        return Some(reason);
    }
    if crate::ledger::background::enabled() {
        // A failure to start is not the hook's failure: SessionEnd and the next turn
        // publish too.
        let _ = crate::ledger::background::start(
            session.store.as_ref(),
            crate::ledger::background::DEFAULT_MESSAGE,
        );
    }
    None
}

fn stop_hook_active(input: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(input)
        .ok()
        .and_then(|v| {
            v.get("stop_hook_active")
                .or_else(|| v.get("stopHookActive"))
                .and_then(|a| a.as_bool())
        })
        .unwrap_or(false)
}

/// The reason to block because nothing binds this session or worktree to a thread.
fn unbound_reason(session: &Session) -> Option<String> {
    if is_skipped(session) {
        return None;
    }
    let local = session.store.exists_locally().unwrap_or(false);
    if !local {
        return Some(UNBOUND_PROMPT.to_string());
    }
    if resolve_local(session).ok().flatten().is_some() {
        return None;
    }
    match (
        session.store.missions_load(),
        session.store.doc_list("missions/"),
    ) {
        (Ok(missions), Ok(documents)) if missions.is_empty() && documents.is_empty() => None,
        (Ok(missions), _) => Some(session_unbound_prompt(
            session,
            &open_mission_lines(&missions),
        )),
        _ => Some(UNBOUND_PROMPT.to_string()),
    }
}

/// This session's title: `<mission>: <robot>`, `NO-MISSION: <robot>` with no mission, or
/// the mission alone with no robot.
pub fn current_title(session: &Session) -> Result<Option<String>, String> {
    let actor = crate::actor::current(session)?.map(|actor| actor.name);
    let mission = match resolve_local(session)? {
        Some(binding) => session
            .store
            .thread_info(binding.thread_id())
            .ok()
            .and_then(|info| ops::thread_mission(&info)),
        None => None,
    };
    Ok(ops::session_title(actor.as_deref(), mission.as_deref()))
}

/// In a cloud session, the line that gives the session ID and the title for one
/// `set_session_title` call. `None` in a terminal or with no title.
pub fn title_line(session: &Session) -> Option<String> {
    let title = current_title(session).ok().flatten()?;
    session_start::title_context(session.cloud_session.as_deref(), Some(&title))
}

/// The text of `tsk thread next`: the binding when there is one, else what the Stop hook
/// would ask.
fn next_text(session: &Session) -> Result<String, String> {
    if !session.store.exists_locally()? {
        return Err(
            "error: this clone has no ledger store; run tsk ledger status and do what its Next line says"
                .to_string(),
        );
    }
    if let Some(binding) = resolve_local(session)? {
        let id = binding.thread_id().to_string();
        let mission = session
            .store
            .thread_info(&id)
            .ok()
            .and_then(|info| info.mission_id);
        if let Some(holder) = ops::other_holder(session, &id) {
            return Ok(format!("bound:{}\n{}", id, ops::held_note(&id, &holder)));
        }
        if let Some(prompt) = binding::bound_robot_prompt(session, &id) {
            return Ok(format!("bound:{}\n{}", id, prompt));
        }
        return Ok(format!(
            "bound:{}\nThis session is bound to thread {}{}. Continue the work.",
            id,
            id,
            mission
                .map(|m| format!(" (mission {})", m))
                .unwrap_or_default()
        ));
    }
    Ok(unbound_reason(session).unwrap_or_else(|| {
        "This session works with no thread (tsk thread skip), or the ledger holds no missions."
            .to_string()
    }))
}

pub fn run(action: ThreadCommands) -> Result<i32, String> {
    if let ThreadCommands::Guard { format } = action {
        let mut input = String::new();
        let _ = std::io::stdin().read_to_string(&mut input);
        crate::hook_cwd::enter(format, input.as_bytes());
        if !session_start::is_remote() {
            if let (Some(id), Ok(root)) = (
                crate::live::hook_session_id(&input),
                crate::ledger::location::state_root_from_env(),
            ) {
                crate::live::active(&root, &id);
            }
        }
        let suppress = format == session_start::HookFormat::Copilot && stop_hook_active(&input);
        if let Some(reason) = guard(suppress) {
            println!("{}", block_decision(&reason));
        }
        return Ok(0);
    }

    if let ThreadCommands::Next { .. } = action {
        let session = Session::discover()?;
        let _ = crate::sessions::ensure_recorded_in_cloud(&session);
        println!("{}", next_text(&session)?);
        return Ok(0);
    }

    if let ThreadCommands::SessionStart {
        format,
        install_plugin,
        plugin_version,
    } = action
    {
        if install_plugin == Some(crate::install_plugin::Target::CopilotCli) {
            return Err(
                "error: --install-plugin accepts only claude-cli: GitHub Copilot CLI reads plugin hooks itself"
                    .to_string(),
            );
        }
        return Ok(session_start::run(
            format,
            install_plugin.is_some(),
            plugin_version.as_deref(),
        ));
    }

    let session = Session::discover()?;
    // A command that changes the binding or its mission updates the tmux pane after it.
    let sync_tmux = matches!(
        action,
        ThreadCommands::Start { .. }
            | ThreadCommands::Resume { .. }
            | ThreadCommands::Set { .. }
            | ThreadCommands::Detach
            | ThreadCommands::Stop { .. }
    );
    let result = run_with(&session, action);
    if sync_tmux {
        crate::tmux::sync_if_in_tmux(&session);
    }
    result
}

/// The tmux pane options for this session: the actor name, the mission code of its thread,
/// and the mission name cut short. Reads the ledger store as it is.
pub fn pane_values(session: &Session) -> crate::tmux::PaneValues {
    let actor = crate::actor::current(session)
        .ok()
        .flatten()
        .map(|actor| actor.name);
    let mission = resolve_local(session)
        .ok()
        .flatten()
        .and_then(|binding| session.store.thread_info(binding.thread_id()).ok())
        .and_then(|info| ops::thread_mission(&info));
    let mission_name = mission.as_deref().and_then(|code| {
        session
            .store
            .missions_load()
            .ok()?
            .into_iter()
            .find(|m| m.id == code)
            .map(|m| crate::tmux::short_name(&m.name, crate::tmux::MISSION_NAME_MAX))
    });
    crate::tmux::PaneValues {
        actor,
        mission,
        mission_name,
    }
}

fn run_with(session: &Session, action: ThreadCommands) -> Result<i32, String> {
    match action {
        ThreadCommands::Start {
            mission_id,
            briefing_path,
        } => {
            if briefing_path.is_some() {
                eprintln!(
                    "note: the briefing path argument of tsk thread start is no longer needed and is ignored"
                );
            }
            match ops::start(session, mission_id.as_deref())? {
                StartOutcome::Started(id) => {
                    println!("started:{}", id);
                    Ok(0)
                }
                StartOutcome::ResumeRequired(id) => {
                    println!("resume-required:{}", id);
                    Ok(2)
                }
            }
        }
        ThreadCommands::Pause {
            bound,
            thread_id,
            task_id,
            whats_next,
            legacy_whats_next,
        } => {
            let (thread_id, task_id, whats_next) = if bound {
                // With --bound the first two positionals are the task and what's next.
                if whats_next.is_some() || legacy_whats_next.is_some() {
                    return Err(
                        "error: --bound takes two arguments: tsk thread pause --bound <task-id> <whats-next>"
                            .to_string(),
                    );
                }
                let binding = resolve_local(session)?.ok_or_else(|| {
                    "error: this session or worktree is bound to no thread, so --bound has none to pause. Pass the thread ID: tsk thread pause <thread-id> <task-id> <whats-next>"
                        .to_string()
                })?;
                (binding.thread_id().to_string(), thread_id, task_id)
            } else {
                let whats_next = whats_next.unwrap_or_default();
                // The old form puts a mission link before the task. It is ignored.
                match legacy_whats_next {
                    Some(last) => {
                        eprintln!(
                            "note: the mission link argument of tsk thread pause is no longer needed and is ignored"
                        );
                        (thread_id, whats_next, last)
                    }
                    None => (thread_id, task_id, whats_next),
                }
            };
            ops::pause(session, &thread_id, &task_id, &whats_next)?;
            println!("paused:{}", thread_id);
            for line in ops::pause_report(session) {
                println!("{}", line);
            }
            Ok(0)
        }
        ThreadCommands::Set {
            field:
                SetCommands::Mission {
                    mission_id,
                    thread_id,
                    none,
                },
        } => {
            // With --none the only positional is the thread ID.
            let (mission_id, thread_id) = if none {
                if thread_id.is_some() {
                    return Err(
                        "error: --none takes no mission ID: tsk thread set mission --none [<thread-id>]"
                            .to_string(),
                    );
                }
                (None, mission_id)
            } else {
                (mission_id, thread_id)
            };
            let done = ops::set_mission(session, mission_id.as_deref(), thread_id.as_deref())?;
            match done.mission_id {
                Some(mission_id) => println!("mission-set:{}:{}", done.thread_id, mission_id),
                None => println!("mission-cleared:{}", done.thread_id),
            }
            Ok(0)
        }
        ThreadCommands::Skip => {
            write_skip(session)?;
            println!("skipped");
            if let Some(line) = title_line(session) {
                println!("{}", line);
            }
            Ok(0)
        }
        ThreadCommands::Resume {
            thread_id,
            take_over,
        } => {
            let outcome = ops::resume(session, &thread_id, take_over)?;
            println!("{}", ops::render_resume(&outcome));
            Ok(0)
        }
        ThreadCommands::Detach => {
            let id = ops::detach(session)?;
            println!("detached:{}", id);
            Ok(0)
        }
        ThreadCommands::Stop { thread_id } => {
            let id = ops::stop(session, thread_id.as_deref())?;
            println!("stopped:{}", id);
            Ok(0)
        }
        ThreadCommands::List => {
            for row in ops::list(session)? {
                println!(
                    "{}",
                    serde_json::to_string(&row)
                        .map_err(|e| format!("error: could not render a thread: {}", e))?
                );
            }
            Ok(0)
        }
        ThreadCommands::PruneBindings {
            older_than,
            dry_run,
        } => {
            let rows = ops::prune_bindings(session, older_than, dry_run)?;
            for line in ops::render_prune(&rows, dry_run) {
                println!("{}", line);
            }
            Ok(0)
        }
        ThreadCommands::Binding { no_fetch } => {
            let binding = if no_fetch {
                resolve_local(session)?
            } else {
                session.refresh()?;
                resolve(session)?
            };
            match binding {
                Some(binding) => {
                    println!("{}", binding);
                    // The actor, on a line of its own, so the first line stays the
                    // binding alone. The session, the instance and the session's actors
                    // are in the session start context and `tsk session actor` (ADR 0030).
                    if let Some(actor) = crate::actor::current(session)? {
                        println!("actor: {}", actor.label());
                    }
                    Ok(0)
                }
                None => Ok(1),
            }
        }
        ThreadCommands::Title => match current_title(session)? {
            Some(title) => {
                println!("{}", title);
                Ok(0)
            }
            None => Ok(1),
        },
        ThreadCommands::Guard { .. }
        | ThreadCommands::Next { .. }
        | ThreadCommands::SessionStart { .. } => Ok(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_decision_is_compact_json_with_the_unbound_prompt() {
        let text = block_decision(UNBOUND_PROMPT);
        assert!(
            text.starts_with("{\"decision\":\"block\",\"reason\":\"No thread binding was found")
        );
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["reason"], UNBOUND_PROMPT);
    }
}
