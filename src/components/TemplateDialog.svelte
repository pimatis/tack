<script lang="ts">
	import { create, update } from '$lib/repositories/template.repository';
	import type { TaskTemplate } from '$lib/types/template';
	import type { Label } from '$lib/types/label';
	import type { TaskPriority } from '$lib/types/task';
	import { getSettings } from '$lib/stores/settings';
	import { formatMinutes, parseEstimate } from '$lib/task/time';
	import { Button } from '$lib/components/ui/button/index.js';
	import * as Dialog from '$lib/components/ui/dialog/index.js';
	import { Input } from '$lib/components/ui/input/index.js';
	import * as Select from '$lib/components/ui/select/index.js';
	import { Textarea } from '$lib/components/ui/textarea/index.js';
	import { Separator } from '$lib/components/ui/separator/index.js';
	import PriorityIcon from './task/PriorityIcon.svelte';
	import LabelSelector from './task/LabelSelector.svelte';
	import Icon from '$lib/components/Icon.svelte';

	type Props = {
		open?: boolean;
		template?: TaskTemplate | null;
		labels: Label[];
		onSaved?: (template: TaskTemplate, updated: boolean) => void;
		onLabelCreated?: (label: Label) => void;
		onLabelUpdated?: (label: Label) => void;
		onLabelRemoved?: (id: string) => void;
	};

	let {
		open = $bindable(false),
		template = null,
		labels,
		onSaved,
		onLabelCreated,
		onLabelUpdated,
		onLabelRemoved
	}: Props = $props();

	const priorityLabels: Record<string, string> = {
		'0': 'No priority',
		'1': 'Urgent',
		'2': 'High',
		'3': 'Medium',
		'4': 'Low'
	};

	let name = $state('');
	let description = $state('');
	let priority = $state('0');
	let estimateText = $state('');
	let subtaskTitles = $state<string[]>([]);
	let newSubtaskTitle = $state('');
	let selectedLabelIds = $state<string[]>([]);
	let error = $state<string | null>(null);
	let submitting = $state(false);
	let nameRef = $state<HTMLInputElement | null>(null);

	$effect(() => {
		if (!open) return;
		if (template) {
			name = template.name;
			description = template.description ?? '';
			priority = String(template.priority);
			estimateText = formatMinutes(template.estimateMinutes);
			subtaskTitles = template.subtasks.map((subtask) => subtask.title);
			selectedLabelIds = [...template.labelIds];
		} else {
			name = '';
			description = '';
			priority = String(getSettings().defaultPriority);
			estimateText = '';
			subtaskTitles = [];
			selectedLabelIds = [];
		}
		newSubtaskTitle = '';
		error = null;
		requestAnimationFrame(() => nameRef?.focus());
	});

	function addSubtask() {
		const title = newSubtaskTitle.trim();
		if (!title) return;
		subtaskTitles = [...subtaskTitles, title];
		newSubtaskTitle = '';
	}

	function removeSubtask(index: number) {
		subtaskTitles = subtaskTitles.filter((_, i) => i !== index);
	}

	async function handleSubmit(event: SubmitEvent) {
		event.preventDefault();
		const trimmedName = name.trim();
		if (!trimmedName) {
			error = 'Template name is required';
			return;
		}
		if (estimateText.trim() && parseEstimate(estimateText) === null) {
			error = 'Invalid estimate (try 90m, 2h or 1h30m)';
			return;
		}

		submitting = true;
		error = null;
		try {
			const input = {
				name: trimmedName,
				description: description.trim() || null,
				priority: Number(priority) as TaskPriority,
				estimateMinutes: parseEstimate(estimateText),
				subtasks: subtaskTitles,
				labelIds: selectedLabelIds
			};
			if (template) {
				const updated = await update(template.id, input);
				if (updated) onSaved?.(updated, true);
			} else {
				const created = await create(input);
				onSaved?.(created, false);
			}
			open = false;
		} catch (err) {
			error = err instanceof Error ? err.message : 'Failed to save template';
		} finally {
			submitting = false;
		}
	}
</script>

