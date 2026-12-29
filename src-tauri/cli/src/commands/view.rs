use super::task;
use crate::db::*;
use chrono::{Duration, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Map, Value};

struct SavedViewRecord {
    id: String,
    name: String,
    filters: Value,
    view_type: Option<String>,
    group_by: Option<String>,
    sort: Option<String>,
    sort_order: i64,
    created_at: String,
}

fn parse_filters(raw: &str) -> Value {
    match serde_json::from_str::<Value>(raw) {
        Ok(v) if v.is_object() => v,
        _ => json!({}),
    }
}

fn row_to_view(row: &rusqlite::Row) -> rusqlite::Result<SavedViewRecord> {
    let filters: String = row.get(2)?;
    Ok(SavedViewRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        filters: parse_filters(&filters),
        view_type: row.get(3)?,
        group_by: row.get(4)?,
        sort: row.get(5)?,
        sort_order: row.get(6)?,
        created_at: row.get(7)?,
    })
}

fn view_json(view: &SavedViewRecord) -> Value {
    json!({
        "id": view.id,
        "name": view.name,
        "filters": view.filters,
        "view_type": view.view_type,
        "group_by": view.group_by,
        "sort": view.sort,
        "sort_order": view.sort_order,
        "created_at": view.created_at,
    })
}

fn find_all(conn: &Connection) -> Result<Vec<SavedViewRecord>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, name, filters, view_type, group_by, sort, sort_order, created_at
             FROM saved_views ORDER BY sort_order, created_at",
        )
        .map_err(|e| format!("Failed to query views: {}", e))?;
    let rows = stmt
        .query_map([], row_to_view)
        .map_err(|e| format!("Failed to query views: {}", e))?
        .filter_map(|r| r.ok())
        .collect();
    Ok(rows)
}

fn load_by_id(conn: &Connection, id: &str) -> Result<Option<SavedViewRecord>> {
    conn.query_row(
        "SELECT id, name, filters, view_type, group_by, sort, sort_order, created_at
         FROM saved_views WHERE id = ?1",
        params![id],
        row_to_view,
    )
    .optional()
    .map_err(|e| format!("Failed to load view: {}", e))
}

// resolve by uuid, exact name or hyphenated name (like templates)
fn resolve_view(conn: &Connection, reference: &str) -> Result<SavedViewRecord> {
    let reference = reference.trim();
    if reference.is_empty() {
        return Err("View name or id is required".to_string());
    }
    let spaced = reference.replace('-', " ");
    let id: Option<String> = conn
        .query_row(
            "SELECT id FROM saved_views
             WHERE id = ?1 OR name = ?1 COLLATE NOCASE OR name = ?2 COLLATE NOCASE
             ORDER BY sort_order, created_at LIMIT 1",
            params![reference, spaced],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("Failed to find view: {}", e))?;
    match id {
        Some(id) => load_by_id(conn, &id)?
            .ok_or_else(|| format!("View '{}' not found", reference)),
        None => Err(format!("View '{}' not found", reference)),
    }
}

pub fn list(conn: &Connection, json: bool) -> Result<()> {
    let views = find_all(conn)?;
    if json {
        let items: Vec<Value> = views.iter().map(view_json).collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({ "views": items })).map_err(|e| e.to_string())?
        );
    } else {
        let rows: Vec<Vec<String>> = views
            .iter()
            .map(|v| {
                vec![
                    v.id.clone(),
                    v.name.clone(),
                    v.view_type.clone().unwrap_or_else(|| "-".to_string()),
                    v.group_by.clone().unwrap_or_else(|| "-".to_string()),
                    v.sort.clone().unwrap_or_else(|| "-".to_string()),
                    v.filters
                        .get("query")
                        .and_then(Value::as_str)
                        .unwrap_or("-")
                        .to_string(),
                ]
            })
            .collect();
        print_table(&["ID", "NAME", "VIEW", "GROUP", "SORT", "QUERY"], &rows);
    }
    Ok(())
}

