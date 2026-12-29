import { getDb } from '$lib/db/client';
import { newId } from '$lib/utils';
import type { TaskTemplate, TemplateSubtask } from '$lib/types/template';
import type { Task, TaskPriority, TaskStatus } from '$lib/types/task';
import type { Project } from '$lib/types/project';
import { create as createTask, findById as findTaskById } from './task.repository';
import { create as createSubtask, findByTaskId as findSubtasks } from './subtask.repository';
import { setTaskLabels, findLabelIdsByTaskId } from './label.repository';
import { create as createProject, findAll as findProjects } from './project.repository';
import { generatePrefix, isValidPrefix } from '$lib/prefix';

export type TemplateInput = {
	name: string;
	description?: string | null;
	priority?: TaskPriority;
	estimateMinutes?: number | null;
	subtasks?: string[];
	labelIds?: string[];
};

type TemplateRow = {
	id: string;
	name: string;
	description: string | null;
	priority: number;
	estimate_minutes: number | null;
	created_at: string;
	updated_at: string;
};

type SubtaskRow = {
	id: string;
	template_id: string;
	title: string;
	sort_order: number;
	created_at: string;
};

function toSubtask(row: SubtaskRow): TemplateSubtask {
	return {
		id: row.id,
		templateId: row.template_id,
		title: row.title,
		sortOrder: row.sort_order,
		createdAt: row.created_at
	};
}

function toTemplate(
	row: TemplateRow,
	subtasks: TemplateSubtask[],
	labelIds: string[]
): TaskTemplate {
	return {
		id: row.id,
		name: row.name,
		description: row.description,
		priority: Number(row.priority) as TaskPriority,
		estimateMinutes: row.estimate_minutes,
		subtasks,
		labelIds,
		createdAt: row.created_at,
		updatedAt: row.updated_at
	};
}

async function insertTemplate(input: TemplateInput): Promise<TaskTemplate> {
	const name = input.name.trim();
	if (!name) throw new Error('Template name is required');
	const priority = (input.priority ?? 0) as TaskPriority;
	const estimateMinutes = input.estimateMinutes ?? null;
	const subtaskTitles = (input.subtasks ?? [])
		.map((title) => title.trim())
		.filter((title) => title.length > 0);
	const labelIds = [...new Set(input.labelIds ?? [])];

	const db = await getDb();
	const id = newId();
	const now = new Date().toISOString();
	await db.execute(
		`INSERT INTO task_templates (id, name, description, priority, estimate_minutes, created_at, updated_at)
		 VALUES ($1, $2, $3, $4, $5, $6, $7)`,
		[id, name, input.description?.trim() || null, priority, estimateMinutes, now, now]
	);

	try {
		const subtasks: TemplateSubtask[] = [];
		for (let i = 0; i < subtaskTitles.length; i++) {
			const subtaskId = newId();
			await db.execute(
				`INSERT INTO template_subtasks (id, template_id, title, sort_order, created_at)
				 VALUES ($1, $2, $3, $4, $5)`,
				[subtaskId, id, subtaskTitles[i], i, now]
			);
			subtasks.push({
				id: subtaskId,
				templateId: id,
				title: subtaskTitles[i],
				sortOrder: i,
				createdAt: now
			});
		}
		for (const labelId of labelIds) {
			await db.execute(
				'INSERT OR IGNORE INTO template_labels (template_id, label_id) VALUES ($1, $2)',
				[id, labelId]
			);
		}
		return {
			id,
			name,
			description: input.description?.trim() || null,
			priority,
			estimateMinutes,
			subtasks,
			labelIds,
			createdAt: now,
			updatedAt: now
		};
	} catch (error) {
		// keep a failed create from leaving an empty template behind
		await db.execute('DELETE FROM template_subtasks WHERE template_id = $1', [id]).catch(() => {});
		await db.execute('DELETE FROM template_labels WHERE template_id = $1', [id]).catch(() => {});
		await db.execute('DELETE FROM task_templates WHERE id = $1', [id]).catch(() => {});
		throw error;
	}
}

