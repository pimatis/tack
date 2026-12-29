mod agent;
mod backup;
mod commands;
mod db;
mod mcp;
mod quickadd;
mod recurrence;

use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "tack", version, about = "CLI for tack task manager")]
struct Cli {
    #[arg(long, global = true, help = "Override database path")]
    db: Option<PathBuf>,

    #[arg(long, global = true, help = "Output machine-readable JSON")]
    json: bool,

    #[arg(
        long,
        global = true,
        help = "Agent harness name for activity attribution; auto-detected from the harness env when omitted"
    )]
    agent: Option<String>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Manage projects
    Project {
        #[command(subcommand)]
        action: ProjectAction,
    },
    /// Manage tasks
    Task {
        #[command(subcommand)]
        action: TaskAction,
    },
    /// Manage subtasks
    Subtask {
        #[command(subcommand)]
        action: SubtaskAction,
    },
    /// Manage labels
    Label {
        #[command(subcommand)]
        action: LabelAction,
    },
    /// Manage task templates (reusable subtasks, labels and estimates)
    Template {
        #[command(subcommand)]
        action: TemplateAction,
    },
    /// Manage saved views (filters plus view type, grouping and sort)
    View {
        #[command(subcommand)]
        action: ViewAction,
    },
    /// Manage attachments
    Attachment {
        #[command(subcommand)]
        action: AttachmentAction,
    },
    /// View activity log
    Activity {
        #[command(subcommand)]
        action: ActivityAction,
    },
    /// Data export/import/reset
    Data {
        #[command(subcommand)]
        action: DataAction,
    },
    /// Manage settings
    Settings {
        #[command(subcommand)]
        action: SettingsAction,
    },
    /// Manage the live server
    Live {
        #[command(subcommand)]
        action: LiveAction,
    },
    /// Quick-add a task from a natural language line (alias for `task add`),
    /// e.g. `tack add tomorrow 15:00 finish report #work !high every friday`
    Add {
        #[arg(required = true, num_args = 1.., help = "Free-form text; #project +label !priority ~estimate and date/time/recurrence words are parsed out. Quote the line if it contains #")]
        text: Vec<String>,
        #[arg(long, help = "Print the parsed task without creating it")]
        dry_run: bool,
    },
    /// Show workspace stats
    Stats,
    /// List tasks due today
    Today,
    /// Control the running app's ui (ai agent access)
    Ui {
        #[command(subcommand)]
        action: UiAction,
    },
    /// Run an mcp stdio server exposing the app's ui tools
    Mcp,
    /// List known agents (from task assignees)
    Agent {
        #[command(subcommand)]
        action: AgentAction,
    },
    /// Your agent inbox: tasks you own plus activity that mentions them
    Inbox,
}

#[derive(Subcommand)]
enum AgentAction {
    /// List every registered agent, with open counts and last activity
    List,
    /// One agent's workload and recent activity
    Show { name: String },
}

#[derive(Subcommand)]
enum UiAction {
    /// Check whether the agent api is reachable
    Status,
    /// List interactable elements with ref ids (--text for compact lines)
    Snapshot {
        #[arg(long, help = "Print compact text lines instead of json")]
        text: bool,
    },
    /// Capture the app window as png
    Screenshot {
        #[arg(long, help = "Output file path")]
        out: Option<String>,
    },
    /// Click an element: --ref N or --x X --y Y
    Click {
        #[arg(long, alias = "ref")]
        reference: Option<u64>,
        #[arg(long)]
        x: Option<f64>,
        #[arg(long)]
        y: Option<f64>,
        #[arg(long)]
        double: bool,
        #[arg(long)]
        right: bool,
    },
    /// Double-click an element: --ref N or --x X --y Y
    Dblclick {
        #[arg(long, alias = "ref")]
        reference: Option<u64>,
        #[arg(long)]
        x: Option<f64>,
        #[arg(long)]
        y: Option<f64>,
    },
    /// Right-click an element: --ref N or --x X --y Y
    Rightclick {
        #[arg(long, alias = "ref")]
        reference: Option<u64>,
        #[arg(long)]
        x: Option<f64>,
        #[arg(long)]
        y: Option<f64>,
    },
    /// Hover an element: --ref N or --x X --y Y
    Hover {
        #[arg(long, alias = "ref")]
        reference: Option<u64>,
        #[arg(long)]
        x: Option<f64>,
        #[arg(long)]
        y: Option<f64>,
    },
    /// Set an input's text: --ref N --text "..."
    Type {
        #[arg(long, alias = "ref")]
        reference: Option<u64>,
        #[arg(long)]
        x: Option<f64>,
        #[arg(long)]
        y: Option<f64>,
        #[arg(long)]
        text: String,
    },
    /// Press a key or combo: enter, escape, meta+k (meta = cmd)
    Key { keys: String },
    /// Scroll the page or a container
    Scroll {
        #[arg(long, alias = "ref")]
        reference: Option<u64>,
        #[arg(long)]
        x: Option<f64>,
        #[arg(long)]
        y: Option<f64>,
        #[arg(long, default_value_t = 0.0)]
        dx: f64,
        #[arg(long, default_value_t = 400.0)]
        dy: f64,
    },
    /// Drag between points or elements
    Drag {
        #[arg(long, help = "Start point \"x,y\"")]
        from: Option<String>,
        #[arg(long, help = "End point \"x,y\"")]
        to: Option<String>,
        #[arg(long)]
        from_ref: Option<u64>,
        #[arg(long)]
        to_ref: Option<u64>,
    },
    /// Navigate to an app route (/, /settings, /stats, /trash)
    Goto { path: String },
    /// Wait for the ui to settle (max 5000 ms)
    Wait {
        #[arg(long, default_value_t = 500)]
        ms: u64,
    },
    /// Run javascript in the app and print the result
    Eval { code: String },
    /// Ask the user to approve an action in a native dialog
    Confirm {
        #[arg(long)]
        title: String,
        #[arg(long)]
        body: Option<String>,
    },
}

