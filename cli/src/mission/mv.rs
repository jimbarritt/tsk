//! Rename and move: `tsk mission mv`, `tsk task mv`, `tsk decision mv`, `tsk question mv`
//! and `tsk ledger doc mv`. The rules work on plain [`Mission`] values, like the other
//! record rules, and each command prints one line per change, so the output is the record.
//!
//! A mission is renamed by changing its code. Every other table names the mission by its
//! internal ID, so no other row changes. A task, a decision or a question moves by being
//! removed from one mission and added to another with the next free number there. The
//! number it had in the first mission is not used again.

use crate::ledger::store::{check_docs_path, LedgerStore};

use super::model::{self, Decision, Mission, Question, Task};
use super::records::{parse_question, parse_task, question_label, task_label, task_ref};

/// What a move changed: the two missions to save, and the lines that say what moved.
pub struct Moved {
    pub source: Mission,
    pub target: Mission,
    pub lines: Vec<String>,
}

fn two<'a>(
    missions: &'a [Mission],
    from: &str,
    to: &str,
) -> Result<(&'a Mission, &'a Mission), String> {
    let source = model::find(missions, from)?;
    let target = model::find(missions, to)?;
    if source.id == target.id {
        return Err(format!(
            "error: {} is both the mission it moves from and the mission it moves to",
            from
        ));
    }
    Ok((source, target))
}

// --- Tasks ---

/// Move a task, and the decisions that name it, from mission `from` to mission `to`. A
/// task with blocks, in either direction, is refused unless `force` drops them.
pub fn task_mv(
    missions: &[Mission],
    from: &str,
    task: &str,
    to: &str,
    force: bool,
) -> Result<Moved, String> {
    let (source, target) = two(missions, from, to)?;
    let (mut source, mut target) = (source.clone(), target.clone());
    let seq = parse_task(task)?;
    let moved = task_ref(&source, seq)?.clone();
    let label = task_label(seq);

    // The blocks of a task are rows of its own mission, so they cannot follow it.
    let blocks: Vec<String> = moved
        .blocked_by
        .iter()
        .map(|by| format!("{} is blocked by {}", label, task_label(*by)))
        .chain(
            source
                .tasks
                .iter()
                .filter(|other| other.blocked_by.contains(&seq))
                .map(|other| format!("{} is blocked by {}", task_label(other.seq), label)),
        )
        .collect();
    if !blocks.is_empty() && !force {
        return Err(format!(
            "error: {} {} has blocks, which stay in {}: {}.\n       \
             Remove them with tsk task unblock, or run the command again with --force to drop them",
            from,
            label,
            from,
            blocks.join("; ")
        ));
    }
    let mut lines: Vec<String> = blocks
        .iter()
        .map(|block| format!("dropped block in {}: {}", from, block))
        .collect();
    for other in &mut source.tasks {
        other.blocked_by.retain(|by| *by != seq);
    }

    let new_seq = target
        .next_task
        .max(target.tasks.iter().map(|t| t.seq + 1).max().unwrap_or(1));
    source.tasks.retain(|t| t.seq != seq);
    target.tasks.push(Task {
        seq: new_seq,
        description: moved.description,
        status: moved.status,
        blocked_by: Vec::new(),
        // A moved record is a new row under the new mission: it gets a uid of its own.
        uid: String::new(),
        // The ticket stays with the task.
        ext_tracking_id: moved.ext_tracking_id,
    });
    target.next_task = new_seq + 1;
    lines.push(format!(
        "task {} {} -> {} {}",
        from,
        label,
        to,
        task_label(new_seq)
    ));

    // Decisions that name the task move with it, and name it under its new number.
    let (named, kept): (Vec<Decision>, Vec<Decision>) = source
        .decisions
        .iter()
        .cloned()
        .partition(|d| d.task == Some(seq));
    let before: Vec<i64> = source.decisions.iter().map(|d| d.seq).collect();
    source.decisions = kept;
    for decision in named {
        let from_position = before.iter().position(|s| *s == decision.seq).unwrap_or(0) + 1;
        let new = next_decision(&target);
        target.decisions.push(Decision {
            seq: new,
            task: Some(new_seq),
            uid: String::new(),
            ..decision
        });
        lines.push(format!(
            "decision {} {} -> {} {}",
            from,
            from_position,
            to,
            target.decisions.len()
        ));
    }
    Ok(Moved {
        source,
        target,
        lines,
    })
}

fn next_decision(mission: &Mission) -> i64 {
    mission
        .decisions
        .iter()
        .map(|d| d.seq + 1)
        .max()
        .unwrap_or(1)
}

// --- Decisions ---

/// Move the decision at position `n` of `tsk decision list` of mission `from` to mission
/// `to`. It keeps its text, author, date and ADR. Its task link is cleared, because a task
/// belongs to the mission it was made in, unless `task` names a task of the target.
pub fn decision_mv(
    missions: &[Mission],
    from: &str,
    n: usize,
    to: &str,
    task: Option<&str>,
) -> Result<Moved, String> {
    let (source, target) = two(missions, from, to)?;
    let (mut source, mut target) = (source.clone(), target.clone());
    let mut ordered: Vec<&Decision> = source.decisions.iter().collect();
    ordered.sort_by_key(|d| d.seq);
    let found = n
        .checked_sub(1)
        .and_then(|at| ordered.get(at))
        .map(|d| (*d).clone())
        .ok_or_else(|| {
            format!(
                "error: {} has {} decisions, and no decision {}; a decision is numbered by its place in tsk decision list {}, from 1",
                from,
                source.decisions.len(),
                n,
                from
            )
        })?;
    let link = match task {
        Some(label) => {
            let seq = parse_task(label)?;
            task_ref(&target, seq)?;
            Some(seq)
        }
        None => None,
    };
    source.decisions.retain(|d| d.seq != found.seq);
    let new = next_decision(&target);
    target.decisions.push(Decision {
        seq: new,
        task: link,
        uid: String::new(),
        ..found.clone()
    });
    let mut lines = vec![format!(
        "decision {} {} -> {} {}",
        from,
        n,
        to,
        target.decisions.len()
    )];
    match (found.task, link) {
        (Some(was), None) => lines.push(format!(
            "task link cleared (was {} of {})",
            task_label(was),
            from
        )),
        (_, Some(seq)) => lines.push(format!("task link {} of {}", task_label(seq), to)),
        (None, None) => {}
    }
    Ok(Moved {
        source,
        target,
        lines,
    })
}

