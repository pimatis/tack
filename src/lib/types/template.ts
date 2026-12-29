import type { TaskPriority } from './task';

export type TemplateSubtask = {
	id: string;
	templateId: string;
	title: string;
	sortOrder: number;
	createdAt: string;
};

export type TaskTemplate = {
	id: string;
	name: string;
	description?: string | null;
	priority: TaskPriority;
	estimateMinutes?: number | null;
	subtasks: TemplateSubtask[];
	labelIds: string[];
	createdAt: string;
	updatedAt: string;
};
