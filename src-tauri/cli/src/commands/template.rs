use super::{label, task};
use crate::db::*;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::json;
use std::collections::HashSet;

// a template is a reusable blueprint: title/description/priority/estimate plus
// the subtask checklist and labels it stamps onto each new task or project
pub(crate) struct LoadedTemplate {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub priority: i32,
    pub estimate_minutes: Option<i64>,
    pub subtask_titles: Vec<String>,
    pub label_ids: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

fn loaded_json(t: &LoadedTemplate) -> serde_json::Value {
    json!({
        "id": t.id,
        "name": t.name,
        "description": t.description,
        "priority": t.priority,
        "estimate_minutes": t.estimate_minutes,
        "subtasks": t.subtask_titles,
        "label_ids": t.label_ids,
        "created_at": t.created_at,
        "updated_at": t.updated_at,
    })
}

fn load_by_id(conn: &Connection, id: &str) -> Result<LoadedTemplate> {
    let row = conn
        .query_row(
            "SELECT id, name, description, priority, estimate_minutes, created_at, updated_at
             FROM task_templates WHERE id = ?1",
            params![id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, i32>(3)?,
                    row.get::<_, Option<i64>>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                ))
            },
        )
        .optional()
        .map_err(|e| format!("Failed to load template: {}", e))?;
    let Some((id, name, description, priority, estimate_minutes, created_at, updated_at)) = row
    else {
        return Err(format!("Template {} not found", id));
    };

    let mut stmt = conn
        .prepare(
            "SELECT title FROM template_subtasks WHERE template_id = ?1
             ORDER BY sort_order ASC, created_at ASC",
        )
        .map_err(|e| format!("Failed to load template subtasks: {}", e))?;
    let subtask_titles: Vec<String> = stmt
        .query_map(params![id], |row| row.get::<_, String>(0))
        .map_err(|e| format!("Failed to load template subtasks: {}", e))?
        .filter_map(|r| r.ok())
        .collect();

    let mut stmt = conn
        .prepare("SELECT label_id FROM template_labels WHERE template_id = ?1 ORDER BY label_id")
        .map_err(|e| format!("Failed to load template labels: {}", e))?;
    let label_ids: Vec<String> = stmt
        .query_map(params![id], |row| row.get::<_, String>(0))
        .map_err(|e| format!("Failed to load template labels: {}", e))?
        .filter_map(|r| r.ok())
        .collect();

    Ok(LoadedTemplate {
        id,
        name,
        description,
        priority,
        estimate_minutes,
        subtask_titles,
        label_ids,
        created_at,
        updated_at,
    })
}

// resolve by uuid, exact name, or hyphenated name ("weekly-review" -> "Weekly review")
pub(crate) fn load_by_input(conn: &Connection, input: &str) -> Result<LoadedTemplate> {
    let input = input.trim();
    if input.is_empty() {
        return Err("Template name is required".to_string());
    }
    let spaced = input.replace('-', " ");
    let id: Option<String> = conn
        .query_row(
            "SELECT id FROM task_templates
             WHERE id = ?1 OR name = ?1 COLLATE NOCASE OR name = ?2 COLLATE NOCASE
             ORDER BY updated_at DESC LIMIT 1",
            params![input, spaced],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("Failed to find template: {}", e))?;
    match id {
        Some(id) => load_by_id(conn, &id),
        None => Err(format!("Template '{}' not found", input)),
    }
}

fn find_by_name(conn: &Connection, name: &str) -> Result<Option<String>> {
    let name = name.trim();
    let spaced = name.replace('-', " ");
    conn.query_row(
        "SELECT id FROM task_templates
         WHERE name = ?1 COLLATE NOCASE OR name = ?2 COLLATE NOCASE
         LIMIT 1",
        params![name, spaced],
        |row| row.get(0),
    )
    .optional()
    .map_err(|e| format!("Failed to look up template: {}", e))
}

