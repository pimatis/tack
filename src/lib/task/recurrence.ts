// recurring task schedules. the rule stays one short string so the app, the
// cli and the live server read the same column without separate storage:
//   daily[:<interval>]
//   weekly[:<interval>]:<iso weekdays 1-7, comma separated or range>
//   monthly[:<interval>]:<day 1-31 | last-business | business:<1-23>>
// optional end conditions append as ;until=YYYY-MM-DD and ;count=N
// legacy daily / weekly:<day> / monthly:<day> stay valid.

export type RecurrenceFrequency = 'daily' | 'weekly' | 'monthly';

export type RecurrenceRule = {
	frequency: RecurrenceFrequency;
	// repeat every N days / weeks / months; 1 when omitted
	interval?: number;
	// iso weekdays, monday = 1 ... sunday = 7 (weekly rules)
	weekdays?: number[];
	// day of the month, 1..31; clamped to the month's last day
	monthDay?: number;
	// last monday-friday of the month
	lastBusinessDay?: boolean;
	// nth monday-friday of the month, 1..23; clamped to the last business day
	businessDay?: number;
	// stop spawning occurrences after this date (inclusive)
	until?: string;
	// total occurrences in the series, including the first
	count?: number;
};

export const WEEKDAYS = [
	{ value: 1, label: 'Monday' },
	{ value: 2, label: 'Tuesday' },
	{ value: 3, label: 'Wednesday' },
	{ value: 4, label: 'Thursday' },
	{ value: 5, label: 'Friday' },
	{ value: 6, label: 'Saturday' },
	{ value: 7, label: 'Sunday' }
] as const;

const DAY_MS = 24 * 60 * 60 * 1000;
const MAX_INTERVAL = 999;
const MAX_COUNT = 9999;
const MAX_BUSINESS_DAY = 23;

const WEEKDAY_NAMES: Record<string, number> = {
	mon: 1,
	monday: 1,
	tue: 2,
	tues: 2,
	tuesday: 2,
	wed: 3,
	wednesday: 3,
	thu: 4,
	thur: 4,
	thurs: 4,
	thursday: 4,
	fri: 5,
	friday: 5,
	sat: 6,
	saturday: 6,
	sun: 7,
	sunday: 7
};

export function parseRecurrence(rule: string | null | undefined): RecurrenceRule | null {
	if (!rule) return null;
	const trimmed = rule.trim().toLowerCase();
	if (!trimmed) return null;
	const [schedule, ...params] = trimmed.split(';');
	const base = schedule.trim();
	if (!base) return null;

	let parsed: RecurrenceRule | null = null;
	const parts = base.split(':');
	const kind = parts[0];

	if (kind === 'daily') {
		if (parts.length === 1) parsed = { frequency: 'daily' };
		else if (parts.length === 2) {
			const interval = parseInterval(parts[1]);
			if (interval) parsed = { frequency: 'daily', interval };
		}
	} else if (kind === 'weekly') {
		if (parts.length === 2) {
			const weekdays = parseWeekdays(parts[1]);
			if (weekdays) parsed = { frequency: 'weekly', weekdays };
		} else if (parts.length === 3) {
			const interval = parseInterval(parts[1]);
			const weekdays = parseWeekdays(parts[2]);
			if (interval && weekdays) parsed = { frequency: 'weekly', interval, weekdays };
		}
	} else if (kind === 'monthly') {
		if (parts.length === 2) {
			if (parts[1] === 'last-business') {
				parsed = { frequency: 'monthly', lastBusinessDay: true };
			} else {
				const day = parseMonthDay(parts[1]);
				if (day) parsed = { frequency: 'monthly', monthDay: day };
			}
		} else if (parts.length === 3) {
			if (parts[1] === 'business') {
				const businessDay = parseBusinessDay(parts[2]);
				if (businessDay) parsed = { frequency: 'monthly', businessDay };
			} else {
				const interval = parseInterval(parts[1]);
				if (interval) {
					if (parts[2] === 'last-business') {
						parsed = { frequency: 'monthly', interval, lastBusinessDay: true };
					} else {
						const day = parseMonthDay(parts[2]);
						if (day) parsed = { frequency: 'monthly', interval, monthDay: day };
					}
				}
			}
		} else if (parts.length === 4 && parts[2] === 'business') {
			const interval = parseInterval(parts[1]);
			const businessDay = parseBusinessDay(parts[3]);
			if (interval && businessDay) {
				parsed = { frequency: 'monthly', interval, businessDay };
			}
		}
	}

	if (!parsed) return null;

	for (const rawParam of params) {
		const param = rawParam.trim();
		if (!param) continue;
		const eq = param.indexOf('=');
		if (eq <= 0) return null;
		const key = param.slice(0, eq).trim();
		const value = param.slice(eq + 1).trim();
		if (key === 'until') {
			if (!isValidIsoDate(value)) return null;
			parsed.until = value;
		} else if (key === 'count') {
			if (!/^\d+$/.test(value)) return null;
			const count = Number(value);
			if (count < 1 || count > MAX_COUNT) return null;
			parsed.count = count;
		} else {
			return null;
		}
	}

	return parsed;
}

