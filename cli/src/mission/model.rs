//! The mission record and every rule that applies to it. The rules work on plain Rust
//! values, so both ledger backends share them: a backend only loads and saves
//! [`Mission`] values. Derived state (blocked) and all output are computed here.

use serde::{Deserialize, Serialize};

pub const FIELDS: &[&str] = &["name", "status", "purpose", "decision-authority"];

const MAX_NAME_CHARS: usize = 255;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Operational,
    Administrative,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Category::Operational => "operational",
            Category::Administrative => "administrative",
        }
    }

    pub fn parse(value: &str) -> Result<Category, String> {
        match value {
            "operational" => Ok(Category::Operational),
            "administrative" => Ok(Category::Administrative),
            other => Err(format!(
                "error: '{}' is not a category; the categories are operational and administrative",
                other
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    #[serde(rename = "todo")]
    Todo,
    #[serde(rename = "in-progress")]
    InProgress,
    #[serde(rename = "done")]
    Done,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Todo => "todo",
            Status::InProgress => "in-progress",
            Status::Done => "done",
        }
    }

    pub fn parse(value: &str) -> Result<Status, String> {
        match value {
            "todo" => Ok(Status::Todo),
            "in-progress" => Ok(Status::InProgress),
            "done" => Ok(Status::Done),
            other => Err(format!(
                "error: '{}' is not a status; the statuses are todo, in-progress and done",
                other
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Intelligence,
    Report,
    Design,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Intelligence => "intelligence",
            Role::Report => "report",
            Role::Design => "design",
        }
    }

    pub fn parse(value: &str) -> Result<Role, String> {
        match value {
            "intelligence" => Ok(Role::Intelligence),
            "report" => Ok(Role::Report),
            "design" => Ok(Role::Design),
            other => Err(format!(
                "error: '{}' is not a role; the roles are intelligence, report and design",
                other
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    pub seq: i64,
    pub outcome: String,
    pub met: bool,
}

/// One line of a mission's constraints or out-of-scope list, numbered like an objective
/// outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub seq: i64,
    pub text: String,
}

/// Which of the two lists of a mission an operation works on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListKind {
    Constraint,
    OutOfScope,
}

impl ListKind {
    /// How an error names one item: `a constraint`.
    fn noun(self) -> &'static str {
        match self {
            ListKind::Constraint => "constraint",
            ListKind::OutOfScope => "out-of-scope item",
        }
    }

    fn article(self) -> &'static str {
        match self {
            ListKind::Constraint => "a",
            ListKind::OutOfScope => "an",
        }
    }
}

/// The items a text value held before the lists existed: one per line, trimmed, empty
/// lines skipped, numbered from 1 in order.
pub fn lines_to_items(text: &str) -> Vec<Item> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .enumerate()
        .map(|(at, line)| Item {
            seq: at as i64 + 1,
            text: line.to_string(),
        })
        .collect()
}

/// Read a list that an older file holds as one string, or the list form.
fn items_or_text<'de, D>(deserializer: D) -> Result<Vec<Item>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Form {
        Text(String),
        Items(Vec<Item>),
    }
    Ok(match Form::deserialize(deserializer)? {
        Form::Text(text) => lines_to_items(&text),
        Form::Items(items) => items,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Document {
    /// The id of the document (layout 14): 8 lowercase hexadecimal characters, also in the
    /// file name. Empty for a path with no id, which only a ledger below layout 14 holds.
    #[serde(default)]
    pub id: String,
    /// The path now, which carries the id. It follows a rename of the file.
    pub path: String,
    pub role: Role,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub seq: i64,
    pub description: String,
    pub status: Status,
    /// The sequence numbers of the tasks of this mission this one waits for, sorted.
    /// Whether one of them still blocks is derived, never stored.
    pub blocked_by: Vec<i64>,
    /// The uid of the task (layout 13). Empty for a task not yet written: the store gives it
    /// one at the first write. A renumbering never changes it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub uid: String,
    /// The ticket of this task in an external tracker (layout 15), as the full URN
    /// `urn:tsk:ext:ticket:<system>:<id>`. None when the task has no ticket.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ext_tracking_id: Option<String>,
}

/// The start of every URN of a thing outside tsk: `urn:tsk:ext:<kind>:`. Only the kind
/// `ticket` is valid for `ext_tracking_id`.
const EXT_PREFIX: &str = "urn:tsk:ext:";

/// The kind of external thing that `ext_tracking_id` names.
const TICKET_KIND: &str = "ticket";

/// Split `urn:tsk:ext:<kind>:<rest>` into the kind and the rest. None when the string is
/// not an `ext` URN.
fn split_ext(urn: &str) -> Option<(&str, &str)> {
    urn.strip_prefix(EXT_PREFIX)?.split_once(':')
}

/// Check an external tracking ID and return the full URN. The input is the full form
/// `urn:tsk:ext:ticket:<system>:<id>` or the bare form `<system>:<id>`. The system starts
/// with a lower-case letter and holds lower-case letters, digits and hyphens. The ID is not
/// empty and has no whitespace and no colon.
pub fn parse_tracking_id(input: &str) -> Result<String, String> {
    let bad = |why: &str| {
        format!(
            "error: '{}' is not an external tracking ID: {}; the form is urn:tsk:ext:ticket:<system>:<id>, for example urn:tsk:ext:ticket:linear:TEAM1-546, or linear:TEAM1-546",
            input, why
        )
    };
    let bare = if input.starts_with(EXT_PREFIX) {
        match split_ext(input) {
            Some((TICKET_KIND, rest)) => rest,
            Some((kind, _)) => {
                return Err(bad(&format!(
                    "the kind '{}' is not accepted here, only '{}'",
                    kind, TICKET_KIND
                )))
            }
            None => return Err(bad("it has no kind, system and ID")),
        }
    } else {
        input
    };
    let Some((system, id)) = bare.split_once(':') else {
        return Err(bad("it has no system and ID"));
    };
    let mut chars = system.chars();
    let system_ok = chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !system_ok {
        return Err(bad(
            "the system starts with a lower-case letter and holds only lower-case letters, digits and hyphens",
        ));
    }
    if id.is_empty() {
        return Err(bad("the ID is empty"));
    }
    if id.contains(':') || id.chars().any(char::is_whitespace) {
        return Err(bad("the ID has a colon or whitespace"));
    }
    Ok(format!("{}{}:{}:{}", EXT_PREFIX, TICKET_KIND, system, id))
}

/// The system and the ID of an external ticket URN, as `(system, id)`: for
/// `urn:tsk:ext:ticket:linear:TEAM1-546` that is `("linear", "TEAM1-546")`. None for a
/// string that is not a ticket URN.
pub fn tracking_parts(urn: &str) -> Option<(&str, &str)> {
    let (kind, rest) = split_ext(urn)?;
    if kind != TICKET_KIND {
        return None;
    }
    let (system, id) = rest.split_once(':')?;
    (!system.is_empty() && !id.is_empty()).then_some((system, id))
}

impl Task {
    /// The system and the ID of the task's external ticket, as `(system, id)`, for example
    /// `("linear", "TEAM1-546")`. None when the task has no ticket.
    pub fn ext_tracking_parts(&self) -> Option<(&str, &str)> {
        self.ext_tracking_id.as_deref().and_then(tracking_parts)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decision {
    pub seq: i64,
    pub text: String,
    pub decided_by: String,
    /// `YYYY-MM-DD`, UTC.
    pub decided_on: String,
    pub task: Option<i64>,
    /// The path of an ADR in the code repository, relative to its root. A file written
    /// before this field existed reads as none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adr: Option<String>,
    /// The uid of the decision (layout 13). Empty until the first write.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub uid: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QuestionStatus {
    Open,
    Answered,
}

impl QuestionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            QuestionStatus::Open => "open",
            QuestionStatus::Answered => "answered",
        }
    }

    pub fn parse(value: &str) -> Option<QuestionStatus> {
        match value {
            "open" => Some(QuestionStatus::Open),
            "answered" => Some(QuestionStatus::Answered),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub seq: i64,
    pub text: String,
    pub status: QuestionStatus,
    pub answer: Option<String>,
    pub answered_by: Option<String>,
    pub answered_on: Option<String>,
    pub asked_on: String,
    /// The uid of the question (layout 13). Empty until the first write.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub uid: String,
}

fn one() -> i64 {
    1
}

/// One mission. The field order is the key order of the file ledger's JSON file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mission {
    pub id: String,
    /// The internal ID, from layout 10. A rename changes `id` and never this. Empty for a
    /// mission read from a ledger below layout 10, which has none yet.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub uid: String,
    pub name: String,
    pub category: Category,
    pub status: Status,
    pub parent: Option<String>,
    pub purpose: String,
    pub decision_authority: String,
    /// One line each, numbered per mission. A file written before the lists existed holds
    /// a string here and reads as one item per non-empty line.
    #[serde(default, deserialize_with = "items_or_text")]
    pub constraints: Vec<Item>,
    #[serde(default, deserialize_with = "items_or_text")]
    pub out_of_scope: Vec<Item>,
    /// The number the next objective outcome gets. It only grows.
    pub next_objective: i64,
    pub objective: Vec<Outcome>,
    /// The IDs of the missions this one waits for, sorted. Whether one of them still
    /// blocks is derived, never stored.
    pub blocked_by: Vec<String>,
    pub documents: Vec<Document>,
    /// The number the next task gets. It only grows. A file written before tasks existed
    /// reads as 1.
    #[serde(default = "one")]
    pub next_task: i64,
    /// The number the next question gets. It only grows.
    #[serde(default = "one")]
    pub next_question: i64,
    /// The number the next constraint gets. It only grows.
    #[serde(default = "one")]
    pub next_constraint: i64,
    /// The number the next out-of-scope item gets. It only grows.
    #[serde(default = "one")]
    pub next_out_of_scope: i64,
    #[serde(default)]
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub decisions: Vec<Decision>,
    #[serde(default)]
    pub questions: Vec<Question>,
}

impl Mission {
    /// Make the constraint and out-of-scope counters follow the rows. A file written
    /// before the lists existed holds strings, which read as rows with no counter.
    pub fn follow_list_counters(&mut self) {
        let after = |items: &[Item]| items.iter().map(|i| i.seq + 1).max().unwrap_or(1);
        self.next_constraint = self.next_constraint.max(after(&self.constraints));
        self.next_out_of_scope = self.next_out_of_scope.max(after(&self.out_of_scope));
    }
}

// --- Validation ---

/// `^M-[A-Z0-9]+(-[A-Z0-9]+)*$`
pub fn valid_id(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("M-") else {
        return false;
    };
    !rest.is_empty()
        && rest.split('-').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        })
}

pub fn check_id(id: &str) -> Result<(), String> {
    if valid_id(id) && id.len() <= 64 {
        Ok(())
    } else {
        Err(format!(
            "error: '{}' is not a mission ID; a mission ID looks like M-XXX-EXAMPLE-DE (capitals and digits in groups after M-, at most 64 characters)",
            id
        ))
    }
}

fn check_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("error: a mission name cannot be empty".to_string());
    }
    if name.chars().any(char::is_control) {
        return Err("error: a mission name is one line, with no tabs or line breaks".to_string());
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(format!(
            "error: a mission name is at most {} characters",
            MAX_NAME_CHARS
        ));
    }
    Ok(())
}