fn resolve_label_ids(conn: &Connection, inputs: &[String]) -> Result<Vec<String>> {
    let mut ids: Vec<String> = Vec::new();
    for raw in inputs {
        let token = raw.trim();
        if token.is_empty() {
            continue;
        }
        let spaced = token.replace('-', " ");
        let id: Option<String> = conn
            .query_row(
                "SELECT id FROM labels
                 WHERE id = ?1 OR name = ?1 COLLATE NOCASE OR name = ?2 COLLATE NOCASE
                 LIMIT 1",
                params![token, spaced],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("Failed to look up label: {}", e))?;
        match id {
            Some(id) => {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            None => return Err(format!("Label not found: {}", token)),
        }
    }
    Ok(ids)
}

fn write_contents(
    conn: &Connection,
    template_id: &str,
    subtask_titles: &[String],
    label_ids: &[String],
    now: &str,
) -> Result<()> {
    conn.execute(
        "DELETE FROM template_subtasks WHERE template_id = ?1",
        params![template_id],
    )
    .map_err(|e| format!("Failed to update template subtasks: {}", e))?;
    conn.execute(
        "DELETE FROM template_labels WHERE template_id = ?1",
        params![template_id],
    )
    .map_err(|e| format!("Failed to update template labels: {}", e))?;
    for (i, title) in subtask_titles.iter().enumerate() {
        conn.execute(
            "INSERT INTO template_subtasks (id, template_id, title, sort_order, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![new_id(), template_id, title, i as i64, now],
        )
        .map_err(|e| format!("Failed to save template subtask: {}", e))?;
    }
    for label_id in label_ids {
        conn.execute(
            "INSERT OR IGNORE INTO template_labels (template_id, label_id) VALUES (?1, ?2)",
            params![template_id, label_id],
        )
        .map_err(|e| format!("Failed to save template label: {}", e))?;
    }
    Ok(())
}

fn insert_template(
    conn: &Connection,
    name: &str,
    description: Option<&str>,
    priority: i32,
    estimate_minutes: Option<i64>,
    subtask_titles: &[String],
    label_ids: &[String],
) -> Result<String> {
    let id = new_id();
    let now = now_iso();
    let description = description.map(str::trim).filter(|s| !s.is_empty());
    conn.execute(
        "INSERT INTO task_templates (id, name, description, priority, estimate_minutes, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![id, name, description, priority, estimate_minutes, now, now],
    )
    .map_err(|e| format!("Failed to create template: {}", e))?;
    write_contents(conn, &id, subtask_titles, label_ids, &now)?;
    Ok(id)
}

fn update_template(
    conn: &Connection,
    id: &str,
    name: &str,
    description: Option<&str>,
    priority: i32,
    estimate_minutes: Option<i64>,
    subtask_titles: &[String],
    label_ids: &[String],
) -> Result<()> {
    let now = now_iso();
    let description = description.map(str::trim).filter(|s| !s.is_empty());
    let changed = conn
        .execute(
            "UPDATE task_templates
             SET name = ?1, description = ?2, priority = ?3, estimate_minutes = ?4, updated_at = ?5
             WHERE id = ?6",
            params![name, description, priority, estimate_minutes, now, id],
        )
        .map_err(|e| format!("Failed to update template: {}", e))?;
    if changed == 0 {
        return Err(format!("Template {} not found", id));
    }
    write_contents(conn, id, subtask_titles, label_ids, &now)?;
    Ok(())
}

fn validate_priority(priority: i32) -> Result<()> {
    if !(0..=4).contains(&priority) {
        return Err(format!("Invalid priority '{}': use 0-4", priority));
    }
    Ok(())
}

fn format_estimate(minutes: i64) -> String {
    let h = minutes / 60;
    let m = minutes % 60;
    match (h, m) {
        (0, m) => format!("{}m", m),
        (h, 0) => format!("{}h", h),
        (h, m) => format!("{}h{}m", h, m),
    }
}

fn print_template_text(t: &LoadedTemplate) {
    println!("Template: {}", t.name);
    println!("ID: {}", t.id);
    if let Some(desc) = t.description.as_deref() {
        println!("Description: {}", desc);
    }
    println!("Priority: {}", priority_label(t.priority));
    if let Some(minutes) = t.estimate_minutes {
        println!("Estimate: {}", format_estimate(minutes));
    }
    if t.subtask_titles.is_empty() {
        println!("Subtasks: (none)");
    } else {
        println!("Subtasks:");
        for (i, title) in t.subtask_titles.iter().enumerate() {
            println!("  {}. {}", i + 1, title);
        }
    }
}

pub fn create(
    conn: &Connection,
    json: bool,
    name: &str,
    description: Option<&str>,
    priority: i32,
    estimate: Option<&str>,
    labels: &[String],
    subtasks: &[String],
) -> Result<()> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Template name is required".to_string());
    }
    validate_priority(priority)?;
    let estimate_minutes = match estimate {
        Some(value) if !value.trim().is_empty() => task::parse_estimate(value)?,
        _ => None,
    };
    if find_by_name(conn, name)?.is_some() {
        return Err(format!("A template named '{}' already exists", name));
    }
    let label_ids = resolve_label_ids(conn, labels)?;
    let subtask_titles: Vec<String> = subtasks
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let id = insert_template(
        conn,
        name,
        description,
        priority,
        estimate_minutes,
        &subtask_titles,
        &label_ids,
    )?;
    let template = load_by_id(conn, &id)?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "success": true,
                "action": "template_created",
                "template": loaded_json(&template)
            }))
            .map_err(|e| e.to_string())?
        );
    } else {
        println!("Created template: {}", template.name);
        println!("ID: {}", template.id);
    }
    Ok(())
}