#[derive(Subcommand)]
enum ProjectAction {
    /// Create a new project
    Create {
        #[arg(long)]
        name: String,
        #[arg(long)]
        prefix: String,
        #[arg(long)]
        description: Option<String>,
    },
    /// List all projects
    List,
    /// Update a project
    Update {
        id: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        prefix: String,
        #[arg(long)]
        description: Option<String>,
    },
    /// Delete a project and its tasks
    Delete { id: String },
}

#[derive(Subcommand)]
enum TaskAction {
    /// Create a new task
    Create {
        #[arg(long)]
        title: String,
        #[arg(long, help = "Project ID")]
        project: Option<String>,
        #[arg(long, help = "Project prefix (alternative to --project)")]
        project_prefix: Option<String>,
        #[arg(long, help = "Status: todo, in_progress, done, canceled")]
        status: Option<String>,
        #[arg(
            long,
            help = "Priority 0-4 (0=none, 1=urgent, 2=high, 3=medium, 4=low)"
        )]
        priority: Option<i32>,
        #[arg(long, help = "Due date (YYYY-MM-DD)")]
        due_date: Option<String>,
        #[arg(long, help = "End date (YYYY-MM-DD)")]
        end_date: Option<String>,
        #[arg(long, help = "Reminder (ISO 8601, e.g. 2026-09-14T09:00)")]
        reminder: Option<String>,
        #[arg(
            long,
            help = "Repeat schedule: daily[:<n>], weekly[:<n>]:<mon..sun|1-7,list/range>, monthly[:<n>]:<1-31|last-business|business:<1-23>>, optional ;until=YYYY-MM-DD or ;count=N"
        )]
        repeat: Option<String>,
        #[arg(long)]
        description: Option<String>,
        #[arg(long, help = "Parent task id or number")]
        parent: Option<String>,
        #[arg(long, help = "Estimate: 90m, 2h, 1h30m")]
        estimate: Option<String>,
        #[arg(long, help = "Assign the task to an agent or person by name")]
        assignee: Option<String>,
    },
    /// Create a task from a natural language line, e.g.
    /// `tack task add tomorrow 15:00 finish report #work !high every friday`
    /// (quote the line if it contains #, the shell reads it as a comment)
    Add {
        #[arg(required = true, num_args = 1.., help = "Free-form text; #project +label !priority ~estimate and date/time/recurrence words are parsed out. Quote the line if it contains #")]
        text: Vec<String>,
        #[arg(long, help = "Print the parsed task without creating it")]
        dry_run: bool,
    },
    /// Patch a task with the same natural language line as `task add`:
    /// `tack task edit TSK-4 'tomorrow !high +bug'` applies only parsed fields
    Edit {
        id: String,
        #[arg(required = true, num_args = 1..)]
        text: Vec<String>,
    },
    /// List tasks with optional filters
    List {
        #[arg(long, help = "Filter by project ID")]
        project: Option<String>,
        #[arg(long, help = "Filter by project prefix")]
        project_prefix: Option<String>,
        #[arg(long, help = "Filter by status")]
        status: Option<String>,
        #[arg(long, help = "Filter by priority 0-4")]
        priority: Option<i32>,
        #[arg(long, help = "Show only pinned tasks")]
        pinned: bool,
        #[arg(long, help = "Show tasks updated since timestamp (ISO 8601)")]
        since: Option<String>,
        #[arg(long, help = "Filter by assignee name")]
        assignee: Option<String>,
    },
    /// Full-text search (title, description, subtasks, labels, project, issue number)
    Search {
        #[arg(long, help = "Search query")]
        query: String,
        #[arg(long, help = "Filter by project ID")]
        project: Option<String>,
        #[arg(long, help = "Filter by project prefix")]
        project_prefix: Option<String>,
        #[arg(long, help = "Filter by status")]
        status: Option<String>,
        #[arg(long, help = "Max results (default 50)")]
        limit: Option<i64>,
    },
    /// Show task details
    Show { id: String },
    /// Update a task
    Update {
        id: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        description: Option<String>,
        #[arg(long, help = "Status: todo, in_progress, done, canceled")]
        status: Option<String>,
        #[arg(long, help = "Priority 0-4")]
        priority: Option<i32>,
        #[arg(long, help = "Due date (YYYY-MM-DD), use empty string to clear")]
        due_date: Option<String>,
        #[arg(long, help = "End date (YYYY-MM-DD), use empty string to clear")]
        end_date: Option<String>,
        #[arg(long, help = "Reminder (ISO 8601); use empty string to clear")]
        reminder: Option<String>,
        #[arg(
            long,
            help = "Repeat schedule: daily[:<n>], weekly[:<n>]:<mon..sun|1-7,list/range>, monthly[:<n>]:<1-31|last-business|business:<1-23>>, optional ;until=YYYY-MM-DD or ;count=N; use empty string to clear"
        )]
        repeat: Option<String>,
        #[arg(long, help = "Parent task id or number; empty clears")]
        parent: Option<String>,
        #[arg(long, help = "Estimate: 90m, 2h, 1h30m; empty clears")]
        estimate: Option<String>,
        #[arg(long, help = "Assignee name; empty clears")]
        assignee: Option<String>,
    },
    /// Assign a task to an agent or person
    Assign { id: String, name: String },
    /// Clear a task's assignee
    Unassign { id: String },
    /// Assign a task to yourself (the detected agent, e.g. claude, codex, devin).
    /// Refuses if someone else owns it; --force takes it anyway
    Claim {
        id: String,
        #[arg(long, help = "Take the task even if another agent owns it")]
        force: bool,
    },
    /// List tasks assigned to the detected agent
    Mine,
    /// List tasks currently in progress with an owner
    Wip,
    /// Show the single best open task to work on next (yours first, then unclaimed; blocked tasks excluded)
    Next,
    /// Mark a task done (same as update --status done; banks timers, rolls recurring tasks)
    Done { id: String },
    /// Assign a task to another agent or person, optionally with a note in the activity feed
    Handoff {
        id: String,
        name: String,
        #[arg(long, help = "Reason or context note logged to the activity feed")]
        note: Option<String>,
    },
    /// Delegate a task to an agent: assign + start progress in one step
    Delegate { id: String, name: String },
    /// Log a progress note and refresh the task timestamp ("still working")
    Progress {
        id: String,
        #[arg(long, help = "Note for the activity feed (default: still working on it)")]
        note: Option<String>,
    },
    /// Move a task back to backlog with an optional reason note ("i'm stuck")
    Block {
        id: String,
        #[arg(long)]
        reason: Option<String>,
    },
    /// List open tasks nobody owns (the triage queue)
    Inbox,
    /// Everything about a task in one call: fields, labels, subtasks, relations, recent activity
    Context { id: String },
    /// Assignee x status workload matrix
    Board,
    /// Delete a task
    Delete { id: String },
    /// Duplicate a task
    Duplicate { id: String },
    /// Pin a task
    Pin { id: String },
    /// Unpin a task
    Unpin { id: String },
    /// Move task to a different project
    Move {
        id: String,
        #[arg(long, help = "Target project ID (use empty for no project)")]
        project: Option<String>,
        #[arg(long, help = "Target project prefix")]
        project_prefix: Option<String>,
    },
    /// Delete multiple tasks
    BulkDelete {
        #[arg(long, help = "Comma-separated task IDs")]
        ids: String,
    },
    /// Update status of multiple tasks
    BulkStatus {
        #[arg(long, help = "Comma-separated task IDs")]
        ids: String,
        #[arg(long, help = "New status")]
        status: String,
    },
    /// Update priority of multiple tasks
    BulkPriority {
        #[arg(long, help = "Comma-separated task IDs")]
        ids: String,
        #[arg(long, help = "New priority 0-4")]
        priority: i32,
    },
    /// Move multiple tasks to a project
    BulkMove {
        #[arg(long, help = "Comma-separated task IDs")]
        ids: String,
        #[arg(long, help = "Target project ID")]
        project: Option<String>,
        #[arg(long, help = "Target project prefix")]
        project_prefix: Option<String>,
    },
    /// Add or remove a label on multiple tasks
    BulkLabel {
        #[arg(long, help = "Comma-separated task IDs")]
        ids: String,
        #[arg(long, help = "Label ID (see `tack label list`)")]
        label: String,
        #[arg(long, help = "Remove the label instead of adding it")]
        remove: bool,
    },
    /// List child tasks
    Children { id: String },
    /// Start time tracking on a task
    Start { id: String },
    /// Stop the running timer on a task
    Stop { id: String },
    /// Manage task relations (blocks, relates, duplicates)
    Relation {
        #[command(subcommand)]
        action: RelationAction,
    },
    /// List trashed tasks
    Trash,
    /// Restore a task from trash
    Restore { id: String },
    /// Permanently delete a task from trash
    PermanentDelete { id: String },
    /// Permanently delete all trashed tasks
    EmptyTrash,
}

