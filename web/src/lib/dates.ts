// One way to show a date across the web, in the reader's language: "21 Aug
// 2014", "21 aug. 2014". Plain English is shown the British way (day first).

/** The locale Intl formats dates with: `en` becomes `en-GB`. */
export function dateLocale(locale: string): string {
	return locale === 'en' ? 'en-GB' : locale;
}

/** A timestamp from the server ("2026-12-05T10:12:00Z") as a date; unreadable ones stay as they are. */
export function formatDate(ts: string, locale: string): string {
	const date = new Date(ts);
	return Number.isNaN(date.getTime()) ? ts : new Intl.DateTimeFormat(dateLocale(locale), { dateStyle: 'medium' }).format(date);
}

/** The same, with the time of day. */
export function formatDateTime(ts: string, locale: string): string {
	const date = new Date(ts);
	return Number.isNaN(date.getTime())
		? ts
		: new Intl.DateTimeFormat(dateLocale(locale), { dateStyle: 'medium', timeStyle: 'short' }).format(date);
}