// save a task's current shape as a template; repeated saves with the same name
// refresh the existing blueprint instead of duplicating it
pub fn save(conn: &Connection, json: bool, task_ref: &str, name: Option<&str>) -> Result<()> {
    let task_id = resolve_task_id(conn, task_ref)?;
    let row = conn
        .query_row(
            "SELECT title, description, priority, estimate_minutes FROM tasks WHERE id = ?1",
            params![task_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, i32>(2)?,
                    row.get::<_, Option<i64>>(3)?,
                ))
            },
        )
        .optional()
        .map_err(|e| format!("Failed to load task: {}", e))?;
    let Some((title, description, priority, estimate_minutes)) = row else {
        return Err(format!("Task {} not found", task_ref));
    };
    let name = name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(title.as_str())
        .to_string();
    if name.is_empty() {
        return Err("Template name is required".to_string());
    }

    let mut stmt = conn
        .prepare(
            "SELECT title FROM subtasks WHERE task_id = ?1
             ORDER BY sort_order ASC, created_at ASC",
        )
        .map_err(|e| format!("Failed to load subtasks: {}", e))?;
    let subtask_titles: Vec<String> = stmt
        .query_map(params![task_id], |row| row.get::<_, String>(0))
        .map_err(|e| format!("Failed to load subtasks: {}", e))?
        .filter_map(|r| r.ok())
        .collect();

    let mut stmt = conn
        .prepare("SELECT label_id FROM task_labels WHERE task_id = ?1 ORDER BY label_id")
        .map_err(|e| format!("Failed to load labels: {}", e))?;
    let label_ids: Vec<String> = stmt
        .query_map(params![task_id], |row| row.get::<_, String>(0))
        .map_err(|e| format!("Failed to load labels: {}", e))?
        .filter_map(|r| r.ok())
        .collect();

    let existing = find_by_name(conn, &name)?;
    let (id, updated) = match existing {
        Some(id) => {
            update_template(
                conn,
                &id,
                &name,
                description.as_deref(),
                priority,
                estimate_minutes,
                &subtask_titles,
                &label_ids,
            )?;
            (id, true)
        }
        None => {
            let id = insert_template(
                conn,
                &name,
                description.as_deref(),
                priority,
                estimate_minutes,
                &subtask_titles,
                &label_ids,
            )?;
            (id, false)
        }
    };
    let template = load_by_id(conn, &id)?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "success": true,
                "action": "template_saved",
                "updated": updated,
                "template": loaded_json(&template)
            }))
            .map_err(|e| e.to_string())?
        );
    } else {
        println!(
            "{} template: {}",
            if updated { "Updated" } else { "Created" },
            template.name
        );
        println!("ID: {}", template.id);
    }
    Ok(())
}