pub fn find<'a>(missions: &'a [Mission], id: &str) -> Result<&'a Mission, String> {
    missions
        .iter()
        .find(|m| m.id == id)
        .ok_or_else(|| no_such_mission(id))
}

pub fn no_such_mission(id: &str) -> String {
    format!("error: no such mission: {}", id)
}

/// Strip one trailing line break, which a value read from stdin carries.
pub fn strip_line_break(value: &str) -> &str {
    let value = value.strip_suffix('\n').unwrap_or(value);
    value.strip_suffix('\r').unwrap_or(value)
}

// --- Operations. Each takes the whole mission set and returns the missions to save. ---

pub fn create(
    missions: &[Mission],
    id: &str,
    name: &str,
    category: Category,
    parent: Option<&str>,
) -> Result<Mission, String> {
    check_id(id)?;
    check_name(name)?;
    if missions.iter().any(|m| m.id == id) {
        return Err(format!("error: mission {} already exists", id));
    }
    if let Some(parent) = parent {
        if !missions.iter().any(|m| m.id == parent) {
            return Err(format!("error: no such parent mission: {}", parent));
        }
    }
    Ok(Mission {
        id: id.to_string(),
        uid: String::new(),
        name: name.to_string(),
        category,
        // An administrative mission has no end, so it starts in progress.
        status: match category {
            Category::Operational => Status::Todo,
            Category::Administrative => Status::InProgress,
        },
        parent: parent.map(str::to_string),
        purpose: String::new(),
        decision_authority: String::new(),
        constraints: Vec::new(),
        out_of_scope: Vec::new(),
        next_objective: 1,
        objective: Vec::new(),
        blocked_by: Vec::new(),
        documents: Vec::new(),
        next_task: 1,
        next_question: 1,
        next_constraint: 1,
        next_out_of_scope: 1,
        tasks: Vec::new(),
        decisions: Vec::new(),
        questions: Vec::new(),
    })
}

