<script lang="ts">
	import { onMount } from 'svelte';
	import {
		findAll as findTemplates,
		remove as removeTemplate,
		createTaskFromTemplate,
		createProjectFromTemplate
	} from '$lib/repositories/template.repository';
	import { findAll as findLabels } from '$lib/repositories/label.repository';
	import { getSettings } from '$lib/stores/settings';
	import { onDbChanged } from '$lib/db/client';
	import { formatMinutes } from '$lib/task/time';
	import { priorityConfig } from '$lib/task/constants';
	import { labelColorMap } from '$lib/types/label';
	import type { TaskTemplate } from '$lib/types/template';
	import type { Label } from '$lib/types/label';
	import { goHomeThenDispatch } from '$lib/palette/utils';
	import { toast } from 'svelte-sonner';
	import { Button } from '$lib/components/ui/button/index.js';
	import { Spinner } from '$lib/components/ui/spinner/index.js';
	import * as DropdownMenu from '$lib/components/ui/dropdown-menu/index.js';
	import * as Empty from '$lib/components/ui/empty/index.js';
	import PriorityIcon from '../../components/task/PriorityIcon.svelte';
	import TemplateDialog from '../../components/TemplateDialog.svelte';
	import Icon from '$lib/components/Icon.svelte';

	let templates = $state<TaskTemplate[]>([]);
	let labels = $state<Label[]>([]);
	let loading = $state(true);
	let error = $state<string | null>(null);
	let dialogOpen = $state(false);
	let editing = $state<TaskTemplate | null>(null);
	let busyKey = $state<string | null>(null);

	let labelMap = $derived(new Map(labels.map((label) => [label.id, label])));

	function templateLabels(template: TaskTemplate): Label[] {
		return template.labelIds
			.map((id) => labelMap.get(id))
			.filter((label): label is Label => label !== undefined);
	}

	async function load(showLoading = true) {
		if (showLoading) loading = true;
		error = null;
		try {
			const [t, l] = await Promise.all([findTemplates(), findLabels()]);
			templates = t;
			labels = l;
		} catch {
			error = 'Failed to load templates';
		} finally {
			loading = false;
		}
	}

	function openNew() {
		editing = null;
		dialogOpen = true;
	}

	function openEdit(template: TaskTemplate) {
		editing = template;
		dialogOpen = true;
	}

	function handleSaved(template: TaskTemplate, updated: boolean) {
		toast.success(
			updated ? `Template "${template.name}" updated` : `Template "${template.name}" created`
		);
		void load(false);
	}

	function handleLabelCreated(label: Label) {
		labels = [...labels, label].sort((a, b) => a.name.localeCompare(b.name));
	}

	function handleLabelUpdated(label: Label) {
		labels = labels.map((item) => (item.id === label.id ? label : item));
	}

	function handleLabelRemoved(id: string) {
		labels = labels.filter((label) => label.id !== id);
	}

	async function handleDelete(template: TaskTemplate) {
		try {
			await removeTemplate(template.id);
			templates = templates.filter((item) => item.id !== template.id);
			toast.success(`Template "${template.name}" deleted`);
		} catch {
			toast.error('Failed to delete template');
		}
	}

	async function useAsTask(template: TaskTemplate) {
		busyKey = `${template.id}:task`;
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
		} catch {
			toast.error('Failed to create task from template');
		} finally {
			busyKey = null;
		}
	}

	async function useAsProject(template: TaskTemplate) {
		busyKey = `${template.id}:project`;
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
		} catch {
			toast.error('Failed to create project from template');
		} finally {
			busyKey = null;
		}
	}

	onMount(() => {
		void load();
		let refreshTimer: ReturnType<typeof setTimeout> | null = null;
		const unlisten = onDbChanged(() => {
			if (refreshTimer) clearTimeout(refreshTimer);
			refreshTimer = setTimeout(() => void load(false), 200);
		});
		const onNew = () => {
			void load(false).then(() => openNew());
		};
		const onEdit = (event: Event) => {
			const id = (event as CustomEvent<string>).detail;
			void load(false).then(() => {
				const template = templates.find((item) => item.id === id);
				if (template) openEdit(template);
			});
		};
		window.addEventListener('new-template', onNew);
		window.addEventListener('edit-template', onEdit);
		return () => {
			if (refreshTimer) clearTimeout(refreshTimer);
			unlisten();
			window.removeEventListener('new-template', onNew);
			window.removeEventListener('edit-template', onEdit);
		};
	});
