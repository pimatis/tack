use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha384};
use std::path::PathBuf;
use std::sync::OnceLock;

pub type Result<T> = std::result::Result<T, String>;

// which agent harness is driving this process, set once at startup from
// --agent or TACK_AGENT. used for activity attribution and forwarded to the
// agent api as the X-Tack-Agent header
static AGENT_NAME: OnceLock<Option<String>> = OnceLock::new();
static ACTIVITY_SOURCE: OnceLock<String> = OnceLock::new();

// letters, digits, dot, dash and underscore only so the name stays safe for
// logs, headers and the "agent:<name>" source format
fn sanitize_agent_name(raw: &str) -> Option<String> {
    let name: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .take(64)
        .collect();
    if name.is_empty() {
        return None;
    }
    Some(name)
}

// env-var prefixes each agent harness leaks into the shells it spawns.
// order decides precedence when several are present
const HARNESS_ENV_PREFIXES: &[(&str, &str)] = &[
    ("CLAUDECODE", "claude"),
    ("CLAUDE_CODE", "claude"),
    ("CODEX", "codex"),
    ("OPENCODE", "opencode"),
    ("AMP", "amp"),
    ("AIDER", "aider"),
    ("GEMINI", "gemini"),
    ("GOOSE", "goose"),
    ("AUGMENT", "augment"),
    ("CURSOR", "cursor"),
    ("WINDSURF", "windsurf"),
    ("CODEIUM", "windsurf"),
    ("DEVIN", "devin"),
    ("ZED", "zed"),
    ("COPILOT", "copilot"),
    ("CONTINUE", "continue"),
];

// process names worth trusting as a harness when walking the parent chain
const HARNESS_BINARIES: &[(&str, &str)] = &[
    ("claude", "claude"),
    ("codex", "codex"),
    ("opencode", "opencode"),
    ("amp", "amp"),
    ("aider", "aider"),
    ("gemini", "gemini"),
    ("goose", "goose"),
    ("devin", "devin"),
    ("cursor", "cursor"),
    ("windsurf", "windsurf"),
    ("zed", "zed"),
];

// devin-style names like "devin_3000-11-238_agent" collapse to "devin"
fn normalize_agent_name(raw: &str) -> Option<String> {
    let head: String = raw
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    sanitize_agent_name(&head)
}

// best-effort: who spawned this shell? explicit flag and TACK_AGENT win,
// then harness env vars, then the parent process chain for cli tools that
// export nothing (opencode, amp, ...)
fn detect_agent_name() -> Option<String> {
    if let Ok(v) = std::env::var("AI_AGENT") {
        if let Some(n) = normalize_agent_name(&v) {
            return Some(n);
        }
    }
    if let Ok(v) = std::env::var("ACP_BACKEND") {
        if let Some(n) = normalize_agent_name(&v) {
            return Some(n);
        }
    }
    for key in std::env::vars_os().filter_map(|k| k.0.into_string().ok()) {
        for (prefix, name) in HARNESS_ENV_PREFIXES {
            if key.starts_with(prefix) {
                return Some((*name).to_string());
            }
        }
    }
    ancestor_process_name()
}

// walk up to 10 ancestors via ps; returns the first known harness binary name
#[cfg(unix)]
fn ancestor_process_name() -> Option<String> {
    let mut pid = std::process::id().to_string();
    for _ in 0..10 {
        let output = std::process::Command::new("ps")
            .args(["-o", "ppid=,comm=", "-p", &pid])
            .output()
            .ok()?;
        let line = String::from_utf8_lossy(&output.stdout);
        let line = line.trim();
        if line.is_empty() {
            return None;
        }
        let (ppid, comm) = line.split_once(char::is_whitespace).unwrap_or(("1", ""));
        let binary = comm
            .trim()
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_lowercase();
        for (bin, name) in HARNESS_BINARIES {
            if binary == *bin || binary.starts_with(&format!("{} ", bin)) {
                return Some((*name).to_string());
            }
        }
        let next = ppid.trim();
        if next.is_empty() || next == "0" || next == pid {
            return None;
        }
        pid = next.to_string();
    }
    None
}

#[cfg(not(unix))]
fn ancestor_process_name() -> Option<String> {
    None
}

pub fn init_agent_name(flag: Option<&str>) {
    let name = flag
        .and_then(sanitize_agent_name)
        .or_else(|| std::env::var("TACK_AGENT").ok().and_then(|v| sanitize_agent_name(&v)))
        .or_else(detect_agent_name);
    let source = match &name {
        Some(n) => format!("agent:{}", n),
        None => "cli".to_string(),
    };
    let _ = ACTIVITY_SOURCE.set(source);
    let _ = AGENT_NAME.set(name);
}

