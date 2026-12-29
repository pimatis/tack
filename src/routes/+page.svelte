<script lang="ts">
	import { onMount } from 'svelte';
	import TaskHeader from '../components/task/TaskHeader.svelte';
	import BulkActionBar from '../components/task/BulkActionBar.svelte';
	import FilterBar from '../components/task/FilterBar.svelte';
	import TaskStates from '../components/task/TaskStates.svelte';
	import TaskList from '../components/task/TaskList.svelte';
	import { Separator } from '$lib/components/ui/separator/index.js';
	import { TaskPageState } from '$lib/task/taskState.svelte';
	import { statusOrder } from '$lib/task/constants';

	const state = TaskPageState.get();

	onMount(() => state.init());
</script>

<svelte:head>
	<title>Tasks | Tack</title>
</svelte:head>

{#if state.dialogOpen}
	{#await import('../components/task/TaskCreateDialog.svelte') then { default: TaskCreateDialogComponent }}
		<TaskCreateDialogComponent
			bind:open={state.dialogOpen}
			projects={state.projects}
			labels={state.labels}
			initialDueDate={state.createDueDate}
			initialTitle={state.createInitialTitle}
			initialParentId={state.createParentId}
			initial={state.createInitial}
			onCreated={(t) => state.handleCreated(t)}
			onLabelCreated={(l) => state.handleLabelCreated(l)}
			onLabelUpdated={(l) => state.handleLabelUpdated(l)}
			onLabelRemoved={(id) => state.handleLabelRemoved(id)}
		/>
	{/await}
{/if}
{#if state.projectDialogOpen}
	{#await import('../components/ProjectCreateDialog.svelte') then { default: ProjectCreateDialogComponent }}
		<ProjectCreateDialogComponent
			bind:open={state.projectDialogOpen}
			onCreated={(p) => state.handleProjectCreated(p)}
		/>
	{/await}
{/if}
{#if state.projectEditOpen}
	{#await import('../components/ProjectEditDialog.svelte') then { default: ProjectEditDialogComponent }}
		<ProjectEditDialogComponent
			bind:open={state.projectEditOpen}
			project={state.editingProject}
			onUpdated={(p) => state.handleProjectUpdated(p)}
		/>
	{/await}
{/if}
{#if state.editDialogOpen}
	{#await import('../components/task/TaskDetailPanel.svelte') then { default: TaskDetailPanelComponent }}
		<TaskDetailPanelComponent
			bind:open={state.editDialogOpen}
			task={state.editingTask}
			prefix={state.projects.find((project) => project.id === state.editingTask?.projectId)
				?.prefix ?? ''}
			labels={state.labels}
			onUpdated={(t) => state.handleUpdated(t)}
			onLabelCreated={(l) => state.handleLabelCreated(l)}
			onLabelUpdated={(l) => state.handleLabelUpdated(l)}
			onLabelRemoved={(id) => state.handleLabelRemoved(id)}
		/>
	{/await}
{/if}

<section class="flex h-full flex-col px-3 py-3 sm:px-5 sm:py-5 lg:px-8 lg:py-8">
	<TaskHeader
		pinnedFilter={state.pinnedFilter}
		hasFilters={state.hasFilters}
		filteredCount={state.filteredTasks.length}
		totalCount={state.tasks.length}
		bind:viewMode={state.viewMode}
		bind:sort={state.sort}
	/>

	{#if !state.loading && !state.error && state.tasks.length > 0}
		{#if state.hasSelection}
			<BulkActionBar
				selectedCount={state.selectedCount}
				isAllSelected={state.isAllSelected()}
				projects={state.projects}
				labels={state.labels}
				selectedTasks={state.selectedTasks}
				onBulkChangeStatus={(s) => state.bulkChangeStatus(s)}
				onBulkChangePriority={(p) => state.bulkChangePriority(p)}
				onBulkMoveProject={(id) => state.bulkMoveProject(id)}
				onBulkLabel={(id, add) => state.bulkApplyLabel(id, add)}
				onBulkDuplicate={() => state.bulkDuplicateTasks()}
				onBulkDelete={() => state.bulkDeleteTasks()}
				onClearSelection={() => state.clearSelection()}
				onToggleSelectAll={() => state.toggleSelectAll()}
			/>
			<Separator class="mb-4" />
		{:else}
			<FilterBar
				bind:searchQuery={state.searchQuery}
				statusFilters={state.statusFilters}
				projectFilters={state.projectFilters}
				labelFilters={state.labelFilters}
				projects={state.projects}
				labels={state.labels}
				hasFilters={state.hasFilters}
				canSaveView={state.hasViewConfig}
				updatedSinceDays={state.updatedSinceDays}
				onToggleStatusFilter={(s) => state.toggleStatusFilter(s)}
				onToggleProjectFilter={(id) => state.toggleProjectFilter(id)}
				onToggleLabelFilter={(id) => state.toggleLabelFilter(id)}
				onSetUpdatedSince={(d) => (state.updatedSinceDays = d)}
				onClearFilters={() => state.clearFilters()}
				onSaveView={(name) => state.saveCurrentView(name)}
			/>
			<Separator class="mb-4" />
		{/if}
	{/if}

	{#if state.loading || state.error || state.tasks.length === 0 || state.filteredTasks.length === 0}
		<TaskStates
			loading={state.loading}
			error={state.error}
			tasksEmpty={state.tasks.length === 0}
			filteredEmpty={state.tasks.length > 0 && state.filteredTasks.length === 0}
			onRefresh={() => state.refresh()}
			onClearFilters={() => state.clearFilters()}
		/>
	{:else if state.viewMode === 'list'}
		<TaskList
			groups={state.groupedTasks}
			statusOrderList={statusOrder}
			collapsedStatuses={state.collapsedStatuses}
			onToggleCollapse={(s) => state.toggleStatusCollapsed(s)}
			projects={state.projects}
			appSettings={state.appSettings}
			labelMap={state.labelMap}
			selectedIds={state.selectedIds}
			onToggleSelect={(id, shift) => state.toggleSelect(id, shift)}
			onChangePriority={(t, p) => state.changePriority(t, p)}
			onChangeStatus={(t, s) => state.changeStatus(t, s)}
			onEdit={(t) => state.handleEdit(t)}
			onTogglePin={(t) => state.handleTogglePin(t)}
			onDuplicate={(id) => state.duplicateTask(id)}
			onDelete={(id) => state.handleDelete(id)}
			onListDrop={(s, t) => state.handleListDrop(s, t)}
		/>
	{:else if state.viewMode === 'board'}
		{#await import('../components/task/BoardView.svelte') then { default: BoardViewComponent }}
			<svelte:component
				this={BoardViewComponent}
				tasks={state.filteredTasks}
				groups={state.groupedTasks}
				statusOrderList={statusOrder}
				projects={state.projects}
				appSettings={state.appSettings}
				labelMap={state.labelMap}
				selectedIds={state.selectedIds}
				bind:groupBy={state.boardGroupBy}
				bind:dialogOpen={state.dialogOpen}
				onEdit={(t) => state.handleEdit(t)}
				onChangeStatus={(t, s) => state.changeStatus(t, s)}
				onChangePriority={(t, p) => state.changePriority(t, p)}
				onTogglePin={(t) => state.handleTogglePin(t)}
				onDuplicate={(id) => state.duplicateTask(id)}
				onDelete={(id) => state.handleDelete(id)}
				onBoardDrop={(s, t) => state.handleBoardDrop(s, t)}
				onFieldDrop={(s, k) => state.handleBoardFieldDrop(s, k)}
			/>
		{/await}
	{:else if state.viewMode === 'calendar'}
		{#await import('../components/task/CalendarView.svelte') then { default: CalendarViewComponent }}
			<svelte:component
				this={CalendarViewComponent}
				tasks={state.filteredTasks}
				projects={state.projects}
				appSettings={state.appSettings}
				labelMap={state.labelMap}
				onEdit={(t) => state.handleEdit(t)}
				onChangeStatus={(t, s) => state.changeStatus(t, s)}
				onChangePriority={(t, p) => state.changePriority(t, p)}
				onTogglePin={(t) => state.handleTogglePin(t)}
				onDuplicate={(id) => state.duplicateTask(id)}
				onDelete={(id) => state.handleDelete(id)}
				onAddTask={(d) => {
					state.createDueDate = d;
					state.dialogOpen = true;
				}}
			/>
		{/await}
	{:else if state.viewMode === 'timeline'}
		{#await import('../components/task/TimelineView.svelte') then { default: TimelineViewComponent }}
			<svelte:component
				this={TimelineViewComponent}
				tasks={state.filteredTasks}
				projects={state.projects}
				appSettings={state.appSettings}
				labelMap={state.labelMap}
				onEdit={(t) => state.handleEdit(t)}
			/>
		{/await}
	{/if}
</section>