pub fn set(missions: &[Mission], id: &str, field: &str, value: &str) -> Result<Mission, String> {
    let mut mission = find(missions, id)?.clone();
    match field {
        "name" => {
            check_name(value)?;
            mission.name = value.to_string();
        }
        "status" => {
            let status = Status::parse(value)?;
            if mission.category == Category::Administrative && status != Status::InProgress {
                return Err(format!(
                    "error: {} is an administrative mission and has no end; its status stays in-progress",
                    id
                ));
            }
            mission.status = status;
        }
        "purpose" => mission.purpose = value.to_string(),
        "constraints" => {
            return Err(
                "error: constraints are a list now; use tsk mission constraint add|remove|list"
                    .to_string(),
            )
        }
        "out-of-scope" => {
            return Err(
                "error: out-of-scope is a list now; use tsk mission out-of-scope add|remove|list"
                    .to_string(),
            )
        }
        "decision-authority" => mission.decision_authority = value.to_string(),
        other => {
            return Err(format!(
                "error: '{}' is not a mission field; the fields are {}",
                other,
                FIELDS.join(", ")
            ))
        }
    }
    Ok(mission)
}

pub fn block(missions: &[Mission], id: &str, by: &str) -> Result<Mission, String> {
    let mut mission = find(missions, id)?.clone();
    find(missions, by)?;
    if id == by {
        return Err(format!("error: {} cannot block itself", id));
    }
    if mission.blocked_by.iter().any(|b| b == by) {
        return Err(format!("error: {} is already blocked by {}", id, by));
    }
    // Adding id -> by closes a cycle when id is already reachable from by.
    if let Some(chain) = path_between(missions, by, id) {
        let mut shown = vec![id.to_string()];
        shown.extend(chain);
        return Err(format!(
            "error: {} cannot be blocked by {}: that makes a cycle ({})",
            id,
            by,
            shown.join(" -> ")
        ));
    }
    mission.blocked_by.push(by.to_string());
    mission.blocked_by.sort();
    Ok(mission)
}