pub fn list(conn: &Connection, json: bool) -> Result<()> {
    let mut stmt = conn
        .prepare("SELECT id FROM task_templates ORDER BY name COLLATE NOCASE")
        .map_err(|e| format!("Failed to query templates: {}", e))?;
    let ids: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|e| format!("Failed to query templates: {}", e))?
        .filter_map(|r| r.ok())
        .collect();
    let templates: Vec<LoadedTemplate> = ids
        .iter()
        .map(|id| load_by_id(conn, id))
        .collect::<Result<Vec<_>>>()?;

    if json {
        let items: Vec<_> = templates.iter().map(loaded_json).collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({ "templates": items }))
                .map_err(|e| e.to_string())?
        );
    } else {
        let rows: Vec<Vec<String>> = templates
            .iter()
            .map(|t| {
                vec![
                    t.id.clone(),
                    t.name.clone(),
                    t.subtask_titles.len().to_string(),
                    t.estimate_minutes
                        .map(format_estimate)
                        .unwrap_or_else(|| "-".to_string()),
                    priority_label(t.priority).to_string(),
                    t.label_ids.len().to_string(),
                ]
            })
            .collect();
        print_table(
            &["ID", "NAME", "SUBTASKS", "ESTIMATE", "PRIORITY", "LABELS"],
            &rows,
        );
    }
    Ok(())
}

pub fn show(conn: &Connection, json: bool, input: &str) -> Result<()> {
    let template = load_by_input(conn, input)?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({ "template": loaded_json(&template) }))
                .map_err(|e| e.to_string())?
        );
    } else {
        print_template_text(&template);
        let mut stmt = conn
            .prepare(
                "SELECT l.name FROM template_labels tl JOIN labels l ON l.id = tl.label_id
                 WHERE tl.template_id = ?1 ORDER BY l.name COLLATE NOCASE",
            )
            .map_err(|e| format!("Failed to load labels: {}", e))?;
        let names: Vec<String> = stmt
            .query_map(params![template.id], |row| row.get::<_, String>(0))
            .map_err(|e| format!("Failed to load labels: {}", e))?
            .filter_map(|r| r.ok())
            .collect();
        if !names.is_empty() {
            println!("Labels: {}", names.join(", "));
        }
    }
    Ok(())
}

pub fn delete(conn: &Connection, json: bool, input: &str) -> Result<()> {
    let template = load_by_input(conn, input)?;
    conn.execute(
        "DELETE FROM template_subtasks WHERE template_id = ?1",
        params![template.id],
    )
    .map_err(|e| format!("Failed to delete template subtasks: {}", e))?;
    conn.execute(
        "DELETE FROM template_labels WHERE template_id = ?1",
        params![template.id],
    )
    .map_err(|e| format!("Failed to delete template labels: {}", e))?;
    let result = conn
        .execute(
            "DELETE FROM task_templates WHERE id = ?1",
            params![template.id],
        )
        .map_err(|e| format!("Failed to delete template: {}", e))?;
    if result == 0 {
        return Err(format!("Template {} not found", input));
    }
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "success": true,
                "action": "template_deleted",
                "template": { "id": template.id, "name": template.name }
            }))
            .map_err(|e| e.to_string())?
        );
    } else {
        println!("Deleted template: {}", template.name);
    }
    Ok(())
}

pub(crate) struct CreatedTask {
    pub id: String,
    pub number: i32,
    pub title: String,
    pub status: String,
    pub priority: i32,
    pub due_date: Option<String>,
    pub end_date: Option<String>,
    pub estimate_minutes: Option<i64>,
    pub created_at: String,
    pub assignee: Option<String>,
    pub subtask_count: usize,
    pub label_ids: Vec<String>,
}

pub(crate) struct InstantiateOptions<'a> {
    pub title: Option<&'a str>,
    pub project_id: Option<&'a str>,
    pub status: &'a str,
    pub priority: Option<i32>,
    pub due_date: Option<&'a str>,
    pub end_date: Option<&'a str>,
    pub reminder_at: Option<&'a str>,
    pub recurrence_rule: Option<&'a str>,
    pub estimate_minutes: Option<i64>,
    pub extra_label_ids: &'a [String],
    pub assign_self: bool,
    pub pinned: bool,
}