fn print_view_text(view: &SavedViewRecord) {
    println!("View: {}", view.name);
    println!("ID: {}", view.id);
    println!("Type: {}", view.view_type.as_deref().unwrap_or("-"));
    println!("Group by: {}", view.group_by.as_deref().unwrap_or("-"));
    println!("Sort: {}", view.sort.as_deref().unwrap_or("-"));
    println!(
        "Filters: {}",
        serde_json::to_string_pretty(&view.filters).unwrap_or_else(|_| "{}".to_string())
    );
}

pub fn show(conn: &Connection, json: bool, reference: &str) -> Result<()> {
    let view = resolve_view(conn, reference)?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({ "view": view_json(&view) }))
                .map_err(|e| e.to_string())?
        );
    } else {
        print_view_text(&view);
    }
    Ok(())
}

fn string_array(filters: &Value, key: &str) -> Vec<String> {
    filters
        .get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn placeholders(count: usize) -> String {
    (0..count).map(|_| "?").collect::<Vec<_>>().join(", ")
}

// run a saved view's filters, query and sort over the task table. uses the
// same operator semantics as `tack task search` so cli and app agree.
pub fn apply(conn: &Connection, json: bool, reference: &str, limit: i64) -> Result<()> {
    let view = resolve_view(conn, reference)?;
    let filters = &view.filters;

    let query = filters
        .get("query")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|q| !q.is_empty());
    let (match_query, op_sql, op_args) = match query {
        Some(q) => {
            let (text, ops) = task::split_search(q);
            let match_query = task::fts_query(&text);
            let (op_sql, op_args) = task::search_op_sql(&ops);
            (match_query, op_sql, op_args)
        }
        None => (String::new(), String::new(), Vec::new()),
    };

    let mut sql = String::from(
        "SELECT t.id, t.number, t.title, t.status, t.priority, t.due_date, t.end_date, t.pinned, p.prefix, t.updated_at, t.created_at, t.recurrence_rule, t.assignee
         FROM tasks t
         LEFT JOIN projects p ON t.project_id = p.id",
    );
    if !match_query.is_empty() {
        sql.push_str(" JOIN tasks_fts ON tasks_fts.task_id = t.id");
    }
    sql.push_str(" WHERE t.deleted_at IS NULL");

    let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    if !match_query.is_empty() {
        sql.push_str(" AND tasks_fts MATCH ?");
        args.push(Box::new(match_query));
    }

    let statuses = string_array(filters, "statuses");
    if !statuses.is_empty() {
        sql.push_str(&format!(" AND t.status IN ({})", placeholders(statuses.len())));
        for status in statuses {
            args.push(Box::new(status));
        }
    }

    let project_ids: Vec<String> = string_array(filters, "projectIds")
        .into_iter()
        .filter(|id| !id.is_empty())
        .collect();
    let include_inbox = filters
        .get("projectIds")
        .and_then(Value::as_array)
        .map(|items| items.iter().any(|v| v.as_str() == Some("")))
        .unwrap_or(false);
    if !project_ids.is_empty() || include_inbox {
        if project_ids.is_empty() {
            sql.push_str(" AND t.project_id IS NULL");
        } else if include_inbox {
            sql.push_str(&format!(
                " AND (t.project_id IN ({}) OR t.project_id IS NULL)",
                placeholders(project_ids.len())
            ));
            for id in project_ids {
                args.push(Box::new(id));
            }
        } else {
            sql.push_str(&format!(
                " AND t.project_id IN ({})",
                placeholders(project_ids.len())
            ));
            for id in project_ids {
                args.push(Box::new(id));
            }
        }
    }

    let label_ids = string_array(filters, "labelIds");
    if !label_ids.is_empty() {
        sql.push_str(&format!(
            " AND EXISTS (SELECT 1 FROM task_labels tl WHERE tl.task_id = t.id AND tl.label_id IN ({}))",
            placeholders(label_ids.len())
        ));
        for id in label_ids {
            args.push(Box::new(id));
        }
    }

    if let Some(priority) = filters.get("priority").and_then(Value::as_i64) {
        sql.push_str(" AND t.priority = ?");
        args.push(Box::new(priority));
    }
    if filters
        .get("pinned")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        sql.push_str(" AND t.pinned = 1");
    }

    match filters.get("due").and_then(Value::as_str) {
        Some("today") => sql.push_str(
            " AND t.status NOT IN ('done', 'canceled') AND (t.due_date IS NOT NULL OR t.end_date IS NOT NULL) AND (t.due_date IS NULL OR t.due_date <= date('now', 'localtime')) AND (t.end_date IS NULL OR t.end_date >= date('now', 'localtime'))",
        ),
        Some("upcoming") => sql.push_str(
            " AND t.status NOT IN ('done', 'canceled') AND ((t.due_date IS NOT NULL AND t.due_date > date('now', 'localtime') AND t.due_date <= date('now', 'localtime', '+7 days')) OR (t.end_date IS NOT NULL AND t.end_date > date('now', 'localtime') AND t.end_date <= date('now', 'localtime', '+7 days')))",
        ),
        Some("overdue") => sql.push_str(
            " AND t.status NOT IN ('done', 'canceled') AND ((t.due_date IS NOT NULL AND t.due_date < date('now', 'localtime')) OR (t.end_date IS NOT NULL AND t.end_date < date('now', 'localtime')))",
        ),
        _ => {}
    }

    if let Some(days) = filters.get("updatedSinceDays").and_then(Value::as_i64) {
        let cutoff = (Utc::now() - Duration::days(days))
            .format("%Y-%m-%dT%H:%M:%S%.3fZ")
            .to_string();
        sql.push_str(" AND t.updated_at >= ?");
        args.push(Box::new(cutoff));
    }

    if !op_sql.is_empty() {
        sql.push_str(&op_sql);
        for arg in op_args {
            args.push(Box::new(arg));
        }
    }

    let order_by = match view.sort.as_deref().unwrap_or("manual") {
        "updated-desc" => "t.updated_at DESC",
        "updated-asc" => "t.updated_at ASC",
        "created-desc" => "t.created_at DESC",
        "created-asc" => "t.created_at ASC",
        "priority-asc" => "CASE t.priority WHEN 0 THEN 5 ELSE t.priority END ASC, t.updated_at DESC",
        "priority-desc" => {
            "CASE t.priority WHEN 0 THEN 5 ELSE 5 - t.priority END ASC, t.updated_at DESC"
        }
        "due-asc" => "(t.due_date IS NULL), t.due_date ASC, t.updated_at DESC",
        "due-desc" => "(t.due_date IS NULL), t.due_date DESC, t.updated_at DESC",
        "title-asc" => "t.title COLLATE NOCASE ASC",
        "title-desc" => "t.title COLLATE NOCASE DESC",
        _ => "CASE t.status WHEN 'backlog' THEN 0 WHEN 'todo' THEN 1 WHEN 'in_progress' THEN 2 WHEN 'done' THEN 3 ELSE 4 END, t.sort_order ASC, t.updated_at DESC",
    };
    sql.push_str(" ORDER BY ");
    sql.push_str(order_by);
    sql.push_str(" LIMIT ?");
    args.push(Box::new(limit));

    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| format!("Failed to apply view: {}", e))?;
    let arg_refs: Vec<&dyn rusqlite::ToSql> = args.iter().map(|a| a.as_ref()).collect();
    let rows: Vec<task::TaskRow> = stmt
        .query_map(&arg_refs[..], task::map_task_row)
        .map_err(|e| format!("Failed to apply view: {}", e))?
        .filter_map(|r| r.ok())
        .collect();

    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "view": view_json(&view),
                "tasks": task::task_rows_json(&rows),
            }))
            .map_err(|e| e.to_string())?
        );
    } else {
        println!("View: {}", view.name);
        println!(
            "Type: {} · Group by: {} · Sort: {}",
            view.view_type.as_deref().unwrap_or("-"),
            view.group_by.as_deref().unwrap_or("-"),
            view.sort.as_deref().unwrap_or("-")
        );
        if let Some(q) = query {
            println!("Query: {}", q);
        }
        task::print_task_rows(&rows);
    }
    Ok(())
}

