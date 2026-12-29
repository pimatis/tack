import type { Task } from '$lib/types/task';
import type { ViewSort } from '$lib/types/view';

export const SORT_OPTIONS: { value: ViewSort; label: string }[] = [
	{ value: 'manual', label: 'Manual order' },
	{ value: 'updated-desc', label: 'Updated (newest)' },
	{ value: 'updated-asc', label: 'Updated (oldest)' },
	{ value: 'created-desc', label: 'Created (newest)' },
	{ value: 'created-asc', label: 'Created (oldest)' },
	{ value: 'priority-asc', label: 'Priority (urgent first)' },
	{ value: 'priority-desc', label: 'Priority (low first)' },
	{ value: 'due-asc', label: 'Due date (soonest)' },
	{ value: 'due-desc', label: 'Due date (latest)' },
	{ value: 'title-asc', label: 'Title (A–Z)' },
	{ value: 'title-desc', label: 'Title (Z–A)' }
];

export const SORT_BUTTON_LABELS: Record<ViewSort, string> = {
	manual: 'Sort',
	'updated-desc': 'Updated ↓',
	'updated-asc': 'Updated ↑',
	'created-desc': 'Created ↓',
	'created-asc': 'Created ↑',
	'priority-asc': 'Priority ↑',
	'priority-desc': 'Priority ↓',
	'due-asc': 'Due ↑',
	'due-desc': 'Due ↓',
	'title-asc': 'Title A–Z',
	'title-desc': 'Title Z–A'
};

function timestamp(value: string | undefined): string {
	return (value ?? '').replace(' ', 'T');
}

function priorityRank(priority: number, descending: boolean): number {
	if (priority === 0) return 5;
	return descending ? 5 - priority : priority;
}

function compareDue(a: Task, b: Task, descending: boolean): number {
	const da = a.dueDate ?? null;
	const db = b.dueDate ?? null;
	if (da === db) return 0;
	// undated tasks always sink to the bottom
	if (!da) return 1;
	if (!db) return -1;
	return descending ? db.localeCompare(da) : da.localeCompare(db);
}

// order the filtered task list before it is grouped or rendered; manual keeps
// the stored order and lets the list/board group code apply sort_order
export function sortTasks(tasks: Task[], sort: ViewSort): Task[] {
	if (sort === 'manual') return tasks;
	const sorted = [...tasks];
	const tieBreak = (a: Task, b: Task) =>
		timestamp(b.updatedAt).localeCompare(timestamp(a.updatedAt));
	sorted.sort((a, b) => {
		let diff = 0;
		switch (sort) {
			case 'updated-desc':
				diff = timestamp(b.updatedAt).localeCompare(timestamp(a.updatedAt));
				break;
			case 'updated-asc':
				diff = timestamp(a.updatedAt).localeCompare(timestamp(b.updatedAt));
				break;
			case 'created-desc':
				diff = timestamp(b.createdAt).localeCompare(timestamp(a.createdAt));
				break;
			case 'created-asc':
				diff = timestamp(a.createdAt).localeCompare(timestamp(b.createdAt));
				break;
			case 'priority-asc':
			case 'priority-desc':
				diff =
					priorityRank(a.priority, sort === 'priority-desc') -
					priorityRank(b.priority, sort === 'priority-desc');
				break;
			case 'due-asc':
			case 'due-desc':
				diff = compareDue(a, b, sort === 'due-desc');
				break;
			case 'title-asc':
				diff = a.title.localeCompare(b.title, undefined, { sensitivity: 'base' });
				break;
			case 'title-desc':
				diff = b.title.localeCompare(a.title, undefined, { sensitivity: 'base' });
				break;
		}
		return diff || tieBreak(a, b);
	});
	return sorted;
}