#[derive(Subcommand)]
enum RelationAction {
    /// Add a relation: blocks, relates, duplicates
    Add {
        id: String,
        other: String,
        #[arg(long, help = "blocks, relates or duplicates")]
        kind: String,
    },
    /// Remove a relation
    Remove {
        id: String,
        other: String,
        #[arg(long, help = "blocks, relates or duplicates")]
        kind: String,
    },
    /// List a task's relations
    List { id: String },
}

#[derive(Subcommand)]
enum SubtaskAction {
    /// Add a subtask to a task
    Add {
        #[arg(long)]
        task: String,
        #[arg(long)]
        title: String,
    },
    /// List subtasks of a task
    List {
        #[arg(long)]
        task: String,
    },
    /// Toggle subtask completion
    Toggle { id: String },
    /// Rename a subtask
    Rename {
        id: String,
        #[arg(long)]
        title: String,
    },
    /// Delete a subtask
    Delete { id: String },
}

#[derive(Subcommand)]
enum LabelAction {
    /// Create a new label
    Create {
        #[arg(long)]
        name: String,
        #[arg(
            long,
            help = "Color: gray, blue, green, amber, red, purple, pink, teal, orange, indigo"
        )]
        color: String,
    },
    /// List all labels
    List,
    /// Update a label
    Update {
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long, help = "Color")]
        color: Option<String>,
    },
    /// Delete a label
    Delete { id: String },
    /// Assign labels to a task (replaces existing)
    Assign {
        #[arg(long)]
        task: String,
        #[arg(long, help = "Comma-separated label IDs")]
        labels: String,
    },
    /// Show labels assigned to a task
    Show {
        #[arg(long)]
        task: String,
    },
}

