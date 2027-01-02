<script lang="ts">
	import BookCover from '#lib/library/BookCover.svelte';
	import Vocabulary from '#lib/library/Vocabulary.svelte';
	import openLibraryIcon from '#lib/assets/openlibrary.svg?raw';
	import { goto, invalidateAll } from '$app/navigation';
	import { ArrowLeft, BookMarked, BookOpen, Bookmark, BookmarkCheck, Check, ChevronLeft, ChevronRight, CircleCheck, Download, HardDriveDownload, RotateCcw, FileWarning, Highlighter, Layers, Pencil, Send, TabletSmartphone, Tag, Wrench } from '@lucide/svelte';
	import { formatLength } from '#lib/audio';
	import { canRepair, fixedList, issueText, needsAttention } from '#lib/health';
	import { getLocale, t } from '#lib/i18n';
	import { dateLocale, formatDate } from '#lib/dates';
	import { onOpenLibrary } from '#lib/library';
	import { splitAuthors } from '#lib/library/authors';
	import { authorYears, yearsText, type Years } from '#lib/library/authorYears';
	import MoreByAuthor from '#lib/library/MoreByAuthor.svelte';
	import { fedHost } from '#lib/fed';
	import { licenseName, licenseUrl } from '#lib/license';
	import { renderMarkdown } from '#lib/markdown';
	import { formatPublished } from '#lib/pubdate';
	import ConfirmDialog from '#lib/ConfirmDialog.svelte';
	import Rating from '#lib/Rating.svelte';
	import { localPercent } from '#lib/reader/progress';
	import { minutesFor, roughly } from '#lib/readingTime';
	import { availability, fileVersion, removeBook, saveBook, savedVersion } from '#lib/offline/store';
	import type { PageData } from './$types';

	let authorYearsByKey = $state<Record<string, Years>>({});
	$effect(() => {
		authorYears().then((y) => (authorYearsByKey = y));
	});

	let { data }: { data: PageData } = $props();

	const book = $derived(data.book);

	// Saved on the device, for reading without the network (lib/offline).
	const offline = availability();
	let onDevice = $state<boolean | null>(null);
	/** Books the reader opens (and that can be saved on the device to read there): EPUB and PDF. */
	const readHere = (b: { format: string }) => b.format === 'epub' || b.format === 'pdf' || b.format === 'cbz';
	let saving = $state<number | null>(null);
	let offlineError = $state('');
	$effect(() => {
		const current = book;
		onDevice = null;
		offlineError = '';
		if (!readHere(current) || offline === 'unsupported') return;
		savedVersion(current.id)
			.then((version) => {
				if (book.id !== current.id) return;
				onDevice = version !== null;
				// The file has changed since it was saved: bring the device's copy up to date.
				if (version !== null && version !== fileVersion(current) && saving === null) keepOnDevice(true);
			})
			.catch(() => (onDevice = false));
	});
	async function keepOnDevice(quiet = false) {
		const current = book;
		if (!data.user) return;
		if (!quiet) saving = 0;
		offlineError = '';
		try {
			await saveBook(current, data.user.id, quiet ? undefined : (fraction) => (saving = fraction));
			if (book.id === current.id) onDevice = true;
		} catch (err) {
			if (!quiet) offlineError = (err as Error)?.name === 'QuotaExceededError' ? t('offline.noRoom') : t('offline.saveFailed');
		}
		if (!quiet) saving = null;
	}
	async function dropFromDevice() {
		await removeBook(book.id).catch(() => {});
		onDevice = false;
	}

	let resetOpen = $state(false);
	let readBusy = $state(false);
	async function setRead(read: boolean) {
		resetOpen = false;
		readBusy = true;
		try {
			const res = await fetch(`/api/books/${book.id}/read`, {
				method: 'PUT',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ read })
			});
			if (res.ok) await invalidateAll();
		} catch {
			// Nothing changed; the buttons stay as they were.
		}
		readBusy = false;
	}
	const readDateFmt = $derived(new Intl.DateTimeFormat(dateLocale(getLocale()), { dateStyle: 'medium' }));

	let kindleState = $state<'idle' | 'sending' | 'sent'>('idle');
	let kindleError = $state('');
	async function sendToKindle() {
		kindleState = 'sending';
		kindleError = '';
		try {
			const res = await fetch(`/api/books/${book.id}/kindle`, { method: 'POST' });
			if (res.ok) {
				kindleState = 'sent';
				return;
			}
			const code = (await res.json().catch(() => null))?.error;
			kindleError =
				code === 'too-large' ? t('kindle.tooLarge') : code === 'too-many' ? t('kindle.tooMany') : t('kindle.failed');
		} catch {
			kindleError = t('common.network');
		}
		kindleState = 'idle';
	}
	const descriptionHtml = $derived(book.description ? renderMarkdown(book.description) : '');

	function seriesLabel(name: string, index: number | null): string {
		if (index == null) return name;
		const n = Number.isInteger(index) ? String(index) : String(index);
		return `${name} #${n}`;
	}

	// The server reports progress across devices; a server without the progress
	// API leaves the reader's own copy in this browser.
	const progress = $derived(book.progress_percent ?? localPercent(book.id));
	/** The whole book and, partway through, what is left, at the owner's pace. */
	const readingTime = $derived.by(() => {
		const r = book.reading_time;
		if (!r) return null;
		const whole = roughly(minutesFor(r.chars, r.pace));
		if (!whole) return null;
		const left = progress !== null && progress > 0 && progress < 0.99 ? roughly(minutesFor(r.chars * (1 - progress), r.pace)) : null;
		const pace = r.pace.toLocaleString(getLocale());
		return {
			line: t(r.paced_by > 0 ? 'book.readingTime.own' : 'book.readingTime', { time: whole }),
			left: left ? t('book.readingTimeLeft', { time: left }) : null,
			about: r.paced_by > 0 ? t('book.readingPace.own', { pace }) : t('book.readingPace.common', { pace })
		};
	});
	// Read, or read again from the start: by hand, whatever the position says.
	const finished = $derived(!!book.read_at || (progress !== null && progress >= 0.99));

	// Shown at once; the server's value takes over when the reload lands.
	// Want-to-read: shown at once, confirmed by the reload.
	let pendingWant = $state<boolean | undefined>(undefined);
	const wanted = $derived(pendingWant ?? book.want_to_read);

	async function toggleWant() {
		const want = !wanted;
		pendingWant = want;
		try {
			const res = await fetch(`/api/books/${book.id}/want`, {
				method: 'PUT',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ want })
			});
			if (res.ok) await invalidateAll();
		} finally {
			pendingWant = undefined;
		}
	}

	let pendingRating = $state<number | null | undefined>(undefined);
	const rating = $derived(pendingRating !== undefined ? pendingRating : book.rating);

	async function rate(value: number | null) {
		pendingRating = value;
		try {
			const res = await fetch(`/api/books/${book.id}/rating`, {
				method: 'PUT',
				headers: { 'content-type': 'application/json' },
				body: JSON.stringify({ rating: value })
			});
			if (res.ok) await invalidateAll();
		} finally {
			pendingRating = undefined;
		}
	}

	let restoring = $state(false);

	async function sendToKobo() {
		restoring = true;
		try {
			const res = await fetch(`/api/books/${book.id}/kobo-restore`, { method: 'POST' });
			if (res.ok) await invalidateAll();
		} finally {
			restoring = false;
		}
	}

	// The health check: what is wrong with the file, and what a repair would mend.
	// Issues that call for something to be done are shown up front; the rest
	// is detail, folded away.
	const health = $derived(book.health);
	const attention = $derived((health?.issues ?? []).filter(needsAttention));
	const details = $derived((health?.issues ?? []).filter((i) => !needsAttention(i)));
	const repairable = $derived(attention.some((i) => canRepair(i, book)));
	let repairing = $state(false);
	let repairFailed = $state(false);

	// A missing file can still be read from a copy saved on this device.
	const readable = $derived(readHere(book) && (book.folder !== 'missing' || onDevice === true));

	// A book of the library folder: its file is not written to, so a repair
	// needs a copy of it in the library first.
	let copying = $state(false);
	let copyFailed = $state(false);

	async function copyIntoLibrary() {
		copying = true;
		copyFailed = false;
		try {
			const res = await fetch(`/api/books/${book.id}/copy`, { method: 'POST' });
			if (res.ok) await invalidateAll();
			else copyFailed = true;
		} catch {
			copyFailed = true;
		} finally {
			copying = false;
		}
	}

	async function repairFile() {
		repairing = true;
		repairFailed = false;
		try {
			const res = await fetch(`/api/books/${book.id}/repair`, { method: 'POST' });
			if (res.ok) await invalidateAll();
			else repairFailed = true;
		} catch {
			repairFailed = true;
		} finally {
			repairing = false;
		}
	}

	function formatSize(bytes: number): string {
		if (bytes >= 1024 * 1024) return (bytes / 1024 / 1024).toFixed(1) + ' MB';
		return Math.max(1, Math.round(bytes / 1024)) + ' kB';
	}

	// Open Library's mark, drawn in white in its file, in the colour of the link.
	const openLibraryMark = openLibraryIcon
		.replace(/<\?xml[^>]*>\s*/, '')
		.replace(/fill="#(?:fff|ffffff)"/gi, 'fill="currentColor"')
		.replace('<svg ', '<svg aria-hidden="true" ');
