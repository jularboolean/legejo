import { describe, expect, it } from 'vitest';
import { getLocale, LANGUAGES, loadMessages, setLocale, t, type MessageKey } from '#lib/i18n';
import { en } from './en';

const placeholders = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();

const locales = Object.fromEntries(await Promise.all(LANGUAGES.map(async ({ code }) => [code, await loadMessages(code)] as const)));

describe('translations', () => {
	it('have a text for every key they list, in every language', () => {
		for (const [code, messages] of Object.entries(locales)) {
			for (const [key, text] of Object.entries(messages)) {
				expect(key in en, `${code}: ${key} is not a key of the English texts`).toBe(true);
				expect(typeof text === 'string' && text.length > 0, `${code}: ${key} is empty`).toBe(true);
			}
		}
	});

	it('have every key of the English texts, in every language', () => {
		for (const [code, messages] of Object.entries(locales)) {
			const missing = Object.keys(en).filter((key) => !(key in messages));
			expect(missing, `${code} lacks texts`).toEqual([]);
		}
	});

	it('use only the placeholders the English text has', () => {
		for (const [code, messages] of Object.entries(locales)) {
			for (const [key, text] of Object.entries(messages)) {
				const known = placeholders(en[key as MessageKey]);
				for (const name of placeholders(text as string)) {
					expect(known, `${code}: ${key} uses {${name}}`).toContain(name);
				}
			}
		}
	});

	it('use every placeholder the English text has', () => {
		for (const [code, messages] of Object.entries(locales)) {
			for (const [key, text] of Object.entries(messages)) {
				const used = placeholders(text as string);
				for (const name of placeholders(en[key as MessageKey])) {
					expect(used, `${code}: ${key} lacks {${name}}`).toContain(name);
				}
			}
		}
	});
});

describe('setLocale', () => {
	it('changes to every language offered', async () => {
		for (const { code } of LANGUAGES) {
			expect(await setLocale(code), code).toBe(true);
			expect(getLocale()).toBe(code);
			expect(t('nav.logout')).toBe(locales[code]['nav.logout']);
		}
		await setLocale('en');
	});

	it('stays with the language it has when there is no such one', async () => {
		expect(await setLocale('xx')).toBe(false);
		expect(getLocale()).toBe('en');
	});

	it('ends with the one chosen last', async () => {
		await Promise.all([setLocale('sv'), setLocale('fi'), setLocale('en')]);
		expect(getLocale()).toBe('en');
	});
});

describe('t', () => {
	it('fills in the parameters', () => {
		setLocale('en');
		expect(t('log.book.deleted', { title: 'Dracula' })).toBe('deleted “Dracula”');
	});

	it('falls back to English for a text the language lacks', async () => {
		await setLocale('sv');
		const missing = (Object.keys(en) as MessageKey[]).find((key) => !(key in locales.sv));
		if (missing) expect(t(missing)).toBe(en[missing]);
		setLocale('en');
	});

	it('gives the key back, with or without parameters, when there is no text at all', () => {
		const unknown = 'log.no.such.action' as MessageKey;
		expect(t(unknown)).toBe(unknown);
		expect(t(unknown, { title: 'x' })).toBe(unknown);
	});
});
