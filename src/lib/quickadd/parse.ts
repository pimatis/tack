import { isoDate, parseRecurrence, serializeRecurrence } from '$lib/task/recurrence';
import langs from './langs.json';

// natural language quick-add parser, mirrored by the cli port in
// src-tauri/cli/src/quickadd.rs; both sides read the shared vocabulary in
// ./langs.json so a new language is a data change, not a code change.
// every language is active at once - users can mix ("yarın at 5pm").
// recognized tokens:
//   #key                       project (prefix or name, case-insensitive)
//   +name                      label (existing label name)
//   @name                      template (name or hyphenated name, case-insensitive)
//   !urgent !high ... !p0..p4  priority (localized words in langs.json)
//   !pin !pinned               pin the task
//   ~90m ~2h ~1h30m ~90        estimate in minutes
//   today tomorrow YYYY-MM-DD <weekday>   due date; weekdays resolve to the
//                              next occurrence strictly after today
//   <next> <weekday|week|month>  due date pushed one step further (gelecek)
//   <in> <N><unit|d|w|m>       due date N units out ("in 3 days", "in 3d")
//   <on|by|due> <date>         due date
//   <end|until> <date>         end date; with a recurrence rule it becomes the
//                              rule's end date ("until" / "kadar")
//   <date> <end>               same, for suffix forms like "2026-12-31'e kadar"
//   HH:MM, 3pm, 3:45pm, 18h30, <at> <time>   reminder; lands on the due date
//                              when one was given, else today (or tomorrow
//                              once the time has already passed)
//   daily weekly monthly weekly:N monthly:N   recurrence rule (storage format)
//   <every> <day|week|month|weekday|1-31>     same, natural form
//   <every> <N> <days|weeks|months> [<day>...]  interval rules ("her 2 haftada bir pazartesi")
//   <every> <weekday>[, <weekday>]*           multiple weekdays or ranges (pzt-cum)
//   <month> <last> <business day> | <month> <N>. <business day>  monthly business rules
//   <N> <times|kez|tekrar> (after a rule)     repeat count, optionally "... sonra"
// anything unrecognized stays in the title. quoted terms above ("next", "in",
// "every" ...) come from the merged vocabulary, not a fixed language.
export type ParsedQuickAdd = {
	title: string;
	projectKey: string | null;
	templateName: string | null;
	labelNames: string[];
	priority: number | null;
	pinned: boolean;
	dueDate: string | null;
	endDate: string | null;
	// utc iso instant for the reminder notification
	reminderAt: string | null;
	recurrenceRule: string | null;
	estimateMinutes: number | null;
};

type RuleKind = 'daily' | 'weekly' | 'monthly';

type LangVocab = {
	weekdays?: string[][];
	today?: string[];
	tomorrow?: string[];
	nextWeek?: string[];
	nextMonth?: string[];
	next?: string[];
	in?: string[];
	every?: string[];
	day?: string[];
	week?: string[];
	month?: string[];
	end?: string[];
	due?: string[];
	at?: string[];
	weekdayAll?: string[];
	businessDay?: string[];
	last?: string[];
	ordinals?: Record<string, number>;
	countUnits?: string[];
	after?: string[];
	conjunction?: string[];
	of?: string[];
	article?: string[];
	filler?: string[];
	namedTimes?: Record<string, number>;
	rules?: Partial<Record<RuleKind, string[]>>;
	priorities?: Record<string, string[]>;
	pin?: string[];
};

const WEEKDAYS = new Map<string, number>();
const TODAY = new Set<string>();
const TOMORROW = new Set<string>();
const NEXT_WEEK = new Set<string>();
const NEXT_MONTH = new Set<string>();
const NEXT = new Set<string>();
const IN = new Set<string>();
const EVERY = new Set<string>();
const END = new Set<string>();
const DUE = new Set<string>();
const AT = new Set<string>();
const WEEKDAY_ALL = new Set<string>();
const BUSINESS_DAY = new Set<string>();
const LAST = new Set<string>();
const COUNT_UNITS = new Set<string>();
const AFTER = new Set<string>();
const CONJUNCTION = new Set<string>();
const OF = new Set<string>();
const ARTICLE = new Set<string>();
const FILLER = new Set<string>();
const UNITS = new Map<string, 'd' | 'w' | 'm'>();
const NAMED_TIMES = new Map<string, number>();
const RULE_WORDS = new Map<string, RuleKind>();
const ORDINALS = new Map<string, number>();
const PRIORITIES = new Map<string, number>();
const PIN = new Set<string>();

