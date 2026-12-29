import { getDb } from '$lib/db/client';
import { newId } from '$lib/utils';
import {
	VIEW_GROUP_BYS,
	VIEW_SORTS,
	VIEW_TYPES,
	type SavedView,
	type ViewFilters,
	type ViewGroupBy,
	type ViewSort,
	type ViewType
} from '$lib/types/view';

type ViewRow = {
	id: string;
	name: string;
	filters: string;
	view_type: string | null;
	group_by: string | null;
	sort: string | null;
	sort_order: number;
	created_at: string;
};

function parseEnum<T extends string>(value: string | null, allowed: T[]): T | null {
	if (value && allowed.includes(value as T)) return value as T;
	return null;
}

function toView(row: ViewRow): SavedView {
	let filters: ViewFilters = {};
	try {
		filters = JSON.parse(row.filters) as ViewFilters;
	} catch {
		// corrupt row: treat as empty filter set instead of dropping the view
	}
	return {
		id: row.id,
		name: row.name,
		filters,
		viewType: parseEnum(row.view_type, VIEW_TYPES),
		groupBy: parseEnum(row.group_by, VIEW_GROUP_BYS),
		sort: parseEnum(row.sort, VIEW_SORTS),
		sortOrder: row.sort_order,
		createdAt: row.created_at
	};
}

export async function findAll(): Promise<SavedView[]> {
	try {
		const db = await getDb();
		const rows = await db.select<ViewRow[]>(
			'SELECT id, name, filters, view_type, group_by, sort, sort_order, created_at FROM saved_views ORDER BY sort_order, created_at'
		);
		return rows.map(toView);
	} catch (error) {
		throw new Error('Failed to load saved views', { cause: error });
	}
}

export type ViewSettings = {
	viewType?: ViewType | null;
	groupBy?: ViewGroupBy | null;
	sort?: ViewSort | null;
};

export async function create(
	name: string,
	filters: ViewFilters,
	settings: ViewSettings = {}
): Promise<SavedView> {
	try {
		const db = await getDb();
		const view: SavedView = {
			id: newId(),
			name,
			filters,
			viewType: settings.viewType ?? null,
			groupBy: settings.groupBy ?? null,
			sort: settings.sort ?? null,
			sortOrder: 0,
			createdAt: new Date().toISOString()
		};
		await db.execute(
			`INSERT INTO saved_views (id, name, filters, view_type, group_by, sort, sort_order, created_at)
			 VALUES ($1, $2, $3, $4, $5, $6, (SELECT COALESCE(MAX(sort_order), -1) + 1 FROM saved_views), $7)`,
			[
				view.id,
				view.name,
				JSON.stringify(filters),
				view.viewType,
				view.groupBy,
				view.sort,
				view.createdAt
			]
		);
		return view;
	} catch (error) {
		throw new Error('Failed to save view', { cause: error });
	}
}

export async function remove(id: string): Promise<void> {
	try {
		const db = await getDb();
		await db.execute('DELETE FROM saved_views WHERE id = $1', [id]);
	} catch (error) {
		throw new Error('Failed to delete view', { cause: error });
	}
}

export async function rename(id: string, name: string): Promise<void> {
	const trimmed = name.trim();
	if (!trimmed) return;
	try {
		const db = await getDb();
		await db.execute('UPDATE saved_views SET name = $1 WHERE id = $2', [trimmed, id]);
	} catch (error) {
		throw new Error('Failed to rename view', { cause: error });
	}
}

export async function reorder(orderedIds: string[]): Promise<void> {
	try {
		const db = await getDb();
		for (let i = 0; i < orderedIds.length; i++) {
			await db.execute('UPDATE saved_views SET sort_order = $1 WHERE id = $2', [i, orderedIds[i]]);
		}
	} catch (error) {
		throw new Error('Failed to reorder views', { cause: error });
	}
}