pub struct SaveOptions<'a> {
    pub name: &'a str,
    pub query: Option<&'a str>,
    pub view: Option<&'a str>,
    pub group: Option<&'a str>,
    pub sort: Option<&'a str>,
    pub sort_dir: Option<&'a str>,
    pub statuses: &'a [String],
    pub projects: &'a [String],
    pub labels: &'a [String],
    pub priority: Option<&'a str>,
    pub pinned: bool,
    pub due: Option<&'a str>,
    pub updated_since: Option<i64>,
}

fn normalize_view(value: Option<&str>) -> Result<String> {
    let value = value.unwrap_or("list").trim().to_lowercase();
    match value.as_str() {
        "" | "list" => Ok("list".to_string()),
        "board" | "kanban" => Ok("board".to_string()),
        "calendar" => Ok("calendar".to_string()),
        "timeline" => Ok("timeline".to_string()),
        other => Err(format!(
            "Invalid view type '{}'. Valid: list, board, calendar, timeline",
            other
        )),
    }
}

fn normalize_group(value: Option<&str>) -> Result<String> {
    let value = value.unwrap_or("status").trim().to_lowercase();
    match value.as_str() {
        "" | "status" => Ok("status".to_string()),
        "assignee" => Ok("assignee".to_string()),
        "priority" => Ok("priority".to_string()),
        "label" | "labels" => Ok("label".to_string()),
        other => Err(format!(
            "Invalid grouping '{}'. Valid: status, assignee, priority, label",
            other
        )),
    }
}