export function serializeRecurrence(rule: RecurrenceRule): string {
	const interval = rule.interval && rule.interval > 1 ? Math.min(rule.interval, MAX_INTERVAL) : 1;
	let base: string;

	if (rule.frequency === 'daily') {
		base = interval === 1 ? 'daily' : `daily:${interval}`;
	} else if (rule.frequency === 'weekly') {
		const days = uniqueSorted(rule.weekdays?.length ? rule.weekdays : [1]).filter(
			(day) => day >= 1 && day <= 7
		);
		const dayList = (days.length ? days : [1]).join(',');
		base = interval === 1 ? `weekly:${dayList}` : `weekly:${interval}:${dayList}`;
	} else {
		let target: string;
		if (rule.lastBusinessDay) target = 'last-business';
		else if (rule.businessDay) target = `business:${rule.businessDay}`;
		else target = String(rule.monthDay ?? 1);
		base = interval === 1 ? `monthly:${target}` : `monthly:${interval}:${target}`;
	}

	if (rule.until) base += `;until=${rule.until}`;
	if (rule.count) base += `;count=${rule.count}`;
	return base;
}

// human label shared by the task row, the detail panel and the picker
export function recurrenceLabel(rule: string | null | undefined): string | null {
	const parsed = parseRecurrence(rule);
	if (!parsed) return null;
	const interval = parsed.interval && parsed.interval > 1 ? parsed.interval : 1;
	let label: string;

	if (parsed.frequency === 'daily') {
		label = interval === 1 ? 'Every day' : `Every ${interval} days`;
	} else if (parsed.frequency === 'weekly') {
		const days = uniqueSorted(parsed.weekdays ?? []);
		const isWeekdays = days.length === 5 && days.every((day, i) => day === i + 1);
		const dayLabel = isWeekdays ? 'weekdays' : days.map((day) => weekdayName(day)).join(', ');
		label =
			interval === 1
				? isWeekdays
					? 'Every weekday'
					: `Every ${dayLabel}`
				: `Every ${interval} weeks on ${dayLabel}`;
	} else {
		const prefix = interval === 1 ? 'Every month' : `Every ${interval} months`;
		if (parsed.lastBusinessDay) label = `${prefix} on the last business day`;
		else if (parsed.businessDay) {
			label = `${prefix} on the ${ordinal(parsed.businessDay)} business day`;
		} else {
			label = `${prefix} on the ${ordinal(parsed.monthDay ?? 1)}`;
		}
	}

	if (parsed.until) label += ` · until ${parsed.until}`;
	if (parsed.count) label += ` · ${parsed.count} times`;
	return label;
}

function weekdayName(day: number): string {
	return WEEKDAYS.find((entry) => entry.value === day)?.label ?? 'week';
}

function parseInterval(value: string): number | null {
	if (!/^\d+$/.test(value)) return null;
	const interval = Number(value);
	return interval >= 1 && interval <= MAX_INTERVAL ? interval : null;
}

function parseMonthDay(value: string): number | null {
	if (!/^\d{1,2}$/.test(value)) return null;
	const day = Number(value);
	return day >= 1 && day <= 31 ? day : null;
}

function parseBusinessDay(value: string): number | null {
	if (!/^\d{1,2}$/.test(value)) return null;
	const day = Number(value);
	return day >= 1 && day <= MAX_BUSINESS_DAY ? day : null;
}

function parseWeekdayWord(value: string): number | null {
	const word = value.trim();
	if (WEEKDAY_NAMES[word]) return WEEKDAY_NAMES[word];
	if (/^[1-7]$/.test(word)) return Number(word);
	return null;
}

// accepts 1,3,5 ; mon,wed,fri ; 1-5 ; mon-fri
function parseWeekdays(value: string): number[] | null {
	const days: number[] = [];
	for (const rawPart of value.split(',')) {
		const part = rawPart.trim();
		if (!part) return null;
		const rangeSep = part.includes('–') ? '–' : '-';
		if (part.includes(rangeSep)) {
			const [startRaw, endRaw, extra] = part.split(rangeSep);
			if (!startRaw || !endRaw || extra !== undefined) return null;
			const start = parseWeekdayWord(startRaw);
			const end = parseWeekdayWord(endRaw);
			if (!start || !end) return null;
			if (start <= end) {
				for (let day = start; day <= end; day++) days.push(day);
			} else {
				for (let day = start; day <= 7; day++) days.push(day);
				for (let day = 1; day <= end; day++) days.push(day);
			}
		} else {
			const day = parseWeekdayWord(part);
			if (!day) return null;
			days.push(day);
		}
	}
	const unique = uniqueSorted(days);
	return unique.length ? unique : null;
}

