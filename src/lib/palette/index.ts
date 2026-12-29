import type { PaletteProvider } from './types';
import { recentProvider } from './providers/recent';
import { actionsProvider } from './providers/actions';
import { templatesProvider } from './providers/templates';
import { tasksProvider } from './providers/tasks';
import { trashProvider } from './providers/trash';
import { projectsProvider } from './providers/projects';
import { labelsProvider } from './providers/labels';
import { filtersProvider } from './providers/filters';
import { viewsProvider } from './providers/views';
import { themesProvider } from './providers/themes';
import { navigationProvider } from './providers/navigation';

// display order in the palette follows this array
export const paletteProviders: PaletteProvider[] = [
	recentProvider,
	actionsProvider,
	templatesProvider,
	tasksProvider,
	trashProvider,
	projectsProvider,
	labelsProvider,
	viewsProvider,
	filtersProvider,
	themesProvider,
	navigationProvider
];

export type { PaletteContext, PaletteItem, PaletteProvider } from './types';