#[derive(Subcommand)]
enum TemplateAction {
    /// List all templates
    List,
    /// Show one template with its subtasks and labels
    Show { name: String },
    /// Create a template from scratch
    Create {
        #[arg(long)]
        name: String,
        #[arg(long)]
        description: Option<String>,
        #[arg(long, help = "Priority 0-4 (0=none, 1=urgent, 2=high, 3=medium, 4=low)")]
        priority: Option<i32>,
        #[arg(long, help = "Estimate: 90m, 2h, 1h30m")]
        estimate: Option<String>,
        #[arg(long = "label", help = "Label name or id; repeat for multiple")]
        labels: Vec<String>,
        #[arg(long = "subtask", help = "Subtask title; repeat for multiple")]
        subtasks: Vec<String>,
    },
    /// Save an existing task's subtasks, labels and estimate as a template
    Save {
        task: String,
        #[arg(long, help = "Template name (defaults to the task title)")]
        name: Option<String>,
    },
    /// Create a task or project from a template
    Apply {
        name: String,
        #[arg(long, help = "Override the created task title")]
        title: Option<String>,
        #[arg(long, help = "Target project id for the new task")]
        project: Option<String>,
        #[arg(long, help = "Target project prefix for the new task")]
        project_prefix: Option<String>,
        #[arg(long, help = "Create a new project from the template instead of a task")]
        as_project: bool,
        #[arg(long, help = "Project prefix when using --as-project (auto-generated when omitted)")]
        prefix: Option<String>,
        #[arg(long, help = "Due date (YYYY-MM-DD)")]
        due_date: Option<String>,
        #[arg(long, help = "End date (YYYY-MM-DD)")]
        end_date: Option<String>,
        #[arg(long, help = "Override template priority 0-4")]
        priority: Option<i32>,
        #[arg(long, help = "Override template estimate: 90m, 2h, 1h30m")]
        estimate: Option<String>,
    },
    /// Delete a template
    Delete { name: String },
}