// --- Questions ---

/// Move a question from mission `from` to mission `to`. It keeps its text, status,
/// answer and dates.
pub fn question_mv(
    missions: &[Mission],
    from: &str,
    question: &str,
    to: &str,
) -> Result<Moved, String> {
    let (source, target) = two(missions, from, to)?;
    let (mut source, mut target) = (source.clone(), target.clone());
    let seq = parse_question(question)?;
    let found: Question = source
        .questions
        .iter()
        .find(|q| q.seq == seq)
        .cloned()
        .ok_or_else(|| format!("error: {} has no question {}", from, question_label(seq)))?;
    source.questions.retain(|q| q.seq != seq);
    let new_seq = target.next_question.max(
        target
            .questions
            .iter()
            .map(|q| q.seq + 1)
            .max()
            .unwrap_or(1),
    );
    target.questions.push(Question {
        seq: new_seq,
        uid: String::new(),
        ..found
    });
    target.next_question = new_seq + 1;
    let lines = vec![format!(
        "question {} {} -> {} {}",
        from,
        question_label(seq),
        to,
        question_label(new_seq)
    )];
    Ok(Moved {
        source,
        target,
        lines,
    })
}

/// Save the two missions of a move in one local change, and print its lines.
pub fn save_moved(store: &dyn LedgerStore, moved: Moved) -> Result<(), String> {
    store.missions_save(&[moved.source, moved.target])?;
    for line in moved.lines {
        println!("{}", line);
    }
    Ok(())
}

// --- Missions ---

/// What a rename does, before it does it.
pub struct Rename {
    /// The documents to rename, as `(old path, new path)`.
    pub docs: Vec<(String, String)>,
    /// One line per change, then one per record whose text names the old ID.
    pub lines: Vec<String>,
}

/// Whether a path component belongs to the mission with the code `code`: it is the code, or
/// starts with it and a `-` or `.` (`M-EXAMPLE-FL.md`, `M-EXAMPLE-FL-slug.md`, a directory `M-EXAMPLE-FL`). A component
/// that starts with the code of another mission that is longer belongs to that one.
fn names_mission(component: &str, code: &str, missions: &[Mission]) -> bool {
    let after = |component: &str, code: &str| -> bool {
        component == code
            || component
                .strip_prefix(code)
                .is_some_and(|rest| rest.starts_with('-') || rest.starts_with('.'))
    };
    after(component, code)
        && !missions
            .iter()
            .any(|m| m.id.len() > code.len() && after(component, &m.id))
}

/// The path with `from` replaced by `to` in each component that names the mission, or
/// `None` when no component does.
pub fn renamed_path(path: &str, from: &str, to: &str, missions: &[Mission]) -> Option<String> {
    let mut changed = false;
    let parts: Vec<String> = path
        .split('/')
        .map(|component| {
            if names_mission(component, from, missions) {
                changed = true;
                format!("{}{}", to, &component[from.len()..])
            } else {
                component.to_string()
            }
        })
        .collect();
    changed.then(|| parts.join("/"))
}

/// Whether `text` holds `code` as a whole word: not part of a longer ID.
fn mentions_code(text: &str, code: &str) -> bool {
    let id_char = |c: char| c.is_ascii_alphanumeric() || c == '-';
    text.match_indices(code).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + code.len()..].chars().next();
        !before.is_some_and(id_char) && !after.is_some_and(id_char)
    })
}

/// One line for each record, of any mission, whose text names the old ID. They are not
/// changed: a person decides what a mention means.
fn mention_lines(missions: &[Mission], code: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for mission in missions {
        let id = &mission.id;
        let mut note = |what: String, text: &str| {
            if mentions_code(text, code) {
                lines.push(format!("mentions {} {}", id, what));
            }
        };
        note("name".to_string(), &mission.name);
        note("purpose".to_string(), &mission.purpose);
        for o in &mission.objective {
            note(format!("objective {}", o.seq), &o.outcome);
        }
        for c in &mission.constraints {
            note(format!("constraint {}", c.seq), &c.text);
        }
        for o in &mission.out_of_scope {
            note(format!("out-of-scope {}", o.seq), &o.text);
        }
        for t in &mission.tasks {
            note(task_label(t.seq), &t.description);
        }
        for (at, d) in mission.decisions.iter().enumerate() {
            note(format!("decision {}", at + 1), &d.text);
        }
        for q in &mission.questions {
            note(question_label(q.seq), &q.text);
        }
    }
    lines
}

/// The text with `from` replaced by `to` where it stands as a whole word, or `None` when it
/// does not.
fn replace_code(text: &str, from: &str, to: &str) -> Option<String> {
    let id_char = |c: char| c.is_ascii_alphanumeric() || c == '-';
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (at, _) in text.match_indices(from) {
        if at < last {
            continue;
        }
        let before = text[..at].chars().next_back();
        let after = text[at + from.len()..].chars().next();
        if before.is_some_and(id_char) || after.is_some_and(id_char) {
            continue;
        }
        out.push_str(&text[last..at]);
        out.push_str(to);
        last = at + from.len();
    }
    if last == 0 && !text.starts_with(to) && out.is_empty() {
        return None;
    }
    out.push_str(&text[last..]);
    (out != text).then_some(out)
}

/// What a rewrite changed: the missions to save, and one `rewrote <mission> <record>` line
/// for each text it changed.
pub struct Rewritten {
    pub missions: Vec<Mission>,
    pub lines: Vec<String>,
}