export async function findAll(): Promise<TaskTemplate[]> {
	try {
		const db = await getDb();
		const [rows, subtaskRows, labelRows] = await Promise.all([
			db.select<TemplateRow[]>(
				`SELECT id, name, description, priority, estimate_minutes, created_at, updated_at
				 FROM task_templates ORDER BY name COLLATE NOCASE`
			),
			db.select<SubtaskRow[]>(
				`SELECT id, template_id, title, sort_order, created_at
				 FROM template_subtasks ORDER BY template_id, sort_order ASC, created_at ASC`
			),
			db.select<{ template_id: string; label_id: string }[]>(
				'SELECT template_id, label_id FROM template_labels ORDER BY template_id, label_id'
			)
		]);

		const subtaskMap = new Map<string, TemplateSubtask[]>();
		for (const row of subtaskRows) {
			const list = subtaskMap.get(row.template_id) ?? [];
			list.push(toSubtask(row));
			subtaskMap.set(row.template_id, list);
		}
		const labelMap = new Map<string, string[]>();
		for (const row of labelRows) {
			const list = labelMap.get(row.template_id) ?? [];
			list.push(row.label_id);
			labelMap.set(row.template_id, list);
		}

		return rows.map((row) =>
			toTemplate(row, subtaskMap.get(row.id) ?? [], labelMap.get(row.id) ?? [])
		);
	} catch (error) {
		throw new Error('Failed to load templates', { cause: error });
	}
}

export async function findById(id: string): Promise<TaskTemplate | null> {
	const templates = await findAll();
	return templates.find((template) => template.id === id) ?? null;
}

export async function findByName(name: string): Promise<TaskTemplate | null> {
	const needle = name.trim().toLowerCase();
	if (!needle) return null;
	const templates = await findAll();
	return templates.find((template) => template.name.trim().toLowerCase() === needle) ?? null;
}

export async function create(input: TemplateInput): Promise<TaskTemplate> {
	const existing = await findByName(input.name);
	if (existing) {
		throw new Error(`A template named "${existing.name}" already exists`);
	}
	try {
		return await insertTemplate(input);
	} catch (error) {
		throw new Error('Failed to create template', { cause: error });
	}
}

export async function update(id: string, input: TemplateInput): Promise<TaskTemplate | null> {
	const existing = await findById(id);
	if (!existing) return null;

	const name = input.name.trim();
	if (!name) throw new Error('Template name is required');
	const duplicate = await findByName(name);
	if (duplicate && duplicate.id !== id) {
		throw new Error(`A template named "${duplicate.name}" already exists`);
	}

	try {
		const description =
			input.description !== undefined ? input.description?.trim() || null : existing.description;
		const priority = (input.priority ?? existing.priority) as TaskPriority;
		const estimateMinutes =
			input.estimateMinutes !== undefined ? input.estimateMinutes : existing.estimateMinutes;
		const db = await getDb();
		const now = new Date().toISOString();

		await db.execute(
			`UPDATE task_templates
			 SET name = $1, description = $2, priority = $3, estimate_minutes = $4, updated_at = $5
			 WHERE id = $6`,
			[name, description, priority, estimateMinutes, now, id]
		);

		if (input.subtasks !== undefined) {
			await db.execute('DELETE FROM template_subtasks WHERE template_id = $1', [id]);
			const titles = input.subtasks.map((title) => title.trim()).filter(Boolean);
			for (let i = 0; i < titles.length; i++) {
				await db.execute(
					`INSERT INTO template_subtasks (id, template_id, title, sort_order, created_at)
					 VALUES ($1, $2, $3, $4, $5)`,
					[newId(), id, titles[i], i, now]
				);
			}
		}

		if (input.labelIds !== undefined) {
			await db.execute('DELETE FROM template_labels WHERE template_id = $1', [id]);
			for (const labelId of new Set(input.labelIds)) {
				await db.execute(
					'INSERT OR IGNORE INTO template_labels (template_id, label_id) VALUES ($1, $2)',
					[id, labelId]
				);
			}
		}

		return await findById(id);
	} catch (error) {
		throw new Error('Failed to update template', { cause: error });
	}
}

export async function remove(id: string): Promise<boolean> {
	try {
		const db = await getDb();
		await db.execute('DELETE FROM template_subtasks WHERE template_id = $1', [id]);
		await db.execute('DELETE FROM template_labels WHERE template_id = $1', [id]);
		const result = await db.execute('DELETE FROM task_templates WHERE id = $1', [id]);
		return result.rowsAffected > 0;
	} catch (error) {
		throw new Error('Failed to delete template', { cause: error });
	}
}

