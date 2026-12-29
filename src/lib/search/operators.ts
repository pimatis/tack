import type { TaskStatus } from '$lib/types/task';

// structured filters extracted from a query like
// "is:open due:week +bug #api !high @claude login"; the remaining words go
// through full-text search. mirrors the cli parser in src-tauri/cli/src/commands/task.rs
export type SearchOperators = {
	statuses: TaskStatus[];
	priorities: number[];
	projectKeys: string[];
	labelNames: string[];
	assignees: string[];
	// keywords today/tomorrow/week/month/overdue/none or an ISO date YYYY-MM-DD
	due: string | null;
	pinned: boolean | null;
	blocked: boolean | null;
	hasParent: boolean | null;
	subtask: boolean | null;
};

const STATUS_ALIASES: Record<string, TaskStatus> = {
	backlog: 'backlog',
	todo: 'todo',
	open: 'todo',
	in_progress: 'in_progress',
	'in-progress': 'in_progress',
	inprogress: 'in_progress',
	doing: 'in_progress',
	done: 'done',
	canceled: 'canceled',
	cancelled: 'canceled'
};

const PRIORITY_NAMES: Record<string, number> = {
	none: 0,
	no: 0,
	urgent: 1,
	high: 2,
	medium: 3,
	normal: 3,
	low: 4
};

const DUE_VALUES = new Set(['today', 'tomorrow', 'week', 'month', 'overdue', 'none']);

function parseBool(value: string): boolean | null {
	if (['1', 'true', 'yes'].includes(value)) return true;
	if (['0', 'false', 'no'].includes(value)) return false;
	return null;
}

function parsePriority(value: string): number | undefined {
	if (/^p[0-4]$/.test(value)) return Number(value.slice(1));
	if (/^[0-4]$/.test(value)) return Number(value);
	return PRIORITY_NAMES[value];
}

function isIsoDate(value: string): boolean {
	if (!/^\d{4}-\d{2}-\d{2}$/.test(value)) return false;
	const [year, month, day] = value.split('-').map(Number);
	const date = new Date(Date.UTC(year, month - 1, day));
	return (
		date.getUTCFullYear() === year && date.getUTCMonth() === month - 1 && date.getUTCDate() === day
	);
}

// pull "key:value" and sigil (+tag #project !priority @assignee) tokens out of
// the query; unknown keys and bare words stay in the text part so nothing
// silently filters to zero results
export function parseSearchQuery(query: string): { text: string; ops: SearchOperators } {
	const ops: SearchOperators = {
		statuses: [],
		priorities: [],
		projectKeys: [],
		labelNames: [],
		assignees: [],
		due: null,
		pinned: null,
		blocked: null,
		hasParent: null,
		subtask: null
	};
	const text: string[] = [];

	for (const raw of query.trim().split(/\s+/)) {
		if (!raw) continue;
		const token = raw.toLowerCase();

		// sigil operators: +label #project !priority @assignee
		if (token.startsWith('+') && token.length > 1) {
			ops.labelNames.push(token.slice(1));
			continue;
		}
		if (token.startsWith('#') && token.length > 1) {
			ops.projectKeys.push(token.slice(1));
			continue;
		}
		if (token.startsWith('@') && token.length > 1) {
			ops.assignees.push(token.slice(1));
			continue;
		}
		if (token.startsWith('!') && token.length > 1) {
			const priority = parsePriority(token.slice(1));
			if (priority !== undefined) {
				ops.priorities.push(priority);
				continue;
			}
		}

		const colon = token.indexOf(':');
		const key = colon > 0 ? token.slice(0, colon) : '';
		const value = colon > 0 ? token.slice(colon + 1) : '';

		if (!value) {
			text.push(raw);
			continue;
		}

		if ((key === 'status' || key === 'is') && STATUS_ALIASES[value] !== undefined) {
			ops.statuses.push(STATUS_ALIASES[value]);
			continue;
		}
		if (key === 'is' && (value === 'blocked' || value === 'unblocked')) {
			ops.blocked = value === 'blocked';
			continue;
		}
		if (key === 'is' && (value === 'pinned' || value === 'unpinned')) {
			ops.pinned = value === 'pinned';
			continue;
		}
		if (key === 'priority' || key === 'p') {
			const priority = parsePriority(value);
			if (priority !== undefined) {
				ops.priorities.push(priority);
				continue;
			}
		}
		if (key === 'project') {
			ops.projectKeys.push(value);
			continue;
		}
		if (key === 'label' || key === 'tag') {
			ops.labelNames.push(value);
			continue;
		}
		if (key === 'assignee') {
			ops.assignees.push(value);
			continue;
		}
		if (key === 'due' && (DUE_VALUES.has(value) || isIsoDate(value))) {
			ops.due = value;
			continue;
		}
		if (key === 'has' && value === 'parent') {
			ops.hasParent = true;
			continue;
		}
		if (key === 'type' && (value === 'subtask' || value === 'toplevel')) {
			ops.subtask = value === 'subtask';
			continue;
		}
		if (key === 'pinned') {
			const parsed = parseBool(value);
			if (parsed !== null) {
				ops.pinned = parsed;
				continue;
			}
		}
		text.push(raw);
	}

	return { text: text.join(' '), ops };
}

export function hasOperators(ops: SearchOperators): boolean {
	return (
		ops.statuses.length > 0 ||
		ops.priorities.length > 0 ||
		ops.projectKeys.length > 0 ||
		ops.labelNames.length > 0 ||
		ops.assignees.length > 0 ||
		ops.due !== null ||
		ops.pinned !== null ||
		ops.blocked !== null ||
		ops.hasParent !== null ||
		ops.subtask !== null
	);
}