for (const lang of Object.values(langs as unknown as Record<string, LangVocab>)) {
	lang.weekdays?.forEach((names, i) => names.forEach((n) => WEEKDAYS.set(n, i + 1)));
	lang.today?.forEach((w) => TODAY.add(w));
	lang.tomorrow?.forEach((w) => TOMORROW.add(w));
	lang.nextWeek?.forEach((w) => NEXT_WEEK.add(w));
	lang.nextMonth?.forEach((w) => NEXT_MONTH.add(w));
	lang.next?.forEach((w) => NEXT.add(w));
	lang.in?.forEach((w) => IN.add(w));
	lang.every?.forEach((w) => EVERY.add(w));
	lang.end?.forEach((w) => END.add(w));
	lang.due?.forEach((w) => DUE.add(w));
	lang.at?.forEach((w) => AT.add(w));
	lang.weekdayAll?.forEach((w) => WEEKDAY_ALL.add(w));
	lang.businessDay?.forEach((w) => BUSINESS_DAY.add(w));
	lang.last?.forEach((w) => LAST.add(w));
	lang.countUnits?.forEach((w) => COUNT_UNITS.add(w));
	lang.after?.forEach((w) => AFTER.add(w));
	lang.conjunction?.forEach((w) => CONJUNCTION.add(w));
	lang.of?.forEach((w) => OF.add(w));
	lang.article?.forEach((w) => ARTICLE.add(w));
	lang.filler?.forEach((w) => FILLER.add(w));
	lang.day?.forEach((w) => UNITS.set(w, 'd'));
	lang.week?.forEach((w) => UNITS.set(w, 'w'));
	lang.month?.forEach((w) => UNITS.set(w, 'm'));
	for (const [w, mins] of Object.entries(lang.namedTimes ?? {})) NAMED_TIMES.set(w, mins);
	for (const [kind, words] of Object.entries(lang.rules ?? {}))
		for (const w of words ?? []) RULE_WORDS.set(w, kind as RuleKind);
	for (const [word, value] of Object.entries(lang.ordinals ?? {})) ORDINALS.set(word, value);
	for (const [p, words] of Object.entries(lang.priorities ?? {}))
		for (const w of words ?? []) PRIORITIES.set(w, Number(p));
	lang.pin?.forEach((w) => PIN.add(w));
}

// language-neutral forms: unit letters and p0..p4 / digit priorities
UNITS.set('d', 'd').set('w', 'w').set('m', 'm');
for (let p = 0; p <= 4; p++) {
	PRIORITIES.set(`p${p}`, p);
	PRIORITIES.set(String(p), p);
}

function addDays(date: Date, days: number): Date {
	const next = new Date(date);
	next.setDate(next.getDate() + days);
	return next;
}

function addMonths(date: Date, months: number): Date {
	const next = new Date(date);
	next.setMonth(next.getMonth() + months);
	return next;
}

function isoWeekday(date: Date): number {
	return date.getDay() === 0 ? 7 : date.getDay();
}

function uniqueSorted(values: number[]): number[] {
	return [...new Set(values)].sort((a, b) => a - b);
}

function dailyRule(interval: number): string {
	return interval <= 1 ? 'daily' : `daily:${interval}`;
}

function weeklyRule(interval: number, days: number[]): string {
	const list = uniqueSorted(days).join(',');
	return interval <= 1 ? `weekly:${list}` : `weekly:${interval}:${list}`;
}

function monthlyRule(interval: number, target: string): string {
	return interval <= 1 ? `monthly:${target}` : `monthly:${interval}:${target}`;
}

// vocabulary matching ignores sentence punctuation around a word
function cleanWord(token: string): string {
	return token
		.toLowerCase()
		.replace(/^[,;]+/, '')
		.replace(/[,;.]+$/, '');
}

