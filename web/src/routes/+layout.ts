import { error, redirect } from '@sveltejs/kit';
import { setLocale, t } from '#lib/i18n';
import { CACHED_HEADER } from '#lib/offline/keys';
import { keepOnlyFor } from '#lib/offline/store';
import { nextPage } from '#lib/nextPage';
import type { FedStatus, Shelf } from '#lib/types';
import type { LayoutLoad } from './$types';

export const ssr = false;

export const prerender = false;

export const load: LayoutLoad = async ({ fetch, url }) => {
	let res: Response;
	try {
		res = await fetch('/api/auth/me');
	} catch {
		// No network, and nothing kept on the device to go by.
		error(503, t('offline.unreachable'));
	}
	const user = res.ok ? await res.json() : null;
	// Fetches the language's texts beside the rest below. Without them the
	// page is shown in English rather than not at all.
	const language = setLocale(user?.locale ?? 'en');
	// The answer came from the device's own cache (service-worker.ts): the
	// server cannot be reached. Only what is on the device can be shown.
	const offline = res.headers.get(CACHED_HEADER) === '1';
	if (offline && user && url.pathname !== '/offline' && !/^\/books\/\d+\/read$/.test(url.pathname)) {
		redirect(307, '/offline');
	}
	if (user && !offline) await keepOnlyFor(user.id).catch(() => {});

	const openPaths = ['/login', '/register', '/verify', '/confirm-email', '/forgot', '/reset', '/invite'];
	if (!user && !openPaths.includes(url.pathname)) {
		// Back here once logged in; the start page needs no saying.
		const here = url.pathname + url.search;
		redirect(307, here === '/' ? '/login' : `/login?next=${encodeURIComponent(here)}`);
	}
	if (user && url.pathname === '/login') {
		redirect(307, nextPage(url.searchParams.get('next')));
	}

	let shelves: Shelf[] = [];
	let librisEnabled = false;
	let openLibraryEnabled = false;
	let mcpEnabled = false;
	let audiobooksEnabled = false;
	let sendToKindle = false;
	let librarian = false;
	let catalogs = false;
	let catalogsAvailable = false;
	let shelfLinks = false;
	let authorFacts = false;
	let fulltext = false;
	let dictionary = false;
	let words = false;
	// Federation UI stays hidden unless the server says it is available.
	let fed: FedStatus = { available: false, enabled: false, mode: 'off', host: null };
	if (user) {
		const [shelvesRes, configRes, fedRes] = await Promise.all([
			fetch('/api/shelves').catch(() => null),
			fetch('/api/config').catch(() => null),
			fetch('/api/fed/status').catch(() => null),
			language
		]);
		if (fedRes?.ok) {
			fed = await fedRes.json().catch(() => fed);
		}
		shelves = shelvesRes?.ok ? await shelvesRes.json() : [];
		if (configRes?.ok) {
			const config: {
				libris_enabled: boolean;
				openlibrary_enabled?: boolean;
				mcp_enabled?: boolean;
				audiobooks_enabled?: boolean;
				send_to_kindle?: boolean;
				librarian?: boolean;
				catalogs?: boolean;
				catalogs_available?: boolean;
				shelf_links?: boolean;
				author_facts?: boolean;
				fulltext?: boolean;
				dictionary?: boolean;
				words?: boolean;
			} = await configRes.json();
			audiobooksEnabled = config.audiobooks_enabled ?? false;
			sendToKindle = config.send_to_kindle ?? false;
			librarian = config.librarian ?? false;
			catalogs = config.catalogs ?? false;
			catalogsAvailable = config.catalogs_available ?? false;
			shelfLinks = config.shelf_links ?? false;
			authorFacts = config.author_facts ?? false;
			fulltext = config.fulltext ?? false;
			dictionary = config.dictionary ?? false;
			words = config.words ?? false;
			mcpEnabled = config.mcp_enabled ?? false;
			librisEnabled = config.libris_enabled;
			openLibraryEnabled = config.openlibrary_enabled ?? false;
		}
	}

	return { user, offline, shelves, librisEnabled, openLibraryEnabled, mcpEnabled, audiobooksEnabled, sendToKindle, librarian, catalogs, catalogsAvailable, shelfLinks, authorFacts, fulltext, dictionary, words, fed };
};