</script>

<svelte:head>
	<title>Templates | Tack</title>
</svelte:head>

<section class="flex h-full flex-col">
	<header
		class="flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-3 sm:px-6 sm:py-4"
	>
		<div class="min-w-0">
			<div class="flex items-center gap-3">
				<h1 class="text-base font-semibold tracking-tight sm:text-lg">Templates</h1>
				{#if !loading}
					<div class="flex items-center gap-1.5 text-[12px] text-muted-foreground">
						<span class="size-1.5 rounded-full bg-foreground/30"></span>
						<span>{templates.length} {templates.length === 1 ? 'template' : 'templates'}</span>
					</div>
				{/if}
			</div>
			<p class="truncate text-xs text-muted-foreground sm:text-sm">
				Reusable blueprints with subtasks, labels and estimates
			</p>
		</div>
		<div class="flex shrink-0 items-center gap-2">
			<Button size="sm" onclick={openNew}>
				<Icon icon="add" size={15} />
				New template
			</Button>
			<Button variant="ghost" size="sm" href="/">
				<Icon icon="arrow-left" size={16} />
				Back
			</Button>
		</div>
	</header>

	<div class="flex-1 overflow-y-auto px-4 py-4 sm:px-6 sm:py-6">
		<div class="mx-auto flex w-full max-w-3xl flex-col gap-3">
			{#if loading}
				<div class="flex items-center justify-center gap-2 py-20 text-[13px] text-muted-foreground">
					<Spinner class="size-3.5" />
					<span>Loading templates...</span>
				</div>
			{:else if error}
				<div class="flex flex-col items-center gap-3 py-20 text-muted-foreground">
					<Icon icon="alert-triangle" size={20} class="text-muted-foreground/40" />
					<span class="text-[13px]">{error}</span>
					<Button variant="outline" size="sm" onclick={() => void load()}>Retry</Button>
				</div>
			{:else if templates.length === 0}
				<Empty.Root class="border border-dashed border-border/70">
					<Empty.Header>
						<Empty.Media variant="icon">
							<Icon icon="checklist" size={24} />
						</Empty.Media>
						<Empty.Title>No templates yet</Empty.Title>
						<Empty.Description>
							Save a task as a template, or create one with the subtasks, labels and estimate you
							repeat every time.
						</Empty.Description>
					</Empty.Header>
					<Empty.Content>
						<Button size="sm" onclick={openNew}>
							<Icon icon="add" size={15} />
							New template
						</Button>
					</Empty.Content>
				</Empty.Root>
			{:else}
				{#each templates as template (template.id)}
					<article
						class="rounded-lg border border-border/60 bg-card px-4 py-3.5 transition-colors hover:border-border"
					>
						<div class="flex flex-wrap items-start justify-between gap-3">
							<div class="min-w-0 flex-1">
								<div class="flex min-w-0 flex-wrap items-center gap-x-2.5 gap-y-1">
									<Icon icon="checklist" size={15} class="shrink-0 text-muted-foreground" />
									<h2 class="truncate text-[14px] font-medium text-foreground">
										{template.name}
									</h2>
									{#if template.estimateMinutes}
										<span class="flex items-center gap-1 text-[11px] text-muted-foreground/60">
											<Icon icon="stopwatch" size={11} />
											{formatMinutes(template.estimateMinutes)}
										</span>
									{/if}
									{#if template.priority > 0}
										<span class="flex items-center gap-1 text-[11px] text-muted-foreground/60">
											<PriorityIcon priority={template.priority} size={11} />
											{priorityConfig[template.priority].label}
										</span>
									{/if}
								</div>
								{#if template.description}
									<p class="mt-1 line-clamp-2 text-[12px] text-muted-foreground/80">
										{template.description}
									</p>
								{/if}
								{#if templateLabels(template).length > 0}
									<div class="mt-2 flex flex-wrap gap-1">
										{#each templateLabels(template) as label (label.id)}
											<span
												class="flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[11px] font-medium {labelColorMap[
													label.color
												].badge}"
											>
												<span class="size-1.5 rounded-full {labelColorMap[label.color].dot}"></span>
												{label.name}
											</span>
										{/each}
									</div>
								{/if}
							</div>
							<div class="flex shrink-0 items-center gap-1">
								<Button
									variant="outline"
									size="sm"
									class="h-7 gap-1.5 rounded-lg px-2 text-[12px]"
									disabled={busyKey !== null}
									onclick={() => void useAsTask(template)}
								>
									{#if busyKey === `${template.id}:task`}
										<Spinner class="size-3" />
									{:else}
										<Icon icon="compose" size={12} />
									{/if}
									New task
								</Button>
								<Button
									variant="outline"
									size="sm"
									class="h-7 gap-1.5 rounded-lg px-2 text-[12px]"
									disabled={busyKey !== null}
									onclick={() => void useAsProject(template)}
								>
									{#if busyKey === `${template.id}:project`}
										<Spinner class="size-3" />
									{:else}
										<Icon icon="add" size={12} />
									{/if}
									New project
								</Button>
								<DropdownMenu.Root>
									<DropdownMenu.Trigger>
										{#snippet child({ props })}
											<Button
												{...props}
												variant="ghost"
												size="icon-sm"
												class="size-7 text-muted-foreground hover:text-foreground"
												aria-label="Template actions"
											>
												<Icon icon="more" size={16} />
											</Button>
										{/snippet}
									</DropdownMenu.Trigger>
									<DropdownMenu.Content class="w-40" align="end">
										<DropdownMenu.Item onclick={() => openEdit(template)}>
											<Icon icon="pencil" size={15} />
											Edit template
										</DropdownMenu.Item>
										<DropdownMenu.Separator />
										<DropdownMenu.Item
											variant="destructive"
											onclick={() => void handleDelete(template)}
										>
											<Icon icon="trash" size={15} />
											Delete template
										</DropdownMenu.Item>
									</DropdownMenu.Content>
								</DropdownMenu.Root>
							</div>
						</div>

						{#if template.subtasks.length > 0}
							<div class="mt-3 rounded-lg border border-border/50 bg-muted/15 px-3 py-2">
								<div
									class="flex items-center gap-1.5 pb-1 text-[11px] font-medium text-muted-foreground/60"
								>
									<Icon icon="checklist" size={12} />
									<span>Subtasks</span>
									<span>{template.subtasks.length}</span>
								</div>
								<div class="grid gap-0.5 sm:grid-cols-2">
									{#each template.subtasks as subtask (subtask.id)}
										<div class="flex items-center gap-2 py-0.5 text-[12px] text-foreground/80">
											<Icon
												icon="circle-outline"
												size={12}
												class="shrink-0 text-muted-foreground/40"
											/>
											<span class="truncate">{subtask.title}</span>
										</div>
									{/each}
								</div>
							</div>
						{/if}
					</article>
				{/each}
			{/if}
		</div>
	</div>
</section>

<TemplateDialog
	bind:open={dialogOpen}
	template={editing}
	{labels}
	onSaved={handleSaved}
	onLabelCreated={handleLabelCreated}
	onLabelUpdated={handleLabelUpdated}
	onLabelRemoved={handleLabelRemoved}
/>
