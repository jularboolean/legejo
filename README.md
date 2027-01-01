<p align="center">
  <img src="web/src/lib/assets/legejo.svg" alt="Legejo" width="150">
</p>

<p align="center">
  <a href="https://legejo.se">Website</a> ·
  <a href="https://hub.docker.com/r/slurvdjur/legejo">Docker Hub</a> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="docs/configuration.md">Configuration</a> ·
  <a href="server/assets/the-legejo-cookbook.epub">The Legejo Cookbook</a>
</p>

<p align="center">
  <a href="https://github.com/jularboolean/legejo/releases"><img src="https://img.shields.io/github/v/release/jularboolean/legejo?label=version" alt="Latest version"></a>
  <a href="https://hub.docker.com/r/slurvdjur/legejo"><img src="https://img.shields.io/docker/pulls/slurvdjur/legejo" alt="Docker pulls"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/jularboolean/legejo" alt="License"></a>
</p>

# Legejo

Legejo is a self-hosted library for your e-books. Upload them, put them on
shelves, and read them in the browser, on a Kobo, in KOReader or in any OPDS
app, with your place following you between devices.

It is built around EPUB, and also keeps PDF files, comics (CBZ) and
audiobooks. It runs as one small container, written in Rust and SvelteKit,
with SQLite built in.

<p>
  <img src="docs/screenshots/library.jpg" alt="The library view, light" width="49%">
  <img src="docs/screenshots/library-dark.jpg" alt="The library view, dark" width="49%">
</p>

## Features

- **Library:** metadata read from the file or looked up in Open Library and
  Libris, and written back into the EPUB. Every EPUB is checked and repaired
  on upload. Series, tags, ratings and duplicate detection.
- **Search:** titles and authors, and, when turned on, the text of all your
  books at once, PDFs, Chinese and Japanese included.
- **A folder of your own (optional):** EPUB, PDF and CBZ files on a NAS or in a
  folder other programs use are read where they lie, and never written to,
  moved or copied. See [Library folder](docs/configuration.md#environment-variables).
- **Reading:** a web reader with themes, highlights, notes and reading aloud.
  It also reads PDF files and comics, and works offline when installed on a
  phone or tablet. A highlight can be shared as a picture, and a PDF taken out
  with your highlights and notes in it.
- **Vocabulary and analysis:** for each book, how far its commonest words
  reach, a study list in order of frequency with English meanings and an
  export to Anki, and a closer look at its language: readability, repeated
  phrases, people, a concordance and the grammar it is written in.
  Esperanto is built in; other languages come as language packs, installed
  with a click from [legejo.se/languages](https://legejo.se/languages).
- **E-readers:** Kobo sync (books, collections, progress and highlights),
  a KOReader sync server, OPDS 1.2 and Send to Kindle. If a Kobo with firmware 6
  fails to sync through your proxy, see
  [An address of its own for Kobo](docs/configuration.md#an-address-of-its-own-for-kobo).
- **Shelves to share:** with users on your instance, with someone on another
  Legejo or a reading app by a private link, and, for free books, with the
  fediverse over ActivityPub. You see what happens on the shelves you share, and
  can get a mail when a shelf you follow has new books.
- **Audiobooks (optional):** each one becomes a private podcast feed for the
  podcast app you already use.
- **Other libraries (optional):** browse OPDS catalogs such as Project
  Gutenberg and fetch a book into your library with one click.
- **AI (optional, off by default):** a read-only MCP server for your own
  assistant, and a librarian that suggests books from your shelves and
  translates passages you select, using a model the operator chooses.
- **Accounts:** several users, invitations, OpenID Connect sign-in, a full
  export, and an interface in English, Swedish, Norwegian Bokmål, Finnish, German,
  French, Spanish, Esperanto, Simplified Chinese, Traditional Chinese, Japanese and Korean.

*The Legejo Cookbook*, the user manual, comes with every new instance and
describes it all in detail.

### What it is not

- Not a comic server: CBZ only, no CBR or webtoon mode.
- Not an audiobook player: listening happens in your podcast app.
- Not an organizer of your folders: Legejo keeps its own copy of the books you
  upload, so that it can repair them and write your corrections into them. Books
  in a library folder are only read.

## Running Legejo

The image is [`slurvdjur/legejo`](https://hub.docker.com/r/slurvdjur/legejo)
for `linux/amd64` and `linux/arm64`.

```sh
curl -O https://raw.githubusercontent.com/jularboolean/legejo/main/docker-compose.yml
docker compose up -d
```

Open <http://localhost:3000> and create the admin account. The first visitor
of a new instance makes it, so on a server reachable from the internet, do it
straight away or set `LEGEJO_ADMIN_PASSWORD` to have it made at the start.

Behind a reverse proxy that terminates TLS, set the instance's public address
on the Admin page or as `LEGEJO_PUBLIC_URL`: Kobo sync, links in mail and
federation need it. Mail and the librarian are set up on the Admin page too.

[Configuration](docs/configuration.md) covers PostgreSQL, book files in S3 or
R2, deployment platforms such as Coolify and Dokploy, and every environment
variable.

## Building from source

```sh
cd web && npm ci && npm run build
cd ../server && LEGEJO_WEB_DIR=../web/build cargo run --release
```

Requires Rust and Node.js 24. [kepubify](https://github.com/pgaskin/kepubify)
in `PATH` enables KEPUB conversion for Kobo devices.

## Built with

[Axum](https://github.com/tokio-rs/axum), [SQLx](https://github.com/launchbadge/sqlx),
[SvelteKit](https://svelte.dev), [epub.js](https://github.com/futurepress/epub.js),
[kepubify](https://github.com/pgaskin/kepubify), [Lucide](https://lucide.dev),
[Inter](https://rsms.me/inter/), [Fraunces](https://fonts.google.com/specimen/Fraunces)
and the [Snowball](https://snowballstem.org) stemmers ([rust-stemmers](https://github.com/CurrySoftware/rust-stemmers)).
Esperanto meanings come from [ESPDIC](http://www.denisowski.org/Esperanto/ESPDIC/espdic_readme.htm)
by Paul Denisowski (CC BY 3.0), built in.

## License

Free software under the [GNU Affero General Public License v3.0](LICENSE).