<Dialog.Root bind:open>
	<Dialog.Content class="w-[calc(100vw-2rem)] max-w-lg gap-0 p-0" showCloseButton={false}>
		<Dialog.Title class="sr-only">{template ? 'Edit template' : 'New template'}</Dialog.Title>
		<form onsubmit={handleSubmit} class="flex flex-col">
			<header
				class="flex items-center justify-between gap-2 border-b border-border/60 px-4 py-3 sm:px-5"
			>
				<div class="flex min-w-0 items-center gap-2">
					<Icon icon="checklist" size={15} class="shrink-0 text-muted-foreground" />
					<span class="truncate text-[12px] text-muted-foreground">
						{template ? 'Edit template' : 'New template'}
					</span>
				</div>
				<Dialog.Close>
					{#snippet child({ props })}
						<Button
							{...props}
							variant="ghost"
							size="icon-sm"
							class="text-muted-foreground hover:text-foreground"
						>
							<Icon icon="close" size={16} />
						</Button>
					{/snippet}
				</Dialog.Close>
			</header>

			<div class="flex flex-col gap-4 px-4 py-4 sm:px-5">
				<Input
					bind:ref={nameRef}
					bind:value={name}
					placeholder="Template name"
					class="h-auto px-3 py-2 text-[18px] font-semibold placeholder:text-muted-foreground/40"
				/>

				<section>
					<div class="pb-1">
						<span class="text-[11px] font-medium text-muted-foreground/60">Description</span>
					</div>
					<Textarea
						bind:value={description}
						placeholder="What is this blueprint for?"
						rows={2}
						class="min-h-0 text-[13px] placeholder:text-muted-foreground/50"
					/>
				</section>

				<div class="flex flex-wrap gap-1.5">
					<Select.Root type="single" bind:value={priority as never}>
						<Select.Trigger
							size="sm"
							class="gap-1.5 rounded-lg border-border bg-muted/30 px-2.5 text-[12px] font-normal shadow-none hover:bg-muted/50"
						>
							{#if priority !== '0'}
								<PriorityIcon priority={Number(priority)} size={13} />
							{/if}
							{priorityLabels[priority]}
						</Select.Trigger>
						<Select.Content>
							{#each Object.entries(priorityLabels) as [value, label] (value)}
								<Select.Item {value} {label}>
									<PriorityIcon priority={Number(value)} size={14} />
									<span>{label}</span>
								</Select.Item>
							{/each}
						</Select.Content>
					</Select.Root>

					<div class="relative min-w-[12rem] flex-1">
						<Icon
							icon="stopwatch"
							size={13}
							class="pointer-events-none absolute top-1/2 left-2.5 -translate-y-1/2 text-muted-foreground/50"
						/>
						<Input
							bind:value={estimateText}
							placeholder="Estimate (90m, 2h, 1h30m)"
							class="h-8 w-full rounded-lg border-input bg-transparent pr-3 pl-8 text-[12px] text-foreground outline-none placeholder:text-muted-foreground/50 dark:bg-input/30"
						/>
					</div>
				</div>

				<LabelSelector
					bind:selectedIds={selectedLabelIds}
					{labels}
					onCreated={onLabelCreated}
					onUpdated={onLabelUpdated}
					onRemoved={onLabelRemoved}
				/>

				<section class="pt-1">
					<div
						class="flex items-center gap-1.5 pb-2 text-[11px] font-medium text-muted-foreground/60"
					>
						<Icon icon="checklist" size={12} />
						<span>Subtasks</span>
						{#if subtaskTitles.length > 0}
							<span>{subtaskTitles.length}</span>
						{/if}
					</div>
					{#if subtaskTitles.length > 0}
						<div class="flex flex-col gap-0.5">
							{#each subtaskTitles as subtaskTitle, i (i)}
								<div
									class="group/subtask flex items-center gap-2 rounded-md py-1 pr-1 transition-colors hover:bg-muted/30"
								>
									<Icon icon="circle-outline" size={14} class="shrink-0 text-muted-foreground/40" />
									<span class="min-w-0 flex-1 truncate text-[13px] text-foreground/90">
										{subtaskTitle}
									</span>
									<Button
										variant="ghost"
										size="icon-xs"
										class="flex size-5 shrink-0 items-center justify-center rounded text-muted-foreground/30 opacity-0 transition-all group-hover/subtask:opacity-100 hover:text-destructive"
										onclick={() => removeSubtask(i)}
										aria-label="Remove subtask"
									>
										<Icon icon="close" size={12} />
									</Button>
								</div>
							{/each}
						</div>
					{/if}
					<div class="flex items-center gap-2 pt-1">
						<Icon icon="add" size={14} class="text-muted-foreground/30" />
						<Input
							bind:value={newSubtaskTitle}
							placeholder="Add a subtask..."
							onkeydown={(e) => {
								if (e.key === 'Enter') {
									e.preventDefault();
									addSubtask();
								}
							}}
							class="h-8 flex-1 text-[13px] placeholder:text-muted-foreground/40"
						/>
						{#if newSubtaskTitle.trim()}
							<Button variant="ghost" size="sm" class="h-6 px-2 text-[11px]" onclick={addSubtask}>
								Add
							</Button>
						{/if}
					</div>
				</section>

				{#if error}
					<p class="text-[12px] text-destructive" role="alert">{error}</p>
				{/if}
			</div>

			<Separator />

			<footer class="flex items-center justify-end gap-2 px-4 py-3 sm:px-5">
				<Button type="button" variant="ghost" size="sm" onclick={() => (open = false)}>
					Cancel
				</Button>
				<Button type="submit" size="sm" disabled={submitting || !name.trim()}>
					{submitting ? 'Saving...' : template ? 'Save changes' : 'Create template'}
				</Button>
			</footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