/// Replace the ID `from` with `to`, as a whole word, in the text of every mission: its name,
/// purpose, decision authority, objective outcomes, constraints, out-of-scope items, task
/// descriptions, decision texts, question texts and answers. A mission with no change is
/// not returned. The text of a document is not touched.
pub fn rewrite_ids(missions: &[Mission], from: &str, to: &str) -> Rewritten {
    let mut changed = Vec::new();
    let mut lines = Vec::new();
    for original in missions {
        let mut mission = original.clone();
        let id = mission.id.clone();
        let mut touched = false;
        let mut one = |what: String, text: &mut String| {
            if let Some(new) = replace_code(text, from, to) {
                *text = new;
                touched = true;
                lines.push(format!("rewrote {} {}", id, what));
            }
        };
        one("name".to_string(), &mut mission.name);
        one("purpose".to_string(), &mut mission.purpose);
        one(
            "decision-authority".to_string(),
            &mut mission.decision_authority,
        );
        for o in &mut mission.objective {
            one(format!("objective {}", o.seq), &mut o.outcome);
        }
        for c in &mut mission.constraints {
            one(format!("constraint {}", c.seq), &mut c.text);
        }
        for o in &mut mission.out_of_scope {
            one(format!("out-of-scope {}", o.seq), &mut o.text);
        }
        for t in &mut mission.tasks {
            one(task_label(t.seq), &mut t.description);
        }
        for (at, d) in mission.decisions.iter_mut().enumerate() {
            one(format!("decision {}", at + 1), &mut d.text);
        }
        for q in &mut mission.questions {
            one(question_label(q.seq), &mut q.text);
            if let Some(answer) = q.answer.as_mut() {
                one(format!("{} answer", question_label(q.seq)), answer);
            }
        }
        if touched {
            changed.push(mission);
        }
    }
    Rewritten {
        missions: changed,
        lines,
    }
}

/// `tsk mission rewrite <from> <to>`: rewrite the ID `from` in the text of every mission, and
/// print one line for each text it changed. The mission `to` has to exist. `from` may be a
/// mission that was renamed earlier. With `dry_run` it prints the lines and changes nothing.
pub fn rewrite(store: &dyn LedgerStore, from: &str, to: &str, dry_run: bool) -> Result<(), String> {
    let missions = store.missions_load()?;
    model::find(&missions, to)?;
    if from == to {
        return Err(format!(
            "error: {} is both the old ID and the new one",
            from
        ));
    }
    let rewritten = rewrite_ids(&missions, from, to);
    for line in &rewritten.lines {
        println!("{}", line);
    }
    if dry_run {
        eprintln!("note: dry run, nothing changed");
    } else if rewritten.missions.is_empty() {
        eprintln!("note: no text names {}", from);
    } else {
        store.missions_save(&rewritten.missions)?;
    }
    Ok(())
}

/// Plan the rename of the mission with the code `from` to `to`. `exists` says whether a
/// document is on the documents branch. Fails when `to` is not a mission ID, is the ID of
/// a mission, or is the path of a document that a rename would overwrite.
pub fn plan_rename(
    missions: &[Mission],
    from: &str,
    to: &str,
    exists: &dyn Fn(&str) -> bool,
) -> Result<Rename, String> {
    let mission = model::find(missions, from)?;
    model::check_id(to)?;
    if from == to {
        return Err(format!("error: {} already has the ID {}", from, to));
    }
    if missions.iter().any(|m| m.id.eq_ignore_ascii_case(to)) {
        return Err(format!("error: mission {} already exists", to));
    }
    let mut docs = Vec::new();
    for document in &mission.documents {
        if let Some(new) = renamed_path(&document.path, from, to, missions) {
            if exists(&new) {
                return Err(format!(
                    "error: {} would be renamed to {}, which exists; move that document away first",
                    document.path, new
                ));
            }
            if exists(&document.path) {
                docs.push((document.path.clone(), new));
            }
        }
    }
    let mut lines = vec![format!("mission {} -> {}", from, to)];
    for (old, new) in &docs {
        lines.push(format!("doc {} -> {}", old, new));
    }
    lines.extend(mention_lines(missions, from));
    Ok(Rename { docs, lines })
}

/// Rename a mission and the documents named for it, and print one line per change. With
/// `dry_run` it prints the same lines and changes nothing.
pub fn mission_mv(
    store: &dyn LedgerStore,
    from: &str,
    to: &str,
    dry_run: bool,
    rewrite_text: bool,
) -> Result<(), String> {
    let missions = store.missions_load()?;
    // With a mission prefix, the new ID gets it when it lacks it, and a numbered ID has to be
    // a part of the mission that is the parent of the mission.
    let prefix = store.mission_prefix()?;
    let parent = model::find(&missions, from)?.parent.clone();
    let placed = super::prefix::place(
        &missions,
        prefix.as_deref(),
        to,
        parent.as_deref(),
        Some(from),
    )?;
    if prefix.is_some() && placed.parent != parent {
        return Err(format!(
            "error: {} is a part of {}, and {} has the parent {}",
            placed.id,
            placed.parent.as_deref().unwrap_or("-"),
            from,
            parent.as_deref().unwrap_or("none")
        ));
    }
    apply_rename(
        store,
        &missions,
        from,
        &placed.id,
        None,
        dry_run,
        rewrite_text,
    )
}

/// The ID a part takes under a new parent, or `None` when `id` is not numbered, so it keeps
/// its ID: the new parent and the next free number there, such as `M-XXX-EXAMPLE-CN-01`.
pub fn reparented_id(missions: &[Mission], id: &str, parent: &str) -> Option<String> {
    super::prefix::whole_of(id)?;
    let next = missions
        .iter()
        .filter_map(|m| m.id.strip_prefix(parent)?.strip_prefix('-'))
        .filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        .filter_map(|n| n.parse::<u32>().ok())
        .max()
        .map_or(1, |n| n + 1);
    Some(format!("{}-{:02}", parent, next))
}