fn normalize_sort(sort: Option<&str>, dir: Option<&str>) -> Result<String> {
    let raw = sort.unwrap_or("manual").trim().to_lowercase();
    if raw.is_empty() {
        return Ok("manual".to_string());
    }
    let (field, inline_dir) = if let Some((f, d)) = raw.rsplit_once('-') {
        if d == "asc" || d == "desc" {
            (f.to_string(), Some(d.to_string()))
        } else {
            (raw.clone(), None)
        }
    } else {
        (raw.clone(), None)
    };
    let field = match field.as_str() {
        "manual" | "manual-order" | "order" => "manual",
        "updated" | "updated-at" => "updated",
        "created" | "created-at" => "created",
        "priority" | "prio" => "priority",
        "due" | "due-date" | "duedate" => "due",
        "title" | "name" => "title",
        other => {
            return Err(format!(
                "Invalid sort '{}'. Valid: manual, updated, created, priority, due, title (optionally -asc/-desc)",
                other
            ))
        }
    };
    if field == "manual" {
        return Ok("manual".to_string());
    }
    let direction = dir
        .map(|d| d.trim().to_lowercase())
        .or(inline_dir)
        .unwrap_or_else(|| match field {
            "updated" | "created" => "desc".to_string(),
            _ => "asc".to_string(),
        });
    if direction != "asc" && direction != "desc" {
        return Err(format!(
            "Invalid sort direction '{}'. Use asc or desc",
            direction
        ));
    }
    Ok(format!("{}-{}", field, direction))
}

fn normalize_status(value: &str) -> Result<String> {
    let v = value.trim().to_lowercase();
    match v.as_str() {
        "backlog" => Ok("backlog".to_string()),
        "todo" | "open" => Ok("todo".to_string()),
        "in_progress" | "in-progress" | "inprogress" | "doing" => Ok("in_progress".to_string()),
        "done" => Ok("done".to_string()),
        "canceled" | "cancelled" => Ok("canceled".to_string()),
        other => Err(format!(
            "Invalid status '{}'. Valid: backlog, todo, in_progress, done, canceled",
            other
        )),
    }
}

fn normalize_priority(value: &str) -> Result<i64> {
    let v = value.trim().to_lowercase();
    let parsed = match v.as_str() {
        "none" | "no" => Some(0),
        "urgent" => Some(1),
        "high" => Some(2),
        "medium" | "normal" => Some(3),
        "low" => Some(4),
        _ => {
            let digit = v.strip_prefix('p').unwrap_or(&v);
            if digit.len() == 1 {
                digit.parse::<i64>().ok().filter(|n| (0..=4).contains(n))
            } else {
                None
            }
        }
    };
    parsed.ok_or_else(|| {
        format!(
            "Invalid priority '{}'. Use 0-4 or urgent/high/medium/low",
            value
        )
    })
}