pub(crate) fn instantiate(
    conn: &Connection,
    template: &LoadedTemplate,
    opts: InstantiateOptions,
) -> Result<CreatedTask> {
    let title = opts
        .title
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(template.name.as_str());
    let priority = opts.priority.unwrap_or(template.priority);
    validate_priority(priority)?;
    let estimate_minutes = opts.estimate_minutes.or(template.estimate_minutes);

    let (id, number, created_at) = task::insert_task(
        conn,
        title,
        opts.project_id,
        template.description.as_deref(),
        opts.status,
        priority,
        opts.due_date,
        opts.end_date,
        opts.reminder_at,
        opts.recurrence_rule,
        None,
        estimate_minutes,
        opts.pinned,
    )?;

    let mut label_ids: Vec<String> = template.label_ids.clone();
    for label_id in opts.extra_label_ids {
        if !label_ids.contains(label_id) {
            label_ids.push(label_id.clone());
        }
    }
    if !label_ids.is_empty() {
        label::set_labels(conn, &id, &label_ids)?;
    }

    for (i, subtask_title) in template.subtask_titles.iter().enumerate() {
        conn.execute(
            "INSERT INTO subtasks (id, task_id, title, completed, sort_order, created_at)
             VALUES (?1, ?2, ?3, 0, ?4, ?5)",
            params![new_id(), id, subtask_title, i as i64, created_at],
        )
        .map_err(|e| format!("Failed to create subtask: {}", e))?;
        let _ = log_activity(
            conn,
            &id,
            "subtask_added",
            None,
            None,
            Some(subtask_title),
            activity_source(),
        );
    }

    let assignee = if opts.assign_self {
        if let Some(name) = agent_name() {
            task::set_assignee(conn, &id, Some(name))?;
            Some(name.to_string())
        } else {
            None
        }
    } else {
        None
    };

    Ok(CreatedTask {
        id,
        number,
        title: title.to_string(),
        status: opts.status.to_string(),
        priority,
        due_date: opts.due_date.map(str::to_string),
        end_date: opts.end_date.map(str::to_string),
        estimate_minutes,
        created_at,
        assignee,
        subtask_count: template.subtask_titles.len(),
        label_ids,
    })
}

fn generate_prefix(name: &str) -> String {
    let mapped: String = name
        .chars()
        .map(|c| match c {
            'İ' | 'I' | 'ı' | 'i' => 'I',
            'Ş' | 'ş' => 'S',
            'Ç' | 'ç' => 'C',
            'Ğ' | 'ğ' => 'G',
            'Ü' | 'ü' => 'U',
            'Ö' | 'ö' => 'O',
            _ => c,
        })
        .collect();
    let chars: Vec<char> = mapped
        .chars()
        .map(|c| c.to_ascii_uppercase())
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let consonants: Vec<char> = chars
        .iter()
        .copied()
        .filter(|c| !matches!(c, 'A' | 'E' | 'I' | 'O' | 'U'))
        .collect();
    let chosen = if consonants.len() >= 2 {
        consonants
    } else {
        chars
    };
    chosen.into_iter().take(4).collect()
}

fn valid_prefix(prefix: &str) -> bool {
    (2..=4).contains(&prefix.len())
        && prefix
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

fn generate_unique_prefix(conn: &Connection, name: &str) -> Result<String> {
    let mut stmt = conn
        .prepare("SELECT prefix FROM projects")
        .map_err(|e| format!("Failed to read project prefixes: {}", e))?;
    let taken: HashSet<String> = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|e| format!("Failed to read project prefixes: {}", e))?
        .filter_map(|r| r.ok())
        .map(|p| p.to_uppercase())
        .collect();

    let generated = generate_prefix(name);
    let base = if valid_prefix(&generated) {
        generated
    } else {
        "TPL".to_string()
    };
    if !taken.contains(&base) {
        return Ok(base);
    }
    for n in 2..=999 {
        let suffix = n.to_string();
        let keep = 4usize.saturating_sub(suffix.len()).max(1);
        let prefix_part = &base[..base.len().min(keep)];
        let mut candidate = format!("{}{}", prefix_part, suffix).to_uppercase();
        while candidate.len() < 2 {
            candidate.push('0');
        }
        if valid_prefix(&candidate) && !taken.contains(&candidate) {
            return Ok(candidate);
        }
    }
    Err("Could not generate a unique project prefix".to_string())
}

fn requested_prefix(conn: &Connection, prefix: &str) -> Result<String> {
    let normalized = prefix.trim().to_uppercase();
    if !valid_prefix(&normalized) {
        return Err("Prefix must be 2-4 letters or numbers".to_string());
    }
    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE prefix = ?1 COLLATE NOCASE)",
            params![normalized],
            |row| row.get(0),
        )
        .map_err(|e| format!("Failed to check project prefix: {}", e))?;
    if exists {
        return Err(format!("Prefix {} is already in use", normalized));
    }
    Ok(normalized)
}