/// Check a move of mission `id` under `parent`: the parent exists, is not the mission, is
/// not a part of it at any depth, and a numbered mission has no parts of its own (their IDs
/// carry its ID).
fn check_reparent(missions: &[Mission], id: &str, parent: &str) -> Result<(), String> {
    let mission = model::find(missions, id)?;
    model::find(missions, parent)
        .map_err(|_| format!("error: no such parent mission: {}", parent))?;
    let mut cursor = Some(parent);
    while let Some(current) = cursor {
        if current == id {
            return Err(format!(
                "error: {} cannot move under {}, which is {} or a part of it",
                id, parent, id
            ));
        }
        cursor = missions
            .iter()
            .find(|m| m.id == current)
            .and_then(|m| m.parent.as_deref());
    }
    if mission.parent.as_deref() == Some(parent) {
        return Err(format!("error: {} is already a part of {}", id, parent));
    }
    if super::prefix::whole_of(id).is_some()
        && missions.iter().any(|m| m.parent.as_deref() == Some(id))
    {
        return Err(format!(
            "error: {} has parts, and their IDs carry its ID; move them first",
            id
        ));
    }
    Ok(())
}

/// Move a mission under another parent: `tsk mission reparent`. A numbered part takes the
/// next free number under the new parent and is renamed as `mission mv` does; any other
/// mission keeps its ID. Every record follows, and the parent changes. With `dry_run` it
/// prints the lines and changes nothing.
pub fn mission_reparent(
    store: &dyn LedgerStore,
    id: &str,
    parent: &str,
    dry_run: bool,
    rewrite_text: bool,
) -> Result<(), String> {
    let missions = store.missions_load()?;
    check_reparent(&missions, id, parent)?;
    let old_parent = model::find(&missions, id)?.parent.clone();
    let to = reparented_id(&missions, id, parent).unwrap_or_else(|| id.to_string());
    apply_rename(
        store,
        &missions,
        id,
        &to,
        Some((old_parent.as_deref(), parent)),
        dry_run,
        rewrite_text,
    )
}

/// The rename and parent change shared by `mv` and `reparent`. `parent` is the old and new
/// parent when the parent changes.
fn apply_rename(
    store: &dyn LedgerStore,
    missions: &[Mission],
    from: &str,
    to: &str,
    parent: Option<(Option<&str>, &str)>,
    dry_run: bool,
    rewrite_text: bool,
) -> Result<(), String> {
    let missions = missions.to_vec();
    let renames = to != from;
    let mut plan = if renames || parent.is_none() {
        plan_rename(&missions, from, to, &|path| {
            store.doc_exists(path).unwrap_or(false)
        })?
    } else {
        Rename {
            docs: Vec::new(),
            lines: Vec::new(),
        }
    };
    let threads = threads_to_follow(store, &plan.docs)?;
    // The thread lines come after the document lines and before the mentions.
    let at = 1 + plan.docs.len();
    for (offset, (id, old, new)) in threads.iter().enumerate() {
        plan.lines
            .insert(at + offset, format!("thread {} {} -> {}", id, old, new));
    }
    // A document can be linked by another mission too. Its link follows the file.
    let links = other_links(&missions, from, &plan.docs);
    let at = at + threads.len();
    for (offset, link) in links.iter().enumerate() {
        plan.lines.insert(at + offset, link.clone());
    }
    if let Some((old, new)) = parent {
        plan.lines.insert(
            at + links.len(),
            format!("parent {} {} -> {}", to, old.unwrap_or("-"), new),
        );
    }
    if rewrite_text {
        // The mentions lines give way to the lines of the rewrite, which names each mission
        // by the ID it will have.
        plan.lines.retain(|line| !line.starts_with("mentions "));
        let mut view = missions.clone();
        if let Some(mission) = view.iter_mut().find(|m| m.id == from) {
            mission.id = to.to_string();
        }
        plan.lines.extend(rewrite_ids(&view, from, to).lines);
    }
    if dry_run {
        for line in &plan.lines {
            println!("{}", line);
        }
        eprintln!("note: dry run, nothing changed");
        return Ok(());
    }
    // The documents first: a rename of the code that follows needs the paths in place.
    for (old, new) in &plan.docs {
        move_document(store, old, new)?;
    }
    if renames {
        store.mission_rename(from, to)?;
    }
    if let Some((_, new)) = parent {
        let mut moved = model::find(&store.missions_load()?, to)?.clone();
        moved.parent = Some(new.to_string());
        store.missions_save(&[moved])?;
    }
    // A thread that stores the path of its briefing, and not the internal ID of a mission,
    // reads its mission from the file name. It now names the mission by the internal ID.
    for (id, _, new) in &threads {
        store.thread_set_mission(id, Some(to), Some(new))?;
    }
    if !plan.docs.is_empty() {
        // Every mission that links a moved document, the renamed one and any other, follows it.
        let mut changed: Vec<Mission> = Vec::new();
        for mut mission in store.missions_load()? {
            let mut touched = false;
            for document in &mut mission.documents {
                if let Some((_, new)) = plan.docs.iter().find(|(old, _)| *old == document.path) {
                    document.path = new.clone();
                    touched = true;
                }
            }
            if touched {
                document_sort(&mut mission);
                changed.push(mission);
            }
        }
        if !changed.is_empty() {
            store.missions_save(&changed)?;
        }
    }
    if rewrite_text {
        let rewritten = rewrite_ids(&store.missions_load()?, from, to);
        if !rewritten.missions.is_empty() {
            store.missions_save(&rewritten.missions)?;
        }
    }
    for line in &plan.lines {
        println!("{}", line);
    }
    Ok(())
}

