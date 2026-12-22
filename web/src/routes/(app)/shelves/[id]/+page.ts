import { error } from '@sveltejs/kit';
import { t } from '#lib/i18n';
import type { ShelfDetail } from '#lib/types';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params, parent }) => {
	const res = await fetch(`/api/shelves/${params.id}`);
	if (!res.ok) {
		// The layout has the reader's language ready before the text is taken.
		await parent();
		error(res.status === 404 ? 404 : 500, t('shelf.notFound'));
	}
	const shelf: ShelfDetail = await res.json();
	return { shelf };
};