fn resolve_project_ids(conn: &Connection, projects: &[String]) -> Result<Vec<String>> {
    let mut ids: Vec<String> = Vec::new();
    for raw in projects {
        let value = raw.trim();
        if value.is_empty() {
            continue;
        }
        if value.eq_ignore_ascii_case("none") || value.eq_ignore_ascii_case("inbox") {
            if !ids.iter().any(|id| id.is_empty()) {
                ids.push(String::new());
            }
            continue;
        }
        let id: Option<String> = conn
            .query_row(
                "SELECT id FROM projects WHERE prefix = ?1 COLLATE NOCASE OR name = ?1 COLLATE NOCASE LIMIT 1",
                params![value],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("Failed to find project: {}", e))?;
        let id = id.ok_or_else(|| format!("No project matches '#{}'", value))?;
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Ok(ids)
}

fn resolve_label_ids(conn: &Connection, labels: &[String]) -> Result<Vec<String>> {
    let mut ids: Vec<String> = Vec::new();
    for raw in labels {
        let value = raw.trim();
        if value.is_empty() {
            continue;
        }
        let spaced = value.replace('-', " ");
        let id: Option<String> = conn
            .query_row(
                "SELECT id FROM labels WHERE name = ?1 COLLATE NOCASE OR name = ?2 COLLATE NOCASE LIMIT 1",
                params![value, spaced],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("Failed to find label: {}", e))?;
        let id = id.ok_or_else(|| format!("No label matches '+{}'", value))?;
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Ok(ids)
}

pub fn save(conn: &Connection, json: bool, options: SaveOptions<'_>) -> Result<()> {
    let name = options.name.trim();
    if name.is_empty() {
        return Err("View name is required".to_string());
    }
    let view_type = normalize_view(options.view)?;
    let group_by = normalize_group(options.group)?;
    let sort = normalize_sort(options.sort, options.sort_dir)?;

    let mut statuses = Vec::new();
    for raw in options.statuses {
        for part in raw.split(',') {
            if part.trim().is_empty() {
                continue;
            }
            let status = normalize_status(part)?;
            if !statuses.contains(&status) {
                statuses.push(status);
            }
        }
    }
    let project_ids = resolve_project_ids(conn, options.projects)?;
    let label_ids = resolve_label_ids(conn, options.labels)?;

    let mut filters = Map::new();
    if !statuses.is_empty() {
        filters.insert("statuses".to_string(), json!(statuses));
    }
    if !project_ids.is_empty() {
        filters.insert("projectIds".to_string(), json!(project_ids));
    }
    if !label_ids.is_empty() {
        filters.insert("labelIds".to_string(), json!(label_ids));
    }
    if let Some(raw) = options.priority {
        let priority = normalize_priority(raw)?;
        filters.insert("priority".to_string(), json!(priority));
    }
    if options.pinned {
        filters.insert("pinned".to_string(), json!(true));
    }
    if let Some(raw) = options.due {
        let due = raw.trim().to_lowercase();
        if !["today", "upcoming", "overdue"].contains(&due.as_str()) {
            return Err(format!(
                "Invalid due filter '{}'. Valid: today, upcoming, overdue",
                raw
            ));
        }
        filters.insert("due".to_string(), json!(due));
    }
    if let Some(days) = options.updated_since {
        if days < 0 {
            return Err("updated-since must be 0 or greater".to_string());
        }
        filters.insert("updatedSinceDays".to_string(), json!(days));
    }
    if let Some(query) = options.query.map(str::trim).filter(|q| !q.is_empty()) {
        filters.insert("query".to_string(), json!(query));
    }
    let filters = Value::Object(filters);

    let existing: Option<String> = conn
        .query_row(
            "SELECT id FROM saved_views WHERE name = ?1 COLLATE NOCASE ORDER BY sort_order, created_at LIMIT 1",
            params![name],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("Failed to find view: {}", e))?;

    let (id, updated) = match existing {
        Some(id) => {
            conn.execute(
                "UPDATE saved_views SET name = ?1, filters = ?2, view_type = ?3, group_by = ?4, sort = ?5 WHERE id = ?6",
                params![name, filters.to_string(), view_type, group_by, sort, id],
            )
            .map_err(|e| format!("Failed to update view: {}", e))?;
            (id, true)
        }
        None => {
            let id = new_id();
            let sort_order: i64 = conn
                .query_row(
                    "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM saved_views",
                    [],
                    |row| row.get(0),
                )
                .map_err(|e| format!("Failed to assign view order: {}", e))?;
            conn.execute(
                "INSERT INTO saved_views (id, name, filters, view_type, group_by, sort, sort_order, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![id, name, filters.to_string(), view_type, group_by, sort, sort_order, now_iso()],
            )
            .map_err(|e| format!("Failed to save view: {}", e))?;
            (id, false)
        }
    };

    let view = load_by_id(conn, &id)?
        .ok_or_else(|| format!("View '{}' not found after save", name))?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "success": true,
                "action": if updated { "view_updated" } else { "view_saved" },
                "view": view_json(&view),
            }))
            .map_err(|e| e.to_string())?
        );
    } else {
        println!("{} view: {}", if updated { "Updated" } else { "Saved" }, view.name);
        println!("ID: {}", view.id);
        print_view_text(&view);
    }
    Ok(())
}