/// The chain of blockers from `from` down to `to`, both included, or `None`.
fn path_between(missions: &[Mission], from: &str, to: &str) -> Option<Vec<String>> {
    fn walk(
        missions: &[Mission],
        at: &str,
        to: &str,
        seen: &mut Vec<String>,
        trail: &mut Vec<String>,
    ) -> bool {
        trail.push(at.to_string());
        if at == to {
            return true;
        }
        if !seen.iter().any(|s| s == at) {
            seen.push(at.to_string());
            if let Some(mission) = missions.iter().find(|m| m.id == at) {
                for next in &mission.blocked_by {
                    if walk(missions, next, to, seen, trail) {
                        return true;
                    }
                }
            }
        }
        trail.pop();
        false
    }
    let mut trail = Vec::new();
    walk(missions, from, to, &mut Vec::new(), &mut trail).then_some(trail)
}

pub fn unblock(missions: &[Mission], id: &str, by: &str) -> Result<Mission, String> {
    let mut mission = find(missions, id)?.clone();
    if !mission.blocked_by.iter().any(|b| b == by) {
        return Err(format!("error: {} is not blocked by {}", id, by));
    }
    mission.blocked_by.retain(|b| b != by);
    Ok(mission)
}

pub fn objective_add(missions: &[Mission], id: &str, outcome: &str) -> Result<Mission, String> {
    let mut mission = find(missions, id)?.clone();
    if outcome.trim().is_empty() {
        return Err("error: an objective outcome cannot be empty".to_string());
    }
    if outcome.contains(['\n', '\r']) {
        return Err("error: an objective outcome is one line".to_string());
    }
    let seq = mission.next_objective.max(
        mission
            .objective
            .iter()
            .map(|o| o.seq + 1)
            .max()
            .unwrap_or(1),
    );
    mission.objective.push(Outcome {
        seq,
        outcome: outcome.to_string(),
        met: false,
    });
    mission.next_objective = seq + 1;
    Ok(mission)
}

fn outcome_mut(mission: &mut Mission, n: i64) -> Result<&mut Outcome, String> {
    let id = mission.id.clone();
    mission
        .objective
        .iter_mut()
        .find(|o| o.seq == n)
        .ok_or_else(|| format!("error: {} has no objective outcome {}", id, n))
}

pub fn objective_met(missions: &[Mission], id: &str, n: i64, met: bool) -> Result<Mission, String> {
    let mut mission = find(missions, id)?.clone();
    outcome_mut(&mut mission, n)?.met = met;
    Ok(mission)
}

pub fn objective_remove(missions: &[Mission], id: &str, n: i64) -> Result<Mission, String> {
    let mut mission = find(missions, id)?.clone();
    outcome_mut(&mut mission, n)?;
    mission.objective.retain(|o| o.seq != n);
    Ok(mission)
}

/// The list and the counter of `kind`.
fn list_of(mission: &mut Mission, kind: ListKind) -> (&mut Vec<Item>, &mut i64) {
    match kind {
        ListKind::Constraint => (&mut mission.constraints, &mut mission.next_constraint),
        ListKind::OutOfScope => (&mut mission.out_of_scope, &mut mission.next_out_of_scope),
    }
}

pub fn item_add(
    missions: &[Mission],
    id: &str,
    kind: ListKind,
    text: &str,
) -> Result<Mission, String> {
    let mut mission = find(missions, id)?.clone();
    if text.trim().is_empty() {
        return Err(format!(
            "error: {} {} cannot be empty",
            kind.article(),
            kind.noun()
        ));
    }
    if text.contains(['\n', '\r']) {
        return Err(format!(
            "error: {} {} is one line",
            kind.article(),
            kind.noun()
        ));
    }
    let (items, next) = list_of(&mut mission, kind);
    // A counter that is behind the rows, as in a file written by hand, never repeats a number.
    let seq = (*next).max(items.iter().map(|i| i.seq + 1).max().unwrap_or(1));
    items.push(Item {
        seq,
        text: text.to_string(),
    });
    *next = seq + 1;
    Ok(mission)
}

pub fn item_remove(
    missions: &[Mission],
    id: &str,
    kind: ListKind,
    n: i64,
) -> Result<Mission, String> {
    let mut mission = find(missions, id)?.clone();
    let (items, _) = list_of(&mut mission, kind);
    if !items.iter().any(|i| i.seq == n) {
        return Err(format!("error: {} has no {} {}", id, kind.noun(), n));
    }
    items.retain(|i| i.seq != n);
    Ok(mission)
}

/// One `constraint list` or `out-of-scope list` line: n, text, tab-separated.
pub fn item_line(item: &Item) -> String {
    format!("{}\t{}", item.seq, item.text)
}

