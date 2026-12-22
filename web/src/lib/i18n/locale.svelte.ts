import { en, type MessageKey } from './en';
import { sv } from './sv';
import { fi } from './fi';
import { eo } from './eo';
import { fr } from './fr';
import { de } from './de';
import { es } from './es';
import { nb } from './nb';
import { zhCN } from './zh-cn';
import { zhTW } from './zh-tw';
import { ja } from './ja';
import { ko } from './ko';

// Translations are keyed by locale (Partial<typeof en> — missing keys fall
// back to English). To add a language: create the file, register it here and
// in LANGUAGES below.
export const locales: Record<string, Partial<Record<MessageKey, string>>> = {
	en, sv, fi, eo, fr, de, es, nb, 'zh-CN': zhCN, 'zh-TW': zhTW, ja, ko
};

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

export function setLocale(locale: string) {
	if (locale in locales) current = locale;
}

export function getLocale(): string {
	return current;
}

export function t(key: MessageKey, params?: Record<string, string | number>): string {
	// A key without a text (an action logged by a newer server, say) is
	// shown as it is rather than breaking the page.
	let msg: string = locales[current][key] ?? en[key] ?? key;
	if (params) {
		for (const [name, value] of Object.entries(params)) {
			msg = msg.replaceAll(`{${name}}`, String(value));
		}
	}
	return msg;
}
