import type { TaskStatus } from './task';

export type ViewType = 'list' | 'board' | 'calendar' | 'timeline';
export type ViewGroupBy = 'status' | 'assignee' | 'priority' | 'label';
export type ViewSort =
	| 'manual'
	| 'updated-desc'
	| 'updated-asc'
	| 'created-desc'
	| 'created-asc'
	| 'priority-asc'
	| 'priority-desc'
	| 'due-asc'
	| 'due-desc'
	| 'title-asc'
	| 'title-desc';

export const VIEW_TYPES: ViewType[] = ['list', 'board', 'calendar', 'timeline'];
export const VIEW_GROUP_BYS: ViewGroupBy[] = ['status', 'assignee', 'priority', 'label'];
export const VIEW_SORTS: ViewSort[] = [
	'manual',
	'updated-desc',
	'updated-asc',
	'created-desc',
	'created-asc',
	'priority-asc',
	'priority-desc',
	'due-asc',
	'due-desc',
	'title-asc',
	'title-desc'
];

// the filter snapshot a saved view restores; projectIds may contain '' for
// tasks with no project. query is the raw search bar text (including search
// operators) when the view was saved with a search active
export type ViewFilters = {
	statuses?: TaskStatus[];
	projectIds?: string[];
	labelIds?: string[];
	priority?: number | null;
	pinned?: boolean;
	due?: 'today' | 'upcoming' | 'overdue' | null;
	updatedSinceDays?: number | null;
	query?: string;
};

export type SavedView = {
	id: string;
	name: string;
	filters: ViewFilters;
	// null on views saved before full saved views: applying those keeps the
	// current view type, grouping and sort while restoring the filters
	viewType: ViewType | null;
	groupBy: ViewGroupBy | null;
	sort: ViewSort | null;
	sortOrder: number;
	createdAt: string;
};
