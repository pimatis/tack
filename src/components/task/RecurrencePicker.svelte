<script lang="ts">
	import * as Dialog from '$lib/components/ui/dialog/index.js';
	import { Button } from '$lib/components/ui/button/index.js';
	import { Input } from '$lib/components/ui/input/index.js';
	import { Separator } from '$lib/components/ui/separator/index.js';
	import Icon from '$lib/components/Icon.svelte';
	import {
		parseRecurrence,
		recurrenceLabel,
		serializeRecurrence,
		WEEKDAYS,
		type RecurrenceFrequency
	} from '$lib/task/recurrence';

	type Props = {
		value: string;
		title?: string;
		// due date (yyyy-mm-dd) the schedule anchors to, so a weekly or monthly
		// rule starts on the day the user already picked
		anchorDate?: string | null;
		onSelect: (rule: string) => void;
		onClear: () => void;
	};

	type MonthMode = 'day' | 'last-business' | 'business';

	let { value, title = 'Repeat', anchorDate = null, onSelect, onClear }: Props = $props();
	let open = $state(false);

	let triggerRef = $state<HTMLButtonElement | null>(null);
	let contentWidth = $state<number | null>(null);

	let frequency = $state<RecurrenceFrequency | 'none'>('none');
	let intervalText = $state('1');
	let weekdays = $state<number[]>([1]);
	let monthMode = $state<MonthMode>('day');
	let monthDay = $state(1);
	let businessDayText = $state('1');
	let until = $state('');
	let countText = $state('');

	$effect(() => {
		if (!open) return;
		const measured = triggerRef?.offsetWidth ?? 0;
		const max = window.innerWidth - 32;
		contentWidth = Math.min(Math.max(340, measured), max);
	});

	// seed the picker from the task's current rule, or from its due date
	$effect(() => {
		if (!open) return;
		const anchor = anchorDate ? new Date(anchorDate + 'T00:00:00') : new Date();
		const anchorWeekday = anchor.getDay() === 0 ? 7 : anchor.getDay();
		const anchorMonthDay = anchor.getDate();
		const parsed = parseRecurrence(value);
		if (parsed) {
			frequency = parsed.frequency;
			intervalText = String(parsed.interval ?? 1);
			weekdays = parsed.weekdays?.length ? [...parsed.weekdays] : [anchorWeekday];
			monthDay = parsed.monthDay ?? anchorMonthDay;
			monthMode = parsed.lastBusinessDay
				? 'last-business'
				: parsed.businessDay
					? 'business'
					: 'day';
			businessDayText = String(parsed.businessDay ?? 1);
			until = parsed.until ?? '';
			countText = parsed.count ? String(parsed.count) : '';
			return;
		}
		frequency = 'none';
		intervalText = '1';
		weekdays = [anchorWeekday];
		monthMode = 'day';
		monthDay = anchorMonthDay;
		businessDayText = '1';
		until = '';
		countText = '';
	});

	function clampInt(raw: string, min: number, max: number, fallback: number): number {
		const parsed = Number.parseInt(raw, 10);
		if (!Number.isFinite(parsed)) return fallback;
		return Math.min(Math.max(parsed, min), max);
	}

	const intervalNumber = $derived(clampInt(intervalText, 1, 999, 1));
	const businessDayNumber = $derived(clampInt(businessDayText, 1, 23, 1));
	const countNumber = $derived(
		countText.trim() === '' ? undefined : clampInt(countText, 1, 9999, 1)
	);
	const canConfirm = $derived(
		frequency !== 'none' && (frequency !== 'weekly' || weekdays.length > 0)
	);
	const intervalUnit = $derived.by(() => {
		if (frequency === 'daily') return intervalNumber === 1 ? 'day' : 'days';
		if (frequency === 'weekly') return intervalNumber === 1 ? 'week' : 'weeks';
		if (frequency === 'monthly') return intervalNumber === 1 ? 'month' : 'months';
		return '';
	});

	function toggleWeekday(day: number) {
		if (weekdays.includes(day)) {
			weekdays = weekdays.filter((value) => value !== day);
		} else {
			weekdays = [...weekdays, day].sort((a, b) => a - b);
		}
	}

	function handleConfirm() {
		if (frequency === 'none' || !canConfirm) return;
		onSelect(
			serializeRecurrence({
				frequency,
				interval: intervalNumber,
				weekdays: frequency === 'weekly' ? [...weekdays].sort((a, b) => a - b) : undefined,
				monthDay: frequency === 'monthly' && monthMode === 'day' ? monthDay : undefined,
				lastBusinessDay:
					frequency === 'monthly' && monthMode === 'last-business' ? true : undefined,
				businessDay:
					frequency === 'monthly' && monthMode === 'business' ? businessDayNumber : undefined,
				until: until || undefined,
				count: countNumber
			})
		);
		open = false;
	}

	function handleClear() {
		frequency = 'none';
		onClear();
		open = false;
	}

	const frequencies: { value: RecurrenceFrequency | 'none'; label: string }[] = [
		{ value: 'none', label: 'Never' },
		{ value: 'daily', label: 'Daily' },
		{ value: 'weekly', label: 'Weekly' },
		{ value: 'monthly', label: 'Monthly' }
	];

	const monthModes: { value: MonthMode; label: string }[] = [
		{ value: 'day', label: 'Day of month' },
		{ value: 'last-business', label: 'Last business day' },
		{ value: 'business', label: 'Business day' }
	];

	const chip = 'rounded-md border-border px-2.5 py-1 text-[11px] font-medium transition-colors';
	const activeChip = 'bg-primary/10 text-foreground';
	const idleChip = 'bg-muted/30 text-muted-foreground hover:bg-muted/50 hover:text-foreground';
