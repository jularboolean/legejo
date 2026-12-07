import { describe, expect, it } from 'vitest';
import { dateLocale, formatDate, formatDateTime } from './dates';

describe('dates', () => {
	it('shows plain English day first', () => {
		expect(dateLocale('en')).toBe('en-GB');
		expect(dateLocale('sv')).toBe('sv');
	});

	it('formats a server timestamp in the reader’s language', () => {
		expect(formatDate('2026-12-05T12:00:00Z', 'en')).toBe('5 Dec 2026');
		expect(formatDate('2026-12-05T12:00:00Z', 'sv')).toBe('5 dec. 2026');
	});

	it('adds the time of day', () => {
		expect(formatDateTime('2026-12-05T12:00:00Z', 'en')).toMatch(/^5 Dec 2026, \d{2}:00$/);
	});

	it('leaves an unreadable timestamp alone', () => {
		expect(formatDate('soon', 'en')).toBe('soon');
		expect(formatDateTime('soon', 'en')).toBe('soon');
	});
});
