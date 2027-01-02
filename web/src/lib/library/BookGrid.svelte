<script lang="ts" generics="T extends Book">
	import BookCover from '#lib/library/BookCover.svelte';
	import { Check } from '@lucide/svelte';
	import type { Snippet } from 'svelte';
	import { getLocale, t } from '#lib/i18n';
	import { cover } from '#lib/cover';
	import { languageName } from '#lib/library';
	import type { Book } from '#lib/types';

	let {
		books,
		showLanguage = false,
		href = (book: T) => `/books/${book.id}`,
		coverSrc = (book: T) =>
			`/api/books/${book.id}/cover?size=thumb&v=${encodeURIComponent(book.updated_at ?? book.created_at)}`,
		onopen,
		oncoverfail,
		action,
		selected = null,
		ontoggle
	}: {
		books: T[];
		/** Name each book's language under its author. */
		showLanguage?: boolean;
		href?: (book: T) => string;
		coverSrc?: (book: T) => string;
		/** Opening a book shows this instead of following `href`. */
		onopen?: (book: T) => void;
		/** A cover could not be fetched, as from another instance. */
		oncoverfail?: (book: T) => void;
		/** Shown under the book, e.g. an import button. */
		action?: Snippet<[T]>;
		/** Selection mode when set: a tap selects instead of opening the book. */
		selected?: Set<number> | null;
		ontoggle?: (id: number) => void;
	} = $props();

	function open(event: MouseEvent, book: T) {
		if (!onopen) return;
		event.preventDefault();
		onopen(book);
	}
</script>

<div class="grid">
	{#each books as book (book.id)}
		<div class="card" class:picked={selected?.has(book.id)}>
			{#if selected}
				<button
					type="button"
					class="pick"
					aria-pressed={selected.has(book.id)}
					aria-label={book.title}
					onclick={() => ontoggle?.(book.id)}
				>
					<span class="tick">{#if selected.has(book.id)}<Check size={14} strokeWidth={3} />{/if}</span>
				</button>
			{/if}
			<a class="cover turning" style:--turn="5" href={href(book)} onclick={(e) => open(e, book)}>
				{#if book.has_cover}
					<img
						use:cover
						src={coverSrc(book)}
						alt={book.title}
						loading="lazy"
						referrerpolicy="no-referrer"
						onerror={() => oncoverfail?.(book)}
					/>
				{:else}
					<BookCover title={book.title} author={book.author} format={book.format} />
				{/if}
				{#if book.has_cover && book.format && book.format !== 'epub'}<span class="format">{book.format.toUpperCase()}</span>{/if}
				{#if book.folder === 'missing'}<span class="format gone">{t('folder.badge')}</span>{/if}
				{#if book.progress_percent != null}
					{@const percent = Math.round(book.progress_percent * 100)}
					<span class="read-progress" title={t('book.progress', { percent })}>
						<span style:width={`${percent}%`}></span>
					</span>
				{/if}
			</a>
			<div class="meta">
				<span class="title" title={book.title}>{book.title}</span>
				{#if book.author}<span class="author">{book.author}</span>{/if}
				{#if showLanguage && languageName(book.language, getLocale())}
					<span class="author">{languageName(book.language, getLocale())}</span>
				{/if}
			</div>
			{#if action}{@render action(book)}{/if}
		</div>
	{/each}
</div>

<style>
	/* Selection mode: one button over the whole card catches the tap. */
	.pick {
		position: absolute;
		inset: -0.3rem;
		z-index: 3;
		background: transparent;
		border: 2px solid transparent;
		border-radius: var(--radius);
		padding: 0;
		cursor: pointer;
	}
	.pick:hover {
		filter: none;
		border-color: var(--border);
	}
	.picked .pick {
		border-color: var(--accent);
		background: color-mix(in srgb, var(--accent) 10%, transparent);
	}
	.tick {
		position: absolute;
		top: 0.55rem;
		left: 0.55rem;
		width: 1.4rem;
		height: 1.4rem;
		border-radius: 50%;
		display: grid;
		place-items: center;
		background: rgb(255 255 255 / 0.85);
		border: 1.5px solid var(--muted);
		color: var(--bg);
	}
	.picked .tick {
		background: var(--accent);
		border-color: var(--accent);
	}
	.grid {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(9.5rem, 1fr));
		gap: 1.75rem 1.5rem;
	}
	.card {
		position: relative;
		display: flex;
		flex-direction: column;
		gap: 0.4rem;
	}
	.read-progress {
		position: absolute;
		inset: auto 0 0 0;
		height: 5px;
		background: rgba(0, 0, 0, 0.45);
	}
	.read-progress span {
		display: block;
		height: 100%;
		background: color-mix(in srgb, var(--mark) 82%, white);
	}
	.cover {
		position: relative;
		aspect-ratio: 2 / 3;
		border-radius: 3px 6px 6px 3px;
		overflow: hidden;
		background: var(--card);
		border: 1px solid var(--border);
		display: flex;
		box-shadow: var(--shadow);
	}
	/* Told only for the formats that cannot be read here. */
	.format {
		position: absolute;
		top: 0.4rem;
		left: 0.4rem;
		padding: 0.05rem 0.4rem;
		border-radius: 4px;
		background: color-mix(in srgb, var(--fg) 78%, transparent);
		color: var(--bg);
		font-size: var(--size-small);
		font-weight: 700;
		letter-spacing: 0.04em;
	}
	.gone {
		left: auto;
		right: 0.4rem;
	}
	.cover img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
	.meta {
		display: flex;
		flex-direction: column;
	}
	.title {
		font-size: var(--size-text);
		font-weight: 600;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.author {
		font-size: var(--size-text);
		color: var(--muted);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
</style>