function matchPhrase(
	tokens: string[],
	start: number,
	phrases: Set<string>
): { length: number } | null {
	if (!phrases.size) return null;
	const max = Math.min(3, tokens.length - start);
	for (let length = max; length >= 1; length--) {
		const candidate = tokens
			.slice(start, start + length)
			.map(cleanWord)
			.join(' ');
		if (phrases.has(candidate)) return { length };
	}
	return null;
}

function weekdayWord(word: string): number | null {
	const cleaned = cleanWord(word);
	const day = WEEKDAYS.get(cleaned);
	return day ?? null;
}

function parseWeekdaySpec(token: string): number[] | null {
	const raw = token
		.trim()
		.replace(/^[,;]+/, '')
		.replace(/[,;]+$/, '');
	if (!raw) return null;
	const days: number[] = [];
	for (const rawPart of raw.split(',')) {
		const part = rawPart.trim();
		if (!part) continue;
		const sep = part.includes('–') ? '–' : '-';
		if (part.includes(sep)) {
			const bits = part.split(sep);
			if (bits.length !== 2) return null;
			const start = weekdayWord(bits[0]);
			const end = weekdayWord(bits[1]);
			if (!start || !end) return null;
			if (start <= end) {
				for (let day = start; day <= end; day++) days.push(day);
			} else {
				for (let day = start; day <= 7; day++) days.push(day);
				for (let day = 1; day <= end; day++) days.push(day);
			}
		} else {
			const day = weekdayWord(part);
			if (!day) return null;
			days.push(day);
		}
	}
	const unique = uniqueSorted(days);
	return unique.length ? unique : null;
}

function parseWeekdayList(
	tokens: string[],
	start: number
): { days: number[]; next: number } | null {
	let idx = start;
	let parsedAny = false;
	const days: number[] = [];
	while (idx < tokens.length) {
		const cleaned = cleanWord(tokens[idx]);
		if (CONJUNCTION.has(cleaned)) {
			if (!parsedAny) break;
			if (idx + 1 >= tokens.length || !parseWeekdaySpec(tokens[idx + 1])) break;
			idx++;
			continue;
		}
		const spec = parseWeekdaySpec(tokens[idx]);
		if (!spec) break;
		days.push(...spec);
		parsedAny = true;
		idx++;
	}
	return parsedAny ? { days: uniqueSorted(days), next: idx } : null;
}

