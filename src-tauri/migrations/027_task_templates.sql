-- reusable task templates: a thin blueprint over subtasks and labels.
-- names are the lookup handle for cli/palette quick-add, so they stay unique
CREATE TABLE task_templates (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (length(trim(name)) > 0),
    description TEXT,
    priority INTEGER NOT NULL DEFAULT 0 CHECK (priority BETWEEN 0 AND 4),
    estimate_minutes INTEGER,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE template_subtasks (
    id TEXT PRIMARY KEY NOT NULL,
    template_id TEXT NOT NULL REFERENCES task_templates(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE template_labels (
    template_id TEXT NOT NULL REFERENCES task_templates(id) ON DELETE CASCADE,
    label_id TEXT NOT NULL REFERENCES labels(id) ON DELETE CASCADE,
    PRIMARY KEY (template_id, label_id)
);

CREATE INDEX IF NOT EXISTS idx_template_subtasks_template_id ON template_subtasks (template_id);
CREATE INDEX IF NOT EXISTS idx_template_labels_template_id ON template_labels (template_id);
CREATE INDEX IF NOT EXISTS idx_template_labels_label_id ON template_labels (label_id);