// saving a task as a template keeps one template per name: saving again with
// the same name refreshes the blueprint instead of creating a duplicate
export async function save(
	input: TemplateInput
): Promise<{ template: TaskTemplate; updated: boolean }> {
	const existing = await findByName(input.name);
	if (existing) {
		const template = await update(existing.id, input);
		if (!template) throw new Error('Failed to update template');
		return { template, updated: true };
	}
	return { template: await create(input), updated: false };
}

export async function saveTaskAsTemplate(
	taskId: string,
	name?: string
): Promise<{ template: TaskTemplate; updated: boolean }> {
	const task = await findTaskById(taskId);
	if (!task) throw new Error('Task not found');
	const [subtasks, labelIds] = await Promise.all([
		findSubtasks(taskId),
		task.labelIds?.length ? Promise.resolve(task.labelIds) : findLabelIdsByTaskId(taskId)
	]);
	return save({
		name: name?.trim() || task.title,
		description: task.description ?? null,
		priority: task.priority,
		estimateMinutes: task.estimateMinutes ?? null,
		subtasks: subtasks.map((subtask) => subtask.title),
		labelIds
	});
}

export type InstantiateTaskOptions = {
	title?: string;
	projectId?: string | null;
	status?: TaskStatus;
	priority?: TaskPriority;
	dueDate?: string | null;
	endDate?: string | null;
	reminderAt?: string | null;
	recurrenceRule?: string | null;
	estimateMinutes?: number | null;
	assignee?: string | null;
	labelIds?: string[];
};

export async function createTaskFromTemplate(
	template: TaskTemplate,
	options: InstantiateTaskOptions = {}
): Promise<Task> {
	const labelIds = [...new Set([...template.labelIds, ...(options.labelIds ?? [])])];
	const task = await createTask({
		title: options.title?.trim() || template.name,
		description: template.description ?? null,
		status: options.status,
		priority: options.priority ?? template.priority,
		projectId: options.projectId ?? null,
		dueDate: options.dueDate ?? null,
		endDate: options.endDate ?? null,
		reminderAt: options.reminderAt ?? null,
		recurrenceRule: options.recurrenceRule ?? null,
		estimateMinutes:
			options.estimateMinutes !== undefined
				? options.estimateMinutes
				: (template.estimateMinutes ?? null),
		assignee: options.assignee ?? null
	});

	if (labelIds.length > 0) {
		await setTaskLabels(task.id, labelIds);
		task.labelIds = labelIds;
	}
	for (const subtask of template.subtasks) {
		await createSubtask(task.id, subtask.title);
	}
	return task;
}

function resolveProjectPrefix(name: string, taken: Set<string>, requested?: string): string {
	if (requested !== undefined && requested.trim().length > 0) {
		const normalized = requested.trim().toUpperCase();
		if (!isValidPrefix(normalized)) {
			throw new Error('Prefix must be 2-4 letters or numbers');
		}
		if (taken.has(normalized)) {
			throw new Error(`Prefix ${normalized} is already in use`);
		}
		return normalized;
	}

	const generated = generatePrefix(name);
	const base = isValidPrefix(generated) ? generated : 'TPL';
	if (!taken.has(base)) return base;

	for (let n = 2; n <= 999; n++) {
		const suffix = String(n);
		const candidate = `${base.slice(0, Math.max(1, 4 - suffix.length))}${suffix}`;
		const normalized = candidate.padEnd(2, '0').toUpperCase();
		if (isValidPrefix(normalized) && !taken.has(normalized)) return normalized;
	}
	throw new Error('Could not generate a unique project prefix');
}

export type InstantiateProjectOptions = {
	name?: string;
	prefix?: string;
	status?: TaskStatus;
};

export async function createProjectFromTemplate(
	template: TaskTemplate,
	options: InstantiateProjectOptions = {}
): Promise<{ project: Project; task: Task }> {
	const name = options.name?.trim() || template.name;
	const existing = await findProjects();
	const prefix = resolveProjectPrefix(
		name,
		new Set(existing.map((project) => project.prefix.toUpperCase())),
		options.prefix
	);
	const project = await createProject({
		name,
		prefix,
		description: template.description ?? null
	});
	const task = await createTaskFromTemplate(template, {
		title: template.name,
		projectId: project.id,
		status: options.status
	});
	return { project, task };
}