</script>

<Dialog.Root bind:open>
	<Dialog.Trigger>
		{#snippet child({ props })}
			<Button
				bind:ref={triggerRef}
				{...props}
				variant="outline"
				size="sm"
				class="flex h-8 w-full items-center justify-start gap-1.5 rounded-lg border-border bg-muted/30 px-2.5 text-[12px] font-normal shadow-none transition-colors hover:bg-muted/50"
			>
				<Icon icon="repeat" size={13} class="shrink-0 text-muted-foreground" />
				{#if value}
					<span class="truncate">{recurrenceLabel(value)}</span>
					<span
						role="button"
						tabindex="0"
						class="ml-0.5 text-muted-foreground/50 transition-colors hover:text-foreground"
						onclick={(e) => {
							e.stopPropagation();
							handleClear();
						}}
						onkeydown={(e) => {
							if (e.key === 'Enter' || e.key === ' ') {
								e.preventDefault();
								e.stopPropagation();
								handleClear();
							}
						}}
						aria-label="Clear {title.toLowerCase()}"
					>
						<Icon icon="close" size={11} />
					</span>
				{:else}
					<span>{title}</span>
				{/if}
			</Button>
		{/snippet}
	</Dialog.Trigger>
	<Dialog.Content
		class="max-h-[calc(100vh-2rem)] w-[calc(100vw-2rem)] gap-0 overflow-y-auto p-0"
		style={contentWidth ? `width: ${contentWidth}px` : undefined}
		showCloseButton={false}
	>
		<Dialog.Title class="sr-only">Pick {title.toLowerCase()}</Dialog.Title>

		<div class="flex items-center justify-between px-4 pt-4 pb-3">
			<span class="text-[13px] font-medium text-foreground">{title}</span>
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
		</div>

		<!-- frequency -->
		<div class="flex flex-wrap items-center gap-1.5 px-4 pb-3">
			{#each frequencies as option (option.value)}
				<Button
					variant="outline"
					size="xs"
					class="{chip} {frequency === option.value ? activeChip : idleChip}"
					onclick={() => (frequency = option.value)}
				>
					{option.label}
				</Button>
			{/each}
		</div>

		{#if frequency !== 'none'}
			<Separator />
			<div class="space-y-3 px-4 py-3">
				<div class="flex items-center gap-2">
					<span class="text-[11px] text-muted-foreground/60">Every</span>
					<Input
						type="number"
						min="1"
						max="999"
						bind:value={intervalText}
						aria-label="Repeat interval"
						class="h-8 w-16 rounded-lg border-border bg-muted/30 px-2 text-center text-[12px] text-foreground shadow-none"
					/>
					<span class="text-[11px] text-muted-foreground/60">{intervalUnit}</span>
				</div>

				{#if frequency === 'weekly'}
					<div>
						<div class="flex items-center justify-between gap-2 pb-1.5">
							<span class="text-[11px] text-muted-foreground/60">Days of the week</span>
							<div class="flex items-center gap-1">
								<Button
									variant="ghost"
									size="xs"
									class="h-5 px-1.5 text-[10px] text-muted-foreground/70 hover:text-foreground"
									onclick={() => (weekdays = [1, 2, 3, 4, 5])}
								>
									Weekdays
								</Button>
								<Button
									variant="ghost"
									size="xs"
									class="h-5 px-1.5 text-[10px] text-muted-foreground/70 hover:text-foreground"
									onclick={() => (weekdays = [1, 2, 3, 4, 5, 6, 7])}
								>
									Every day
								</Button>
							</div>
						</div>
						<div class="flex flex-wrap gap-1">
							{#each WEEKDAYS as day (day.value)}
								{@const selected = weekdays.includes(day.value)}
								<Button
									variant="outline"
									size="xs"
									class="size-8 rounded-md border-border p-0 text-[11px] font-medium transition-colors {selected
										? activeChip
										: idleChip}"
									aria-label={day.label}
									aria-pressed={selected}
									onclick={() => toggleWeekday(day.value)}
								>
									{day.label.slice(0, 2)}
								</Button>
							{/each}
						</div>
					</div>
				{:else if frequency === 'monthly'}
					<div>
						<span class="block pb-1.5 text-[11px] text-muted-foreground/60">Monthly rule</span>
						<div class="flex flex-wrap gap-1.5 pb-2.5">
							{#each monthModes as mode (mode.value)}
								<Button
									variant="outline"
									size="xs"
									class="rounded-md border-border px-2 py-1 text-[11px] font-medium transition-colors {monthMode ===
									mode.value
										? activeChip
										: idleChip}"
									onclick={() => (monthMode = mode.value)}
								>
									{mode.label}
								</Button>
							{/each}
						</div>
						{#if monthMode === 'day'}
							<div class="grid grid-cols-7 gap-1">
								{#each Array.from({ length: 31 }, (_, i) => i + 1) as day (day)}
									<Button
										variant="outline"
										size="xs"
										class="h-8 rounded-md border-border p-0 text-[11px] font-medium transition-colors {monthDay ===
										day
											? activeChip
											: idleChip}"
										aria-label={`Day ${day}`}
										onclick={() => (monthDay = day)}
									>
										{day}
									</Button>
								{/each}
							</div>
						{:else if monthMode === 'last-business'}
							<p class="text-[11px] text-muted-foreground/60">
								Runs on the last Monday-Friday of the month.
							</p>
						{:else}
							<div class="flex items-center gap-2">
								<Input
									type="number"
									min="1"
									max="23"
									bind:value={businessDayText}
									aria-label="Business day of the month"
									class="h-8 w-16 rounded-lg border-border bg-muted/30 px-2 text-center text-[12px] text-foreground shadow-none"
								/>
								<span class="text-[11px] text-muted-foreground/60">
									nth business day of the month (Monday-Friday)
								</span>
							</div>
						{/if}
					</div>
				{/if}
			</div>

			<Separator />

			<div class="grid grid-cols-2 gap-2 px-4 py-3">
				<label class="flex flex-col gap-1">
					<span class="text-[11px] text-muted-foreground/60">Until (optional)</span>
					<Input
						type="date"
						bind:value={until}
						aria-label="Repeat until date"
						class="h-8 w-full rounded-lg border-border bg-muted/30 px-2 text-[12px] text-foreground shadow-none"
					/>
				</label>
				<label class="flex flex-col gap-1">
					<span class="text-[11px] text-muted-foreground/60">After (optional)</span>
					<div class="relative">
						<Input
							type="number"
							min="1"
							max="9999"
							placeholder="No limit"
							bind:value={countText}
							aria-label="Repeat count"
							class="h-8 w-full rounded-lg border-border bg-muted/30 pr-10 text-[12px] text-foreground shadow-none placeholder:text-muted-foreground/40"
						/>
						<span
							class="pointer-events-none absolute top-1/2 right-2 -translate-y-1/2 text-[10px] text-muted-foreground/50"
						>
							times
						</span>
					</div>
				</label>
			</div>
		{/if}

		<Separator />

		<div class="flex flex-wrap items-center justify-between gap-2 px-4 py-3">
			<Button
				type="button"
				variant="ghost"
				size="sm"
				onclick={handleClear}
				disabled={!value && frequency === 'none'}
			>
				Clear
			</Button>
			<Button type="button" size="sm" onclick={handleConfirm} disabled={!canConfirm}>
				{frequency === 'none' ? 'Pick a rule' : 'Set repeat'}
			</Button>
		</div>
	</Dialog.Content>
</Dialog.Root>