#[derive(Subcommand)]
enum ViewAction {
    /// List saved views
    List,
    /// Show one saved view
    Show {
        /// View name or id
        reference: String,
    },
    /// Apply a saved view: print its matching tasks in the view's sort order
    Apply {
        /// View name or id
        reference: String,
        #[arg(long, help = "Max results (default 50)")]
        limit: Option<i64>,
    },
    /// Save or update a saved view
    Save {
        /// View name (positional; --name also accepted)
        #[arg(value_name = "NAME")]
        view_name: Option<String>,
        #[arg(long = "name", value_name = "NAME")]
        name: Option<String>,
        #[arg(
            long,
            alias = "filter",
            help = "Search query saved with the view, e.g. \"is:open due:week +bug #api !high @claude\""
        )]
        query: Option<String>,
        #[arg(
            long = "view",
            alias = "view-type",
            help = "View type: list, board, calendar, timeline"
        )]
        view: Option<String>,
        #[arg(
            long = "group",
            alias = "group-by",
            help = "Grouping: status, assignee, priority, label"
        )]
        group: Option<String>,
        #[arg(
            long,
            help = "Sort: manual, updated, created, priority, due, title or <field>-asc|desc"
        )]
        sort: Option<String>,
        #[arg(long = "sort-dir", alias = "order", help = "Sort direction: asc or desc")]
        sort_dir: Option<String>,
        #[arg(
            long = "status",
            value_delimiter = ',',
            help = "Filter by status (repeatable)"
        )]
        statuses: Vec<String>,
        #[arg(
            long = "project",
            value_delimiter = ',',
            help = "Filter by project prefix or name (repeatable)"
        )]
        projects: Vec<String>,
        #[arg(
            long = "label",
            value_delimiter = ',',
            help = "Filter by label name (repeatable)"
        )]
        labels: Vec<String>,
        #[arg(long, help = "Filter by priority: 0-4 or urgent/high/medium/low")]
        priority: Option<String>,
        #[arg(long, help = "Only pinned tasks")]
        pinned: bool,
        #[arg(long, help = "Due filter: today, upcoming, overdue")]
        due: Option<String>,
        #[arg(
            long = "updated-since",
            alias = "updated-since-days",
            help = "Only tasks updated in the last N days"
        )]
        updated_since: Option<i64>,
    },
    /// Delete a saved view
    Delete {
        /// View name or id
        reference: String,
    },
}

#[derive(Subcommand)]
enum AttachmentAction {
    /// Add a file attachment to a task
    Add {
        #[arg(long)]
        task: String,
        #[arg(long)]
        file: String,
    },
    /// List attachments of a task
    List {
        #[arg(long)]
        task: String,
    },
    /// Delete an attachment
    Delete { id: String },
    /// Download an attachment to a file
    Download {
        id: String,
        #[arg(long, help = "Output path (defaults to original filename)")]
        output: Option<String>,
    },
}

#[derive(Subcommand)]
enum ActivityAction {
    /// List recent activity for a task
    List {
        #[arg(long)]
        task: String,
    },
}

#[derive(Subcommand)]
enum DataAction {
    /// Export all data to a file
    Export {
        #[arg(long, help = "Output file path (defaults to tack-export.json)")]
        output: Option<String>,
        #[arg(long, default_value = "json", help = "json, csv or markdown")]
        format: String,
    },
    /// Import data from a JSON file
    Import {
        #[arg(long)]
        file: String,
    },
    /// Create a local backup of the database and attachments
    Backup {
        #[arg(long, help = "How many backups to keep (default 7)")]
        keep: Option<usize>,
    },
    /// Restore database and attachments from a backup by name
    Restore {
        #[arg(help = "Backup name (see: tack data backup-list or backups/ directory)")]
        name: String,
    },
    /// List available backups
    BackupList,
    /// Delete a backup by name
    BackupDelete {
        #[arg(help = "Backup name (see: tack data backup-list)")]
        name: String,
    },
    /// Reset the database (delete all data)
    Reset,
}

#[derive(Subcommand)]
enum SettingsAction {
    /// Show all settings
    Get,
    /// Set a setting value
    Set { key: String, value: String },
}

#[derive(Subcommand)]
enum LiveAction {
    /// Enable the live server
    On {
        #[arg(long, help = "Port to listen on (default 17890)")]
        port: Option<u16>,
    },
    /// Disable the live server
    Off,
    /// Show live server status
    Status,
    /// Watch db changes in real time (server-sent events)
    Watch,
}

fn parse_ids(s: &str) -> Vec<String> {
    s.split(',')
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty())
        .collect()
}

