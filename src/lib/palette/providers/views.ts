import { goHomeThenDispatch, matches } from '../utils';
import type { PaletteItem, PaletteProvider } from '../types';
import type { SavedView } from '$lib/types/view';
import type { IconName } from '$lib/icons';

const VIEW_LABELS = {
	list: 'List',
	board: 'Board',
	calendar: 'Calendar',
	timeline: 'Timeline'
} as const;

function viewIcon(view: SavedView): IconName {
	switch (view.viewType) {
		case 'list':
			return 'list';
		case 'board':
			return 'kanban';
		case 'calendar':
			return 'calendar';
		case 'timeline':
			return 'timeline';
		default:
			return 'widget';
	}
}

function toItem(view: SavedView): PaletteItem {
	const typeLabel = view.viewType ? VIEW_LABELS[view.viewType] : 'View';
	return {
		id: view.id,
		label: view.name,
		icon: viewIcon(view),
		hint: typeLabel,
		keywords: `view saved ${view.viewType ?? ''} ${view.groupBy ?? ''} ${view.sort ?? ''} ${view.filters.query ?? ''}`,
		run: () => goHomeThenDispatch('apply-view', view)
	};
}

export const viewsProvider: PaletteProvider = {
	id: 'views',
	heading: 'Views',
	search(query, ctx) {
		return ctx.views
			.filter((view) =>
				matches(
					`${view.name} ${view.viewType ?? ''} ${view.groupBy ?? ''} ${view.sort ?? ''} ${view.filters.query ?? ''}`,
					query
				)
			)
			.map(toItem);
	},
	resolve(itemId, ctx) {
		const view = ctx.views.find((v) => v.id === itemId);
		if (!view) return null;
		return toItem(view);
	}
};