pub struct ApplyArgs<'a> {
    pub title: Option<&'a str>,
    pub project: Option<&'a str>,
    pub project_prefix: Option<&'a str>,
    pub as_project: bool,
    pub prefix: Option<&'a str>,
    pub due_date: Option<&'a str>,
    pub end_date: Option<&'a str>,
    pub priority: Option<i32>,
    pub estimate: Option<&'a str>,
}

pub fn apply(conn: &Connection, json: bool, name: &str, args: ApplyArgs) -> Result<()> {
    let template = load_by_input(conn, name)?;
    if let Some(p) = args.priority {
        validate_priority(p)?;
    }
    let estimate_override = match args.estimate {
        Some(value) if !value.trim().is_empty() => task::parse_estimate(value)?,
        _ => None,
    };
    let status = get_default_status(conn);

    if args.as_project {
        let prefix = match args.prefix {
            Some(requested) if !requested.trim().is_empty() => requested_prefix(conn, requested)?,
            _ => generate_unique_prefix(conn, &template.name)?,
        };
        let project_id = new_id();
        let now = now_iso();
        conn.execute(
            "INSERT INTO projects (id, name, prefix, description, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                project_id,
                template.name,
                prefix,
                template.description,
                now,
                now
            ],
        )
        .map_err(|e| format!("Failed to create project: {}", e))?;

        let created = instantiate(
            conn,
            &template,
            InstantiateOptions {
                title: args.title.or(Some(template.name.as_str())),
                project_id: Some(&project_id),
                status: &status,
                priority: args.priority,
                due_date: args.due_date,
                end_date: args.end_date,
                reminder_at: None,
                recurrence_rule: None,
                estimate_minutes: estimate_override,
                extra_label_ids: &[],
                assign_self: true,
                pinned: false,
            },
        )?;

        if json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "success": true,
                    "action": "project_created_from_template",
                    "template": { "id": template.id, "name": template.name },
                    "project": {
                        "id": project_id,
                        "name": template.name,
                        "prefix": prefix,
                        "description": template.description,
                        "created_at": now
                    },
                    "task": {
                        "id": created.id,
                        "number": created.number,
                        "title": created.title,
                        "status": created.status,
                        "priority": created.priority,
                        "estimate_minutes": created.estimate_minutes,
                        "project_id": project_id,
                        "assignee": created.assignee,
                        "created_at": created.created_at
                    },
                    "subtask_count": created.subtask_count,
                    "label_ids": created.label_ids
                }))
                .map_err(|e| e.to_string())?
            );
        } else {
            println!("Created project from template '{}': {} ({})", template.name, template.name, prefix);
            println!("Project ID: {}", project_id);
            println!("Created task: #{} - {}", created.number, created.title);
            println!("Task ID: {}", created.id);
            if created.subtask_count > 0 {
                println!("Subtasks: {}", created.subtask_count);
            }
        }
        return Ok(());
    }

    let project_id = resolve_project_id(conn, args.project, args.project_prefix)?;
    let created = instantiate(
        conn,
        &template,
        InstantiateOptions {
            title: args.title,
            project_id: project_id.as_deref(),
            status: &status,
            priority: args.priority,
            due_date: args.due_date,
            end_date: args.end_date,
            reminder_at: None,
            recurrence_rule: None,
            estimate_minutes: estimate_override,
            extra_label_ids: &[],
            assign_self: true,
            pinned: false,
        },
    )?;

    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "success": true,
                "action": "task_created_from_template",
                "template": { "id": template.id, "name": template.name },
                "task": {
                    "id": created.id,
                    "number": created.number,
                    "title": created.title,
                    "status": created.status,
                    "priority": created.priority,
                    "due_date": created.due_date,
                    "end_date": created.end_date,
                    "estimate_minutes": created.estimate_minutes,
                    "project_id": project_id,
                    "assignee": created.assignee,
                    "created_at": created.created_at
                },
                "subtask_count": created.subtask_count,
                "label_ids": created.label_ids
            }))
            .map_err(|e| e.to_string())?
        );
    } else {
        println!(
            "Created task from template '{}': #{} - {}",
            template.name, created.number, created.title
        );
        println!("ID: {}", created.id);
        println!("Status: {}", status_label(&created.status));
        println!("Priority: {}", priority_label(created.priority));
        if created.subtask_count > 0 {
            println!("Subtasks: {}", created.subtask_count);
        }
    }
    Ok(())
}