fn main() {
    let cli = Cli::parse();
    db::init_agent_name(cli.agent.as_deref());
    let db_path = cli.db.unwrap_or_else(db::get_db_path);
    let json = cli.json;

    let conn = match db::connect(&db_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    };

    let result = match cli.command {
        Commands::Project { action } => match action {
            ProjectAction::Create {
                name,
                prefix,
                description,
            } => commands::project::create(&conn, json, &name, &prefix, description.as_deref()),
            ProjectAction::List => commands::project::list(&conn, json),
            ProjectAction::Update {
                id,
                name,
                prefix,
                description,
            } => {
                commands::project::update(&conn, json, &id, &name, &prefix, description.as_deref())
            }
            ProjectAction::Delete { id } => commands::project::delete(&conn, json, &id),
        },
        Commands::Task { action } => match action {
            TaskAction::Create {
                title,
                project,
                project_prefix,
                status,
                priority,
                due_date,
                end_date,
                reminder,
                repeat,
                description,
                parent,
                estimate,
                assignee,
            } => {
                let dd = due_date.as_deref().filter(|s| !s.is_empty());
                let ed = end_date.as_deref().filter(|s| !s.is_empty());
                commands::task::create(
                    &conn,
                    json,
                    &title,
                    project.as_deref(),
                    project_prefix.as_deref(),
                    status.as_deref(),
                    priority,
                    dd,
                    ed,
                    description.as_deref(),
                    reminder.as_deref(),
                    repeat.as_deref(),
                    parent.as_deref(),
                    estimate.as_deref(),
                    assignee.as_deref(),
                )
            }
            TaskAction::Add { text, dry_run } => {
                commands::task::add(&conn, json, &text.join(" "), dry_run)
            }
            TaskAction::Edit { id, text } => {
                commands::task::edit(&conn, json, &id, &text.join(" "))
            }
            TaskAction::List {
                project,
                project_prefix,
                status,
                priority,
                pinned,
                since,
                assignee,
            } => commands::task::list(
                &conn,
                json,
                project.as_deref(),
                project_prefix.as_deref(),
                status.as_deref(),
                priority,
                pinned,
                since.as_deref(),
                assignee.as_deref(),
            ),
            TaskAction::Search {
                query,
                project,
                project_prefix,
                status,
                limit,
            } => commands::task::search(
                &conn,
                json,
                &query,
                project.as_deref(),
                project_prefix.as_deref(),
                status.as_deref(),
                limit.unwrap_or(50),
            ),
            TaskAction::Show { id } => commands::task::show(&conn, json, &id),
            TaskAction::Update {
                id,
                title,
                description,
                status,
                priority,
                due_date,
                end_date,
                reminder,
                repeat,
                parent,
                estimate,
                assignee,
            } => commands::task::update(
                &conn,
                json,
                &id,
                title.as_deref(),
                description.as_deref(),
                status.as_deref(),
                priority,
                due_date.as_deref(),
                end_date.as_deref(),
                reminder.as_deref(),
                repeat.as_deref(),
                parent.as_deref(),
                estimate.as_deref(),
                assignee.as_deref(),
            ),
            TaskAction::Assign { id, name } => {
                commands::task::assign(&conn, json, &id, &name)
            }
            TaskAction::Unassign { id } => commands::task::unassign(&conn, json, &id),
            TaskAction::Claim { id, force } => commands::task::claim(&conn, json, &id, force),
            TaskAction::Mine => commands::task::mine(&conn, json),
            TaskAction::Wip => commands::task::wip(&conn, json),
            TaskAction::Next => commands::task::next(&conn, json),
            TaskAction::Done { id } => commands::task::done(&conn, json, &id),
            TaskAction::Handoff { id, name, note } => {
                commands::task::handoff(&conn, json, &id, &name, note.as_deref())
            }
            TaskAction::Delegate { id, name } => commands::task::delegate(&conn, json, &id, &name),
            TaskAction::Progress { id, note } => {
                commands::task::progress(&conn, json, &id, note.as_deref())
            }
            TaskAction::Block { id, reason } => {
                commands::task::block(&conn, json, &id, reason.as_deref())
            }
            TaskAction::Inbox => commands::task::inbox_tasks(&conn, json),
            TaskAction::Context { id } => commands::task::context(&conn, json, &id),
            TaskAction::Board => commands::task::board(&conn, json),
            TaskAction::Delete { id } => commands::task::delete(&conn, json, &id),
            TaskAction::Duplicate { id } => commands::task::duplicate(&conn, json, &id),
            TaskAction::Pin { id } => commands::task::toggle_pin(&conn, json, &id, true),
            TaskAction::Unpin { id } => commands::task::toggle_pin(&conn, json, &id, false),
            TaskAction::Move {
                id,
                project,
                project_prefix,
            } => commands::task::move_to_project(
                &conn,
                json,
                &id,
                project.as_deref(),
                project_prefix.as_deref(),
            ),
            TaskAction::BulkDelete { ids } => {
                commands::task::bulk_delete(&conn, json, &parse_ids(&ids))
            }
            TaskAction::BulkStatus { ids, status } => {
                commands::task::bulk_status(&conn, json, &parse_ids(&ids), &status)
            }
            TaskAction::BulkPriority { ids, priority } => {
                commands::task::bulk_priority(&conn, json, &parse_ids(&ids), priority)
            }
            TaskAction::BulkMove {
                ids,
                project,
                project_prefix,
            } => commands::task::bulk_move(
                &conn,
                json,
                &parse_ids(&ids),
                project.as_deref(),
                project_prefix.as_deref(),
            ),
            TaskAction::BulkLabel { ids, label, remove } => {
                commands::task::bulk_label(&conn, json, &parse_ids(&ids), &label, remove)
            }
            TaskAction::Children { id } => commands::task::children(&conn, json, &id),
            TaskAction::Start { id } => commands::task::timer_start(&conn, json, &id),
            TaskAction::Stop { id } => commands::task::timer_stop(&conn, json, &id),
            TaskAction::Relation { action } => match action {
                RelationAction::Add { id, other, kind } => {
                    commands::task::relation_add(&conn, json, &id, &other, &kind)
                }
                RelationAction::Remove { id, other, kind } => {
                    commands::task::relation_remove(&conn, json, &id, &other, &kind)
                }
                RelationAction::List { id } => {
                    commands::task::relation_list(&conn, json, &id)
                }
            },
            TaskAction::Trash => commands::task::trash_list(&conn, json),
            TaskAction::Restore { id } => commands::task::restore(&conn, json, &id),
            TaskAction::PermanentDelete { id } => {
                commands::task::permanent_delete(&conn, json, &id)
            }
            TaskAction::EmptyTrash => commands::task::empty_trash(&conn, json),
        },
        Commands::Subtask { action } => match action {
            SubtaskAction::Add { task, title } => {
                commands::subtask::add(&conn, json, &task, &title)
            }
            SubtaskAction::List { task } => commands::subtask::list(&conn, json, &task),
            SubtaskAction::Toggle { id } => commands::subtask::toggle(&conn, json, &id),
            SubtaskAction::Rename { id, title } => {
                commands::subtask::rename(&conn, json, &id, &title)
            }
            SubtaskAction::Delete { id } => commands::subtask::delete(&conn, json, &id),
        },
        Commands::Label { action } => match action {
            LabelAction::Create { name, color } => {
                commands::label::create(&conn, json, &name, &color)
            }
            LabelAction::List => commands::label::list(&conn, json),
            LabelAction::Update { id, name, color } => {
                commands::label::update(&conn, json, &id, name.as_deref(), color.as_deref())
            }
            LabelAction::Delete { id } => commands::label::delete(&conn, json, &id),
            LabelAction::Assign { task, labels } => {
                commands::label::assign(&conn, json, &task, &parse_ids(&labels))
            }
            LabelAction::Show { task } => commands::label::show(&conn, json, &task),
        },
        Commands::Template { action } => match action {
            TemplateAction::List => commands::template::list(&conn, json),
            TemplateAction::Show { name } => commands::template::show(&conn, json, &name),
            TemplateAction::Create {
                name,
                description,
                priority,
                estimate,
                labels,
                subtasks,
            } => commands::template::create(
                &conn,
                json,
                &name,
                description.as_deref(),
                priority.unwrap_or(0),
                estimate.as_deref(),
                &labels,
                &subtasks,
            ),
            TemplateAction::Save { task, name } => {
                commands::template::save(&conn, json, &task, name.as_deref())
            }
            TemplateAction::Apply {
                name,
                title,
                project,
                project_prefix,
                as_project,
                prefix,
                due_date,
                end_date,
                priority,
                estimate,
            } => commands::template::apply(
                &conn,
                json,
                &name,
                commands::template::ApplyArgs {
                    title: title.as_deref(),
                    project: project.as_deref(),
                    project_prefix: project_prefix.as_deref(),
                    as_project,
                    prefix: prefix.as_deref(),
                    due_date: due_date.as_deref(),
                    end_date: end_date.as_deref(),
                    priority,
                    estimate: estimate.as_deref(),
                },
            ),
            TemplateAction::Delete { name } => commands::template::delete(&conn, json, &name),
        },
        Commands::View { action } => match action {
            ViewAction::List => commands::view::list(&conn, json),
            ViewAction::Show { reference } => commands::view::show(&conn, json, &reference),
            ViewAction::Apply { reference, limit } => {
                commands::view::apply(&conn, json, &reference, limit.unwrap_or(50))
            }
            ViewAction::Save {
                view_name,
                name,
                query,
                view,
                group,
                sort,
                sort_dir,
                statuses,
                projects,
                labels,
                priority,
                pinned,
                due,
                updated_since,
            } => {
                let name = view_name.or(name).unwrap_or_default();
                commands::view::save(
                    &conn,
                    json,
                    commands::view::SaveOptions {
                        name: &name,
                        query: query.as_deref(),
                        view: view.as_deref(),
                        group: group.as_deref(),
                        sort: sort.as_deref(),
                        sort_dir: sort_dir.as_deref(),
                        statuses: &statuses,
                        projects: &projects,
                        labels: &labels,
                        priority: priority.as_deref(),
                        pinned,
                        due: due.as_deref(),
                        updated_since,
                    },
                )
            }
            ViewAction::Delete { reference } => commands::view::delete(&conn, json, &reference),
        },
        Commands::Attachment { action } => match action {
            AttachmentAction::Add { task, file } => {
                commands::attachment::add(&conn, json, &task, &file)
            }
            AttachmentAction::List { task } => commands::attachment::list(&conn, json, &task),
            AttachmentAction::Delete { id } => commands::attachment::delete(&conn, json, &id),
            AttachmentAction::Download { id, output } => {
                commands::attachment::download(&conn, json, &id, output.as_deref().unwrap_or(""))
            }
        },
        Commands::Activity { action } => match action {
            ActivityAction::List { task } => commands::activity::list(&conn, json, &task),
        },
        Commands::Data { action } => match action {
            DataAction::Export { output, format } => {
                commands::data::export(&conn, json, output.as_deref().unwrap_or(""), &format)
            }
            DataAction::Import { file } => commands::data::import(&conn, json, &file),
            DataAction::Backup { keep } => {
                commands::data::backup(json, &db_path, keep.unwrap_or(7))
            }
            DataAction::Restore { name } => commands::data::restore(json, &db_path, &name),
            DataAction::BackupList => commands::data::backup_list(json, &db_path),
            DataAction::BackupDelete { name } => {
                commands::data::backup_delete(json, &db_path, &name)
            }
            DataAction::Reset => commands::data::reset(&conn, json),
        },
        Commands::Settings { action } => match action {
            SettingsAction::Get => commands::settings::get(&conn, json),
            SettingsAction::Set { key, value } => {
                commands::settings::set(&conn, json, &key, &value)
            }
        },
        Commands::Live { action } => match action {
            LiveAction::On { port } => commands::live::on(&conn, json, port),
            LiveAction::Off => commands::live::off(&conn, json),
            LiveAction::Status => commands::live::status(&conn, json),
            LiveAction::Watch => commands::live::watch(&conn, json),
        },
        Commands::Add { text, dry_run } => {
            commands::task::add(&conn, json, &text.join(" "), dry_run)
        }
        Commands::Stats => commands::stats::stats(&conn, json),
        Commands::Today => commands::task::today(&conn, json),
        Commands::Ui { action } => match action {
            UiAction::Status => commands::ui::status(&conn, json),
            UiAction::Snapshot { text } => commands::ui::snapshot(&conn, json, text),
            UiAction::Screenshot { out } => commands::ui::screenshot(&conn, out),
            UiAction::Click {
                reference,
                x,
                y,
                double,
                right,
            } => commands::ui::click(&conn, json, reference, x, y, double, right),
            UiAction::Dblclick { reference, x, y } => {
                commands::ui::click(&conn, json, reference, x, y, true, false)
            }
            UiAction::Rightclick { reference, x, y } => {
                commands::ui::click(&conn, json, reference, x, y, false, true)
            }
            UiAction::Hover { reference, x, y } => {
                commands::ui::hover(&conn, json, reference, x, y)
            }
            UiAction::Type {
                reference,
                x,
                y,
                text,
            } => commands::ui::type_text(&conn, json, reference, x, y, text),
            UiAction::Key { keys } => commands::ui::key(&conn, json, keys),
            UiAction::Scroll {
                reference,
                x,
                y,
                dx,
                dy,
            } => commands::ui::scroll(&conn, json, reference, x, y, dx, dy),
            UiAction::Drag {
                from,
                to,
                from_ref,
                to_ref,
            } => commands::ui::drag(&conn, json, from, to, from_ref, to_ref),
            UiAction::Goto { path } => commands::ui::goto(&conn, json, path),
            UiAction::Wait { ms } => commands::ui::wait(&conn, json, ms),
            UiAction::Eval { code } => commands::ui::eval(&conn, json, code),
            UiAction::Confirm { title, body } => commands::ui::confirm(&conn, json, title, body),
        },
        Commands::Mcp => mcp::serve(&conn),
        Commands::Agent { action } => match action {
            AgentAction::List => commands::agents::list(&conn, json),
            AgentAction::Show { name } => commands::agents::show(&conn, json, &name),
        },
        Commands::Inbox => commands::task::agent_inbox(&conn, json),
    };

    if let Err(e) = result {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}