/// One `link <mission> <new path>` line for each mission other than `from` that links a
/// document the rename moves, in mission order.
fn other_links(missions: &[Mission], from: &str, docs: &[(String, String)]) -> Vec<String> {
    let mut lines = Vec::new();
    for mission in missions.iter().filter(|m| m.id != from) {
        for document in &mission.documents {
            if let Some((_, new)) = docs.iter().find(|(old, _)| *old == document.path) {
                lines.push(format!("link {} {}", mission.id, new));
            }
        }
    }
    lines
}

/// The threads whose briefing is a document the rename moves, as `(thread, old path, new
/// path)`. A thread made before layout 5, or from a briefing document, stores that path.
/// Its mission ID is the one in the file name, so it shows the old ID after a rename.
fn threads_to_follow(
    store: &dyn LedgerStore,
    docs: &[(String, String)],
) -> Result<Vec<(String, String, String)>, String> {
    let mut found = Vec::new();
    for id in store.thread_ids()? {
        let Some(path) = store.thread_info(&id)?.briefing_path else {
            continue;
        };
        if let Some((_, new)) = docs.iter().find(|(old, _)| *old == path) {
            found.push((id, path, new.clone()));
        }
    }
    Ok(found)
}

fn document_sort(mission: &mut Mission) {
    mission.documents.sort_by(|a, b| a.path.cmp(&b.path));
}

// --- Documents ---

/// Rename a document, which keeps its id. The target carries the id of the old path, so a
/// plan made from the paths of the links holds.
fn move_document(store: &dyn LedgerStore, from: &str, to: &str) -> Result<(), String> {
    store.doc_mv(from, to)?;
    Ok(())
}