pub fn link(
    missions: &[Mission],
    id: &str,
    path: &str,
    role: &str,
    exists: bool,
) -> Result<Mission, String> {
    let mut mission = find(missions, id)?.clone();
    let role = Role::parse(role)?;
    if !exists {
        return Err(format!("error: no such document: {}", path));
    }
    let doc_id = crate::ledger::doc_id::id_of(path).unwrap_or_default();
    match mission
        .documents
        .iter_mut()
        .find(|d| d.path == path || (!doc_id.is_empty() && d.id == doc_id))
    {
        Some(existing) => {
            existing.path = path.to_string();
            existing.role = role;
        }
        None => mission.documents.push(Document {
            id: doc_id,
            path: path.to_string(),
            role,
        }),
    }
    mission.documents.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(mission)
}

/// The link of a document by any reference to it: the path with its id, the path without it,
/// or the id alone.
fn names_document(document: &Document, reference: &str) -> bool {
    document.path == reference
        || (!document.id.is_empty() && document.id == reference)
        || crate::ledger::doc_id::split_id(&document.path).1 == reference
}

pub fn unlink(missions: &[Mission], id: &str, path: &str) -> Result<Mission, String> {
    let mut mission = find(missions, id)?.clone();
    if !mission.documents.iter().any(|d| names_document(d, path)) {
        return Err(format!("error: {} does not link {}", id, path));
    }
    mission.documents.retain(|d| !names_document(d, path));
    Ok(mission)
}

/// The first linked path that `exists` denies, as an error naming the mission and path.
/// `state` says what the push did and did not do before it stopped.
pub fn check_links(
    missions: &[Mission],
    exists: &dyn Fn(&str) -> bool,
    state: &str,
) -> Result<(), String> {
    for mission in missions {
        for doc in &mission.documents {
            if !exists(&doc.path) {
                return Err(format!(
                    "error: mission {} links the document {}, which is not on the tsk/docs branch.\n       \
                     Restore it with tsk ledger doc put, or run tsk mission unlink {} {}, then re-run tsk ledger push.\n       {}",
                    mission.id, doc.path, mission.id, doc.path, state
                ));
            }
        }
    }
    Ok(())
}

// --- Derived state and output ---

/// The IDs in `blocked_by` whose mission is not done. A blocker that is absent from the
/// set counts as still blocking, so a lost record never frees a mission.
pub fn blocking(missions: &[Mission], mission: &Mission) -> Vec<String> {
    mission
        .blocked_by
        .iter()
        .filter(|by| {
            missions
                .iter()
                .find(|m| &m.id == *by)
                .is_none_or(|m| m.status != Status::Done)
        })
        .cloned()
        .collect()
}

/// One `list` line: id, status, blocked-by, parent, name, tab-separated.
pub fn list_line(missions: &[Mission], mission: &Mission) -> String {
    let blockers = blocking(missions, mission);
    format!(
        "{}\t{}\t{}\t{}\t{}",
        mission.id,
        mission.status.as_str(),
        if blockers.is_empty() {
            "-".to_string()
        } else {
            blockers.join(",")
        },
        mission.parent.as_deref().unwrap_or("-"),
        mission.name
    )
}

/// One `objective list` line: n, met or open, outcome, tab-separated.
pub fn objective_line(outcome: &Outcome) -> String {
    format!(
        "{}\t{}\t{}",
        outcome.seq,
        if outcome.met { "met" } else { "open" },
        outcome.outcome
    )
}

#[derive(Serialize)]
pub struct JsonOutcome<'a> {
    n: i64,
    outcome: &'a str,
    met: bool,
}

#[derive(Serialize)]
pub struct JsonItem<'a> {
    n: i64,
    text: &'a str,
}

fn json_items(items: &[Item]) -> Vec<JsonItem<'_>> {
    items
        .iter()
        .map(|i| JsonItem {
            n: i.seq,
            text: &i.text,
        })
        .collect()
}

#[derive(Serialize)]
pub struct JsonBlocker<'a> {
    id: &'a str,
    blocking: bool,
}

#[derive(Serialize)]
pub struct JsonDocument<'a> {
    path: &'a str,
    /// The id of the document; absent for a link with no id (a ledger below layout 14).
    #[serde(skip_serializing_if = "str::is_empty")]
    id: &'a str,
    /// `urn:tsk:document:<ledger-id>:<id>`.
    #[serde(skip_serializing_if = "Option::is_none")]
    urn: Option<String>,
    role: &'a str,
}

#[derive(Serialize)]
pub struct JsonMission<'a> {
    id: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    uid: &'a str,
    /// `urn:tsk:mission:<ledger-id>:<internal-id>`; absent on a ledger below layout 12.
    #[serde(skip_serializing_if = "Option::is_none")]
    urn: Option<String>,
    name: &'a str,
    category: &'a str,
    status: &'a str,
    parent: Option<&'a str>,
    blocked: bool,
    purpose: &'a str,
    decision_authority: &'a str,
    constraints: Vec<JsonItem<'a>>,
    out_of_scope: Vec<JsonItem<'a>>,
    objective: Vec<JsonOutcome<'a>>,
    blocked_by: Vec<JsonBlocker<'a>>,
    documents: Vec<JsonDocument<'a>>,
    tasks: Vec<super::records::JsonTask<'a>>,
    decisions: Vec<super::records::JsonDecision<'a>>,
    questions: Vec<super::records::JsonQuestion<'a>>,
}