</script>

<div class="topline">
	<a class="back" href="/"><ArrowLeft size={13} /> {t('book.back')}</a>
	<!-- On a phone the way to edit stands up here, clear of the title. -->
	<a class="edit-btn edit-top" href={`/books/${book.id}/edit`}><Pencil size={13} /> {t('book.edit')}</a>
</div>

<div class="detail">
	<div class="side">
		<div class="cover turning">
			{#if book.has_cover}
				<img src={`/api/books/${book.id}/cover?v=${encodeURIComponent(book.updated_at ?? book.created_at)}`} alt={book.title} />
			{:else}
				<BookCover title={book.title} author={book.author} format={book.format} />
			{/if}
		</div>
		{#if progress !== null}
			<div
				class="progress"
				role="progressbar"
				aria-valuemin="0"
				aria-valuemax="100"
				aria-valuenow={Math.round(progress * 100)}
				aria-label={t('book.progress', { percent: Math.round(progress * 100) })}
				title={t('book.progress', { percent: Math.round(progress * 100) })}
			>
				<span style:width={`${Math.round(progress * 100)}%`}></span>
			</div>
		{/if}
		{#if readingTime}
			<p class="elsewhere" title={readingTime.about}>
				{readingTime.line}{#if readingTime.left}<br />{readingTime.left}{/if}
			</p>
		{/if}
		{#if (book.reader_minutes ?? 0) > 0}
			<p class="elsewhere">{t('book.readerTime', { time: formatLength((book.reader_minutes ?? 0) * 60) })}</p>
		{/if}
		{#if (book.kobo_minutes ?? 0) > 0}
			<p class="elsewhere">{t('book.koboTime', { time: formatLength((book.kobo_minutes ?? 0) * 60) })}</p>
		{/if}
		{#if !readHere(book)}<p class="elsewhere">{t('book.readElsewhere', { format: book.format.toUpperCase() })}</p>{/if}
		{#if readable && finished}
			<!-- A finished book opens as a visit, leaving it finished; reading it again starts over. -->
			<a class="read" href={`/books/${book.id}/read?reread=1`}>
				<RotateCcw size={15} />
				{t('book.reread')}
			</a>
			<a class="download" href={`/books/${book.id}/read`}>
				<BookOpen size={14} />
				{t('book.browse')}
			</a>
		{:else if readable}
			<a class="read" href={`/books/${book.id}/read`}>
				<BookOpen size={15} />
				{progress !== null ? t('book.continue') : t('book.read')}
			</a>
		{/if}
		{#if book.folder !== 'missing'}
			<a class="download" href={`/api/books/${book.id}/file`} download>
				<Download size={14} />
				{t('book.download', { format: book.format.toUpperCase() })}
			</a>
		{/if}
		{#if readable && offline === 'ready' && onDevice !== null}
			{#if saving !== null}
				<button type="button" class="want" disabled>
					<HardDriveDownload size={14} />
					{t('offline.saving', { percent: Math.round(saving * 100) })}
				</button>
			{:else if onDevice}
				<button type="button" class="want on" aria-pressed="true" title={t('offline.remove')} onclick={dropFromDevice}>
					<CircleCheck size={14} />
					{t('offline.saved')}
				</button>
			{:else}
				<button type="button" class="want" aria-pressed="false" onclick={() => keepOnDevice()}>
					<HardDriveDownload size={14} />
					{t('offline.save')}
				</button>
			{/if}
			{#if offlineError}<p class="kindle-error" role="alert">{offlineError}</p>{/if}
		{:else if readable && offline === 'install'}
			<p class="elsewhere">{t('offline.installHint')}</p>
		{/if}
		{#if data.sendToKindle && book.format !== 'cbz' && book.folder !== 'missing'}
			<button type="button" class="want" disabled={kindleState === 'sending'} onclick={sendToKindle}>
				<Send size={14} />
				{kindleState === 'sending' ? t('kindle.sending') : kindleState === 'sent' ? t('kindle.sent') : t('kindle.send')}
			</button>
			{#if kindleError}<p class="kindle-error" role="alert">{kindleError}</p>{/if}
		{/if}
		<button type="button" class="want" class:on={wanted} aria-pressed={wanted} onclick={toggleWant}>
			{#if wanted}<BookmarkCheck size={14} />{:else}<Bookmark size={14} />{/if}
			{wanted ? t('book.wanted') : t('book.want')}
		</button>
		{#if finished}
			<button type="button" class="want on" disabled={readBusy} onclick={() => (resetOpen = true)}>
				<Check size={14} />
				{t('book.markUnread')}
			</button>
			{#if book.read_at}<p class="elsewhere">{t('book.markedRead', { date: readDateFmt.format(new Date(book.read_at)) })}</p>{/if}
		{:else}
			<button type="button" class="want" disabled={readBusy} onclick={() => setRead(true)}>
				<Check size={14} />
				{t('book.markRead')}
			</button>
			{#if progress !== null}
				<button type="button" class="want" disabled={readBusy} onclick={() => (resetOpen = true)}>
					<RotateCcw size={14} />
					{t('book.resetTitle').replace(/\?$/, '')}
				</button>
			{/if}
		{/if}
	</div>

	<ConfirmDialog
		open={resetOpen}
		title={t('book.resetTitle')}
		message={t('book.resetConfirm')}
		confirmLabel={finished ? t('book.markUnread') : t('book.resetTitle').replace(/\?$/, '')}
		cancelLabel={t('common.cancel')}
		onconfirm={() => setRead(false)}
		oncancel={() => (resetOpen = false)}
	/>

	<div class="info">
		<div class="headline">
			<div>
				<h1>{book.title}</h1>
				{#if book.author}
					{@const people = splitAuthors(book.author)}
					<p class="author">
						{#if people.length === 0}
							{book.author}
						{:else}
							{#each people as person, i (person.key)}
								{#if i > 0}<span class="sep">, </span>{/if}
								<a href={`/?author=${encodeURIComponent(person.key)}`} title={t('authors.showBooks', { name: person.name })}>{person.name}</a>{#if yearsText(authorYearsByKey[person.key])}<span class="years">&nbsp;({yearsText(authorYearsByKey[person.key])})</span>{/if}
							{/each}
						{/if}
					</p>
				{/if}
				{#if book.series}
					<p class="series">
						<a href={`/series/${encodeURIComponent(book.series)}`} title={t('book.series')}>
							<Layers size={13} />
							{seriesLabel(book.series, book.series_index)}
						</a>
					</p>
					{#if book.previous_in_series || book.next_in_series}
						<p class="series-nav">
							{#if book.previous_in_series}
								<a href={`/books/${book.previous_in_series.id}`} title={t('book.previousInSeries')}>
									<ChevronLeft size={13} />
									{book.previous_in_series.title}
								</a>
							{/if}
							{#if book.next_in_series}
								<a href={`/books/${book.next_in_series.id}`} title={t('book.nextInSeries')}>
									{t('book.nextInSeries')}: {book.next_in_series.title}
									<ChevronRight size={13} />
								</a>
							{/if}
						</p>
					{/if}
				{/if}
				{#if book.annotation_count > 0}
					<p class="notes">
						<Highlighter size={13} />
						<!-- To this book's highlights among all of them, on My notes. -->
						<a href={`/notes#book-${book.id}`}>{book.annotation_count === 1 ? t('book.annotationsOne') : t('book.annotations', { count: book.annotation_count })}</a>
						·
						<a href={`/api/books/${book.id}/annotations/export`} download>{t('book.annotationsExport')}</a>
						{#if book.format === 'pdf'}
							·
							<a href={`/api/books/${book.id}/annotated`} download>{t('book.annotatedPdf')}</a>
						{/if}
					</p>
				{/if}
				<div class="rating"><Rating value={rating} onchange={rate} /></div>
			</div>
			<a class="edit-btn" href={`/books/${book.id}/edit`}><Pencil size={13} /> {t('book.edit')}</a>
		</div>

		{#if book.folder === 'missing'}
			<p class="kobo-removed" role="status">
				<FileWarning size={14} />
				<span>{t('folder.missing')}</span>
			</p>
		{/if}

		{#if attention.length > 0}
			<section class="health" aria-label={t('health.heading')}>
				<h2><FileWarning size={14} /> {t('health.title')}</h2>
				<ul>
					{#each attention as issue (issue.code)}
						<li>
							{issueText(issue)}
							{#if !canRepair(issue, book) && (issue.code === 'no_language' || issue.code === 'no_cover')}
								<a href={`/books/${book.id}/edit`}>{t('health.toEdit')}</a>
							{/if}
						</li>
					{/each}
				</ul>
				{#if repairable && book.folder === 'here'}
					<p class="in-folder">{t('folder.repairHint')}</p>
				{:else if repairable && !book.folder}
					<button type="button" class="ghost" disabled={repairing} onclick={repairFile}>
						<Wrench size={13} />
						{repairing ? t('health.repairing') : t('health.repair')}
					</button>
				{/if}
				{#if repairFailed}<p class="error">{t('health.repairFailed')}</p>{/if}
			</section>
		{/if}

		{#if book.kobo_removed}
			<p class="kobo-removed">
				<TabletSmartphone size={14} />
				<span>{t('book.koboRemoved')}</span>
				<button type="button" class="ghost" disabled={restoring} onclick={sendToKobo}>
					{t('book.koboRestore')}
				</button>
			</p>
		{/if}

		{#if book.category || book.tags.length > 0 || book.shelves.length > 0}
			<div class="chips">
				{#if book.category}
					<span class="chip category" title={t('book.category')}>
						<Layers size={11} />
						{book.category}
					</span>
				{/if}
				{#each book.tags as tag (tag)}
					<a class="chip tag" href={`/?tag=${encodeURIComponent(tag)}`} title={t('book.tagLink', { tag })}>
						<Tag size={11} />
						{tag}
					</a>
				{/each}
				{#each book.shelves as shelf (shelf.id)}
					<a class="chip shelf" href={`/shelves/${shelf.id}`} title={t('book.shelves')}>
						<BookMarked size={11} />
						{shelf.name}
					</a>
				{/each}
			</div>
		{/if}

		{#if data.words}<Vocabulary bookId={book.id} part="study" />{/if}

		{#if descriptionHtml}
			<div class="description">{@html descriptionHtml}</div>
		{:else}
			<p class="nodesc">{t('book.noDescription')}</p>
		{/if}

		<dl>
			{#if book.language}<dt>{t('book.language')}</dt><dd>{book.language}</dd>{/if}
			{#if book.format !== 'epub'}<dt>{t('book.format')}</dt><dd>{book.format.toUpperCase()}</dd>{/if}
			{#if book.first_published != null}<dt>{t('book.firstPublished')}</dt><dd>{book.first_published}</dd>{/if}
			{#if book.published}<dt>{t('book.edition')}</dt><dd>{formatPublished(book.published, getLocale())}</dd>{/if}
			{#if book.publisher}<dt>{t('book.publisher')}</dt><dd>{book.publisher}</dd>{/if}
			{#if book.isbn}
				<dt>{t('book.isbn')}</dt>
				<dd class="isbn">
					{book.isbn}
					{#if onOpenLibrary(book)}
					<a
						class="open-library"
						href={`https://openlibrary.org/search?q=${encodeURIComponent(book.isbn.replace(/[^0-9Xx]/g, ''))}`}
						target="_blank"
						rel="noopener noreferrer"
						title={t('book.openLibrary')}
						aria-label={t('book.openLibrary')}
					>{@html openLibraryMark}</a>
					{/if}
				</dd>
			{/if}
			{#if book.libris_id}
				<dt>{t('book.libris')}</dt>
				<dd><a href={`https://libris.kb.se/bib/${book.libris_id}`} target="_blank" rel="noreferrer">{book.libris_id}</a></dd>
			{/if}
			{#if book.license}
				<dt>{t('book.license')}</dt>
				<dd>
					{#if licenseUrl(book.license)}
						<a href={licenseUrl(book.license)} target="_blank" rel="noreferrer">{licenseName(book.license)}</a>
					{:else}
						{licenseName(book.license)}
					{/if}
					{#if book.license === 'pd' && book.author_death_year != null}
						({t('book.licenseDied', { year: book.author_death_year })})
					{/if}
					{#if book.license_source_url}
						· <a href={book.license_source_url} target="_blank" rel="noreferrer">{t('book.licenseSource')}</a>
					{/if}
				</dd>
			{/if}
			{#if book.fed_source}
				<dt>{t('book.fedSource')}</dt>
				<dd class="fed-source"><a href={book.fed_source} target="_blank" rel="noreferrer">{fedHost(book.fed_source)}</a></dd>
			{/if}
			<dt>{t('book.fileSize')}</dt><dd>{formatSize(book.file_size)}</dd>
			{#if book.folder}
				<dt>{t('folder.label')}</dt>
				<dd class="folder">
					<span title={t('folder.about')}>{book.folder_path}</span>
					{#if book.folder === 'here'}
						<button type="button" class="ghost" disabled={copying} onclick={copyIntoLibrary}>
							{copying ? t('folder.copying') : t('folder.copy')}
						</button>
					{/if}
					{#if copyFailed}<span class="copy-failed" role="alert">{t('folder.copyFailed')}</span>{/if}
				</dd>
			{/if}
			{#if health}
				<dt>{t('health.heading')}</dt>
				<dd>
					{attention.length === 0
						? t('health.ok')
						: attention.length === 1
							? t('health.remark')
							: t('health.remarks', { count: attention.length })}
					{#if health.fixed.length > 0}
						<span class="fixed">· {t('upload.repaired', { list: fixedList(health) })}</span>
					{/if}
				</dd>
			{/if}
			<dt>{t('book.added')}</dt><dd>{formatDate(book.created_at, getLocale())}</dd>
		</dl>

		{#if data.words}<Vocabulary bookId={book.id} part="stats" />{/if}

		{#if details.length > 0}
			<details class="file-details">
				<summary>{t('health.details')}</summary>
				<p>{t('health.readable')}</p>
				<ul>
					{#each details as issue (issue.code)}
						<li>
							{issueText(issue)}
							{#if issue.examples?.length}
								<span class="examples">{issue.examples.join(' · ')}</span>
							{/if}
						</li>
					{/each}
				</ul>
			</details>
		{/if}

		{#if !data.offline}<MoreByAuthor bookId={book.id} author={book.author} />{/if}
	</div>
</div>

<style>
	.years {
		color: var(--muted);
		font-size: 0.9em;
	}
	.topline {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 1rem;
		margin-bottom: 1.25rem;
	}
	.back {
		display: inline-flex;
		align-items: center;
		gap: 0.3rem;
		color: var(--muted);
	}
	.edit-btn.edit-top {
		display: none;
	}
	@media (max-width: 40rem) {
		.edit-btn.edit-top {
			display: inline-flex;
		}
		.headline > .edit-btn {
			display: none;
		}
	}
	.isbn {
		display: flex;
		align-items: center;
		gap: 0.5rem;
	}
	/* Open Library's mark in the page's own ink, and in the pigeons'
	   turquoise when the page is dark. */
	.open-library {
		display: inline-flex;
		color: var(--fg);
		opacity: 0.85;
	}
	.open-library:hover {
		opacity: 1;
	}
	.open-library :global(svg) {
		width: auto;
		height: 1rem;
	}
	:global(:root[data-design='dark']) .open-library {
		color: #8ba7b0;
	}
	@media (prefers-color-scheme: dark) {
		:global(:root:not([data-design])) .open-library {
			color: #8ba7b0;
		}
	}
	.detail {
		display: grid;
		grid-template-columns: 14rem 1fr;
		gap: 2rem;
		align-items: start;
	}
	@media (max-width: 40rem) {
		.detail {
			grid-template-columns: 1fr;
		}
		.side {
			max-width: 14rem;
		}
	}
	.cover {
		aspect-ratio: 2 / 3;
		border-radius: 3px 8px 8px 3px;
		overflow: hidden;
		background: var(--card);
		border: 1px solid var(--border);
		display: flex;
		box-shadow: var(--shadow);
	}
	.cover img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
	.progress {
		height: 3px;
		margin-top: 0.6rem;
		border-radius: 2px;
		background: var(--border);
		overflow: hidden;
	}
	.progress span {
		display: block;
		height: 100%;
		background: var(--mark);
	}
	.read {
		min-height: var(--control);
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 0.4rem;
		margin-top: 0.75rem;
		padding: 0.5rem 0.8rem;
		border-radius: var(--radius);
		background: var(--accent);
		color: var(--bg);
		font-size: var(--size-text);
		font-weight: 600;
	}
	.read:hover {
		text-decoration: none;
		filter: brightness(1.08);
	}
	.download {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 0.4rem;
		margin-top: 0.6rem;
		font-size: var(--size-text);
	}
	.elsewhere {
		margin: 0.7rem 0 0;
		font-size: var(--size-text);
		color: var(--muted);
		text-align: center;
	}
	.kindle-error {
		margin: 0.3rem 0 0;
		font-size: var(--size-text);
		color: var(--danger);
	}
	.want {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 0.4rem;
		margin-top: 0.45rem;
		width: 100%;
		background: none;
		border: 1px solid var(--border);
		color: var(--fg);
		font-size: var(--size-text);
		font-weight: 500;
	}
	.want:hover {
		border-color: var(--accent);
		filter: none;
	}
	.want.on {
		border-color: var(--accent);
		color: var(--accent);
	}
	.headline {
		display: flex;
		align-items: start;
		justify-content: space-between;
		gap: 1rem;
	}
	h1 {
		margin: 0;
		font-size: var(--size-title);
	}
	.author {
		margin: 0.25rem 0 0;
		color: var(--muted);
	}
	.author a {
		color: inherit;
		text-decoration: none;
		border-bottom: 1px dotted var(--muted);
	}
	.author a:hover {
		color: var(--accent);
		border-bottom-color: var(--accent);
	}
	.edit-btn {
		flex-shrink: 0;
		display: inline-flex;
		align-items: center;
		gap: 0.35rem;
		border: 1px solid var(--border);
		border-radius: var(--radius);
		padding: 0.3rem 0.75rem;
		font-size: var(--size-text);
		color: var(--fg);
	}
	.edit-btn:hover {
		text-decoration: none;
		border-color: var(--accent);
	}
	.chips {
		display: flex;
		flex-wrap: wrap;
		gap: 0.4rem;
		margin-top: 0.9rem;
	}
	.chip {
		display: inline-flex;
		align-items: center;
		gap: 0.3rem;
		font-size: var(--size-text);
		padding: 0.15rem 0.6rem;
		border-radius: 99px;
		border: 1px solid var(--border);
		color: var(--muted);
	}
	.chip.category {
		border-color: var(--accent);
		color: var(--accent);
	}
	.chip.shelf {
		border-color: var(--gold);
		color: var(--gold);
	}
	a.chip.shelf:hover,
	a.chip.tag:hover {
		text-decoration: none;
		background: var(--card);
	}
	a.chip.tag:hover {
		color: var(--fg);
	}
	/* A tag is a label, a shelf a place: smaller and square-cornered. */
	.chip.tag {
		font-size: var(--size-small);
		padding: 0.05rem 0.4rem;
		border-radius: 2px;
		gap: 0.25rem;
	}
	.series {
		margin: 0.3rem 0 0;
		font-size: var(--size-text);
	}
	.series a {
		display: inline-flex;
		align-items: center;
		gap: 0.35rem;
		color: var(--gold);
	}
	.notes {
		flex-wrap: wrap;
		display: flex;
		align-items: center;
		gap: 0.35rem;
		margin: 0.3rem 0 0;
		font-size: var(--size-text);
		color: var(--muted);
	}
	.series-nav {
		display: flex;
		flex-wrap: wrap;
		gap: 0.3rem 1.25rem;
		margin: 0.3rem 0 0;
		font-size: var(--size-text);
	}
	.series-nav a {
		display: inline-flex;
		align-items: center;
		gap: 0.25rem;
		color: var(--muted);
	}
	.series-nav a:hover {
		color: var(--accent);
	}
	.folder {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.3rem 0.6rem;
		overflow-wrap: anywhere;
	}
	.folder button {
		padding: 0.1rem 0.5rem;
		font-size: var(--size-text);
	}
	.copy-failed {
		color: var(--danger);
	}
	.in-folder {
		margin: 0.5rem 0 0;
	}
	.kobo-removed {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.5rem;
		margin: 1rem 0 0;
		padding: 0.5rem 0.75rem;
		border: 1px solid var(--border);
		border-radius: var(--radius);
		background: var(--card);
		font-size: var(--size-text);
		color: var(--muted);
	}
	.health {
		margin: 1rem 0 0;
		padding: 0.6rem 0.8rem;
		border: 1px solid var(--border);
		border-left: 3px solid var(--gold, var(--accent));
		border-radius: var(--radius);
		background: var(--card);
		font-size: var(--size-text);
	}
	.health h2 {
		display: flex;
		align-items: center;
		gap: 0.4rem;
		margin: 0 0 0.35rem;
		font-family: inherit;
		font-size: var(--size-text);
		font-weight: 600;
	}
	.health ul {
		margin: 0 0 0.5rem;
		padding-left: 1.1rem;
		display: flex;
		flex-direction: column;
		gap: 0.2rem;
	}
	.health ul:last-child {
		margin-bottom: 0;
	}
	.file-details {
		margin-top: 0.9rem;
		font-size: var(--size-text);
		color: var(--muted);
	}
	.file-details summary {
		cursor: pointer;
	}
	.file-details p {
		margin: 0.4rem 0 0.3rem;
	}
	.file-details ul {
		margin: 0;
		padding-left: 1.1rem;
		display: flex;
		flex-direction: column;
		gap: 0.2rem;
	}
	.examples {
		display: block;
		font-size: var(--size-small);
		overflow-wrap: anywhere;
	}
	.health .error {
		margin: 0.4rem 0 0;
	}
	.fixed {
		color: var(--muted);
	}
	.kobo-removed span {
		flex: 1;
		min-width: 12rem;
	}
	.rating {
		margin: 0.55rem 0 0 -0.15rem;
	}
	.series a:hover {
		color: var(--accent);
		text-decoration: none;
	}
	.description {
		margin-top: 1.25rem;
		max-width: 42rem;
	}
	.description :global(p:first-child) {
		margin-top: 0;
	}
	.nodesc {
		margin-top: 1.25rem;
		color: var(--muted);
		font-style: italic;
	}
	dl {
		margin-top: 1.5rem;
		display: grid;
		grid-template-columns: max-content 1fr;
		gap: 0.3rem 1.25rem;
		font-size: var(--size-text);
	}
	dt {
		color: var(--muted);
	}
	dd {
		margin: 0;
	}
</style>