/// Rename a document, keep its id, and update the path in the link of every mission that
/// links the id. It prints `doc FROM -> TO` and one `link` line for each mission. Fails for
/// a document that does not exist and for a target that does.
pub fn doc_mv(store: &dyn LedgerStore, from: &str, to: &str) -> Result<(), String> {
    check_docs_path(to)?;
    let Some(old) = store.doc_resolve(from)? else {
        return Err(format!("error: no such document: {}", from));
    };
    let (old, new) = store.doc_mv(&old, to)?;
    let id = crate::ledger::doc_id::id_of(&new).unwrap_or_default();
    let mut linked: Vec<Mission> = Vec::new();
    for mission in store.missions_load()? {
        if mission
            .documents
            .iter()
            .any(|d| d.path == old || (!id.is_empty() && d.id == id))
        {
            let mut updated = mission.clone();
            for document in &mut updated.documents {
                if document.path == old || (!id.is_empty() && document.id == id) {
                    document.path = new.clone();
                }
            }
            document_sort(&mut updated);
            linked.push(updated);
        }
    }
    if !linked.is_empty() {
        store.missions_save(&linked)?;
    }
    println!("doc {} -> {}", old, new);
    for mission in &linked {
        let role = mission
            .documents
            .iter()
            .find(|d| d.path == new)
            .map_or("", |d| d.role.as_str());
        println!("link {} {}", mission.id, role);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mission::model::{Category, Status};
    use crate::mission::records;

    fn mission(id: &str) -> Mission {
        model::create(&[], id, "A mission", Category::Operational, None).unwrap()
    }

    fn with(missions: &[Mission], changed: Mission) -> Vec<Mission> {
        let mut all: Vec<Mission> = missions
            .iter()
            .filter(|m| m.id != changed.id)
            .cloned()
            .collect();
        all.push(changed);
        all.sort_by(|a, b| a.id.cmp(&b.id));
        all
    }

    /// M-EXAMPLE-BA with three tasks (T-02 blocked by T-01), a decision on T-01, a decision on no
    /// task, a decision on T-03 and two questions, and an empty M-EXAMPLE-BJ.
    fn world() -> Vec<Mission> {
        let mut all = vec![mission("M-EXAMPLE-BA"), mission("M-EXAMPLE-BJ")];
        for text in ["one", "two", "three"] {
            all = with(&all, records::task_add(&all, "M-EXAMPLE-BA", text).unwrap());
        }
        all = with(
            &all,
            records::task_block(&all, "M-EXAMPLE-BA", "T-02", "T-01").unwrap(),
        );
        for (text, task) in [
            ("on one", Some("T-01")),
            ("on none", None),
            ("on three", Some("T-03")),
        ] {
            all = with(
                &all,
                records::decision_add(&all, "M-EXAMPLE-BA", text, "Alex", task, None, "2026-10-24").unwrap(),
            );
        }
        for text in ["Why?", "How?"] {
            all = with(
                &all,
                records::question_add(&all, "M-EXAMPLE-BA", text, "2026-10-24").unwrap(),
            );
        }
        all
    }

    fn parts_world() -> Vec<Mission> {
        let mut all = Vec::new();
        for (id, parent) in [
            ("M-EXAMPLE-EZ", None),
            ("M-EXAMPLE-EZ-03", Some("M-EXAMPLE-EZ")),
            ("M-EXAMPLE-EX", None),
            ("M-EXAMPLE-EX-01", Some("M-EXAMPLE-EX")),
            ("M-EXAMPLE-EX-04", Some("M-EXAMPLE-EX")),
            ("M-EXAMPLE-EW", None),
        ] {
            all.push(model::create(&all, id, "A mission", Category::Operational, parent).unwrap());
        }
        all
    }

    #[test]
    fn a_part_takes_the_next_free_number_under_the_new_parent() {
        let all = parts_world();
        assert_eq!(
            reparented_id(&all, "M-EXAMPLE-EZ-03", "M-EXAMPLE-EX").as_deref(),
            Some("M-EXAMPLE-EX-05")
        );
        assert_eq!(
            reparented_id(&all, "M-EXAMPLE-EZ-03", "M-EXAMPLE-EW").as_deref(),
            Some("M-EXAMPLE-EW-01")
        );
        assert_eq!(reparented_id(&all, "M-EXAMPLE-EW", "M-EXAMPLE-EX"), None);
    }

    #[test]
    fn a_reparent_refuses_a_cycle_an_unknown_parent_and_a_part_with_parts() {
        let all = parts_world();
        for (id, parent, needle) in [
            ("M-EXAMPLE-EZ", "M-EXAMPLE-EZ", "or a part of it"),
            ("M-EXAMPLE-EZ", "M-EXAMPLE-EZ-03", "or a part of it"),
            ("M-EXAMPLE-EZ-03", "M-EXAMPLE-EY", "no such parent mission"),
            ("M-EXAMPLE-EZ-03", "M-EXAMPLE-EZ", "already a part of"),
            ("M-EXAMPLE-EY", "M-EXAMPLE-EX", "no such mission"),
        ] {
            let err = check_reparent(&all, id, parent).unwrap_err();
            assert!(err.contains(needle), "{}", err);
        }
        let mut all = all;
        all.push(
            model::create(
                &all,
                "M-EXAMPLE-EX-04-01",
                "Deep",
                Category::Operational,
                Some("M-EXAMPLE-EX-04"),
            )
            .unwrap(),
        );
        let err = check_reparent(&all, "M-EXAMPLE-EX-04", "M-EXAMPLE-EZ").unwrap_err();
        assert!(err.contains("has parts"), "{}", err);
        assert!(check_reparent(&all, "M-EXAMPLE-EW", "M-EXAMPLE-EX").is_ok());
    }

    #[test]
    fn a_task_with_blocks_is_refused_and_names_them() {
        let err = task_mv(&world(), "M-EXAMPLE-BA", "T-01", "M-EXAMPLE-BJ", false)
            .err()
            .unwrap();
        assert!(err.contains("T-02 is blocked by T-01"), "{}", err);
        assert!(err.contains("--force"), "{}", err);
        let err = task_mv(&world(), "M-EXAMPLE-BA", "T-02", "M-EXAMPLE-BJ", false)
            .err()
            .unwrap();
        assert!(err.contains("T-02 is blocked by T-01"), "{}", err);
    }

    #[test]
    fn a_task_moves_with_the_decisions_that_name_it_and_takes_the_next_number() {
        let moved = task_mv(&world(), "M-EXAMPLE-BA", "T-03", "M-EXAMPLE-BJ", false).unwrap();
        assert_eq!(
            moved.lines,
            vec![
                "task M-EXAMPLE-BA T-03 -> M-EXAMPLE-BJ T-01".to_string(),
                "decision M-EXAMPLE-BA 3 -> M-EXAMPLE-BJ 1".to_string()
            ]
        );
        assert_eq!(moved.source.tasks.len(), 2);
        assert_eq!(moved.source.decisions.len(), 2);
        // The first mission does not reuse the number.
        assert_eq!(moved.source.next_task, 4);
        assert_eq!(moved.target.tasks[0].description, "three");
        assert_eq!(moved.target.tasks[0].seq, 1);
        assert_eq!(moved.target.next_task, 2);
        assert_eq!(moved.target.decisions[0].task, Some(1));
        assert_eq!(moved.target.decisions[0].text, "on three");
        assert_eq!(moved.target.decisions[0].decided_by, "Alex");
    }

    #[test]
    fn a_force_drops_the_blocks_and_says_so() {
        let moved = task_mv(&world(), "M-EXAMPLE-BA", "T-01", "M-EXAMPLE-BJ", true).unwrap();
        assert_eq!(
            moved.lines,
            vec![
                "dropped block in M-EXAMPLE-BA: T-02 is blocked by T-01".to_string(),
                "task M-EXAMPLE-BA T-01 -> M-EXAMPLE-BJ T-01".to_string(),
                "decision M-EXAMPLE-BA 1 -> M-EXAMPLE-BJ 1".to_string()
            ]
        );
        assert!(moved.source.tasks.iter().all(|t| t.blocked_by.is_empty()));
        assert_eq!(moved.source.tasks.len(), 2);
    }

    #[test]
    fn a_move_keeps_the_status_and_counts_on_from_the_target() {
        let mut all = world();
        all = with(
            &all,
            records::task_set(&all, "M-EXAMPLE-BA", "T-03", "status", "done").unwrap(),
        );
        let moved = task_mv(&all, "M-EXAMPLE-BA", "T-3", "M-EXAMPLE-BJ", false).unwrap();
        assert_eq!(moved.target.tasks[0].status, Status::Done);
        let all = with(&all, moved.target);
        let again = task_mv(&all, "M-EXAMPLE-BA", "T-01", "M-EXAMPLE-BJ", true).unwrap();
        assert_eq!(again.target.tasks[1].seq, 2);
    }

    #[test]
    fn a_decision_moves_by_its_place_in_the_list_and_loses_its_task_link() {
        let moved = decision_mv(&world(), "M-EXAMPLE-BA", 1, "M-EXAMPLE-BJ", None).unwrap();
        assert_eq!(
            moved.lines,
            vec![
                "decision M-EXAMPLE-BA 1 -> M-EXAMPLE-BJ 1".to_string(),
                "task link cleared (was T-01 of M-EXAMPLE-BA)".to_string()
            ]
        );
        assert_eq!(moved.source.decisions.len(), 2);
        assert_eq!(moved.target.decisions[0].task, None);
        assert_eq!(moved.target.decisions[0].text, "on one");
        let none = decision_mv(&world(), "M-EXAMPLE-BA", 2, "M-EXAMPLE-BJ", None).unwrap();
        assert_eq!(none.lines, vec!["decision M-EXAMPLE-BA 2 -> M-EXAMPLE-BJ 1".to_string()]);
        for bad in [0, 4] {
            let err = decision_mv(&world(), "M-EXAMPLE-BA", bad, "M-EXAMPLE-BJ", None)
                .err()
                .unwrap();
            assert!(err.contains("has 3 decisions"), "{}", err);
        }
    }

    #[test]
    fn a_decision_can_name_a_task_of_the_target() {
        let all = with(
            &world(),
            records::task_add(&world(), "M-EXAMPLE-BJ", "target task").unwrap(),
        );
        let moved = decision_mv(&all, "M-EXAMPLE-BA", 1, "M-EXAMPLE-BJ", Some("T-01")).unwrap();
        assert_eq!(moved.target.decisions[0].task, Some(1));
        assert!(moved.lines[1].contains("task link T-01 of M-EXAMPLE-BJ"));
        let err = decision_mv(&all, "M-EXAMPLE-BA", 1, "M-EXAMPLE-BJ", Some("T-09"))
            .err()
            .unwrap();
        assert!(err.contains("no task T-09"), "{}", err);
    }

    #[test]
    fn a_question_keeps_its_answer_and_takes_the_next_number() {
        let mut all = world();
        all = with(
            &all,
            records::question_answer(&all, "M-EXAMPLE-BA", "Q-02", "Because", "Alex", "2026-10-24").unwrap(),
        );
        let moved = question_mv(&all, "M-EXAMPLE-BA", "Q-02", "M-EXAMPLE-BJ").unwrap();
        assert_eq!(
            moved.lines,
            vec!["question M-EXAMPLE-BA Q-02 -> M-EXAMPLE-BJ Q-01".to_string()]
        );
        assert_eq!(moved.source.questions.len(), 1);
        assert_eq!(moved.target.questions[0].answer.as_deref(), Some("Because"));
        assert_eq!(moved.target.next_question, 2);
        let err = question_mv(&all, "M-EXAMPLE-BA", "Q-07", "M-EXAMPLE-BJ").err().unwrap();
        assert!(err.contains("no question Q-07"), "{}", err);
    }

    #[test]
    fn a_move_to_the_same_or_an_unknown_mission_is_refused() {
        assert!(task_mv(&world(), "M-EXAMPLE-BA", "T-01", "M-EXAMPLE-BA", true)
            .err()
            .unwrap()
            .contains("both the mission"));
        assert!(question_mv(&world(), "M-EXAMPLE-BA", "Q-01", "M-EXAMPLE-DR")
            .err()
            .unwrap()
            .contains("no such mission: M-EXAMPLE-DR"));
    }

    #[test]
    fn a_component_names_a_mission_by_its_code_and_a_separator() {
        let all = vec![mission("M-EXAMPLE-CH"), mission("M-EXAMPLE-CH-06")];
        let path = |p: &str, code: &str, to: &str| renamed_path(p, code, to, &all);
        assert_eq!(
            path("missions/operational/M-EXAMPLE-CH.md", "M-EXAMPLE-CH", "M-EXAMPLE-DO").as_deref(),
            Some("missions/operational/M-EXAMPLE-DO.md")
        );
        assert_eq!(
            path("missions/M-EXAMPLE-CH-intelligence.md", "M-EXAMPLE-CH", "M-EXAMPLE-DO").as_deref(),
            Some("missions/M-EXAMPLE-DO-intelligence.md")
        );
        assert_eq!(
            path("missions/M-EXAMPLE-CH/notes.md", "M-EXAMPLE-CH", "M-EXAMPLE-DO").as_deref(),
            Some("missions/M-EXAMPLE-DO/notes.md")
        );
        // A document of the mission with the longer code is not named for this one.
        assert_eq!(
            path("missions/M-EXAMPLE-CH-06-control.md", "M-EXAMPLE-CH", "M-EXAMPLE-DO"),
            None
        );
        assert_eq!(
            path("missions/M-EXAMPLE-CH-06-control.md", "M-EXAMPLE-CH-06", "M-EXAMPLE-DO").as_deref(),
            Some("missions/M-EXAMPLE-DO-control.md")
        );
        assert_eq!(path("missions/M-EXAMPLE-CI.md", "M-EXAMPLE-CH", "M-EXAMPLE-DO"), None);
        assert_eq!(path("notes/design.md", "M-EXAMPLE-CH", "M-EXAMPLE-DO"), None);
    }

    #[test]
    fn a_rename_names_the_documents_and_the_records_that_mention_the_old_id() {
        let mut all = world();
        let mut a = all[0].clone();
        a.documents.push(model::Document {
            id: String::new(),
            path: "missions/M-EXAMPLE-BA-notes.md".to_string(),
            role: model::Role::Intelligence,
        });
        a.documents.push(model::Document {
            id: String::new(),
            path: "other/design.md".to_string(),
            role: model::Role::Design,
        });
        a.purpose = "Work that M-EXAMPLE-BA does for M-EXAMPLE-BA-2".to_string();
        all = with(&all, a);
        let b = records::task_add(&all, "M-EXAMPLE-BJ", "Follow M-EXAMPLE-BA, then stop").unwrap();
        all = with(&all, b);
        let exists = |p: &str| p == "missions/M-EXAMPLE-BA-notes.md" || p == "other/design.md";
        let plan = plan_rename(&all, "M-EXAMPLE-BA", "M-EXAMPLE-BP", &exists).unwrap();
        assert_eq!(
            plan.docs,
            vec![(
                "missions/M-EXAMPLE-BA-notes.md".to_string(),
                "missions/M-EXAMPLE-BP-notes.md".to_string()
            )]
        );
        assert_eq!(
            plan.lines,
            vec![
                "mission M-EXAMPLE-BA -> M-EXAMPLE-BP".to_string(),
                "doc missions/M-EXAMPLE-BA-notes.md -> missions/M-EXAMPLE-BP-notes.md".to_string(),
                // M-EXAMPLE-BA-2 is another ID, so only the first of the two in the purpose counts.
                "mentions M-EXAMPLE-BA purpose".to_string(),
                "mentions M-EXAMPLE-BJ T-01".to_string(),
            ]
        );
    }

    #[test]
    fn a_rename_refuses_a_bad_or_taken_id_and_a_path_that_exists() {
        let all = world();
        let none = |_: &str| false;
        assert!(plan_rename(&all, "M-EXAMPLE-BA", "M-EXAMPLE-BJ", &none)
            .err()
            .unwrap()
            .contains("already exists"));
        assert!(plan_rename(&all, "M-EXAMPLE-BA", "m-example-bp", &none)
            .err()
            .unwrap()
            .contains("is not a mission ID"));
        assert!(plan_rename(&all, "M-EXAMPLE-BA", "M-EXAMPLE-BA", &none)
            .err()
            .unwrap()
            .contains("already has the ID"));
        assert!(plan_rename(&all, "M-EXAMPLE-DR", "M-EXAMPLE-BP", &none)
            .err()
            .unwrap()
            .contains("no such mission"));
        let mut a = all[0].clone();
        a.documents.push(model::Document {
            id: String::new(),
            path: "m/M-EXAMPLE-BA.md".to_string(),
            role: model::Role::Report,
        });
        let all = with(&all, a);
        let both = |p: &str| p == "m/M-EXAMPLE-BA.md" || p == "m/M-EXAMPLE-BP.md";
        assert!(plan_rename(&all, "M-EXAMPLE-BA", "M-EXAMPLE-BP", &both)
            .err()
            .unwrap()
            .contains("m/M-EXAMPLE-BP.md, which exists"));
    }

    #[test]
    fn a_document_that_another_mission_links_gets_a_link_line() {
        let mut all = world();
        let doc = |path: &str| model::Document {
            id: String::new(),
            path: path.to_string(),
            role: model::Role::Report,
        };
        let mut a = all[0].clone();
        a.documents.push(doc("m/M-EXAMPLE-BA.md"));
        let mut b = all[1].clone();
        b.documents.push(doc("m/M-EXAMPLE-BA.md"));
        b.documents.push(doc("m/other.md"));
        all = with(&with(&all, a), b);
        let docs = vec![("m/M-EXAMPLE-BA.md".to_string(), "m/M-EXAMPLE-BP.md".to_string())];
        assert_eq!(
            other_links(&all, "M-EXAMPLE-BA", &docs),
            vec!["link M-EXAMPLE-BJ m/M-EXAMPLE-BP.md".to_string()]
        );
        assert!(other_links(&all, "M-EXAMPLE-BJ", &docs).contains(&"link M-EXAMPLE-BA m/M-EXAMPLE-BP.md".to_string()));
    }

    #[test]
    fn an_id_is_replaced_as_a_whole_word_only() {
        let r = |t: &str| replace_code(t, "M-EXAMPLE-BA", "M-XXX-EXAMPLE-BA");
        assert_eq!(r("Do M-EXAMPLE-BA now").as_deref(), Some("Do M-XXX-EXAMPLE-BA now"));
        assert_eq!(
            r("M-EXAMPLE-BA and M-EXAMPLE-BA, M-EXAMPLE-BA.").as_deref(),
            Some("M-XXX-EXAMPLE-BA and M-XXX-EXAMPLE-BA, M-XXX-EXAMPLE-BA.")
        );
        assert_eq!(r("(M-EXAMPLE-BA)").as_deref(), Some("(M-XXX-EXAMPLE-BA)"));
        assert_eq!(r("M-EXAMPLE-BA-2 is another"), None);
        assert_eq!(r("M-EXAMPLE-BE"), None);
        assert_eq!(r("XM-A"), None);
        assert_eq!(r("M-XXX-EXAMPLE-BA"), None);
        assert_eq!(r("nothing"), None);
        assert_eq!(r("M-EXAMPLE-BA").as_deref(), Some("M-XXX-EXAMPLE-BA"));
    }

    #[test]
    fn a_rewrite_changes_every_kind_of_text_and_names_each() {
        let mut all = world();
        let mut a = all[0].clone();
        a.purpose = "See M-EXAMPLE-BJ.".to_string();
        a.constraints.push(model::Item {
            seq: 1,
            text: "Not M-EXAMPLE-BJ".to_string(),
        });
        a.out_of_scope.push(model::Item {
            seq: 1,
            text: "Not M-EXAMPLE-BJ either".to_string(),
        });
        a.objective.push(model::Outcome {
            seq: 1,
            outcome: "After M-EXAMPLE-BJ".to_string(),
            met: false,
        });
        a.decisions[1].text = "Wait for M-EXAMPLE-BJ".to_string();
        a.tasks[0].description = "Tell M-EXAMPLE-BJ".to_string();
        all = with(&all, a);
        all = with(
            &all,
            records::question_answer(&all, "M-EXAMPLE-BA", "Q-01", "Ask M-EXAMPLE-BJ", "Alex", "2026-10-24").unwrap(),
        );
        let mut b = all[1].clone();
        b.name = "M-EXAMPLE-BJ itself".to_string();
        all = with(&all, b);
        let done = rewrite_ids(&all, "M-EXAMPLE-BJ", "M-XXX-EXAMPLE-BJ");
        assert_eq!(
            done.lines,
            vec![
                "rewrote M-EXAMPLE-BA purpose",
                "rewrote M-EXAMPLE-BA objective 1",
                "rewrote M-EXAMPLE-BA constraint 1",
                "rewrote M-EXAMPLE-BA out-of-scope 1",
                "rewrote M-EXAMPLE-BA T-01",
                "rewrote M-EXAMPLE-BA decision 2",
                "rewrote M-EXAMPLE-BA Q-01 answer",
                "rewrote M-EXAMPLE-BJ name",
            ]
        );
        assert_eq!(done.missions.len(), 2);
        assert_eq!(done.missions[0].decisions[1].text, "Wait for M-XXX-EXAMPLE-BJ");
        assert_eq!(done.missions[1].name, "M-XXX-EXAMPLE-BJ itself");
        // A mission with no text that names it is not returned.
        assert!(rewrite_ids(&all, "M-EXAMPLE-DR", "M-EXAMPLE-FL").missions.is_empty());
    }
}