pub fn agent_name() -> Option<&'static str> {
    AGENT_NAME.get().and_then(|n| n.as_deref())
}

// 'cli' for a human, 'agent:<name>' when a harness identified itself
pub fn activity_source() -> &'static str {
    ACTIVITY_SOURCE.get().map(String::as_str).unwrap_or("cli")
}

pub fn get_db_path() -> PathBuf {
    let data_dir = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    let app_dir = data_dir.join("com.pimatis.tack");
    std::fs::create_dir_all(&app_dir).ok();
    app_dir.join("tack.db")
}

pub fn connect(db_path: &PathBuf) -> Result<Connection> {
    let conn = Connection::open(db_path).map_err(|e| format!("Failed to open database: {}", e))?;
    conn.pragma_update(None, "journal_mode", "WAL")
        .map_err(|e| format!("Failed to set WAL mode: {}", e))?;
    run_migrations(&conn)?;
    Ok(conn)
}

fn run_migrations(conn: &Connection) -> Result<()> {
    let migrations: &[(i32, &str, &str)] = &[
        (
            1,
            "create_tasks_table",
            include_str!("../../migrations/001_initial.sql"),
        ),
        (
            2,
            "create_projects_table",
            include_str!("../../migrations/002_projects.sql"),
        ),
        (
            3,
            "create_attachments_table",
            include_str!("../../migrations/003_attachments.sql"),
        ),
        (
            4,
            "create_labels_table",
            include_str!("../../migrations/004_labels.sql"),
        ),
        (
            5,
            "add_due_date_to_tasks",
            include_str!("../../migrations/005_due_date.sql"),
        ),
        (
            6,
            "add_task_number",
            include_str!("../../migrations/006_task_number.sql"),
        ),
        (
            7,
            "add_project_description",
            include_str!("../../migrations/007_project_description.sql"),
        ),
        (
            8,
            "add_subtasks_activity_log_sort_order",
            include_str!("../../migrations/008_subtasks_activity_sort.sql"),
        ),
        (
            9,
            "add_pinned_to_tasks",
            include_str!("../../migrations/009_pinned.sql"),
        ),
        (
            10,
            "create_settings_table",
            include_str!("../../migrations/010_settings.sql"),
        ),
        (
            11,
            "add_source_to_activity_log",
            include_str!("../../migrations/011_activity_source.sql"),
        ),
        (
            12,
            "add_deleted_at_to_tasks",
            include_str!("../../migrations/012_trash.sql"),
        ),
        (
            13,
            "migrate_attachment_file_path",
            include_str!("../../migrations/013_attachment_file_path.sql"),
        ),
        (
            14,
            "create_fts_search_index",
            include_str!("../../migrations/014_fts_search.sql"),
        ),
        (
            15,
            "fix_fts_triggers",
            include_str!("../../migrations/015_fix_fts_triggers.sql"),
        ),
        (
            16,
            "add_end_date_to_tasks",
            include_str!("../../migrations/016_end_date.sql"),
        ),
        (
            19,
            "add_task_reminders",
            include_str!("../../migrations/019_reminders.sql"),
        ),
        (
            20,
            "expand_task_search_scope",
            include_str!("../../migrations/020_task_search_scope.sql"),
        ),
        (
            22,
            "add_task_recurrence",
            include_str!("../../migrations/022_task_recurrence.sql"),
        ),
        (
            23,
            "index_task_recurrence_parent",
            include_str!("../../migrations/023_task_recurrence_index.sql"),
        ),
        (
            24,
            "backlog_estimates_relations_views",
            include_str!("../../migrations/024_backlog_estimates_relations_views.sql"),
        ),
        (
            25,
            "add_assignee_to_tasks",
            include_str!("../../migrations/025_assignee.sql"),
        ),
        (
            26,
            "create_agents_table",
            include_str!("../../migrations/026_agents.sql"),
        ),
        (
            27,
            "create_task_templates",
            include_str!("../../migrations/027_task_templates.sql"),
        ),
        (
            28,
            "add_saved_view_settings",
            include_str!("../../migrations/028_saved_view_settings.sql"),
        ),
    ];

    let known: std::collections::HashSet<i64> =
        migrations.iter().map(|(v, _, _)| *v as i64).collect();

    // track applied versions via the same table the tauri app uses, so
    // non-idempotent migrations (e.g. 013 column rename) only run once
    let has_tracking = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='_sqlx_migrations'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map(|c| c > 0)
        .unwrap_or(false);

    // db without tracking table but with tack tables was fully migrated by
    // the old untracked runner or the app itself, treat everything as applied
    let has_tack_tables = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='tasks'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map(|c| c > 0)
        .unwrap_or(false);

    let mut applied: std::collections::HashSet<i64> = if has_tracking {
        let mut stmt = conn
            .prepare("SELECT version FROM _sqlx_migrations WHERE success = 1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| r.get::<_, i64>(0))
            .map_err(|e| e.to_string())?;
        rows.filter_map(|r| r.ok()).collect()
    } else if has_tack_tables {
        known.clone()
    } else {
        std::collections::HashSet::new()
    };

    // drop tracking rows for migrations this binary does not know, so a
    // downgrade opens cleanly instead of erroring (schema stays ahead)
    if has_tracking {
        for version in applied.difference(&known) {
            conn.execute(
                "DELETE FROM _sqlx_migrations WHERE version = ?1",
                params![version],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    applied.retain(|v| known.contains(v));

    for (version, description, sql) in migrations {
        if applied.contains(&(*version as i64)) {
            continue;
        }
        // apply the migration and its tracking row atomically: a crash or an
        // error mid-migration must not leave stray schema behind, which the
        // re-run below (any downgrade path) would otherwise trip over
        let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
        apply_migration(&tx, *version, sql)?;
        // same schema sqlx creates; checksum matches sqlx's sha384 so the
        // tauri app (and older binaries) can still verify it
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS _sqlx_migrations (
                version BIGINT PRIMARY KEY,
                description TEXT NOT NULL,
                installed_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
                success BOOLEAN NOT NULL,
                checksum BLOB NOT NULL,
                execution_time BIGINT NOT NULL
            );",
        )
        .map_err(|e| e.to_string())?;
        let checksum: Vec<u8> = Sha384::digest(sql.as_bytes()).to_vec();
        tx.execute(
            "INSERT OR IGNORE INTO _sqlx_migrations (version, description, installed_on, success, checksum, execution_time)
             VALUES (?1, ?2, CURRENT_TIMESTAMP, 1, ?3, 0)",
            params![*version as i64, *description, checksum],
        )
        .map_err(|e| format!("failed to record migration {}: {}", version, e))?;
        tx.commit().map_err(|e| e.to_string())?;
    }
    Ok(())
}

// migrations must survive a replay: a downgraded binary drops the tracking rows
// of migrations it does not know, so the same script runs again on a schema
// that already has its objects. sqlite stops a batch at the first failing
// statement, so ddl that is not idempotent belongs at the end of a file
fn apply_migration(conn: &Connection, version: i32, sql: &str) -> Result<()> {
    if let Err(e) = conn.execute_batch(sql) {
        let message = e.to_string();
        let already_applied =
            message.contains("duplicate column name") || message.contains("already exists");
        if !already_applied {
            return Err(format!("migration {} failed: {}", version, message));
        }
    }
    Ok(())
}

pub fn now_iso() -> String {
    chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

// deterministic badge color per agent name, shared palette with the app
const AGENT_COLORS: &[&str] = &[
    "indigo", "amber", "emerald", "rose", "sky", "violet",
    "orange", "teal", "pink", "lime", "cyan", "fuchsia",
];

pub fn agent_color(name: &str) -> &'static str {
    let h: u32 = name.bytes().fold(5381u32, |h, b| h.wrapping_mul(33).wrapping_add(b as u32));
    AGENT_COLORS[((h ^ (h >> 16)) as usize) % AGENT_COLORS.len()]
}

// register an assignee the first time it is seen; harmless when it exists
pub fn ensure_agent(conn: &Connection, name: &str) {
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    let _ = conn.execute(
        "INSERT OR IGNORE INTO agents (id, name, harness, color, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![new_id(), name, agent_name(), agent_color(name), now_iso()],
    );
}

pub fn log_activity(
    conn: &Connection,
    task_id: &str,
    action: &str,
    field: Option<&str>,
    old_value: Option<&str>,
    new_value: Option<&str>,
    source: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO activity_log (id, task_id, action, field, old_value, new_value, source, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![new_id(), task_id, action, field, old_value, new_value, source, now_iso()],
    ).map_err(|e| format!("Failed to log activity: {}", e))?;
    // a named agent acting is a heartbeat for the registry
    if let Some(name) = source.strip_prefix("agent:") {
        ensure_agent(conn, name);
        let _ = conn.execute(
            "UPDATE agents SET last_seen_at = ?1 WHERE name = ?2",
            params![now_iso(), name],
        );
    }
    Ok(())
}

pub fn print_table(headers: &[&str], rows: &[Vec<String>]) {
    if rows.is_empty() {
        println!("(empty)");
        return;
    }

    let mut widths: Vec<usize> = headers.iter().map(|h| h.len()).collect();
    for row in rows {
        for (i, cell) in row.iter().enumerate() {
            if i < widths.len() {
                widths[i] = widths[i].max(cell.len());
            }
        }
    }

    let header: String = headers
        .iter()
        .enumerate()
        .map(|(i, h)| format!("{:<width$}", h, width = widths[i]))
        .collect::<Vec<_>>()
        .join("  ");
    println!("{}", header);

    let sep: String = widths
        .iter()
        .map(|w| "-".repeat(*w))
        .collect::<Vec<_>>()
        .join("  ");
    println!("{}", sep);

    for row in rows {
        let line: String = row
            .iter()
            .enumerate()
            .map(|(i, cell)| {
                let w = if i < widths.len() {
                    widths[i]
                } else {
                    cell.len()
                };
                format!("{:<width$}", cell, width = w)
            })
            .collect::<Vec<_>>()
            .join("  ");
        println!("{}", line);
    }
}

pub fn status_label(status: &str) -> &'static str {
    match status {
        "backlog" => "Backlog",
        "todo" => "Todo",
        "in_progress" => "In progress",
        "done" => "Done",
        "canceled" => "Canceled",
        _ => "Unknown",
    }
}

pub fn priority_label(priority: i32) -> &'static str {
    match priority {
        0 => "No priority",
        1 => "Urgent",
        2 => "High",
        3 => "Medium",
        4 => "Low",
        _ => "Unknown",
    }
}

pub fn get_setting(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        params![key],
        |row| row.get(0),
    )
    .ok()
}