function parseOrdinalToken(token: string): number | null {
	const raw = token.trim().replace(/[,;]+$/, '');
	const numeric = /^(\d{1,2})(?:\.|(?:st|nd|rd|th)|['’][\p{L}]+)?$/u.exec(raw.toLowerCase());
	if (numeric) {
		const value = Number(numeric[1]);
		return value >= 1 ? value : null;
	}
	return ORDINALS.get(cleanWord(raw)) ?? null;
}

// leading day of a month token, including inflected forms like "15'inde"
function leadingDay(token: string): number | null {
	const raw = token.trim().replace(/^[,;]+/, '');
	const match = /^(\d{1,2})(?:\.|['’][\p{L}]+|[\p{L}]+)?$/u.exec(raw);
	if (!match) return null;
	const day = Number(match[1]);
	return day >= 1 && day <= 31 ? day : null;
}

function consumeOfMonth(tokens: string[], start: number): number | null {
	if (start >= tokens.length || !OF.has(cleanWord(tokens[start]))) return null;
	let idx = start + 1;
	if (idx < tokens.length && ARTICLE.has(cleanWord(tokens[idx]))) idx++;
	if (idx < tokens.length && UNITS.get(cleanWord(tokens[idx])) === 'm') return idx + 1;
	return null;
}

function matchBusinessRule(
	tokens: string[],
	start: number
): { kind: 'last' | 'business'; nth: number | null; consumed: number } | null {
	let idx = start;
	while (idx < tokens.length && ARTICLE.has(cleanWord(tokens[idx]))) idx++;
	if (idx >= tokens.length) return null;
	const word = cleanWord(tokens[idx]);
	if (LAST.has(word)) {
		const phrase = matchPhrase(tokens, idx + 1, BUSINESS_DAY);
		if (!phrase) return null;
		let end = idx + 1 + phrase.length;
		const trailing = consumeOfMonth(tokens, end);
		if (trailing) end = trailing;
		return { kind: 'last', nth: null, consumed: end - start };
	}
	const nth = parseOrdinalToken(tokens[idx]);
	if (nth && nth >= 1 && nth <= 23) {
		const phrase = matchPhrase(tokens, idx + 1, BUSINESS_DAY);
		if (!phrase) return null;
		let end = idx + 1 + phrase.length;
		const trailing = consumeOfMonth(tokens, end);
		if (trailing) end = trailing;
		return { kind: 'business', nth, consumed: end - start };
	}
	return null;
}

function parseMonthAfterUnit(
	tokens: string[],
	pos: number,
	today: Date
): { target: string; consumed: number; explicit: boolean } {
	const offsets = [0];
	if (pos < tokens.length && DUE.has(cleanWord(tokens[pos]))) offsets.push(1);
	for (const offset of offsets) {
		const match = matchBusinessRule(tokens, pos + offset);
		if (match) {
			return {
				target: match.kind === 'last' ? 'last-business' : `business:${match.nth}`,
				consumed: offset + match.consumed,
				explicit: true
			};
		}
	}
	for (const offset of offsets) {
		const index = pos + offset;
		if (index >= tokens.length) continue;
		const day = leadingDay(tokens[index]);
		if (day) {
			return { target: String(day), consumed: offset + 1, explicit: true };
		}
	}
	return { target: String(today.getDate()), consumed: 0, explicit: false };
}

function parseWeekAfterUnit(
	tokens: string[],
	pos: number
): { days: number[]; next: number } | null {
	const direct = parseWeekdayList(tokens, pos);
	if (direct && direct.days.length) return direct;
	if (pos < tokens.length && DUE.has(cleanWord(tokens[pos]))) {
		const afterConnector = parseWeekdayList(tokens, pos + 1);
		if (afterConnector && afterConnector.days.length) return afterConnector;
	}
	return null;
}

function parseEveryClause(
	tokens: string[],
	start: number,
	today: Date
): { rule: string; next: number } | null {
	const j = start + 1;
	if (j >= tokens.length) return null;

	const weekdayAll = matchPhrase(tokens, j, WEEKDAY_ALL);
	if (weekdayAll) {
		return {
			rule: weeklyRule(1, [1, 2, 3, 4, 5]),
			next: j + weekdayAll.length
		};
	}
	const businessDayPhrase = matchPhrase(tokens, j, BUSINESS_DAY);
	if (businessDayPhrase) {
		return {
			rule: weeklyRule(1, [1, 2, 3, 4, 5]),
			next: j + businessDayPhrase.length
		};
	}
	const weekdayList = parseWeekdayList(tokens, j);
	if (weekdayList && weekdayList.days.length) {
		return { rule: weeklyRule(1, weekdayList.days), next: weekdayList.next };
	}

	let interval = 1;
	let unit: 'd' | 'w' | 'm' | undefined;
	let unitIndex = -1;
	const maybeNumber = cleanWord(tokens[j]);
	if (/^\d+$/.test(maybeNumber)) {
		const value = Number(maybeNumber);
		if (value >= 1 && value <= 999 && j + 1 < tokens.length) {
			const nextUnit = UNITS.get(cleanWord(tokens[j + 1]));
			if (nextUnit) {
				interval = value;
				unit = nextUnit;
				unitIndex = j + 1;
			}
		}
	}
	if (!unit) {
		const bareUnit = UNITS.get(cleanWord(tokens[j]));
		if (bareUnit) {
			interval = 1;
			unit = bareUnit;
			unitIndex = j;
		}
	}

	if (unit && unitIndex >= 0) {
		let pos = unitIndex + 1;
		const unitToken = cleanWord(tokens[unitIndex]);
		const fillerPresent = pos < tokens.length && FILLER.has(cleanWord(tokens[pos]));
		const inflected = /(da|de|ta|te)$/.test(unitToken);

		if (unit === 'd') {
			if (fillerPresent && (interval > 1 || inflected)) pos++;
			return { rule: dailyRule(interval), next: pos };
		}

		if (unit === 'w') {
			let match = parseWeekAfterUnit(tokens, pos);
			let end = match ? match.next : pos;
			if (!match && fillerPresent) {
				const afterFiller = parseWeekAfterUnit(tokens, pos + 1);
				if (afterFiller) {
					match = afterFiller;
					end = afterFiller.next;
				}
			}
			if (!match) {
				const days = [isoWeekday(today)];
				end = fillerPresent && (interval > 1 || inflected) ? pos + 1 : pos;
				return { rule: weeklyRule(interval, days), next: end };
			}
			return { rule: weeklyRule(interval, match.days), next: end };
		}

		// monthly: accept the rule after the unit, or after the "bir"/filler word
		const bases = [pos];
		if (fillerPresent) bases.push(pos + 1);
		for (const base of bases) {
			const parsed = parseMonthAfterUnit(tokens, base, today);
			if (parsed.explicit) {
				return {
					rule: monthlyRule(interval, parsed.target),
					next: base + parsed.consumed
				};
			}
		}
		const consumeFiller = fillerPresent && (interval > 1 || inflected);
		const base = consumeFiller ? pos + 1 : pos;
		const fallback = parseMonthAfterUnit(tokens, base, today);
		return {
			rule: monthlyRule(interval, fallback.target),
			next: base + fallback.consumed
		};
	}

	if (/^\d{1,2}$/.test(maybeNumber)) {
		const day = Number(maybeNumber);
		if (day >= 1 && day <= 31) {
			return { rule: monthlyRule(1, String(day)), next: j + 1 };
		}
	}
	return null;
}

// first occurrence of the iso weekday strictly after today
function nextWeekday(today: Date, weekday: number): Date {
	const delta = (((weekday - isoWeekday(today)) % 7) + 7) % 7 || 7;
	return addDays(today, delta);
}

function makeDate(year: number, month: number, day: number): Date | null {
	if (year < 1 || month < 1 || month > 12 || day < 1 || day > 31) return null;
	const date = new Date(year, month - 1, day);
	if (date.getFullYear() !== year || date.getMonth() !== month - 1 || date.getDate() !== day) {
		return null;
	}
	return date;
}

function parseDateToken(token: string, today: Date): Date | null {
	if (TODAY.has(token)) return today;
	if (TOMORROW.has(token)) return addDays(today, 1);
	if (NEXT_WEEK.has(token)) return addDays(today, 7);
	if (NEXT_MONTH.has(token)) return addMonths(today, 1);
	const raw = token.replace(/[,;]+$/, '');
	const match = /^(\d{4}-\d{2}-\d{2}|\d{2}\.\d{2}\.\d{4})(?:['’][\p{L}]+|[\p{L}]+)?$/u.exec(raw);
	if (match) {
		const value = match[1];
		if (value.includes('.')) {
			const [day, month, year] = value.split('.').map(Number);
			return makeDate(year, month, day);
		}
		const [year, month, day] = value.split('-').map(Number);
		return makeDate(year, month, day);
	}
	const weekday = WEEKDAYS.get(token);
	if (weekday) return nextWeekday(today, weekday);
	return null;
}

// "15:00", "9:30", "3pm", "3:45pm", "18h30" -> minutes since midnight
function parseTimeToken(token: string): number | null {
	const clock = /^(\d{1,2}):(\d{2})$/.exec(token);
	if (clock) {
		const h = Number(clock[1]);
		const m = Number(clock[2]);
		if (h > 23 || m > 59) return null;
		return h * 60 + m;
	}
	const ampm = /^(\d{1,2})(?::(\d{2}))?(am|pm)$/.exec(token);
	if (ampm) {
		let h = Number(ampm[1]);
		const m = Number(ampm[2] ?? 0);
		if (h < 1 || h > 12 || m > 59) return null;
		if (ampm[3] === 'pm' && h !== 12) h += 12;
		if (ampm[3] === 'am' && h === 12) h = 0;
		return h * 60 + m;
	}
	const hour = /^(\d{1,2})h(\d{2})?$/.exec(token);
	if (hour) {
		const h = Number(hour[1]);
		const m = Number(hour[2] ?? 0);
		if (h > 23 || m > 59) return null;
		return h * 60 + m;
	}
	return null;
}

// "~90", "~90m", "~2h", "~1h30m", "~1.5h" -> minutes, same format the cli's
// --estimate flag accepts
function parseEstimateToken(token: string): number | null {
	const inner = /^~(.+)$/.exec(token)?.[1];
	if (!inner) return null;
	const hours = /^(\d+(?:\.\d+)?)h(?:(\d+)m?)?$/.exec(inner);
	if (hours) return Math.round(Number(hours[1]) * 60) + Number(hours[2] ?? 0);
	const mins = /^(\d+)m?$/.exec(inner);
	if (mins) return Number(mins[1]);
	return null;
}

// "<in> 3d" / "<in> 3 days" -> [due date, tokens consumed]
function parseInSpan(
	next: string,
	afterNext: string | undefined,
	today: Date
): [Date, number] | null {
	const span = /^(\d+)(\p{L}+)?$/u.exec(next);
	if (!span) return null;
	const n = Number(span[1]);
	const glued = span[2] !== undefined;
	const unit = UNITS.get(glued ? span[2] : (afterNext ?? ''));
	if (!unit) return null;
	const due =
		unit === 'd' ? addDays(today, n) : unit === 'w' ? addDays(today, n * 7) : addMonths(today, n);
	return [due, glued ? 2 : 3];
}

// bare "daily" / "weekly" / "monthly" only count as a rule as the last word,
// so titles like "weekly sync" survive; the storage form (weekly:N etc.) is
// unambiguous and works anywhere
function normalizeRule(token: string, today: Date, isLast: boolean): string | null {
	const bare = RULE_WORDS.get(token);
	if (bare) {
		if (!isLast) return null;
		if (bare === 'daily') return 'daily';
		if (bare === 'weekly') return `weekly:${isoWeekday(today)}`;
		return `monthly:${today.getDate()}`;
	}
	if (!token.includes(':')) return null;
	const parsed = parseRecurrence(token);
	return parsed ? serializeRecurrence(parsed) : null;
}

export function parseQuickAdd(input: string, now: Date = new Date()): ParsedQuickAdd {
	const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
	const tokens = input.split(/\s+/).filter(Boolean);
	const title: string[] = [];
	const result: ParsedQuickAdd = {
		title: '',
		projectKey: null,
		templateName: null,
		labelNames: [],
		priority: null,
		pinned: false,
		dueDate: null,
		endDate: null,
		reminderAt: null,
		recurrenceRule: null,
		estimateMinutes: null
	};

	let due: Date | null = null;
	let dueExplicit = false;
	let pendingEnd: Date | null = null;
	let pendingCount: number | null = null;
	// reminder time-of-day in minutes; converted to an instant after the scan
	let timeOfDay: number | null = null;
	let i = 0;

	while (i < tokens.length) {
		const raw = tokens[i];
		const t = raw.toLowerCase();
		const next = tokens[i + 1]?.toLowerCase();

		// lead words consume the following token only when it matches, so a
		// plain "meet at home" keeps both words in the title
		if (next !== undefined) {
			if (NEXT.has(t)) {
				const weekday = WEEKDAYS.get(next);
				if (weekday) {
					due = addDays(nextWeekday(today, weekday), 7);
					dueExplicit = true;
					i += 2;
					continue;
				}
				const unit = UNITS.get(next);
				if (unit === 'w') {
					due = addDays(today, 7);
					dueExplicit = true;
					i += 2;
					continue;
				}
				if (unit === 'm') {
					due = addMonths(today, 1);
					dueExplicit = true;
					i += 2;
					continue;
				}
			}
			if (IN.has(t)) {
				const span = parseInSpan(next, tokens[i + 2]?.toLowerCase(), today);
				if (span) {
					due = span[0];
					dueExplicit = true;
					i += span[1];
					continue;
				}
			}
			if (EVERY.has(t)) {
				const every = parseEveryClause(tokens, i, today);
				if (every) {
					result.recurrenceRule = every.rule;
					i = every.next;
					continue;
				}
			}
			if (END.has(t)) {
				const end = parseDateToken(next, today);
				if (end) {
					pendingEnd = end;
					i += 2;
					continue;
				}
			}
			if (DUE.has(t)) {
				const date = parseDateToken(next, today);
				if (date) {
					due = date;
					dueExplicit = true;
					i += 2;
					continue;
				}
			}
			if (AT.has(t)) {
				// "<at> 18" accepts a bare hour on top of the regular time forms
				const time =
					parseTimeToken(next) ??
					(/^\d{1,2}$/.test(next) && Number(next) <= 23 ? Number(next) * 60 : null);
				if (time !== null) {
					timeOfDay = time;
					i += 2;
					continue;
				}
			}
		}

		// "<N> kez" / "5 times" after a recurrence caps the series length
		if (result.recurrenceRule && /^\d{1,4}$/.test(t)) {
			const countWord = i + 1 < tokens.length ? cleanWord(tokens[i + 1]) : '';
			if (COUNT_UNITS.has(countWord)) {
				const value = Number(t);
				if (value >= 1 && value <= 9999) {
					pendingCount = value;
					i += 2;
					if (i < tokens.length && AFTER.has(cleanWord(tokens[i]))) i++;
					continue;
				}
			}
		}

		// "hafta içi her gün" / "weekdays" / "weekdays every day"
		const weekdayAll = matchPhrase(tokens, i, WEEKDAY_ALL);
		if (weekdayAll) {
			let end = i + weekdayAll.length;
			if (
				end + 1 < tokens.length &&
				EVERY.has(cleanWord(tokens[end])) &&
				UNITS.get(cleanWord(tokens[end + 1])) === 'd'
			) {
				end += 2;
			}
			result.recurrenceRule = weeklyRule(1, [1, 2, 3, 4, 5]);
			i = end;
			continue;
		}

		// "ayın son iş günü" / "ayın 3. iş günü" without a leading "her"
		if (UNITS.get(cleanWord(t)) === 'm') {
			const monthRule = parseMonthAfterUnit(tokens, i + 1, today);
			if (monthRule.explicit) {
				result.recurrenceRule = monthlyRule(1, monthRule.target);
				i = i + 1 + monthRule.consumed;
				continue;
			}
		}

		const date = parseDateToken(t, today);
		if (date) {
			// suffix form: "2026-12-31'e kadar" / "2026-12-31 until"
			if (i + 1 < tokens.length && END.has(cleanWord(tokens[i + 1]))) {
				pendingEnd = date;
				i += 2;
				continue;
			}
			due = date;
			dueExplicit = true;
			i += 1;
			continue;
		}

		const rule = normalizeRule(t, today, i === tokens.length - 1);
		if (rule) {
			result.recurrenceRule = rule;
			i += 1;
			continue;
		}

		const time = parseTimeToken(t);
		if (time !== null) {
			timeOfDay = time;
			i += 1;
			continue;
		}
		const namedTime = dueExplicit ? NAMED_TIMES.get(t) : undefined;
		if (namedTime !== undefined) {
			timeOfDay = namedTime;
			i += 1;
			continue;
		}

		if (t.startsWith('#') && t.length > 1) {
			result.projectKey = t.slice(1);
			i += 1;
			continue;
		}
		if (t.startsWith('@') && t.length > 1) {
			result.templateName = t.slice(1);
			i += 1;
			continue;
		}
		if (t.startsWith('+') && t.length > 1) {
			result.labelNames.push(t.slice(1));
			i += 1;
			continue;
		}
		if (t.startsWith('!') && t.length > 1) {
			const flag = t.slice(1);
			if (PIN.has(flag)) {
				result.pinned = true;
				i += 1;
				continue;
			}
			const priority = PRIORITIES.get(flag);
			if (priority !== undefined) {
				result.priority = priority;
				i += 1;
				continue;
			}
		}
		const estimate = parseEstimateToken(t);
		if (estimate !== null) {
			result.estimateMinutes = estimate;
			i += 1;
			continue;
		}

		title.push(raw);
		i += 1;
	}

	result.title = title.join(' ');
	if (due) result.dueDate = isoDate(due);

	if (result.recurrenceRule) {
		if (pendingEnd) result.recurrenceRule += `;until=${isoDate(pendingEnd)}`;
		if (pendingCount) result.recurrenceRule += `;count=${pendingCount}`;
	} else if (pendingEnd) {
		result.endDate = isoDate(pendingEnd);
	}

	if (timeOfDay !== null) {
		const day = due ?? today;
		let reminder = new Date(
			day.getFullYear(),
			day.getMonth(),
			day.getDate(),
			Math.floor(timeOfDay / 60),
			timeOfDay % 60
		);
		if (!dueExplicit && reminder.getTime() <= now.getTime()) reminder = addDays(reminder, 1);
		result.reminderAt = reminder.toISOString();
	}

	return result;
}