/// The full record for JSON output, with the derived `blocked` flag. The keys print in
/// the order of the struct.
pub fn to_json<'a>(
    missions: &[Mission],
    mission: &'a Mission,
    ledger_id: Option<&str>,
) -> JsonMission<'a> {
    let blockers = blocking(missions, mission);
    JsonMission {
        id: &mission.id,
        uid: &mission.uid,
        urn: ledger_id
            .filter(|_| !mission.uid.is_empty())
            .map(|ledger| crate::urn::mission_urn(ledger, &mission.uid)),
        name: &mission.name,
        category: mission.category.as_str(),
        status: mission.status.as_str(),
        parent: mission.parent.as_deref(),
        blocked: !blockers.is_empty(),
        purpose: &mission.purpose,
        decision_authority: &mission.decision_authority,
        constraints: json_items(&mission.constraints),
        out_of_scope: json_items(&mission.out_of_scope),
        objective: mission
            .objective
            .iter()
            .map(|o| JsonOutcome {
                n: o.seq,
                outcome: &o.outcome,
                met: o.met,
            })
            .collect(),
        blocked_by: mission
            .blocked_by
            .iter()
            .map(|id| JsonBlocker {
                id,
                blocking: blockers.contains(id),
            })
            .collect(),
        documents: mission
            .documents
            .iter()
            .map(|d| JsonDocument {
                path: &d.path,
                id: &d.id,
                urn: ledger_id
                    .filter(|_| !d.id.is_empty())
                    .map(|ledger| crate::urn::document_urn(ledger, &d.id)),
                role: d.role.as_str(),
            })
            .collect(),
        tasks: super::records::json_tasks(mission, ledger_id),
        decisions: super::records::json_decisions(mission, ledger_id),
        questions: super::records::json_questions(mission, ledger_id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(missions: &mut Vec<Mission>, id: &str) {
        let m = create(missions, id, "Name", Category::Operational, None).unwrap();
        missions.push(m);
    }

    fn put(missions: &mut [Mission], updated: Mission) {
        let at = missions.iter().position(|m| m.id == updated.id).unwrap();
        missions[at] = updated;
    }

    #[test]
    fn ids_follow_the_pattern() {
        for ok in ["M-EXAMPLE-FL", "M-XXX-EXAMPLE-DE", "M-EXAMPLE-BC-03", "M-1"] {
            assert!(valid_id(ok), "{}", ok);
        }
        for bad in [
            "", "M-", "M", "m-example-fl", "M-x", "M--X", "M-EXAMPLE-FL-", "T-01", "M-EXAMPLE-FL Y", "X-M", "M-É",
        ] {
            assert!(!valid_id(bad), "{}", bad);
        }
    }

    #[test]
    fn an_administrative_mission_starts_in_progress_and_keeps_it() {
        let mut all = Vec::new();
        let m = create(&all, "M-EXAMPLE-EN", "Admin", Category::Administrative, None).unwrap();
        assert_eq!(m.status, Status::InProgress);
        all.push(m);
        for status in ["todo", "done"] {
            let err = set(&all, "M-EXAMPLE-EN", "status", status).unwrap_err();
            assert!(err.contains("has no end"), "{}", err);
        }
        assert!(set(&all, "M-EXAMPLE-EN", "status", "in-progress").is_ok());
        let err = set(&all, "M-EXAMPLE-EN", "status", "blocked").unwrap_err();
        assert!(err.contains("todo, in-progress and done"), "{}", err);
    }

    #[test]
    fn a_block_refuses_self_unknown_and_cycles() {
        let mut all = Vec::new();
        for id in ["M-EXAMPLE-BA", "M-EXAMPLE-BJ", "M-EXAMPLE-BP"] {
            mk(&mut all, id);
        }
        assert!(block(&all, "M-EXAMPLE-BA", "M-EXAMPLE-BA").unwrap_err().contains("itself"));
        assert!(block(&all, "M-EXAMPLE-BA", "M-EXAMPLE-FN").unwrap_err().contains("M-EXAMPLE-FN"));
        let a = block(&all, "M-EXAMPLE-BA", "M-EXAMPLE-BJ").unwrap();
        put(&mut all, a);
        let b = block(&all, "M-EXAMPLE-BJ", "M-EXAMPLE-BP").unwrap();
        put(&mut all, b);
        let err = block(&all, "M-EXAMPLE-BP", "M-EXAMPLE-BA").unwrap_err();
        assert!(err.contains("cycle (M-EXAMPLE-BP -> M-EXAMPLE-BA -> M-EXAMPLE-BJ -> M-EXAMPLE-BP)"), "{}", err);
        assert!(block(&all, "M-EXAMPLE-BA", "M-EXAMPLE-BJ")
            .unwrap_err()
            .contains("already blocked"));
        assert!(unblock(&all, "M-EXAMPLE-BA", "M-EXAMPLE-BP")
            .unwrap_err()
            .contains("not blocked"));
    }

    #[test]
    fn blocked_is_derived_from_blockers_that_are_not_done() {
        let mut all = Vec::new();
        mk(&mut all, "M-EXAMPLE-BA");
        mk(&mut all, "M-EXAMPLE-BJ");
        let a = block(&all, "M-EXAMPLE-BA", "M-EXAMPLE-BJ").unwrap();
        put(&mut all, a);
        let a = all[0].clone();
        assert_eq!(blocking(&all, &a), vec!["M-EXAMPLE-BJ".to_string()]);
        assert_eq!(list_line(&all, &a), "M-EXAMPLE-BA\ttodo\tM-EXAMPLE-BJ\t-\tName".to_string());
        let b = set(&all, "M-EXAMPLE-BJ", "status", "done").unwrap();
        put(&mut all, b);
        assert!(blocking(&all, &a).is_empty());
        assert_eq!(list_line(&all, &a), "M-EXAMPLE-BA\ttodo\t-\t-\tName");
    }

    #[test]
    fn objective_numbers_are_never_reused() {
        let mut all = Vec::new();
        mk(&mut all, "M-EXAMPLE-BA");
        for text in ["one", "two", "three"] {
            let m = objective_add(&all, "M-EXAMPLE-BA", text).unwrap();
            put(&mut all, m);
        }
        let m = objective_remove(&all, "M-EXAMPLE-BA", 3).unwrap();
        put(&mut all, m);
        let m = objective_add(&all, "M-EXAMPLE-BA", "four").unwrap();
        assert_eq!(m.objective.last().unwrap().seq, 4);
        put(&mut all, m);
        let m = objective_met(&all, "M-EXAMPLE-BA", 2, true).unwrap();
        assert!(m.objective[1].met);
        assert!(objective_met(&all, "M-EXAMPLE-BA", 3, true)
            .unwrap_err()
            .contains("no objective outcome 3"));
    }

    #[test]
    fn a_text_value_becomes_one_item_per_non_empty_line() {
        let items = lines_to_items("  first \n\n\tsecond\r\n   \nthird");
        assert_eq!(
            items,
            vec![
                Item {
                    seq: 1,
                    text: "first".into()
                },
                Item {
                    seq: 2,
                    text: "second".into()
                },
                Item {
                    seq: 3,
                    text: "third".into()
                },
            ]
        );
        assert!(lines_to_items("").is_empty());
        assert!(lines_to_items(" \n\t\n").is_empty());
    }

    #[test]
    fn a_record_with_strings_reads_as_lists_and_one_with_lists_reads_as_they_are() {
        let old = r#"{"id":"M-EXAMPLE-BA","name":"A","category":"operational","status":"todo","parent":null,
            "purpose":"","decision_authority":"","constraints":"one\ntwo","out_of_scope":"",
            "next_objective":1,"objective":[],"blocked_by":[],"documents":[]}"#;
        let mission: Mission = serde_json::from_str(old).unwrap();
        assert_eq!(mission.constraints.len(), 2);
        assert_eq!(
            mission.constraints[1],
            Item {
                seq: 2,
                text: "two".into()
            }
        );
        assert!(mission.out_of_scope.is_empty());
        assert_eq!(mission.next_constraint, 1);
        // The next number still follows the rows.
        let all = [mission];
        let added = item_add(&all, "M-EXAMPLE-BA", ListKind::Constraint, "three").unwrap();
        assert_eq!(added.constraints[2].seq, 3);
        assert_eq!(added.next_constraint, 4);
        // Written back, the list form reads as itself.
        let text = serde_json::to_string(&added).unwrap();
        assert!(
            text.contains(r#""constraints":[{"seq":1,"text":"one"}"#),
            "{}",
            text
        );
        let again: Mission = serde_json::from_str(&text).unwrap();
        assert_eq!(again, added);
    }

    #[test]
    fn item_numbers_are_never_reused_and_a_missing_number_is_an_error() {
        let mut all = Vec::new();
        mk(&mut all, "M-EXAMPLE-BA");
        for text in ["one", "two", "three"] {
            let m = item_add(&all, "M-EXAMPLE-BA", ListKind::OutOfScope, text).unwrap();
            put(&mut all, m);
        }
        let m = item_remove(&all, "M-EXAMPLE-BA", ListKind::OutOfScope, 3).unwrap();
        put(&mut all, m);
        let m = item_add(&all, "M-EXAMPLE-BA", ListKind::OutOfScope, "four").unwrap();
        assert_eq!(m.out_of_scope.last().unwrap().seq, 4);
        assert!(m.constraints.is_empty());
        put(&mut all, m);
        assert_eq!(
            item_remove(&all, "M-EXAMPLE-BA", ListKind::OutOfScope, 3).unwrap_err(),
            "error: M-EXAMPLE-BA has no out-of-scope item 3"
        );
        assert_eq!(
            item_remove(&all, "M-EXAMPLE-BA", ListKind::Constraint, 1).unwrap_err(),
            "error: M-EXAMPLE-BA has no constraint 1"
        );
        for bad in ["", "  ", "a\nb", "a\rb"] {
            assert!(
                item_add(&all, "M-EXAMPLE-BA", ListKind::Constraint, bad).is_err(),
                "{:?}",
                bad
            );
        }
    }

    #[test]
    fn the_list_fields_are_not_set() {
        let mut all = Vec::new();
        mk(&mut all, "M-EXAMPLE-BA");
        assert_eq!(
            set(&all, "M-EXAMPLE-BA", "constraints", "x").unwrap_err(),
            "error: constraints are a list now; use tsk mission constraint add|remove|list"
        );
        assert_eq!(
            set(&all, "M-EXAMPLE-BA", "out-of-scope", "x").unwrap_err(),
            "error: out-of-scope is a list now; use tsk mission out-of-scope add|remove|list"
        );
        let err = set(&all, "M-EXAMPLE-BA", "bogus", "x").unwrap_err();
        assert!(
            err.contains("name, status, purpose, decision-authority"),
            "{}",
            err
        );
    }

    #[test]
    fn names_are_one_line() {
        assert!(check_name("ok name").is_ok());
        for bad in ["", "  ", "a\nb", "a\tb"] {
            assert!(check_name(bad).is_err(), "{:?}", bad);
        }
        assert!(check_name(&"x".repeat(256)).is_err());
        assert!(check_name(&"\u{e9}".repeat(255)).is_ok());
    }

    #[test]
    fn the_json_record_marks_the_blockers_that_still_block() {
        let mut all = Vec::new();
        for id in ["M-EXAMPLE-BA", "M-EXAMPLE-BJ", "M-EXAMPLE-BP"] {
            mk(&mut all, id);
        }
        let a = block(&all, "M-EXAMPLE-BA", "M-EXAMPLE-BJ").unwrap();
        put(&mut all, a);
        let a = block(&all, "M-EXAMPLE-BA", "M-EXAMPLE-BP").unwrap();
        put(&mut all, a);
        let c = set(&all, "M-EXAMPLE-BP", "status", "done").unwrap();
        put(&mut all, c);
        let json = serde_json::to_value(to_json(&all, &all[0], Some("L"))).unwrap();
        if all[0].uid.is_empty() {
            assert!(json.get("urn").is_none());
        } else {
            assert_eq!(json["urn"], format!("urn:tsk:mission:L:{}", all[0].uid));
        }
        assert_eq!(json["blocked"], true);
        assert_eq!(json["blocked_by"][0]["id"], "M-EXAMPLE-BJ");
        assert_eq!(json["blocked_by"][0]["blocking"], true);
        assert_eq!(json["blocked_by"][1]["blocking"], false);
    }

    #[test]
    fn a_tracking_id_in_either_form_is_stored_as_the_full_urn() {
        let full = "urn:tsk:ext:ticket:linear:TEAM1-546";
        assert_eq!(parse_tracking_id("linear:TEAM1-546").unwrap(), full);
        assert_eq!(parse_tracking_id(full).unwrap(), full);
        assert_eq!(
            parse_tracking_id("jira:ABC-12").unwrap(),
            "urn:tsk:ext:ticket:jira:ABC-12"
        );
        assert_eq!(
            parse_tracking_id("my-tracker2:x/1").unwrap(),
            "urn:tsk:ext:ticket:my-tracker2:x/1"
        );
    }

    #[test]
    fn a_malformed_tracking_id_is_refused() {
        for bad in [
            "",
            "linear",
            "linear:",
            ":TEAM1-546",
            "Linear:TEAM1-546",
            "1linear:TEAM1-546",
            "-x:1",
            "lin ear:1",
            "linear:TEAM 1",
            "linear:TEAM1:546",
            "linear:TEAM1\t546",
            "urn:tsk:ext:ticket:linear",
            "urn:tsk:ext:ticket:linear:",
            "urn:tsk:ext:pr:github:1",
            "urn:tsk:ext:ticket",
            "urn:tsk:tracking:linear:TEAM1-546",
        ] {
            let err = parse_tracking_id(bad).unwrap_err();
            assert!(err.starts_with("error: "), "{:?}: {}", bad, err);
            assert!(err.contains("urn:tsk:ext:ticket:<system>:<id>"), "{}", err);
        }
        assert!(parse_tracking_id("urn:tsk:ext:pr:github:1")
            .unwrap_err()
            .contains("only 'ticket'"));
    }

    #[test]
    fn the_parts_of_a_ticket_urn_are_the_system_and_the_id() {
        assert_eq!(
            tracking_parts("urn:tsk:ext:ticket:linear:TEAM1-546"),
            Some(("linear", "TEAM1-546"))
        );
        assert_eq!(tracking_parts("urn:tsk:ext:pr:github:1"), None);
        assert_eq!(tracking_parts("urn:tsk:ext:ticket:linear"), None);
        assert_eq!(tracking_parts("linear:TEAM1-546"), None);
        let mut task = Task {
            seq: 1,
            description: "t".into(),
            status: Status::Todo,
            blocked_by: Vec::new(),
            uid: String::new(),
            ext_tracking_id: None,
        };
        assert_eq!(task.ext_tracking_parts(), None);
        task.ext_tracking_id = Some("urn:tsk:ext:ticket:jira:ABC-12".into());
        assert_eq!(task.ext_tracking_parts(), Some(("jira", "ABC-12")));
    }
}