function uniqueSorted(values: number[]): number[] {
	return [...new Set(values)].sort((a, b) => a - b);
}

function isValidIsoDate(value: string): boolean {
	if (!/^\d{4}-\d{2}-\d{2}$/.test(value)) return false;
	const date = parseIsoDate(value);
	return isoDate(date) === value;
}

function ordinal(n: number): string {
	const mod100 = n % 100;
	if (mod100 >= 11 && mod100 <= 13) return `${n}th`;
	switch (n % 10) {
		case 1:
			return `${n}st`;
		case 2:
			return `${n}nd`;
		case 3:
			return `${n}rd`;
		default:
			return `${n}th`;
	}
}

export function todayIso(): string {
	return isoDate(new Date());
}

// the next date the rule fires after the task's due date; a stale occurrence
// starts counting from today so the series never lands in the past
export function nextOccurrence(
	rule: string | null | undefined,
	dueDate: string | null | undefined,
	today = todayIso()
): { dueDate: string; deltaDays: number } | null {
	const parsed = parseRecurrence(rule);
	if (!parsed) return null;
	const interval = parsed.interval && parsed.interval > 1 ? parsed.interval : 1;

	const due = dueDate ? parseIsoDate(dueDate) : null;
	const todayDate = parseIsoDate(today);
	const base = due && due.getTime() > todayDate.getTime() ? due : todayDate;
	let next: Date;

	if (parsed.frequency === 'daily') {
		next = addDays(base, interval);
	} else if (parsed.frequency === 'weekly') {
		const days = uniqueSorted(parsed.weekdays ?? []);
		if (!days.length) return null;
		const monday = addDays(base, -(isoWeekday(base) - 1));
		let candidate: Date | null = null;
		for (const day of days) {
			const date = addDays(monday, day - 1);
			if (date.getTime() > base.getTime()) {
				candidate = date;
				break;
			}
		}
		if (!candidate) {
			const nextMonday = addDays(monday, interval * 7);
			candidate = addDays(nextMonday, days[0] - 1);
		}
		next = candidate;
	} else {
		const totalMonths = base.getFullYear() * 12 + base.getMonth() + interval;
		const year = Math.floor(totalMonths / 12);
		const month = ((totalMonths % 12) + 12) % 12;
		if (parsed.lastBusinessDay) {
			next = lastBusinessDayOfMonth(year, month);
		} else if (parsed.businessDay) {
			next = businessDayOfMonth(year, month, parsed.businessDay);
		} else {
			const last = daysInMonth(new Date(year, month, 1));
			next = new Date(year, month, Math.min(parsed.monthDay ?? 1, last));
		}
	}

	if (parsed.until && next.getTime() > parseIsoDate(parsed.until).getTime()) return null;

	const previous = due ?? todayDate;
	return {
		dueDate: isoDate(next),
		deltaDays: Math.round((next.getTime() - previous.getTime()) / DAY_MS)
	};
}

function lastBusinessDayOfMonth(year: number, month: number): Date {
	let date = new Date(year, month + 1, 0);
	while (date.getDay() === 0 || date.getDay() === 6) date = addDays(date, -1);
	return date;
}

function businessDayOfMonth(year: number, month: number, nth: number): Date {
	const last = daysInMonth(new Date(year, month, 1));
	let count = 0;
	let lastWeekday: Date | null = null;
	for (let day = 1; day <= last; day++) {
		const date = new Date(year, month, day);
		if (date.getDay() === 0 || date.getDay() === 6) continue;
		lastWeekday = date;
		count++;
		if (count === nth) return date;
	}
	return lastWeekday ?? new Date(year, month, last);
}

export function addDaysIso(value: string, days: number): string {
	return isoDate(addDays(parseIsoDate(value), days));
}

// reminders are utc instants, so the shift keeps the clock time and moves the
// calendar day with the occurrence
export function addDaysTimestamp(iso: string, days: number): string {
	const date = new Date(iso);
	if (Number.isNaN(date.getTime())) return iso;
	date.setDate(date.getDate() + days);
	return date.toISOString();
}

// due dates are plain calendar days; parse them in local time so a date never
// drifts a day across timezones
export function parseIsoDate(value: string): Date {
	const [year, month, day] = value.split('-').map(Number);
	return new Date(year, month - 1, day);
}

export function isoDate(date: Date): string {
	const month = String(date.getMonth() + 1).padStart(2, '0');
	const day = String(date.getDate()).padStart(2, '0');
	return `${date.getFullYear()}-${month}-${day}`;
}

function addDays(date: Date, days: number): Date {
	const next = new Date(date);
	next.setDate(next.getDate() + days);
	return next;
}

function isoWeekday(date: Date): number {
	return date.getDay() === 0 ? 7 : date.getDay();
}

function daysInMonth(date: Date): number {
	return new Date(date.getFullYear(), date.getMonth() + 1, 0).getDate();
}