pub fn delete(conn: &Connection, json: bool, reference: &str) -> Result<()> {
    let view = resolve_view(conn, reference)?;
    let result = conn
        .execute("DELETE FROM saved_views WHERE id = ?1", params![view.id])
        .map_err(|e| format!("Failed to delete view: {}", e))?;
    if result == 0 {
        return Err(format!("View '{}' not found", reference));
    }
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "success": true,
                "action": "view_deleted",
                "view": { "id": view.id, "name": view.name }
            }))
            .map_err(|e| e.to_string())?
        );
    } else {
        println!("Deleted view: {}", view.name);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_view_group_and_sort() {
        assert_eq!(normalize_view(None).unwrap(), "list");
        assert_eq!(normalize_view(Some("board")).unwrap(), "board");
        assert_eq!(normalize_view(Some("timeline")).unwrap(), "timeline");
        assert!(normalize_view(Some("grid")).is_err());

        assert_eq!(normalize_group(None).unwrap(), "status");
        assert_eq!(normalize_group(Some("assignee")).unwrap(), "assignee");
        assert!(normalize_group(Some("none")).is_err());

        assert_eq!(normalize_sort(None, None).unwrap(), "manual");
        assert_eq!(normalize_sort(Some("priority"), None).unwrap(), "priority-asc");
        assert_eq!(
            normalize_sort(Some("priority"), Some("desc")).unwrap(),
            "priority-desc"
        );
        assert_eq!(normalize_sort(Some("updated"), None).unwrap(), "updated-desc");
        assert_eq!(normalize_sort(Some("title-desc"), None).unwrap(), "title-desc");
        assert_eq!(normalize_sort(Some("due-date"), None).unwrap(), "due-asc");
        assert!(normalize_sort(Some("bogus"), None).is_err());
    }

    #[test]
    fn normalizes_status_and_priority_aliases() {
        assert_eq!(normalize_status("open").unwrap(), "todo");
        assert_eq!(normalize_status("doing").unwrap(), "in_progress");
        assert_eq!(normalize_status("cancelled").unwrap(), "canceled");
        assert!(normalize_status("nope").is_err());
        assert_eq!(normalize_priority("high").unwrap(), 2);
        assert_eq!(normalize_priority("p4").unwrap(), 4);
        assert_eq!(normalize_priority("0").unwrap(), 0);
        assert!(normalize_priority("5").is_err());
    }

    #[test]
    fn parse_filters_falls_back_to_empty_object() {
        assert_eq!(parse_filters("not json"), json!({}));
        assert_eq!(parse_filters("[1,2]"), json!({}));
        assert_eq!(parse_filters("{\"query\":\"is:open\"}")["query"], "is:open");
    }
}
