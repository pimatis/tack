import { toast } from 'svelte-sonner';
import {
	createProjectFromTemplate,
	createTaskFromTemplate
} from '$lib/repositories/template.repository';
import { getSettings } from '$lib/stores/settings';
import { formatMinutes } from '$lib/task/time';
import { goHomeThenDispatch, goThenDispatch, matches } from '../utils';
import type { PaletteContext, PaletteItem, PaletteProvider } from '../types';
import type { TaskTemplate } from '$lib/types/template';

function templateHint(template: TaskTemplate): string {
	const parts: string[] = [];
	if (template.subtasks.length > 0) {
		parts.push(
			`${template.subtasks.length} ${template.subtasks.length === 1 ? 'subtask' : 'subtasks'}`
		);
	}
	if (template.estimateMinutes) parts.push(formatMinutes(template.estimateMinutes));
	return parts.join(' · ') || 'Template';
}

async function createTask(template: TaskTemplate, ctx: PaletteContext) {
	try {
		const task = await createTaskFromTemplate(template, {
			status: getSettings().defaultStatus
		});
		toast.success(`Task created from "${template.name}"`, {
			action: {
				label: 'Open',
				onClick: () => void goHomeThenDispatch('edit-task-from-command', task)
			}
		});
		ctx.refresh?.();
	} catch {
		toast.error('Failed to create task from template');
	}
}

async function createProject(template: TaskTemplate, ctx: PaletteContext) {
	try {
		const { project } = await createProjectFromTemplate(template, {
			status: getSettings().defaultStatus
		});
		toast.success(`Project "${project.name}" created`, {
			action: {
				label: 'Open',
				onClick: () => void goHomeThenDispatch('filter-by-project', project.id)
			}
		});
		ctx.refresh?.();
	} catch {
		toast.error('Failed to create project from template');
	}
}

function toItem(template: TaskTemplate, ctx: PaletteContext): PaletteItem {
	return {
		id: template.id,
		label: template.name,
		icon: 'checklist',
		hint: templateHint(template),
		keywords: `template blueprint reusable ${template.description ?? ''}`,
		actions: [
			{
				combo: 'mod-enter',
				hint: '⌘⏎',
				label: 'Create project from template',
				run: () => createProject(template, ctx)
			},
			{
				combo: 'alt-enter',
				hint: '⌥⏎',
				label: 'Edit template',
				run: () => goThenDispatch('/templates', 'edit-template', template.id)
			}
		],
		run: () => createTask(template, ctx)
	};
}

export const templatesProvider: PaletteProvider = {
	id: 'templates',
	heading: 'Templates',
	search(query, ctx) {
		return ctx.templates
			.filter((template) => matches(`${template.name} ${template.description ?? ''}`, query))
			.map((template) => toItem(template, ctx));
	},
	resolve(itemId, ctx) {
		const template = ctx.templates.find((item) => item.id === itemId);
		return template ? toItem(template, ctx) : null;
	}
};
