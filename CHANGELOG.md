# Changelog

What changed in each release of Legejo, newest first. Versions follow
[semantic versioning](https://semver.org); every release is published as a
container image with the same tag.

## 1.56.0 (2027-01-02)

- **A new light theme.** Ink on warm parchment, after the medieval pictures on
  the shelves, with the red of the rubrics for where one is and the pigeons'
  blue grey for what can be pressed. The sidebar stands at the edge of the
  window in every theme, and buttons, fields and text keep to one set of sizes.
  The colours of the dark theme and Zamenhof are as they were.

## 1.55.0 (2027-01-01)

- **A library folder, read in place.** With `LEGEJO_LIBRARY_DIR` Legejo reads
  the EPUB, PDF and CBZ files of a folder where they lie, and never writes to,
  moves or deletes anything there; it may be mounted read-only. A file that is
  moved or renamed keeps its reading position and notes, and one that is gone
  is marked as missing until it is back. **Copy into the library** makes a copy
  that can be repaired. Suggested by @TenviLi.

## 1.54.0 (2026-12-26)

- **An address of its own for Kobo.** `LEGEJO_KOBO_URL` names a second address
  of the instance for Kobo devices, for one that fails to sync through the proxy
  in front of the public address, as has been seen with Kobo firmware 6 behind
  Cloudflare. Without it nothing changes. How to set it up is in
  [the configuration guide](docs/configuration.md#an-address-of-its-own-for-kobo).

## 1.53.1 (2026-12-22)

- **Only the language in use is loaded.** Every interface language was part
  of the web's first files, so each reader fetched all twelve. They are now
  fetched when chosen, and the login page loads 366 kB of scripts instead of
  more than 1,300 kB. Changing language still works offline.

## 1.53.0 (2026-12-22)

- **Chinese, Japanese and Korean interface.** The web can now be read in
  Simplified Chinese, Traditional Chinese, Japanese and Korean; choose the
  language under Account. Thanks to @TenviLi for the translations.
  Corrections from native speakers, of Japanese and Korean above all, are
  welcome as issues or pull requests.
- **Highlights translated into the right Chinese.** A reader who has chosen
  Simplified or Traditional Chinese gets translations of highlights written
  in those characters.

## 1.52.0 (2026-12-22)

- **Search inside Chinese and Japanese books.** The search inside the books
  took a run of characters written without spaces as one word, so only its
  start could be found. Each Chinese character and Japanese kana is now
  indexed on its own, and a search for several finds them in a row anywhere
  in the text. Text already indexed is indexed again in the background after
  the update. Thanks to @TenviLi for the report and for testing.
- **Vite 8.4.4** in the web build, with a fix for a security advisory about
  its development server, which the released image does not contain.

## 1.51.2 (2026-12-07)

- **Dates in one style.** "Added" on the book page, "since" in Admin →
  Users, the federation admin and the fediverse page showed raw ISO dates;
  they now read like every other date in the web (`7 Dec 2026`).

## 1.51.1 (2026-12-06)

- **rsa 0.10.** The federation signs its requests with the instance's
  private key, and rsa 0.9 leaked timing information about that key (the
  Marvin attack, RUSTSEC-2023-0071). Keys made by earlier versions keep
  working.

## 1.51.0 (2026-12-06)

- **Listen on a unix socket.** `LEGEJO_ADDR` can now be a path to a unix
  socket, an abstract socket (`@name`), or a socket handed over by systemd
  socket activation (`sd-listen`), besides `ip:port`. `legejo healthcheck`
  reaches the server over a unix socket too. Thanks to @quantenzitrone.
- **DOMPurify 3.5.0**, with fixes for two security advisories.

## 1.50.3 (2026-12-06)

- **A warning when a setting is given twice.** When both `NAME` and
  `NAME_FILE` are set, `NAME` wins and the file is not read; the log now
  says so at startup, and the configuration docs and the handbook mention
  it.

## 1.50.2 (2026-12-03)

- **The S3 keys can be read from files.** `AWS_ACCESS_KEY_ID`,
  `AWS_SECRET_ACCESS_KEY` and `AWS_SESSION_TOKEN` now accept the `_FILE`
  form like every other setting, so no secret needs to be in the
  environment. The handbook shows how to use systemd credentials.
- **kepubify no longer sees Legejo's secrets.** It is started with a
  bare environment.

## 1.50.1 (2026-11-24)

- **Search engines are asked to leave the instance out.** Every page, the
  sign-in page too, now says `noindex`, and `robots.txt` keeps crawlers out
  of the API and the feeds. An instance that was already in a search
  engine drops out once the engine has looked again. To let the public
  pages of federated shelves be found, an admin turns on **Let search
  engines find the federated shelves**; everything else stays out.

## 1.50.0 (2026-11-19)

- **Highlights removed on a Kobo wait in a trash.** For 30 days they stand at
  the foot of My notes, under Removed on the Kobo, where Restore brings one
  back, also to the device at its next sync.
- **Esperanto words taken apart.** Looking up a word built from a root and
  affixes shows its parts as Reta Vortaro marks them, each explained in your
  language: *mal·san·ul·ej·o*, the opposite, health, a person, a place, a
  noun.
- **Authors' life years** beside their names on the Authors page and a
  book's page, where Wikidata has given them.
- **More by the same author** under a book's details: your other books by
  that author, however the name is written.
- **Fixes in the reader.** A book opened in a background tab no longer fails
  with "could not be opened" when its tab is shown later. The panels for
  contents, notes and settings no longer close when a selection is dragged
  out of them, and slide in only when the system allows motion. The
  highlight bar and the reading-aloud bar no longer sit partly under the
  status line, and their buttons are larger on touch screens.

## 1.49.0 (2026-11-19)

- **Mail about the shelves you follow.** When books have been put on a shelf
  you follow, you get a mail listing them: at most one a day, an hour after
  the first new book, with only what is new since you last looked. It needs
  mail set up on the instance and an address on your account, and is turned
  off on the account page's Options tab.
- **See what happened on a shelf you share.** The clock beside Edit on your
  own shelf opens its activity: who started or stopped following it, who
  took a copy of a book, what was downloaded through each private link, and
  for a federated shelf, who follows it from other instances and which books
  were fetched from there. Only you see it, and it starts with this version.

## 1.48.0 (2026-11-14)

- **My library by series.** A third button beside the grid and the list,
  **By series**, shows one card per series, with a cover, how many books it
  has and how many of them you have read; the books in no series follow.
  **Series** in the menu leads there once you have more than one series.
  Thanks to RobioEpo for the idea.
- **A series' page tells where you are in it:** how many of its books you
  have read, a button to the one to go on with, and which numbers are
  missing from your library.
- **Put many books in a series at once.** In **Select**, **Series** sets the
  series on the marked books, and can number them 1, 2, 3 in the order the
  library shows them, or takes them out of their series.
- **Tags lead somewhere.** A tag on a book's page opens the library showing
  the books that have it, and the **Filter** menu lists your tags with how
  many books each has. A tag is now drawn smaller and square, so it is not
  taken for a shelf.
- Series names that differ only in case, such as "Det Stora Århundradet" and
  "Det stora århundradet", are one series, also with letters beyond A–Z on
  SQLite.

## 1.47.3 (2026-11-12)

- **Images are left out of a book's text.** The text that search, the
  analysis, the vocabulary and the reading time go by held each image's alt
  text, which converters often set to "image", "images" or a file name: a
  search for "image" found books full of pictures, and their analysis listed
  phrases such as "image images". Books whose text had it are read again by
  the search in the background, and their analysis and vocabulary are
  computed again.

## 1.47.2 (2026-11-10)

- **`LEGEJO_PUBLIC_URL` is checked at start.** The address must begin with
  `http://` or `https://` and have nothing after the host and port, as the
  field under Admin → Connections already asks. Until now anything was
  taken, and a value such as `192.168.1.10:3000` gave a Kobo that synced
  but could not download its books, and mail with links that led nowhere.
  **A server whose variable is not such an address no longer starts**, and
  says what is wrong in its log: correct the value, or leave it empty.

## 1.47.1 (2026-11-10)

- **A language pack's extras take little memory.** The server read what
  each inflected form is into memory all at once the first time a language
  was analysed, which on a small server with several languages could be more
  than it had. It is now read a line at a time.

## 1.47.0 (2026-11-10)

- **Analysis: a closer look at a book's language.** A new page for each
  book, reached from the end of the Vocabulary panel (with *Vocabulary and
  study lists* turned on under Account → Options). **Style** measures the
  sentences and the words, the share of dialogue and how varied the
  vocabulary is, gives the readability as LIX and as the index made for the
  language (Flesch for English, Fernández Huerta for Spanish, Amstad for
  German, Gulpease for Italian), and draws the difficulty through the book.
  **Phrases** lists the fixed expressions the book repeats. **People**
  shows the names, where in the book each is named and who is named with
  whom. **Concordance** lines up every place where a word, in all its forms,
  or a phrase stands. Nothing is worked out until the page is first opened.
- **Grammar, counted.** A book in Esperanto shows its verb forms,
  participles, accusatives and plurals. A book in a language whose pack has
  extras shows its tenses, moods, persons and cases, as Wiktionary's
  inflection tables name them; a form that can be several things is counted
  as possibly each. In the reader, select a word and choose **Forms** for
  the table of its forms.
- **Extras for language packs.** A pack can come with what each inflected
  form is, and with a frequency list that gives a book an estimated CEFR
  level. Under **Admin → Languages**, a pack whose extras the catalogue has
  shows **Fetch the extras for the analysis**; the books' words are not
  counted again for them. The `langpack` program writes them with `--tags`
  and `--frequency`; see `tools/langpack/README.md`. Reading a language's
  extras takes some memory the first time a book in it is analysed.

## 1.46.0 (2026-11-08)

- **Study lists for any language with a language pack.** A pack takes every
  word of a book to its dictionary form (*hizo* to *hacer*) with a short
  English meaning, so books in that language get a study list, the
  Vocabulary panel and My words. Packs for Spanish, French, German, Dutch and
  Swahili are at [legejo.se/languages](https://legejo.se/languages), made
  from Wiktionary. Install them under **Admin → Languages** with one click;
  the page suggests the languages your library has books in, offers updates
  and imports a pack from a zip file. Esperanto is still built in.
- **Upgrading keeps your study lists.** Spanish, French and German were
  built into 1.45; on the first start of 1.46 an instance with books in
  those languages fetches their packs from legejo.se by itself. Set
  `LEGEJO_LANGUAGES_URL` to the empty string to keep an instance from
  reaching legejo.se for packs.
- **Make a pack for your own language.** The image has a `langpack`
  program that builds a pack from the language's file at kaikki.org in one
  command; see
  [legejo-languages](https://github.com/jularboolean/legejo-languages), where
  new languages are welcome.
- **My words.** A new page gathers, per language, how much of each of your
  books you understand, the words worth learning next, a search among all the
  words of your books, and the words you know, a page at a time, sorted by
  when you ticked them, how common they are or alphabetically, by word
  class, with an export as a text file or for Anki. Example sentences from
  your own books show on request, so that nothing gives away the story by
  surprise.
- **A level test.** Answer whether you know some fifty words, from the
  commonest to rarer ones (the meaning shows after a yes, to check
  yourself), and the commonest words you probably know are ticked for you.
  In a study list, **tick all the words down to here** with one click.
- **Honest numbers.** The share of a book's words you know now comes with
  what it means for reading it: some 95 % to follow a text without looking
  words up all the time, 98 % to read it with ease.
- **Words in the reader.** Select a word in a book with a study list to see
  its dictionary form, meaning and how often the book uses it, and tick it
  as known.
- **Vocabulary is an option.** Turn it on under **Account → Options**; it is
  on for everyone who has already ticked words.
- **Large libraries.** My words reads a summary per reader instead of every
  book's list, and the clean-up of old counts runs in small steps, so pages
  stay quick and the database is never held up with thousands of books.
- **Fixes.** Books whose chapters are `.htm` files written as XHTML no longer
  show blank pages in the reader. Credits and licences in another language
  than the book's no longer end up among its words.

## 1.45.1 (2026-11-06)

- **A book's most frequent words, without the little ones.** The
  Vocabulary panel now has three rows, each saying what it holds: the people
  and places the book names most, its **most frequent** words (leaving out
  words such as *and* and *the*, from a stopword list for each language),
  and the **characteristic** words that set it apart from the other books in
  its language. The last needs five books in the language on the instance,
  and says so until then; before, the row was simply missing.

## 1.45.0 (2026-11-06)

- **What a book's words say about it.** Fold out **Vocabulary** at the bottom
  of a book's page: how many words the book has and how many different ones,
  how many of its commonest words cover half, 80, 90 and 95 % of the text, the
  people and places it names most, and the words that set it apart. Once
  there are ten books in a language on the instance, it also says how hard
  the book is compared with them. Every EPUB is counted once, in the
  background, and a new one when you first open it.
- **Learn the words of a book in Esperanto before you read it.** A card
  **Before you read** leads to the book's words in order of frequency, with
  their English meanings from ESPDIC, Paul Denisowski's Esperanto–English
  dictionary, now built in. Tick the words you know (they count for all your
  books in Esperanto) and see how much of the book you understand; export
  the list as a text file or for Anki.
- **Languages from a list.** The edit page offers a list of languages by
  name, and the many ways EPUBs write a language (`swe`, `sv-SE`, `Swedish`)
  become one code, also for the books already in your library.
- **Search inside the books finds other forms of a word.** A search for
  *dogs* also finds *dog*, in the languages of your books.
- **Better Esperanto lookups.** Where Reta Vortaro has nothing in your
  language, ESPDIC answers in English; a Reta Vortaro article without
  translations, such as *kiam*, gives way to Wiktionary.
- **Turning pages no longer runs away.** Taps during a slow page turn no
  longer pile up: at most one waits, a turn the other way cancels it, and in
  Safari pages turn back without the animation that made them slow.

## 1.44.0 (2026-11-06)

- **Legejo speaks Norwegian Bokmål.** Choose **Norsk bokmål** under Language
  on your Account page. The librarian translates passages into it too, and
  the manual lists it among the languages.
- **The keys keep turning pages in Safari.** Pressing Tab while reading put
  the keyboard focus inside the page, after which the arrow keys, Space and
  Page Down did nothing until you clicked the book. Focus now stays with the
  reader.

## 1.43.0 (2026-11-04)

- **The librarian translates a passage.** Select a sentence in a book in
  another language and choose **Translate**, or tap a highlight you have
  already made: the librarian's model puts it into the language you use
  Legejo in. The translation is kept with the highlight, so it is asked for
  once, and stands under it in the reader, on the My notes page and in the
  Markdown export. It needs the librarian, set up by the operator and turned
  on in your account; translations have a limit per hour of their own, and
  the Admin page counts them apart from questions.

## 1.42.0 (2026-11-04)

- **Looking something up no longer moves your place in the book.** Opened from
  a search, from a highlight, or in a book you have finished, the reader is
  only visiting: a bar under the toolbar says so, your place stays where it
  was, and the book does not turn up among the ones you are reading, nor does
  a Kobo move to the passage. Press **Read from here** to read on from there,
  or **To your place** to go back. Ten pages forward in a row, or reading
  aloud, count as reading too.
- **A finished book offers Read again and Browse.** Read again starts from the
  beginning; Browse opens the book as a visit, at the beginning rather than at
  its last page.

## 1.41.3 (2026-11-03)

- **PDFs with pictures in JPEG 2000 or JBIG2, and with text in Chinese, Japanese
  or Korean, come out whole.** Such pages, common in scanned books, lacked their
  pictures or their text: the reader did not have the decoders, character maps
  and standard fonts these PDFs need.
- **Scanned PDFs are no longer black in Safari before version 26.** Pages that
  are one scanned picture came out as black pages there.
- **A highlight in a PDF can be shared as a picture**, from the bar that opens
  on it, as in EPUB books.
- **Selecting text in a PDF no longer takes in whole pages.** A drag that went
  past the text, toward the bars or out of the window, could select every page
  before it, and the highlight then covered the whole page.
- **The bar for selecting several books stands above the tabs on a phone**,
  and its menus stay on the screen.

## 1.41.2 (2026-11-03)

- **Searching the text of the books is fast again with many shared books.**
  With Postgres, a search could take half a minute when many books were
  shared with you, and the page then gave up. The words of each part of a
  book are now kept with it. After the update they are filled in for the
  books already read, which takes a minute or two on a large library;
  until then a search is as slow as before.
- **PDFs open in older browsers.** In Safari before version 26, and other browsers
  more than a year or so old, a PDF did not open at all.
- **A search that gets no answer says so.** If the server takes too long or the
  connection breaks, the search page shows a message instead of an error page.

## 1.41.1 (2026-11-02)

- **Searching a PDF works in Safari.** The search stopped with an error, or stayed
  at 0 %, in Safari on the Mac and in the app added to the Dock.
- **The librarian has moved down the menu**, to just under Authors.
- **You can see the librarian working.** While she looks for books she turns her
  head a little and a line runs across the page, and she is a little smaller.

## 1.41.0 (2026-11-02)

- **Books without a cover get one with the pigeons.** PDFs and other books with
  no picture of their own now have a cover with their title and author on a
  coloured band, and the format at the top. It shows everywhere a cover does,
  also in lists that used to leave an empty box.
- **Reload the app on a device.** If the app gets stuck or stays on an old
  version, a button under Devices and apps on the Account page takes it anew from the
  server. You stay logged in, and saved books and reading places are kept. It
  is meant for an app on the home screen above all, which has no reload of its
  own.
- **A PDF search that fails says so.** It used to stand at 0 % for as long as
  the page was open.

## 1.40.0 (2026-11-02)

- **Search finds words in PDF files.** With searching inside the books turned
  on, PDFs are read as well, both those with text of their own and scans with
  an OCR layer. A scan without one has no text to find. A hit opens the PDF
  with the search in it, and an assistant connected over MCP can read PDFs too.
- **Search in a PDF marks what it finds.** The words are marked on the page, and
  choosing a hit goes to its line. Words broken up inside the file, or split
  over a line end, are found now.
- **A shelf from another instance looks like one of your own.** It has the
  whole page, a picture at the top, the same order and the same choice of grid
  or list, and long titles no longer upset the list.
- **A calmer Zamenhof design.** Lighter paper, a sidebar of paper instead of
  green cloth, and plain buttons and covers without hard edges. The sidebar
  stays put when the page scrolls, as in the other designs, and small buttons
  that look like links no longer get a frame. The pigeons are green.

## 1.39.2 (2026-11-01)

- **A book opens where you left it on a slower device.** The reader could open
  a book at the start of the chapter when the page was not laid out in time.
  It now checks that the place is on screen, and tries again if it is not.

## 1.39.1 (2026-11-01)

- **Highlights and places reach the right chapter on a Kobo.** Some books get
  a blank title page in the copy made for the Kobo, and a place in the browser
  was then counted one chapter wrong.
- **A slow connection no longer costs a place read elsewhere.** With a book
  saved on the device, a position kept on the device could be sent to the
  server over a newer one from another device.
- **The Kobo log says less about the reader.** `LEGEJO_KOBO_TRACE` leaves out
  addresses, searches, words looked up and the account's profile, and a failed
  sync reported by a Kobo logs only that event.

## 1.39.0 (2026-11-01)

- **A PDF with your highlights and notes in it.** The page of a PDF book now
  offers a copy with your highlights and notes written in as ordinary PDF
  annotations, which other PDF readers can show. The book itself is not
  changed.
- **A Kobo finds a place in the whole book.** When the words of a place read
  in the browser are not in the chapter the place names, the Kobo looks for
  them through the rest of the book before it goes to the chapter's start.
- **A book deleted in Legejo leaves the Kobo.** Before, it could stay on the
  device. A Kobo can also renew its login, and always knows where to send
  highlights.
- **A log for when a Kobo will not sync.** `LEGEJO_KOBO_TRACE=true` writes all
  that is said with a Kobo to the log, without tokens and keys but with
  titles, places and highlights, so it is off unless asked for.

## 1.38.0 (2026-11-01)

- **Better support for Esperanto: a new Zamenhof design.** The design for
  esperantists now looks like an old textbook bound in green cloth: the
  sidebar is the spine, with its titles stamped in gold and three bands down
  its edge, on darker dotted paper, and covers and buttons stand off the page
  with a hard printed edge.
- **Someone is hiding behind the pigeons.** In the Zamenhof design, try
  clicking the medallion in the sidebar.

## 1.37.5 (2026-11-01)

- **A Kobo lands nearer the place you read to.** A place read in the browser
  had to match the Kobo's copy of the book word for word and mark for mark.
  Now the letters are enough, or a stretch of them, so the Kobo should come
  to the right sentence more often and to the chapter's start less often.

## 1.37.4 (2026-11-01)

- **A Kobo no longer stays behind when a place cannot be found.** When the
  words at a place read in the browser were not found in the Kobo's copy of
  the book, the Kobo stayed where it was. It now goes to the start of that
  chapter. What is decided about a book's place is written to the log.

## 1.37.3 (2026-11-01)

- **A Kobo takes the place you read to on another device.** A Kobo reports
  its place whenever a book is opened or closed, read or not, and that report
  counted as the latest word, so it could stop the device from ever taking
  a place read in the browser. Only a place the device has moved from counts
  now.
- **A Kobo moved to another instance gets its whole library.** It kept its
  place in the sync from the old server, so books older than that never
  arrived. Sync now belongs to one library. Every Kobo does one full sync
  after this upgrade, and nothing should be downloaded again.

## 1.37.2 (2026-10-31)

- **Accounts made through single sign-on can be changed and deleted.** They
  have no password, and the Account page asked for one. Such an account can
  now be changed or deleted for 15 minutes after signing in; after that, the
  page asks you to sign in again. You can choose a password there too.

## 1.37.1 (2026-10-30)

- **The shared picture no longer stays on "Drawing the picture".** What will
  not load in time is left out, a cover that cannot be used is left off the
  picture, and if no picture can be made you are told so.
- **The two doves on the shared picture are a faint shadow.** They sit at
  the foot on the right, in the colour of the text.

## 1.37.0 (2026-10-30)

- **Find shelves without knowing their address.** The Fediverse page now
  shows the shelves of the instances your admin has connected, with a Follow
  button on each. Until now you needed the exact address of a shelf. Both
  instances need this version; one that is older is left out.

## 1.36.0 (2026-10-30)

- **Be found, if you want to.** A new setting on the Admin page, Show my
  instance publicly, puts your instance on the list at instances.legejo.se,
  so that others can find it. The list shows its address, its version,
  whether federation is on and whether anyone can sign up, and nothing
  else. It is off until you turn it on, and an instance that turns it off
  leaves the list within a day. Instances that anyone can join link to
  their sign-up page.
- **Test your address from outside.** Beside the test of the public address,
  Test from outside has instances.legejo.se try it from the internet. The
  ordinary test runs on the server itself, and can pass where no one
  outside can get in. It runs only when you press it, and it sends the
  address. The address is not kept; an instance that answers is counted
  once a month, by a random id.
- **Missing covers in catalogs.** A cover that a catalog names but does not
  have no longer counts as a server error.

## 1.35.2 (2026-10-29)

- **Two more libraries to begin with.** Under Catalogs, Litteraturbanken
  (free books in Swedish) and Bokselskap (free books in Norwegian) are
  suggested. Unglue.it is no longer among the suggestions.
- **Searching inside the books in every language.** The texts of the
  full-text search, and the time read on a Kobo, were in English in
  Finnish, German, French and Spanish. They are translated now.
- **`docker-compose.yml` works again.** Docker Compose refused the file
  with "environment must be a mapping".
- **A shorter README.** The configuration reference moved to
  `docs/configuration.md`.

## 1.35.1 (2026-10-29)

- **Login throttling behind a proxy can no longer be steered.** With
  `LEGEJO_CLIENT_IP_HEADER=X-Forwarded-For`, Legejo took the first address
  in the header, which a visitor can write themselves, and so could make
  their failed logins count against someone else's address. It now takes the
  last address, the one your proxy added. Behind two proxies, such as
  Cloudflare in front of another, name the header the outer one sets
  (`CF-Connecting-IP`).
- **Logins are `Secure` as soon as an https address is saved.** A public
  address set on the Admin page marked new session cookies `Secure` only
  after Legejo was restarted. Now it does so at once.
  `LEGEJO_SECURE_COOKIES` still decides when it is set.

## 1.35.0 (2026-10-28)

- **Turning a page is a sheet of paper.** Going forward, the page is
  lifted off and drawn aside to the left, over the next one; going back,
  the page before comes in from the left and lies down again, on one page
  as on a spread. Turning back no longer stutters. The page animation is
  still a choice in the reader's settings.
- **The shared picture follows your design.** A highlight shared as a
  picture is drawn in the colours of the design you have chosen, light,
  dark or Zamenhof, with the two doves at its foot.
- **Authors in the OPDS catalog.** Reading apps that use the catalog, such
  as KOReader, can browse your books by author. Each author is a person, as
  in the library: "Selma Lagerlöf" and "Lagerlöf, Selma" are one, and the
  two in "Maj Sjöwall, Per Wahlöö" are two.
- **KOReader on a Kobo finds books sent by Kobo sync.** KOReader there
  reads the KEPUB the Kobo was sent; Legejo now knows that file too, so the
  place you sync from KOReader reaches the book.

## 1.34.0 (2026-10-28)

- **Share a highlight as a picture.** Share, by a highlight on My notes or
  in the reader, draws the passage beside the book's cover, with the title
  and author, ready to post on Mastodon, Bluesky or anywhere else. On a
  phone it goes straight to the share sheet; elsewhere the picture can be
  copied or downloaded. Your words for the post, and a description of the
  picture for those who cannot see it, are there to copy. The picture is
  made in the browser; nothing is published. A passage longer than 500
  characters is cut.
- Updated DOMPurify, which cleans the books' content in the reader, and
  rustls.

## 1.33.0 (2026-10-27)

- **A new Legejo is set up in the browser.** The first visitor of a new
  instance is asked to create the admin account, in the language they
  choose, and lands in the library with the manual on the first shelf. No
  password to find in the log. `LEGEJO_ADMIN_PASSWORD` still makes the
  account at the start, for an instance that is on the internet from the
  first minute.
- **Mail, the public address and the librarian on the Admin page.** Each can
  be set up there and tried before it is saved: a test mail, a check that
  the address leads to this instance, one short question to the model. What
  is saved is used at once, federation included. Search inside the books is
  a switch there too.
- **Environment variables keep working, and win.** An instance that sets
  mail, the librarian, the public address or search inside the books with
  environment variables runs as before; the Admin page shows those settings
  and cannot change them. To move one to the Admin page, remove the variable
  and fill it in there.
- **Book files in an S3 bucket.** With `LEGEJO_STORAGE=s3://bucket/prefix`
  and the usual `AWS_*` variables, book files, covers, audiobooks, avatars
  and exports are kept in a bucket such as Cloudflare R2, and `/data` is
  only a cache. With PostgreSQL, Legejo then runs on hosts without a lasting
  disk. `legejo storage migrate` moves an existing library there.
- **Downloading a book no longer starts the page indicator,** which went on
  and after a while said the connection seemed slow.

## 1.32.1 (2026-10-27)

- **The filters reach Format on a phone.** The filter panel ran on below
  the tabs at the foot of the screen, and a swipe in the list of authors
  stayed there. The panel now ends above the tabs and scrolls as one, with
  the authors last.
- **The year of an edition can be typed.** The year under This edition
  went back to the old one at every key. It now takes what you type, and
  the field is as wide as the others on a phone.

## 1.32.0 (2026-10-27)

- **PDF files open in the browser.** The pages one after another, fitted
  to the screen, zoomed with the buttons, two fingers or Ctrl and the
  wheel. The contents and a search through the text are at the top.
  Select text to highlight it or add a note, as in an EPUB; the notes are
  listed and exported with the others.
- **Comics open in the browser.** A CBZ comic shows a page at a time
  fitted to the screen, or two side by side on a wide one. Tap a side,
  swipe or use the arrow keys to turn; double-tap or use two fingers to
  zoom. Manga, as the comic's ComicInfo.xml says, is read from the right.
- **KOReader and the browser share the page of a PDF or a comic.** The
  browser opens at the page you reached in KOReader, and KOReader is
  offered the page you reached in the browser when it is newer.

## 1.31.0 (2026-10-24)

- **The page turns like a leaf of a book.** With page animation on in the
  reader, one page turns over its left edge, darkening as it rises off
  the next; on a phone it follows your finger as you pull the page aside,
  turns the rest of the way when you let go far enough or with a flick,
  and falls back otherwise. Two pages side by side are lifted and drawn
  aside like a sheet. Without the browser support it takes, the short
  glide remains.
- **A new version loads at the first press of Reload.** The note about a
  new version could take two presses a minute apart, above all in Legejo
  installed as an app.

## 1.30.0 (2026-10-23)

- **Tabs at the foot of the screen on a phone.** Library, Reading, Search,
  Shelves and More are in reach of a thumb; Shelves and More open a sheet
  from below with your shelves, the shared ones and the rest of the menu.
  The bar at the top and the swipe that opened the menu are gone, and the
  pigeon now stands beside the headings of the main pages. The computer
  keeps its sidebar.
- **Time read in Legejo counts.** The reader keeps count of the time you
  spend reading, while the page is in view and you turn pages or listen;
  the book's page shows it, and the estimate of how long a book takes is
  reckoned at your pace from Legejo and your Kobo together.
- **The bar for a highlight keeps out of the way.** It goes to the top of
  the page when the passage is low on it, and fades while you drag the
  handles, so you see what you pick. Picking a passage no longer brings out
  the bars at the top and the foot of the page.
- **Deleting a highlight in the reader is one tap,** without a question.
- **Export all** on the notes page is an icon, so it fits on a phone.

## 1.29.0 (2026-10-23)

- **Picking words on a phone or tablet.** In the reader, hold a finger on
  a word to pick it, and drag on without lifting it to take in more words.
  Afterwards two handles move either end, and *Whole sentence* takes the
  sentence around it. Looking a word up in the dictionary now works on an
  iPhone and iPad too.
- **Deleting a highlight works.** A highlight made twice on the same
  sentence, or one picked again or found by a search, could stay on the
  page after it was deleted. Highlights also take on a new theme at once.
- **No more turning the page by accident** when lifting a finger held on
  the text on an iPhone or iPad.
- **Whole sentences**, also when reading aloud: a line break in the book's
  file no longer cuts a sentence short.
- **How long a book takes to read.** The book's page says about how long
  the book takes, and how long is left; the reader says how long is left of
  the chapter and of the book. It is reckoned at a common pace until your
  Kobo has timed books you finished, and from then on at yours.
- **Steadier shared shelves.** Covers and avatars are kept on the device
  and shown at once, so the shelves no longer blink as they come in, above
  all in Legejo installed as an app.
- **A new app icon,** on the beige of the Zamenhof design instead of grey.

## 1.28.0 (2026-10-22)

- **A closer look at books on other instances.** On a shelf you follow by
  link, and on the Fediverse page, press a book's cover or title to see
  what its instance knows about it: publisher, when it was published,
  language and the whole description, and for federated books also the
  series, the first year it appeared, the license and a link to the book's
  page there. Instances need this release to send all of it.
- **Descriptions without stray HTML.** A shared shelf no longer shows
  descriptions as raw code such as `<p><b>…`; the short text is plain and
  the closer look shows the description as written.
- **Search looks on other instances too.** Below your own results,
  *On other instances* lists matching books on shelves you follow by link
  or on the Fediverse, each with a button to add it to your library.
- **The right cover for a followed shelf.** A shelf from another instance
  shows the cover it has there, not a different one.
- **The suggested shelves moved** to gufujo.legejo.se.

## 1.27.0 (2026-10-22)

- **An admin can delete accounts.** On the admin page, under Users,
  *Delete account* beside a user removes the account with its books,
  shelves, highlights, notes and reading, after a question that says so.
  Federated shelves are withdrawn, the user is logged out everywhere, and
  the system log names the admin who did it. Your own account you still
  delete on the account page, with your password.

## 1.26.1 (2026-10-21)

- **The authors page opens again.** With an author whose name begins with
  a letter the language sorts as another, such as Žižek among the Z's in
  Swedish, the page failed with "500 Internal Error". Such an author is
  now filed under that letter, and each letter comes once.

## 1.26.0 (2026-10-21)

Legejo is Esperanto for a place where one reads, and this release makes
something of that.

- **Search understands the x-system.** Esperanto typed without its own
  letters finds the words as printed: `cxambro` finds *ĉambro*, in the
  library and in the text of the books.
- **The manual in Esperanto.** *La Kuirlibro de Legejo*, with a cover of
  its own. In English or Esperanto, the account page under Language puts
  the manual in that language in your library, so instances started
  earlier get it too.
- **Look a word up while reading.** Select a word in the web reader and
  choose *Look up*: Esperanto from Reta Vortaro, the open Esperanto
  dictionary, with the word in your own language and in English; other
  languages from Wiktionary. A word is looked up as the dictionary has it
  (*ĉambrojn* as *ĉambro*). The server asks on the reader's behalf. An
  admin setting under Library, off by default.
- **Shelves worth following.** The Fediverse page suggests two federated
  shelves, five Esperanto classics and a shelf of gothic fiction, and the
  admin page offers their instance beside *Connect an instance*.
  `LEGEJO_SHELF_SUGGESTIONS=off` hides them.
- **The public page of a federated shelf** follows the design chosen in
  Legejo on that device, dark or Zamenhof, not only the system's setting;
  shows its description and the books' as formatted Markdown; names the
  owner as "by …"; and keeps the note about Legejo to a small footer.
- **Change your email address.** The account page has an email field.
  Where the server sends mail, a new address is used once the link sent to
  it is opened, and the old address is told of the change.
- **The Esperanto interface is complete**, with the texts it lacked for the
  search inside the books and the Kobo's reading time.

## 1.25.0 (2026-10-21)

- **The Kobo store beside Legejo.** A new admin setting, under Kobo on the
  admin page, lets a Kobo that syncs with Legejo keep its Kobo account: the
  store works on the device again, and books bought from Kobo, or borrowed
  through Kobo Plus, arrive beside your own, with their reading places and
  highlights kept by Kobo. Legejo answers for its own books and passes what
  concerns Kobo's on to Kobo, with the device's own Kobo sign-in. If Kobo
  cannot be reached, Legejo's books still sync and Kobo's come later; the
  highlights of a bought book are never answered as "none" in the meantime,
  so the device keeps them. Off by default.
- **The admin settings are grouped.** Metadata, Kobo, Library, Sharing and
  Accounts each have a heading of their own instead of one long list.
- **Libris lookup is off on a new instance**, like the Open Library lookup,
  until an admin turns it on. An instance where the settings were ever saved
  keeps its choice. Its description now says what Libris is: Sweden's
  national library catalogue.
- **A shelf's description fits a phone.** A long word or address in it no
  longer makes the page wider than the screen, and the sort and view buttons
  go below the description when there is no room beside it.

## 1.24.1 (2026-10-19)

- **Searching the text sits beside the search box.** On a wide screen the box
  for searching inside the books stands next to the search field instead of
  below it; on a phone it wraps below.
- **The admin page fits a phone.** The buttons under Version go onto a line
  each when there is no room, instead of making the page wider than the
  screen.
- **What a Kobo gives up, said plainly.** The handbook and the README now
  say that the Kobo store does not work on a Kobo while it syncs with Legejo,
  and that books bought from Kobo do not arrive; the handbook says how to
  switch back.

## 1.24.0 (2026-10-18)

- **The Kobo's reading time.** The time a Kobo counts reading a book shows on
  the book's page, and the time over all books on My reading. AI assistants
  see it in the book details too. Marking a book read or unread in the web no
  longer resets the count on the device.
- **The browser opens at the Kobo's line.** Read on a Kobo, then open the book
  in the browser: it opens at the sentence you stopped at on the device, not
  only at the same percentage. This works for books the Kobo got from
  Legejo; for others the percentage stands, as before.

## 1.23.1 (2026-10-17)

- **The admin page works with PostgreSQL and the text search on.** Its
  account of the search inside the books came back from PostgreSQL in a form
  the server could not read, so the whole settings page failed to load and
  showed defaults instead. The account is read correctly now, and should it
  ever fail again, the rest of the settings load all the same.
- **The features on the admin page are evenly spaced.** Some switches sat
  close under the explanation before them and others further down; now each
  feature is the same distance from the one before.

## 1.23.0 (2026-10-17)

- **Searching inside the books.** Set `LEGEJO_FULLTEXT=true` and the search
  page gets a box for searching the text of the EPUBs, not only their titles
  and authors. Each book comes with the passages that match and where they
  are; choose one to open the book with the search already in it. Every word
  must occur, a word also finds longer words it begins, and words in double
  quotes must stand in a row. Books on shelves shared with you are searched
  too, and quoted, until you take them.
- **The text is kept once.** The server reads the books in the background
  and keeps their text in the database: once per text, so an imported copy
  takes no room of its own, and a book whose details are edited is not
  stored again. The admin page shows how far it has come and how much text
  is kept. Started without the variable, the server drops the text again.
- **An assistant can search all the books.** With the search turned on, the
  MCP server offers `search_text`, which finds words in the text of the whole
  library at once. It is still read-only.
- **The reader opens with a search.** A link to a book can carry the words to
  look for; the reader opens with the search panel showing them.

## 1.22.2 (2026-10-16)

- **Book files are sent as they are read.** A download to a Kobo, to the
  browser, through OPDS or through a private link no longer loads the whole
  book into the server's memory first. A comic made into a book for the
  device can be hundreds of megabytes, and two devices fetching at once held
  two such files; now each takes a small buffer, whatever its size.
- **A file that cannot be read no longer drops the connection.** An EPUB with
  a stray unclosed tag in its package document made the server's file check
  fail in a way that cut the upload off without a word. The check now reads
  past such a tag, and the reading of an uploaded book runs off the request
  threads, so a bad file ends in a message to the uploader, and a large one
  no longer holds up other requests while it is read.
- **Mailed links use the instance's address.** The links in verification and
  password-reset mails are built from `LEGEJO_PUBLIC_URL` when it is set, as
  invitation links already were, rather than from the address the request
  came in on.
- **One round of requests per page load.** The app installed on a device
  asked the server for the session, settings and shelves twice each time a
  page loaded, once for the page and once to warm its offline cache; the
  cache already had them. Now once.
- **Pictures are checked before they are kept.** A cover or an avatar must
  decode as a picture (JPEG, PNG, WebP or GIF), is stored under the type
  found in the file rather than the one the browser claimed, and is served
  with headers that keep a browser from treating it as anything but a
  picture. An avatar is scaled to 512 pixels and stripped of its metadata. A
  cover an EPUB declares as an SVG is served as one, under a policy that
  lets it draw and nothing more.
- **Only the routes that take files accept large bodies.** Books, audio
  files and pictures have their own limits; every other request is capped
  at a megabyte. Past the limit an upload is told it is too large.
- **Passwords are checked off the request threads**, so a burst of logins
  no longer slows down Kobo sync and downloads, and a login for a name that
  does not exist takes as long as a wrong password.
- **Mails from the login page are rationed:** three verification or reset
  mails per address within the login window, and twenty per client address
  when the instance knows client addresses. Asking for a reset twice within
  the hour sends the same link again instead of voiding the first, and the
  mail goes out after the answer. A name is text in a mail, never markup.
- **Expired sessions and unconfirmed registrations are removed daily**, so
  a name registered but never confirmed is free again after two days.
- **One rule for usernames** wherever one is chosen or changed: 1 to 60
  characters, none of them control characters.
- **Upgrading:** nothing to do.

## 1.22.1 (2026-10-16)

- **Covers that went missing.** Some EPUB 3 files name their cover only in
  the older way, and such a book came into the library without one. Legejo
  now finds the cover on upload, and marks it in the file so that a Kobo and
  other reading apps find it too. Books already in the library get their
  cover back after the upgrade, by themselves; their page offers **Repair
  the file** to mark it in the file as well. A cover you chose yourself is
  left as it is.
- **Lists look like the fields beside them.** In Safari, the lists for
  language, licence and federation were drawn as Safari's own small grey
  controls. Every list in the app is now drawn alike, in every browser and
  design.
- **Upgrading:** nothing to do. Every book's file is checked once more after
  the upgrade, which takes a moment on a large library.

## 1.22.0 (2026-10-16)

- **Following a shelf.** A shelf someone shares with you has a **Follow**
  button. Books that come onto a shelf you follow are then announced above
  your library, with the shelf, how many and their titles, and the number
  shows beside **Shared shelves** in the sidebar. On the shelf itself, the new
  ones are marked **New**. Opening the shelf counts as having seen them, and
  **Mark as seen** clears them all at once.
  - Each shelf you follow has an **Atom feed** of its own, for a feed reader:
    an address only you have, which needs no login and stops working when you
    stop following, or when the shelf is no longer shared with you.
- **Your reading, to take elsewhere.** The Account page gives **Reading as
  CSV (Goodreads)**: the books you have read, are reading or want to read,
  with ratings, the date you finished and your shelves, in the form that
  StoryGraph, BookWyrm and Goodreads take in when importing.
- **A new password without mail.** An admin can make a **password reset
  link** for a user on the Admin page, under Users, and pass it on; it works
  once, for a day. When no admin can log in, `legejo reset-password <user>`
  run on the server (with Docker Compose: `docker compose exec legejo legejo
  reset-password <user>`) prints such a link. Both are noted in the system
  log.
- The export on the Account page is now headed **Export your library**.
- *The Legejo Cookbook* has three new recipes: Following a Shared Shelf,
  Taking Your Reading Elsewhere, and Helping Someone Who Has Lost Their
  Password.
- **Upgrading:** nothing to do. A table is added for the shelves people
  follow.

## 1.21.1 (2026-10-15)

- **You see what you pick in Safari.** In Safari, and in the app on a home
  screen, text could only be picked blind: the reader has to lay a cover over
  the book there, and the browser draws no selection under it. Now the
  passage is marked as you drag the mouse, the pointer is a text cursor over
  the page, and on a phone a finger held on a word and then moved picks from
  there to where it is, marked as it moves.
- **From a book to its notes.** The count of highlights on a book's page
  leads to that book on My notes.
- **Upgrading:** nothing to do.

## 1.21.0 (2026-10-15)

- **My notes.** A new page in the sidebar gathers every highlight and note
  from all your books: book by book, in the order they come in the text, the
  book you last changed something in first. Each shows the passage, your
  note set apart below it, and in small grey the chapter, how far through
  the book it is, and the page of the printed edition when the book has a
  page list. Search them all, show only those with notes, write or change a
  note right there, or remove a highlight. **Show in the book** opens the
  reader at the passage, marked for a moment, without moving your place in
  the book, and leads back to your notes. **Export all** gives every book's
  notes in one Markdown file. Highlights from a Kobo are there too.
- Highlights made before this version get their chapter and place the next
  time their book is opened in the reader.
- **A click on a highlight opens it.** On a computer, a click just beside a
  highlight's lines, or in the gap between them, could turn the page
  instead.
- *The Legejo Cookbook* tells of My notes, in Going Through Your Notes.
- **Upgrading:** nothing to do. A column is added for where a highlight
  stands.

## 1.20.2 (2026-10-15)

- **The app holds when the server is down, not only the network.** With the
  network there but the server behind it down, the app installed on a phone
  showed an error, or asked you to log in, and "Books on this device" did
  nothing. Now it opens on the books saved on the device, as it does without
  a network, and finds its way back once the server answers again.
- On a poor connection just after an upgrade, the app no longer mixes the
  page of the new version with the files of the old one, which made every
  page change fail. What could not be fetched is called that, not an
  internal error, and the links on the error page always do something.
- **Upgrading:** nothing to do. The app on a phone takes the change the next
  time it is opened with the server in reach.

## 1.20.1 (2026-10-15)

- **The page of a book stays inside a phone's screen.** On a narrow screen,
  a chapter with a long title made the reader's page a little wider than the
  screen, and the right edge of every line was cut off. The page now keeps to
  the width of the screen, whatever the line at the bottom says.
- **Upgrading:** nothing to do.

## 1.20.0 (2026-10-15)

- **Who an author was.** Filtered on one author, the library says beside
  their name when they lived, who they were in a few words, and links to
  Wikipedia in your language, from Wikidata. It appears only for a person
  Wikidata knows for certain: an author with a common name, or one it does
  not know, gets no line rather than the wrong one. If it is about someone
  else after all, **Wrong person?** hides it for you, with a moment to undo
  it, and **Show again** brings it back. Off until an admin turns on
  **Authors from Wikidata**: the server then asks Wikidata about the authors
  whose books are opened, by name, and keeps the answers for months. Your
  browser never asks Wikidata itself, and a page never waits for it.
- **The selection is only what you see.** Books selected and then filtered
  out of sight left the selection only in name: a change to the selection,
  such as removing it, reached them too. Now they leave it.
- Two files of the same name among an upload's duplicates no longer stop
  the list from showing, an upload cut off no longer leaves the upload
  button locked, a change to many books that worked is no longer reported
  as a network error, and the authors page counts a book marked read by
  hand as read.
- *The Legejo Cookbook* tells of the line about an author, in Browsing by
  Author.
- **Upgrading:** nothing to do. Two tables are added for what Wikidata says.

## 1.19.3 (2026-10-14)

- **Open Library beside the ISBN.** A book in English, or in no stated
  language, links to Open Library from its ISBN. Books in other languages get
  no link: Open Library finds few of them by ISBN.
- **Rating doves look like doves again.** Since the pigeons were redrawn in
  1.17.1, a filled dove in a rating came out black, with its beak, eye and
  wing in a heap in a corner. It is drawn as the logo is again, and the empty
  doves are easier to see on a dark page.
- **Your own shelves can be ordered** like shared ones: by latest added to the
  shelf, author, title or year, with the choice remembered for both.
- **Covers turn a little** under the pointer when animations are on, like a
  book taken off a shelf: on a book's page, and less in the library and on
  shared shelves.
- **The edit button on a phone** stands beside the way back to the catalogue,
  so that the title has the line to itself.
- **Upgrading:** nothing to do.

## 1.19.2 (2026-10-14)

- **Catalogs of other libraries that could not be searched now can.** A
  catalog that gave both a description of its search and the address to
  search with got no search at all when the description could not be
  fetched; the address is now taken first. And an optional part of a search
  address, such as the page to start on, was left empty, which some catalogs
  refuse; it is now filled in. A catalog added before this version keeps the
  search it was given: remove it and add it again to get the search box.
- **Catalogs behind a proxy.** A link written as plain http with port 80 is
  now followed over https on the right port.
- **The librarian** is a little smaller on its page.
- **Upgrading:** nothing to do.

## 1.19.1 (2026-10-13)

- **The app says what the network is doing.** On a poor connection Legejo
  could seem frozen: a press on a link was met with nothing while the page
  was being fetched. Now a line moves along the top while that goes on, a
  note says so when it takes more than a few seconds, and another says when
  there is no connection at all, each with the way to the books saved on the
  device. If the server has not begun to answer in half a minute, the page
  says that it could not be reached instead of waiting without end.
- **A list that could not be fetched is not an empty one.** The library, the
  reading page, authors, a series, audiobooks and shared shelves showed
  nothing when the server answered with an error, as if there were no books.
  They now show the error and a way to try again.
- **Covers no longer blink** with animations on. A cover is only faded in
  when it has kept the page waiting, and the books appear at once when a
  filter changes.
- **The upload's spinner turns again.** With animations off, which is where
  they start since 1.19.0, it stood still.
- **Upgrading:** nothing to do.

## 1.19.0 (2026-10-12)

- **A choice of design.** The Account page has a new part, **Design**, with
  four looks: **Automatic** (light or dark, as your system is set, which is
  what Legejo did before), **Light**, **Dark**, and **Zamenhof**: the browns
  of an old textbook, the green star of Esperanto, the pigeons on a
  medallion, and a book typeface. The choice is kept on the device. The
  reader keeps its own themes.
- **Animations are yours to turn on.** The motion that came with 1.18.1 made
  the app feel slower to some, so it is now off until you tick **Show
  animations** under Design. On, it is clearer than before: menus and dialogs
  come and go, new books fade in, one page fades into the next, and the page
  of a book comes in once it has been laid out. The books no longer slide
  about when the library is filtered or sorted.
- **Covers arrive.** The place of a cover that is still being fetched shows
  a soft shimmer until the picture is there.
- *The Legejo Cookbook* has a new recipe, Choosing How Legejo Looks.
- **Upgrading:** nothing to do.

## 1.18.1 (2026-10-12)

- **A little motion.** Books glide to their places when the library is
  filtered or sorted, menus and dialogs come in rather than appear, the bar
  for selected books rises from the edge, and one page fades into the next
  where the browser can do that. All of it is brief, and none of it happens
  for someone who has asked their system for less motion.
- **A shared shelf's books can be ordered:** by latest added to the shelf,
  author, title or year of publication, either way round, with the same
  control as in My library. The choice is remembered on the device.
- **Room in the library's heading on a phone.** The buttons for selecting
  and for uploading books show their icons only there.
- **Upgrading:** nothing to do.

## 1.18.0 (2026-10-12)

- **Where you are in the browser, the Kobo opens.** A book read in the web
  reader opens on a Kobo at the same sentence after the device's next sync,
  as it already did the other way round. The web reader sends a few words
  from its position along with the place; the server finds them in the copy
  the device reads. The Kobo's own later position, and its reading time,
  stay its own. A book the device has not downloaded yet gets the place with
  the download.
- **Read, or started over, by hand.** A book's page has **Mark as read**,
  whatever the position says, and for a book begun, **Start over**, which
  forgets the place in it here, in KOReader and on a Kobo. **Mark as unread**
  takes back a mark. The reading page and the statistics count a book marked
  read as finished. A book marked unread on the Kobo counts as not begun here
  too.
- **Back to the page you asked for.** A link that needs a login leads to its
  page once you are logged in, with single sign-on as well.
- **What is new.** After an upgrade, the library says so once, with a link to
  what changed; the Admin page shows the same list on demand.
- **Your Kobo devices.** The Account page lists the devices that have synced,
  when each was last seen, and how the last sync went: how many books,
  collections and reading states it got, or what failed.
- **KOReader on a Kobo.** The file Kobo sync hands the device is noted under
  the book, so KOReader on that device finds the book by the file and syncs
  its progress with Legejo too. A comic made into a book for the device
  likewise. The conversion for the device has a time limit and runs two at a
  time at most.
- Highlights made in the web reader are found in the device's copy of the
  book whatever its line breaks; a few that were not placed before are now.
- *The Legejo Cookbook* has a new recipe, for marking a book as read or
  starting over, and says how a place read in the browser reaches a Kobo.
- **Upgrading:** nothing to do. Two columns are added to the tables for
  books and reading positions.

## 1.17.1 (2026-10-12)

- **Improved eyes on pigeons.** Both birds now see the library through
  yellow eyes, and the one on the app's icon has a lighter wing, to match
  its companion. The change is carried through to the app's icons, the pages of federated shelves and
  the cover of *The Legejo Cookbook*. No pigeons were harmed.
- **The app no longer starts as a blank screen.** Opened from the home
  screen, Legejo could show nothing but its background for a couple of
  seconds while it loaded. It now shows the pigeons while they wait with
  you, in light and in dark. Where the app starts at once, nothing is shown.
- **Upgrading:** nothing to do. To get the new icon on a phone, remove
  Legejo from the home screen and add it again.

## 1.17.0 (2026-10-11)

- **A shelf for someone on another Legejo.** The owner of a shelf can make
  private links to it, on the shelf's edit page under **Private links**: an
  address that opens the shelf without a login, one for each person it is
  given to. Each can be given a last day, shows when it was last used, and
  can be taken back on its own, at which it stops working at once.
  - Pasted into another Legejo, at the foot of **Shared shelves**, the link
    becomes a shelf there, under **Shelves from other Legejo instances**,
    with its books to be added to that library. The list marks a shelf whose
    instance is not answering, and one whose link no longer works.
  - The link is an ordinary OPDS catalog, so it also works in KOReader,
    Thorium and other reading apps.
  - Off until an admin turns on **Shelves by private link**. With it on, the
    server hands out the books on a shelf to whoever holds a link to it, and
    fetches shelves from the addresses its users follow. It is meant for
    people you know.
- The login page shows the pair of pigeons, the name and the version.
- *The Legejo Cookbook* has two new recipes, for giving a shelf away by link
  and for following one. A new instance gets the new edition; the file is in
  the repository as `server/assets/the-legejo-cookbook.epub`.
- **Upgrading:** nothing to do. The database gains two tables on first
  start.

## 1.16.0 (2026-10-11)

- **Reading without the network.** With Legejo on your home screen (or in
  the Dock), a book can be saved on the device: **Save on this device** on
  the book's page. The app then opens without the network and shows the
  books that are there, under **On this device**. Your place in them is
  kept and sent when the server can be reached again; if you read further
  on another device meanwhile, the later place wins. Good to know:
  - On iPhone, iPad and in Safari on a Mac the button is offered only in
    the installed app. In a tab, Safari empties what a site has stored
    after a week unvisited; the page says so instead.
  - Without the network, highlights can be read but not made, and the rest
    of the library cannot be browsed.
  - Logging out removes what was saved on the device.
- **A new instance begins with its manual.** *The Legejo Cookbook*, the user
  manual as a book of recipes, is put in the first admin's library when an
  instance is first started. It is in the public domain, and can be deleted
  like any book. Existing instances do not get it; it is in the repository
  as `server/assets/the-legejo-cookbook.epub` for anyone who wants it.
- **Upgrading:** nothing to do. The web app now installs a service worker,
  which is what keeps the app's own files on the device.

## 1.15.0 (2026-10-10)

- **Highlights and notes in the reader.** Select a passage and keep it,
  with a note if you like. A panel (key `N`) lists them, jumps to each and
  exports them as Markdown; the book page says how many a book has. Where
  text cannot be selected (Safari, and the app on iPhone, iPad and Mac),
  drag with the mouse or hold a finger on a sentence. A tap on a highlight
  opens it, and with a mouse its note shows beside the pointer.
- **Highlights sync with a Kobo, both ways.** An admin turns it on under
  Settings ("Highlights from Kobo e-readers"); it is off by default. What
  you highlight and note on the device then lands in Legejo, placed in the
  book; what you highlight in the web reader, and notes you change there,
  reach the device at its next sync. Removing one removes it on the other
  side too. Good to know:
  - It has been tried on one device, a Kobo Clara 2E with firmware 4.38.
  - With the setting on, the device sends its highlights to Legejo instead
    of to Kobo, for all its books. Those of books bought from Kobo are not
    taken in and no longer reach Kobo, and a device that holds such books
    has not been tried: leave the setting off if yours does.
  - Highlights already on the device before the setting was turned on are
    not sent, unless they are changed on the device.
  - The device must sync once after the setting is turned on before its
    highlights are taken in.
- The panel with keyboard shortcuts in the reader opens in Safari, where it
  had no height.
- `LEGEJO_KOBO_ANNOTATIONS_LOG`, the groundwork in 1.14.3 to 1.14.5, is
  gone; the setting above replaces it.
- **Upgrading:** nothing to do. The database gains three tables and a
  column on first start.

## 1.14.5 (2026-10-10)

- The Kobo groundwork from 1.14.3 names its key the way the device spells
  it (`reading_services_host`); the earlier spelling was ignored. Each call
  is answered with the empty shape the device expects, so a sync is never
  aborted by it. Still off unless `LEGEJO_KOBO_ANNOTATIONS_LOG` is set.

## 1.14.4 (2026-10-10)

- The Kobo groundwork from 1.14.3 names the server by its host alone, which
  is the form the device accepts. Still off unless
  `LEGEJO_KOBO_ANNOTATIONS_LOG` is set, and still nothing is stored.

## 1.14.3 (2026-10-10)

- **Groundwork for syncing highlights from a Kobo.** With
  `LEGEJO_KOBO_ANNOTATIONS_LOG=true`, a Kobo is told to send its highlights
  and notes to Legejo, which logs what arrives and stores none of it. This
  is for finding out what the device sends; it does nothing unless the
  variable is set, and nothing is kept either way.
- The web app's dependency `@xmldom/xmldom` is held at a version without
  known vulnerabilities. It is only used by the reader in a browser without
  `DOMParser`, which none is.
- **Upgrading:** nothing to do.

## 1.14.2 (2026-10-10)

- **Is there a newer Legejo?** The admin page has a button that asks
  GitHub for the latest release and says whether this instance is behind,
  with a link to what is new. It asks only when the button is pressed, from
  the admin's browser; the server never asks anyone anything.
- **One tap opens a book on a touch screen.** The download icon that
  appeared on a gallery card when hovered made the first tap on a phone a
  hover instead of a tap. The gallery no longer has it (the book page has
  the download), and the list's icon hides until hovered only where
  hovering exists.
- **SECURITY.md:** how to report a vulnerability, privately, and what counts
  as one.

## 1.14.1 (2026-10-10)

- **A note when a new version is ready.** When a newer Legejo has been
  published, a small note at the bottom of the page says so, with a button
  that reloads. It appears within a minute while the page is open, and at
  once when you come back to it. Until then, the next page change loads
  the new version by itself. This is how an installed home-screen app gets
  a new version too: there is nothing to pull down.
- **Fixed:** deleting a book, an audiobook or a shelf flashed "not found"
  for a moment before the library appeared.

## 1.14.0 (2026-10-10)

- **Shared shelves as a gallery or a list.** The list shows each shelf's
  description, how many books it holds, and a glimpse of its covers, fanned
  out over each other. The choice is remembered on the device, as in the
  library.
- **Next in the series.** The book page points at the books just before and
  after in the series, when you have them.
- **A shared book takes space once.** Fetching a book from a shared shelf
  into your library no longer copies the file: on the same disk, the two
  libraries share it until one owner changes their copy. Books fetched
  before this release stay as they are.
- **On a phone:** a swipe to the right across the page opens the menu, and
  one to the left closes it. Text fields no longer make the page zoom in
  when you tap them.
- **Upgrading:** nothing to do.

## 1.13.0 (2026-10-09)

- **Legejo as an app on your phone.** Add Legejo to the home screen of an
  iPhone, iPad or Android device (in Safari: Share, then Add to Home Screen),
  and it opens as an app of its own, without the browser's address bar, with
  the pigeon as its icon. Desktop browsers offer to install it too. The
  status bar takes the library's colour, light or dark, and the reader's own
  colour while you read. This is the first step; opening the app without a
  network connection is not part of it yet.
- **Upgrading:** nothing to do. The old home-screen bookmark, if you had one,
  keeps the old icon; add it again to get the new one.

## 1.12.0 (2026-10-09)

- **Catalogs of other libraries (optional):** add the OPDS catalog of
  another library, such as Project Gutenberg, by its address. Look through
  it and search it from Legejo, and fetch a book into your library with one
  click.
  - Off until an admin turns it on (Admin, Settings), and then for each user
    until they turn it on from their account page, under Options. With it
    on, the server fetches from addresses its users give it; only public
    `https` addresses are fetched from, never ones inside the server's own
    network.
  - Six catalogs of free books are suggested to begin with: Project
    Gutenberg and Unglue.it (English), Ebooks libres et gratuits and
    Bibliothèque numérique romande (French), Izzy’s freie Bibliothek
    (German and English) and textos.info (Spanish). Any other OPDS catalog
    is added by its address.
  - A fetched book is an ordinary book: checked and repaired like an
    uploaded one, and not added again when you already have the file. No
    licence is set on it; what the catalog says about the rights is shown
    with each book.
  - A book with several files, such as an EPUB with and without images, has
    a button for each.
  - Covers reach your browser by way of the server, so the browser never
    talks to the catalog itself.
  - Legejo reads OPDS 1 catalogs that are open to everyone. Catalogs that
    ask for a login, and OPDS 2, are not read. When a catalog refuses a
    page, has none at the address or is slow to answer, Legejo says which.
- **Upgrading:** nothing to do.

## 1.11.0 (2026-10-09)

- **The fediverse is something each user turns on.** On an instance that
  federates, the Fediverse page stays out of the menu until a user turns it
  on from their account page, under Options. Federating one of your shelves
  turns it on by itself. Users who already follow a shelf or federate one
  keep it on after the upgrade.
- **Account and admin pages in tabs.** The account page is split into
  Profile, Devices and apps, and Options; the admin page into Settings,
  Users, Federation and System log. Each tab has an address of its own.

## 1.10.0 (2026-10-08)

- **Import folder for audiobooks:** set `LEGEJO_AUDIOBOOK_IMPORT_DIR` to a
  folder on the server, and what is dropped into it becomes audiobooks of
  `LEGEJO_AUDIOBOOK_IMPORT_USER` (default: the oldest admin). Each entry at
  the top of the folder is one audiobook: a folder with its mp3, m4a or m4b
  files, or a single audio file.
  - Subfolders such as `CD 1` are included, and the parts come in the order
    of their names, numbers by their value.
  - Title and author come from the files' tags, otherwise from the name of
    the folder. An image beside the files becomes the cover.
  - The audio is never held in memory, and nothing is copied when the
    folder is on the same disk as `/data`, so audiobooks of several
    gigabytes are fine.
  - Afterwards an entry is moved to `imported/`, `duplicates/` or
    `failed/` in the folder, or deleted with
    `LEGEJO_AUDIOBOOK_IMPORT_DELETE`. Audiobooks must be turned on at the
    admin page.
- **The librarian** has a larger portrait, to the right of the question.

## 1.9.0 (2026-10-07)

- **The librarian (optional):** ask for something to read in your own
  words, such as "something short and funny I have not read", and get a
  handful of books from your library and from the shelves others share
  with you. The librarian is a language model that the operator of the
  instance sets up and pays for (`LEGEJO_AI_API_KEY`, with
  `LEGEJO_AI_BASE_URL` and `LEGEJO_AI_MODEL` to choose the provider; any
  service with an OpenAI-style chat API works).
  - It is off for every user until they turn it on from their account
    page.
  - What is sent to the model is the question and what the catalogue says
    about the books: title, author, shelves, tags, reading status and the
    beginning of the description. The books themselves are never sent.
  - The model can only point at books in the catalogue it was given;
    nothing it writes is shown.
  - Each user can ask 30 questions an hour, and the admin page shows how
    many were asked and how many tokens they took. The cost of a question
    grows with the size of the library.
- **Search:** when a search finds nothing and the librarian is on, the page
  offers to ask the librarian instead.

## 1.8.0 (2026-10-07)

- **Comics on a Kobo:** Kobo sync now brings your comics (CBZ) to the
  e-reader. Legejo makes each one into a book the device reads, one page
  per image in reading order, with the images as they are; manga marked as
  such in `ComicInfo.xml` is read from the right. The comic in your library
  is not changed. PDF files still stay out of Kobo sync.
- **Upgrading:** the comics already in a library get today's date as the
  day they were added, so that they reach an e-reader that has synced
  since; they show first under "recently added". The book made for the
  device is kept on disk beside the comic, so a synced comic takes about
  twice its size.

## 1.7.0 (2026-10-07)

- **PDF and comics (CBZ):** these files can now be kept in the library next
  to your EPUB books: upload them, or drop them in the import folder, and
  put them on shelves, tag, search, share, download and export them like
  any other book. Reading apps get them over OPDS.
  - A comic takes its first page as the cover and reads title, series,
    number, writer and language from a `ComicInfo.xml` when it has one.
  - A PDF gives its title and author, and a scanned one its first page as
    the cover. Password-protected PDFs are refused.
  - Legejo keeps these files as they are. The web reader, reading aloud,
    the file check, writing corrections back into the file and Kobo sync
    remain EPUB only, and so does sharing over the fediverse.
  - The library marks them with their format and can filter on it. Send to
    Kindle works for PDF.
- **Upgrading:** nothing to do. Going back to an earlier version afterwards
  works, but that version cannot open the PDF and CBZ books added meanwhile.

## 1.6.1 (2026-10-07)

- **Fixed:** the system log (Admin) did not open once an audiobook had been
  added or deleted. Those entries now have texts, the log has a filter for
  audiobooks, and an entry the page has no text for is shown by its code
  rather than stopping the page.

## 1.6.0 (2026-10-07)

- **Send to Kindle:** give the address of your Kindle on your account page,
  and every book of yours gets a button that mails it there. Needs mail to
  be set up on the server (`LEGEJO_SMTP_*`); the account page names the
  sender address to approve with Amazon. Files over 25 MB are not sent.
- **Search:** finds your own shelves by name and books by their tags, names
  the language of every book and audiobook found, and the shelf a shared
  book is on is now a link to that shelf.
- **Audiobooks:** the cover and the details sit side by side on the
  audiobook's page.
- **Fixed:** the cover of an audiobook did not show in some podcast apps.
  The feed now gives it at an address that ends in the image type, in both
  of the forms apps look for. An app that already follows the feed may need
  the feed added again.

## 1.5.0 (2026-10-07)

- **Audiobooks (optional):** an admin can turn on audiobook support in the
  admin settings. Upload MP3, M4A or M4B files, or a whole folder; each audiobook
  becomes a private podcast feed with one episode per file. Add the address
  in a podcast app, or use the buttons for Apple Podcasts, Pocket Casts,
  Overcast and Castro, and the app keeps your place. Parts can also be
  played on the audiobook's page.
- **Sharing audiobooks:** keep an audiobook to yourself, share it with the
  users you choose, or with everyone on the instance. Every listener has a
  feed address of their own, which stops working when the sharing ends.
- **Finding audiobooks:** category and tags, a filter bar with text search
  (title, author, reader, description), a gallery and a list view, and the
  search over everything finds audiobooks too.
- **Sidebar:** Search is now the first entry.

## 1.4.1 (2026-10-06)

- **AI assistants (MCP):** two new read-only tools list the shelves other
  users share with you and the books on them, so an assistant can suggest
  what is worth importing. The text of those books stays out of reach until
  you have imported them.

## 1.4.0 (2026-10-06)

- **Read aloud:** the web reader reads the book with the voices your device
  already has. The sentence being read is marked, the pages turn along, and
  reading continues into the next chapter. A bar has play and pause, a
  sentence back and forward, speed and the choice of voice. Shortcut: `L`.
- **Page-turn animation:** an optional short glide when the page turns, off
  by default (reader settings).
- **Fixed:** books that hide text for screen readers far outside the page
  (all of Standard Ebooks, among others) no longer get dozens of empty
  pages in chapters such as the title page and the imprint.

## 1.3.2 (2026-10-06)

- **Fixed:** during an update, a browser could be told that a new script
  file did not exist, and caches in front of the server kept that answer
  for a year, so the page stayed blank. A missing file is no longer cached.

## 1.3.1 (2026-10-06)

- A cover you have chosen in Legejo is now put into EPUB files that had no
  cover of their own, when you save or repair the book.
- **Repair files** for a whole selection of books at once.
- The health check shows only what you can do something about. A dead link
  or a missing picture is listed under "Details about the file".
- **Fixed:** the Open Library lookup said "Libris" in its messages.

## 1.3.0 (2026-10-06)

- **Health check on upload:** a missing table of contents, language,
  identifier or cover declaration is repaired before the file is stored,
  as are references to files that are not there. What cannot be repaired is
  reported on the book's page, and the library can be filtered on it.
  Books you already have are checked in the background and repaired when
  you ask.
- **The file follows the catalog:** saving a book writes title, authors,
  language and series into the EPUB itself.
- **Copy-protected (DRM) files are refused** at upload, with an explanation.
- A book whose file claims copyright is marked as protected from the start.
- **Upload progress:** files are sent one at a time, each with its own
  progress and result. The size limit now applies per file.

This release adds a database migration. It only adds columns and a table.

## 1.2.2 (2026-10-06)

- **Fixed (federation):** accounts on servers that require signed requests,
  such as mastodon.social, could not follow a shelf.
- Announcements of deleted accounts from servers that have never been in
  touch are no longer listed as rejected activities.
- The list of rejected activities can be cleared.

## 1.2.1 (2026-10-05)

- **Federation:** a book posted to followers now carries its author and
  description instead of its license, and its cover as an attachment, so
  it shows properly in Mastodon.
- The public page of a federated shelf lists each book's description and
  has the look of the application.
- A server can now start on a database that a newer version has migrated,
  which makes rolling back a release possible.

## 1.2.0 (2026-10-05)

- **Restricted shelves:** share a shelf with the users you choose, beside
  private, everyone on the instance and federated.
- "Public shelves" are now called "Shared shelves".

This release adds a database migration. It only adds a column and a table.

## 1.1.3 (2026-10-05)

- The image has a health check built in, and the README describes running
  Legejo on Coolify, Dokploy and similar platforms.

## 1.1.2 (2026-10-05)

- **AI assistants (MCP):** the app password can be sent in an `X-Api-Key`
  header, for clients that reserve `Authorization` for OAuth.

## 1.1.1 (2026-10-05)

- **Fixed (MCP):** clients speaking the 2026-07-28 revision of the protocol
  rejected the tool list.

## 1.1.0 (2026-10-05)

- **AI assistants (MCP):** a read-only Model Context Protocol server lets an
  assistant you already use search your library, look up books, shelves and
  reading progress, and read or search the text of a book. Off by default;
  turn it on with `LEGEJO_MCP=true`.

## 1.0.0 (2026-10-05)

First release.