pub fn get_default_status(conn: &Connection) -> String {
    get_setting(conn, "defaultStatus").unwrap_or_else(|| "todo".to_string())
}

pub fn get_default_priority(conn: &Connection) -> i32 {
    get_setting(conn, "defaultPriority")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

pub fn resolve_project_id(
    conn: &Connection,
    project: Option<&str>,
    prefix: Option<&str>,
) -> Result<Option<String>> {
    if let Some(id) = project {
        return Ok(Some(id.to_string()));
    }
    if let Some(pfx) = prefix {
        let id: String = conn
            .query_row(
                "SELECT id FROM projects WHERE prefix = ?1 COLLATE NOCASE",
                params![pfx],
                |row| row.get(0),
            )
            .map_err(|_| format!("Project with prefix '{}' not found", pfx))?;
        return Ok(Some(id));
    }
    Ok(None)
}

// resolve a task by its uuid id or display number
pub fn resolve_task_id(conn: &Connection, input: &str) -> Result<String> {
    let is_uuid = input.len() == 36 && input.bytes().filter(|b| *b == b'-').count() == 4;
    if is_uuid {
        return Ok(input.to_string());
    }

    let (prefix, number_str) = match input.split_once('-') {
        Some((p, n)) if !p.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => (Some(p), n),
        _ => {
            let bare = input.strip_prefix('#').unwrap_or(input);
            if bare.bytes().all(|b| b.is_ascii_digit()) {
                (None, bare)
            } else {
                return Err(format!("Task {} is neither an id nor a number", input));
            }
        }
    };
    let number: i32 = number_str
        .parse()
        .map_err(|_| format!("Task {} is neither an id nor a number", input))?;

    let id: Option<String> = match prefix {
        Some(pfx) => conn
            .query_row(
                "SELECT t.id FROM tasks t JOIN projects p ON t.project_id = p.id
                 WHERE p.prefix = ?1 COLLATE NOCASE AND t.number = ?2",
                params![pfx, number],
                |row| row.get(0),
            )
            .optional(),
        None => conn
            .query_row(
                "SELECT t.id FROM tasks t WHERE t.number = ?1 AND t.project_id IS NULL",
                params![number],
                |row| row.get(0),
            )
            .optional(),
    }
    .map_err(|e| e.to_string())?;

    id.ok_or_else(|| format!("Task {} not found", input))
}
