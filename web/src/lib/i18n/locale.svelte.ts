import { en, type MessageKey } from './en';

/** The texts of one language; a key it lacks falls back to English. */
type Messages = Partial<Record<MessageKey, string>>;

// Each language but English, which the others fall back to, is a file of its
// own, fetched when it is chosen. The service worker keeps them all, so that
// changing works without the network too. To add a language: create the file,
// register it here and in LANGUAGES below, and in LOCALES on the server
// (server/src/account.rs).
const files: Record<string, () => Promise<Messages>> = {
	sv: async () => (await import('./sv')).sv,
	fi: async () => (await import('./fi')).fi,
	eo: async () => (await import('./eo')).eo,
	fr: async () => (await import('./fr')).fr,
	de: async () => (await import('./de')).de,
	es: async () => (await import('./es')).es,
	nb: async () => (await import('./nb')).nb,
	'zh-CN': async () => (await import('./zh-cn')).zhCN,
	'zh-TW': async () => (await import('./zh-tw')).zhTW,
	ja: async () => (await import('./ja')).ja,
	ko: async () => (await import('./ko')).ko
};

const loaded: Record<string, Messages> = { en };

/** The texts of a language, fetched the first time; rejects when they cannot be. */
export async function loadMessages(locale: string): Promise<Messages> {
	return (loaded[locale] ??= await files[locale]());
}

/// Shown in the account page's language picker, in each language's own name.
export const LANGUAGES: { code: string; label: string }[] = [
	{ code: 'en', label: 'English' },
	{ code: 'sv', label: 'Svenska' },
	{ code: 'fi', label: 'Suomi' },
	{ code: 'eo', label: 'Esperanto' },
	{ code: 'fr', label: 'Français' },
	{ code: 'de', label: 'Deutsch' },
	{ code: 'es', label: 'Español' },
	{ code: 'nb', label: 'Norsk bokmål' },
	{ code: 'zh-CN', label: '简体中文' },
	{ code: 'zh-TW', label: '繁體中文' },
	{ code: 'ja', label: '日本語' },
	{ code: 'ko', label: '한국어' }
];

// A rune, so every t() call in a template re-renders when the locale changes.
let current = $state('en');

// The language asked for last: a slower answer to an earlier choice must not
// replace it.
let wanted = 'en';

/**
 * Change the language once its texts are here; until then the page stays in
 * the one it has. False when there is no such language or its texts could not
 * be fetched, and the language is then as before.
 */
export async function setLocale(locale: string): Promise<boolean> {
	if (!LANGUAGES.some((l) => l.code === locale)) return false;
	wanted = locale;
	if (!loaded[locale]) {
		try {
			await loadMessages(locale);
		} catch {
			if (wanted === locale) wanted = current;
			return false;
		}
	}
	if (wanted === locale) current = locale;
	return true;
}

export function getLocale(): string {
	return current;
}

export function t(key: MessageKey, params?: Record<string, string | number>): string {
	// A key without a text (an action logged by a newer server, say) is
	// shown as it is rather than breaking the page.
	let msg: string = loaded[current][key] ?? en[key] ?? key;
	if (params) {
		for (const [name, value] of Object.entries(params)) {
			msg = msg.replaceAll(`{${name}}`, String(value));
		}
	}
	return msg;
}
