// The Kobo initialization response is one large json! literal.
#![recursion_limit = "256"]

mod account;
mod admin;
mod analysis;
#[cfg(test)]
mod analysis_tests;
#[cfg(test)]
mod annotation_tests;
mod annotations;
mod app_passwords;
#[cfg(test)]
mod audiobook_tests;
mod audiobooks;
mod audioimport;
#[cfg(test)]
mod audioimport_tests;
mod audit;
mod auth;
mod authorfacts;
mod authorfacts_tests;
mod books;
mod booktext;
#[cfg(test)]
mod catalog_tests;
mod catalogs;
mod changelog;
#[cfg(test)]
mod connections_tests;
mod db;
mod dictionary;
#[cfg(test)]
mod dictionary_tests;
mod directory;
#[cfg(test)]
mod email_change_tests;
mod epubfix;
mod espdic;
mod esperanto;
mod export;
mod fed;
#[cfg(test)]
mod fed_tests;
mod folder;
#[cfg(test)]
mod folder_tests;
mod followmail;
mod follows;
#[cfg(test)]
mod format_tests;
mod formats;
mod fulltext;
#[cfg(test)]
mod fulltext_tests;
mod healthcheck;
mod images;
mod importdir;
mod invite;
#[cfg(test)]
mod kindle_tests;
mod kobo;
#[cfg(test)]
mod kobo_annotations_tests;
#[cfg(test)]
mod kobo_store_tests;
mod kobospan;
mod kobostore;
mod kobotrace;
mod kosync;
mod langadmin;
#[cfg(test)]
mod langadmin_tests;
mod langcatalogue;
mod langpack;
mod language;
mod librarian;
#[cfg(test)]
mod librarian_tests;
#[cfg(test)]
mod library_tests;
mod libris;
mod license;
#[cfg(test)]
mod license_tests;
mod live;
mod mail;
mod mcp;
#[cfg(test)]
mod mcp_tests;
mod metrics;
mod oidc;
#[cfg(test)]
mod oidc_tests;
mod opds;
mod openlibrary;
mod pdfnotes;
mod people;
mod progress;
mod pubdate;
mod public;
mod ratelimit;
mod read_state_tests;
mod readingtime;
#[cfg(test)]
mod readingtime_tests;
mod register;
mod robots;
mod search;
#[cfg(test)]
mod selfhost_tests;
mod settings;
mod setup;
#[cfg(test)]
mod shelf_mail_tests;
mod shelfevents;
mod shelflink_tests;
mod shelflinks;
mod shelves;
mod storage;
#[cfg(test)]
mod testutil;
mod vocabulary;
#[cfg(test)]
mod vocabulary_tests;
mod welcome;

use axum::extract::DefaultBodyLimit;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::Router;
use sqlx::AnyPool;
use std::path::PathBuf;
use tokio_listener::ListenerAddress;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

#[derive(Clone)]
pub struct AppState {
    pub db: AnyPool,
    pub backend: db::Backend,
    pub data_dir: PathBuf,
    /// Where the durable part of the data directory is also kept (storage.rs).
    pub storage: std::sync::Arc<storage::Storage>,
    /// Path to the external kepubify binary, when available: enables KEPUB
    /// downloads for Kobo sync. Overridable via LEGEJO_KEPUBIFY.
    pub kepubify: Option<PathBuf>,
    /// Shared client for outgoing requests (Libris lookups).
    pub http: reqwest::Client,
    /// Mail, the librarian's model and the public address: from the
    /// environment or set by an admin in the browser (live.rs).
    pub live: std::sync::Arc<live::Live>,
    /// Limits concurrent cover decoding for thumbnails (memory).
    pub thumb_gate: std::sync::Arc<tokio::sync::Semaphore>,
    /// Federation: config, SSRF-safe client, worker wake-up.
    pub fed: std::sync::Arc<fed::Fed>,
    /// Pokes the export worker when an export is queued.
    pub export_wake: std::sync::Arc<tokio::sync::Notify>,
    /// Optional OIDC login (LEGEJO_OIDC_*); None = only the password form.
    pub oidc: Option<std::sync::Arc<oidc::Oidc>>,
    /// Operator settings from the environment (settings.rs).
    pub settings: std::sync::Arc<settings::Settings>,
    /// The language packs in the data directory (langpack.rs).
    pub packs: std::sync::Arc<langpack::Packs>,
}

fn find_kepubify() -> Option<PathBuf> {
    // Set but empty means explicitly disabled.
    if let Ok(path) = std::env::var("LEGEJO_KEPUBIFY") {
        if path.is_empty() {
            return None;
        }
        return Some(PathBuf::from(path));
    }
    std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|dir| dir.join("kepubify")).find(|p| p.is_file()))
}

/// Unknown paths under /api are a 404, never the SPA's index.html: OPDS
/// readers and scripts must not get an HTML page with status 200.
async fn api_not_found() -> StatusCode {
    StatusCode::NOT_FOUND
}

/// What a request body may hold unless the route says otherwise: the JSON
/// of a login, a search, an annotation. Only the routes that take files
/// raise it, so that nobody can make the server buffer a book-sized body
/// at an endpoint that wants a line of text.
const API_BODY_LIMIT: usize = 1024 * 1024;
/// Room for the multipart framing around a picture.
const MULTIPART_SLACK: usize = 64 * 1024;

fn router(state: AppState) -> Router {
    // Books and audio files up to LEGEJO_MAX_UPLOAD_MB; a picture up to its
    // own cap (images.rs).
    let upload = DefaultBodyLimit::max(state.settings.max_upload_bytes);
    let cover = DefaultBodyLimit::max(images::MAX_COVER_BYTES + MULTIPART_SLACK);
    let avatar = DefaultBodyLimit::max(images::MAX_AVATAR_BYTES + MULTIPART_SLACK);
    let language_zip = DefaultBodyLimit::max(langadmin::MAX_ZIP_BYTES + MULTIPART_SLACK);
    let api = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/directory", get(directory::instance))
        .route("/auth/login", post(auth::login).layer(axum::middleware::from_fn_with_state(state.clone(), ratelimit::login)))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/me", get(auth::me))
        .route("/config", get(admin::config))
        .route("/admin/settings", get(admin::get_settings).put(admin::update_settings))
        .route("/admin/connections", get(live::get))
        .route("/admin/connections/mail", axum::routing::put(live::put_mail))
        .route("/admin/connections/mail/test", post(live::test_mail))
        .route("/admin/connections/librarian", axum::routing::put(live::put_librarian))
        .route("/admin/connections/librarian/test", post(live::test_librarian))
        .route("/admin/connections/public-url", axum::routing::put(live::put_public_url))
        .route("/admin/connections/public-url/test", post(live::test_public_url))
        .route("/admin/connections/public-url/test-outside", post(directory::test_outside))
        .route("/instance", get(live::instance))
        .route("/admin/users", get(admin::list_users))
        .route("/admin/log", get(audit::list))
        .route("/admin/languages", get(langadmin::list).post(langadmin::import).layer(language_zip))
        .route("/admin/languages/install", post(langadmin::install_from_catalogue))
        .route("/admin/languages/{code}", axum::routing::delete(langadmin::remove))
        .route("/admin/users/{id}", axum::routing::delete(admin::delete_user))
        .route("/admin/users/{id}/admin", axum::routing::put(admin::set_admin))
        .route("/admin/users/{id}/reset", post(register::admin_reset))
        .route("/admin/invites", post(invite::create))
        .route("/admin/invites/{id}", axum::routing::delete(invite::withdraw))
        .route("/admin/invites/{id}/renew", post(invite::renew))
        .route("/invite", get(invite::lookup).post(invite::accept))
        .route("/register", post(register::register))
        .route("/register/enabled", get(register::enabled))
        .route("/register/verify", post(register::verify))
        .route("/register/forgot", post(register::forgot))
        .route("/register/reset", post(register::reset))
        .route("/account", get(account::get).put(account::update).delete(account::delete_account))
        .route("/account/metadata", get(export::metadata))
        .route("/mcp", post(mcp::post).layer(DefaultBodyLimit::max(1024 * 1024)))
        .route("/account/app-passwords", get(app_passwords::list).post(app_passwords::create))
        .route("/account/app-passwords/{id}", axum::routing::delete(app_passwords::delete))
        .route("/account/kosync-key", get(kosync::get_key).post(kosync::create_key).delete(kosync::delete_key))
        .route("/account/export", get(export::status).post(export::start).delete(export::discard))
        .route("/account/export/{id}/{part}", get(export::download))
        .route("/account/kobo/devices", get(account::kobo_devices))
        .route("/account/locale", axum::routing::put(account::set_locale))
        .route("/account/manual", post(welcome::add_manual))
        .route("/account/email/confirm", post(account::confirm_email))
        .route("/dictionary", get(dictionary::lookup))
        .route("/books/{id}/vocabulary", get(vocabulary::for_book))
        .route("/books/{id}/vocabulary/word", get(vocabulary::word_in_book))
        .route("/books/{id}/analysis", get(analysis::for_book))
        .route("/books/{id}/analysis/concordance", get(analysis::concordance))
        .route("/analysis/forms", get(analysis::forms))
        .route("/vocabulary/known", get(vocabulary::known_list).put(vocabulary::known_set))
        .route("/vocabulary/known/words", get(vocabulary::known_words))
        .route("/vocabulary/known/many", axum::routing::put(vocabulary::known_many))
        .route("/vocabulary/level", get(vocabulary::level_sample).post(vocabulary::level_apply))
        .route("/vocabulary/examples", get(vocabulary::examples))
        .route("/vocabulary/languages", get(vocabulary::languages))
        .route("/vocabulary/overview", get(vocabulary::overview))
        .route("/vocabulary/search", get(vocabulary::search))
        .route("/vocabulary/books", get(vocabulary::books))
        .route("/account/kindle", axum::routing::put(account::set_kindle))
        .route("/account/librarian", axum::routing::put(account::set_librarian))
        .route("/account/follow-mail", axum::routing::put(account::set_follow_mail))
        .route("/account/words", axum::routing::put(account::set_words))
        .route("/account/fediverse", axum::routing::put(account::set_fediverse))
        .route("/account/catalogs", axum::routing::put(account::set_catalogs))
        .route("/account/avatar", post(account::upload_avatar).delete(account::delete_avatar).layer(avatar))
        .route("/users/{id}/avatar", get(account::avatar))
        .route("/users/search", get(shelves::search_users))
        .route("/auth/config", get(oidc::config))
        .route("/auth/setup", post(setup::create))
        .route("/auth/oidc/start", get(oidc::start))
        .route("/auth/oidc/callback", get(oidc::callback))
        .route("/account/oidc", get(oidc::account_status))
        .route("/account/kobo-token", post(account::create_kobo_token).delete(account::delete_kobo_token))
        .route("/audiobooks", get(audiobooks::list).post(audiobooks::create))
        .route("/audiobooks/{id}", get(audiobooks::get_one).put(audiobooks::update).delete(audiobooks::delete))
        .route("/audiobooks/{id}/files", post(audiobooks::add_files).layer(upload))
        .route("/audiobooks/{id}/files/{file}", axum::routing::delete(audiobooks::delete_file))
        .route("/audiobooks/{id}/files/{file}/audio", get(audiobooks::audio))
        .route("/audiobooks/{id}/cover", get(audiobooks::cover).post(audiobooks::upload_cover).layer(cover))
        .route("/audiobooks/{id}/feed-key", post(audiobooks::new_feed_key))
        .route("/books", get(books::list).post(books::upload).layer(upload))
        .route("/libris/search", get(libris::search))
        .route("/libris/summary", get(libris::summary))
        .route("/openlibrary/search", get(openlibrary::search))
        .route("/openlibrary/work", get(openlibrary::work))
        .route("/openlibrary/cover/{id}", get(openlibrary::cover))
        .route("/series", get(books::series_list))
        .route("/series/{name}", get(books::series))
        .route("/authors", get(books::authors))
        .route("/books/bulk", post(books::bulk))
        .route("/books/archive", get(books::archive))
        .route("/books/{id}", get(books::get_one).put(books::update).delete(books::delete))
        .route("/books/{id}/cover", get(books::cover).post(books::upload_cover).layer(cover))
        .route("/books/{id}/repair", post(books::repair))
        .route("/books/{id}/copy", post(folder::copy_into_library))
        .route("/books/{id}/kindle", post(books::send_to_kindle))
        .route("/books/{id}/cover/openlibrary", post(openlibrary::use_cover))
        .route("/books/{id}/file", get(books::download))
        .route("/books/{id}/rating", axum::routing::put(books::set_rating))
        .route("/books/{id}/want", axum::routing::put(books::set_want))
        .route("/books/{id}/kobo-restore", post(books::kobo_restore))
        .route("/books/{id}/progress", get(progress::get).put(progress::put))
        .route("/books/{id}/reading-time", axum::routing::post(readingtime::add_reader_time))
        .route("/books/{id}/read", axum::routing::put(progress::set_read))
        .route("/changelog", get(changelog::get))
        .route("/books/{id}/annotations", get(annotations::list).post(annotations::create))
        .route("/books/{id}/annotations/export", get(annotations::export))
        .route("/books/{id}/annotated", get(pdfnotes::annotated))
        .route("/annotations", get(annotations::all))
        .route("/annotations/export", get(annotations::export_all))
        .route("/annotations/{id}", axum::routing::put(annotations::update).delete(annotations::delete))
        .route("/annotations/{id}/translate", post(annotations::translate))
        .route("/annotations/trash", get(annotations::trash))
        .route("/annotations/trash/{id}", axum::routing::delete(annotations::purge))
        .route("/annotations/trash/{id}/restore", post(annotations::restore))
        .route("/search", get(search::search))
        .route("/search/text", get(fulltext::search))
        .route("/librarian", post(librarian::ask))
        // A Kobo's highlights and notes, which the device sends to the site
        // root (kobo::reading_services); the same routes exist under the token.
        .route(
            "/v3/{*rest}",
            axum::routing::any(kobo::reading_services).layer(axum::middleware::from_fn_with_state(state.clone(), kobotrace::trace)),
        )
        .route(
            "/UserStorage/{*rest}",
            axum::routing::any(kobo::reading_services).layer(axum::middleware::from_fn_with_state(state.clone(), kobotrace::trace)),
        )
        .route(
            "/internal/{*rest}",
            axum::routing::any(kobo::reading_services).layer(axum::middleware::from_fn_with_state(state.clone(), kobotrace::trace)),
        )
        .route("/shelves/{id}/links", get(shelflinks::list).post(shelflinks::create))
        .route("/shelves/{id}/events", get(shelfevents::list))
        .route("/shelves/{id}/links/{link}", axum::routing::delete(shelflinks::remove))
        .route("/linked-shelves", get(shelflinks::linked_list).post(shelflinks::follow))
        .route("/linked-shelves/{id}", get(shelflinks::linked_shelf).delete(shelflinks::unfollow))
        .route("/linked-shelves/{id}/image", get(shelflinks::linked_image))
        .route("/linked-shelves/{id}/cover", get(shelflinks::linked_cover))
        .route("/linked-shelves/{id}/import", post(shelflinks::linked_import))
        .route("/authors/facts", get(authorfacts::line))
        .route("/authors/years", get(authorfacts::years))
        .route("/authors/facts/hidden", post(authorfacts::hide).delete(authorfacts::unhide))
        .route("/catalogs", get(catalogs::list).post(catalogs::create))
        .route("/catalogs/{id}", axum::routing::delete(catalogs::delete))
        .route("/catalogs/{id}/feed", get(catalogs::feed))
        .route("/catalogs/{id}/image", get(catalogs::image))
        .route("/catalogs/{id}/import", post(catalogs::import))
        .route("/fed/status", get(fed::remote::status))
        .route("/fed/follows", get(fed::remote::list_follows).post(fed::remote::follow).delete(fed::remote::unfollow))
        .route("/fed/books", get(fed::remote::books))
        .route("/fed/suggestions", get(fed::remote::suggestions))
        .route("/fed/connected", get(fed::remote::connected))
        .route("/search/elsewhere", get(shelflinks::search_elsewhere))
        .route("/fed/import", post(fed::remote::import))
        .route("/admin/federation", get(fed::admin::get_settings).put(fed::admin::update_settings))
        .route("/admin/federation/instances", get(fed::admin::list_instances))
        .route("/admin/federation/instances/{domain}", axum::routing::put(fed::admin::set_instance).delete(fed::admin::delete_instance))
        .route("/admin/federation/preview", post(fed::admin::preview))
        .route("/admin/federation/pending", get(fed::requests::pending))
        .route("/admin/federation/requests/{domain}", axum::routing::delete(fed::requests::dismiss))
        .route("/admin/federation/overview", get(fed::admin::overview))
        .route("/admin/federation/rejections", axum::routing::delete(fed::admin::clear_rejections))
        .route("/public/shelves", get(public::shelves))
        .route("/public/shelves/{id}/cover", get(public::shelf_cover))
        .route("/public/shelves/{id}/follow", axum::routing::put(follows::follow).delete(follows::unfollow))
        .route("/follows/news", get(follows::news))
        .route("/follows/seen", post(follows::seen_all))
        .route("/public/books/{id}/cover", get(public::book_cover))
        .route("/public/books/{id}/import", post(public::import_book))
        .route("/public/{owner}/{shelf}", get(public::shelf))
        .route("/public/{owner}/{shelf}/{uuid}", get(public::shelf_book))
        .route("/shelves", get(shelves::list).post(shelves::create))
        .route("/shelves/{id}", get(shelves::get_one).put(shelves::update).delete(shelves::delete))
        .route("/shelves/{id}/cover", get(shelves::cover).post(shelves::upload_cover).delete(shelves::delete_cover).layer(cover))
        .fallback(api_not_found)
        .layer(DefaultBodyLimit::max(API_BODY_LIMIT));

    let opds = Router::new()
        .fallback(api_not_found)
        .route("/", get(opds::root))
        .route("/search.xml", get(opds::opensearch))
        .route("/books", get(opds::books))
        .route("/books/{id}/cover", get(opds::cover))
        .route("/books/{id}/file", get(opds::download))
        .route("/shelves", get(opds::shelves))
        .route("/shelves/{id}", get(opds::shelf))
        .route("/authors", get(opds::authors))
        .route("/authors/{key}", get(opds::author))
        .route("/series", get(opds::series_list))
        .route("/series/{name}", get(opds::series))
        // A shelf by its private link: no login, the token is the key.
        .route("/shared/{token}", get(shelflinks::feed))
        .route("/shared/{token}/cover", get(shelflinks::shelf_cover))
        .route("/shared/{token}/books/{id}/cover", get(shelflinks::cover))
        .route("/shared/{token}/books/{id}/file", get(shelflinks::file))
        .layer(axum::middleware::from_fn_with_state(state.clone(), ratelimit::basic));

    let kobo = Router::new()
        .route("/v1/initialization", get(kobo::initialization))
        .route("/v1/auth/device", post(kobo::auth_device))
        .route("/v1/auth/refresh", post(kobo::auth_device))
        .route("/v1/library/sync", get(kobo::library_sync))
        .route("/v1/library/{uuid}/metadata", get(kobo::library_metadata))
        .route("/v1/library/{uuid}/state", get(kobo::reading_state_get).put(kobo::reading_state_put))
        // The other methods here are the list's own paths (/v1/library/items).
        .route("/v1/library/{uuid}", axum::routing::delete(kobo::library_delete).fallback(kobostore::fallback))
        .route("/v1/library/tags", post(kobo::create_tag))
        .route("/v1/library/tags/{tag_id}", axum::routing::put(kobo::rename_tag).delete(kobo::delete_tag))
        .route("/v1/library/tags/{tag_id}/items", post(kobo::add_tag_items))
        .route("/v1/library/tags/{tag_id}/items/delete", post(kobo::delete_tag_items))
        .route("/v1/analytics/event", post(kobo::analytics_event))
        .route("/v1/download/{filename}", get(kobo::download))
        .route("/{image_id}/{width}/{height}/{grey}/image.jpg", get(kobo::image))
        .route("/{image_id}/{width}/{height}/{quality}/{grey}/image.jpg", get(kobo::image_quality))
        .route("/api/v3/{*rest}", axum::routing::any(kobo::reading_services))
        .route("/api/UserStorage/{*rest}", axum::routing::any(kobo::reading_services))
        .route("/api/internal/{*rest}", axum::routing::any(kobo::reading_services))
        .fallback(kobostore::fallback)
        .layer(axum::middleware::from_fn_with_state(state.clone(), kobostore::beside))
        .layer(axum::middleware::from_fn_with_state(state.clone(), kobo::access_log))
        .layer(axum::middleware::from_fn_with_state(state.clone(), kobotrace::trace));

    let app = Router::new()
        .nest("/api", api)
        .nest("/api/opds", opds)
        .nest("/podcast", audiobooks::podcast_router())
        .nest("/feeds", follows::router())
        .nest("/api/kobo/{token}", kobo)
        .nest("/api/kosync", kosync::router())
        .route("/metrics", get(metrics::metrics))
        .route("/robots.txt", get(robots::robots_txt))
        .merge(fed::routes::router())
        .layer(axum::middleware::from_fn_with_state(state.clone(), robots::tag))
        .layer(TraceLayer::new_for_http());
    // Tests with a bucket forget the disk after every request (storage.rs).
    #[cfg(test)]
    let app =
        if state.storage.forgets() { app.layer(axum::middleware::from_fn_with_state(state.clone(), storage::forget_after)) } else { app };
    app.with_state(state)
}

/// Add the built web frontend to the router. A hashed file under
/// /_app/immutable never changes and may be kept for good; everything else,
/// index.html above all, is revalidated. A file that is missing must not be
/// remembered as missing: while two versions run side by side during an
/// update, a request for a new file can land on the old one.
pub(crate) fn serve_web(app: Router, web_dir: &std::path::Path) -> Router {
    use axum::http::{header, HeaderValue, StatusCode};
    use tower_http::set_header::SetResponseHeaderLayer;

    let immutable = tower::ServiceBuilder::new()
        .layer(SetResponseHeaderLayer::overriding(header::CACHE_CONTROL, |res: &axum::http::Response<_>| {
            let found = res.status().is_success() || res.status() == StatusCode::NOT_MODIFIED;
            Some(HeaderValue::from_static(if found { "public, max-age=31536000, immutable" } else { "no-store" }))
        }))
        .service(ServeDir::new(web_dir.join("_app/immutable")));
    let shell = tower::ServiceBuilder::new()
        .layer(SetResponseHeaderLayer::overriding(header::CACHE_CONTROL, HeaderValue::from_static("no-cache")))
        .service(ServeDir::new(web_dir).fallback(ServeFile::new(web_dir.join("index.html"))));
    app.nest_service("/_app/immutable", immutable).fallback_service(shell)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        let listen = settings::var("LEGEJO_ADDR")?.unwrap_or_else(|| "127.0.0.1:3000".into());
        let ok = match healthcheck::target(&listen) {
            Ok(target) => healthcheck::healthy(&target),
            Err(e) => {
                eprintln!("{e}");
                false
            }
        };
        std::process::exit(if ok { 0 } else { 1 });
    }
    if std::env::args().nth(1).as_deref() == Some("reset-password") {
        let Some(username) = std::env::args().nth(2) else {
            eprintln!("usage: legejo reset-password <username>");
            std::process::exit(2);
        };
        let data_dir = PathBuf::from(settings::var("LEGEJO_DATA_DIR")?.unwrap_or_else(|| "data".into()));
        let (db, _) = db::connect(&data_dir).await?;
        match register::reset_password_command(&db, &username).await {
            Ok((name, link)) => {
                println!("A link for {name} to choose a new password, valid for {} hours:", register::HANDED_RESET_HOURS);
                println!("{link}");
                if link.starts_with('/') {
                    println!("(No public address is set: put the address of this Legejo in front of it.)");
                }
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("{e:#}");
                std::process::exit(1);
            }
        }
    }
    if std::env::args().nth(1).as_deref() == Some("storage") {
        // `legejo storage migrate`: put the data directory's book files,
        // covers, audiobooks, avatars and exports in the bucket that
        // LEGEJO_STORAGE names, before starting Legejo with it.
        if std::env::args().nth(2).as_deref() != Some("migrate") {
            eprintln!("usage: legejo storage migrate");
            std::process::exit(2);
        }
        let data_dir = PathBuf::from(settings::var("LEGEJO_DATA_DIR")?.unwrap_or_else(|| "data".into()));
        let storage = storage::Storage::from_env(data_dir.clone())?;
        let Some(label) = storage.remote_label().map(String::from) else {
            eprintln!("Set LEGEJO_STORAGE to the bucket first, e.g. s3://my-bucket/legejo.");
            std::process::exit(2);
        };
        println!("Copying {} to {label}…", data_dir.display());
        match storage.migrate().await {
            Ok((uploaded, present)) => {
                println!("Done: {uploaded} files uploaded, {present} already there.");
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("{e:#}");
                std::process::exit(1);
            }
        }
    }
    let filter = tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "legejo=debug,tower_http=info".into());
    // LEGEJO_LOG_FORMAT=json emits one JSON object per line for log
    // shippers. ANSI colours only when stdout is a terminal.
    let ansi = std::io::IsTerminal::is_terminal(&std::io::stdout());
    match settings::var_lossy("LEGEJO_LOG_FORMAT").as_deref() {
        Some("json") => tracing_subscriber::fmt().json().with_env_filter(filter).init(),
        _ => tracing_subscriber::fmt().with_ansi(ansi).with_env_filter(filter).init(),
    }
    settings::warn_shadowed_files();
    let settings = settings::Settings::from_env()?;

    let data_dir = PathBuf::from(settings::var("LEGEJO_DATA_DIR")?.unwrap_or_else(|| "data".into()));
    std::fs::create_dir_all(&data_dir)?;

    let (db, backend) = db::connect(&data_dir).await?;
    let first_admin = db::bootstrap_admin(&db).await?;
    // Mail, the librarian and the public address: the environment, else the admin page.
    let live = std::sync::Arc::new(live::Live::load(&db).await?);
    let settings = std::sync::Arc::new(settings);

    let kepubify = find_kepubify();
    match &kepubify {
        Some(path) => tracing::info!("kepub conversion enabled via {}", path.display()),
        None => tracing::info!("kepubify not found; Kobo sync serves plain EPUB"),
    }
    let http = reqwest::Client::builder()
        .user_agent(concat!("Legejo/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(10))
        .build()?;
    match live.mail() {
        Some(_) => tracing::info!("mail configured"),
        None => tracing::info!("mail not configured (admin page or LEGEJO_SMTP_HOST); self-registration unavailable"),
    }
    let thumb_gate = std::sync::Arc::new(tokio::sync::Semaphore::new(2));
    // The public address names the instance in the fediverse: taken at the start.
    let fed_config = fed::FedConfig::from_url(live.public_url());
    match &fed_config {
        Some(c) => tracing::info!("federation possible as {} (admin setting decides)", c.base),
        None => tracing::info!("no public address; federation unavailable"),
    }
    let fed = fed::Fed::new(fed_config)?;
    let export_wake = std::sync::Arc::new(tokio::sync::Notify::new());
    let oidc = oidc::Oidc::new(oidc::OidcConfig::from_env()?);
    match &oidc {
        Some(o) => tracing::info!("OIDC login enabled via {} ({})", o.config.issuer, o.config.name),
        None => tracing::info!("OIDC login not configured"),
    }
    let l = &settings.limits;
    match (l.max_failures, &l.ip_header) {
        (0, None) => tracing::info!("login throttling off"),
        (n, None) => tracing::info!("login throttling: {n} failures per username in {} min", l.window_minutes),
        (n, Some(h)) => tracing::info!(
            "login throttling: {n} per username+IP, {} per IP or username, in {} min (client IP from {h})",
            l.max_failures_ip,
            l.window_minutes
        ),
    }
    if settings.metrics != settings::Metrics::Off {
        tracing::info!(
            "metrics at /metrics ({})",
            if matches!(settings.metrics, settings::Metrics::Token(_)) { "bearer token" } else { "open" }
        );
    }
    let storage = std::sync::Arc::new(storage::Storage::from_env(data_dir.clone())?);
    if let Some(label) = storage.remote_label() {
        tracing::info!("book files, covers and audiobooks kept in {label}; the data directory is their cache");
        if backend == db::Backend::Sqlite {
            tracing::warn!("the database is SQLite in the data directory: keep that directory on a volume, or use PostgreSQL");
        }
    }
    let packs = std::sync::Arc::new(langpack::Packs::new(data_dir.clone()));
    let state = AppState { db, backend, data_dir, storage, kepubify, http, live, thumb_gate, fed, export_wake, oidc, settings, packs };
    tokio::spawn(books::backfill_thumbs(state.clone()));
    tokio::spawn(books::backfill_sha256(state.clone()));
    tokio::spawn(books::backfill_health(state.clone()));
    tokio::spawn(pubdate::backfill(state.clone()));
    tokio::spawn(kosync::backfill(state.clone()));
    tokio::spawn(fed::deliver::worker(state.clone()));
    tokio::spawn(directory::announce_at_start(state.clone()));
    tokio::spawn(audit::prune_daily(state.clone()));
    tokio::spawn(export::worker(state.clone()));
    tokio::spawn(followmail::worker(state.clone()));
    tokio::spawn(fulltext::worker(state.clone()));
    tokio::spawn(vocabulary::worker(state.clone()));
    tokio::spawn(readingtime::worker(state.clone()));
    // A new instance: its library begins with the manual.
    if let Some(admin) = first_admin {
        welcome::shelve(&state, admin).await;
    }
    tokio::spawn(importdir::worker(state.clone()));
    tokio::spawn(audioimport::worker(state.clone()));
    tokio::spawn(folder::worker(state.clone()));

    let mut app = router(state.clone());

    // Production: serve the built SvelteKit SPA (adapter-static) from the same
    // port as the API. Unknown paths get index.html so client-side routes
    // survive a reload. Unset in development, where Vite serves the frontend.
    //
    // The hashed files under /_app/immutable never change, but index.html must
    // always be revalidated: a heuristically cached shell keeps referencing
    // chunk hashes that no longer exist after a deploy.
    if let Some(web_dir) = settings::var("LEGEJO_WEB_DIR")?.map(PathBuf::from) {
        tracing::info!("serving web frontend from {}", web_dir.display());
        app = serve_web(app, &web_dir);
        // The web's pages, too, say what search engines may have.
        app = app.layer(axum::middleware::from_fn_with_state(state, robots::tag));
    }

    let addr: ListenerAddress =
        settings::var("LEGEJO_ADDR")?.unwrap_or_else(|| "127.0.0.1:3000".into()).parse().map_err(|e: &str| anyhow::anyhow!(e))?;

    match addr {
        ListenerAddress::Tcp(_) => tracing::info!("listening on http://{addr}"),
        ListenerAddress::Path(_) => tracing::info!("listening on unix socket {addr}"),
        ListenerAddress::Abstract(_) => tracing::info!("listening on abstract unix socket {addr}"),
        ListenerAddress::FromFd(_) => tracing::info!("listening on socket provided by socket activation"),
        ListenerAddress::FromFdNamed(_) => tracing::info!("listening on socket provided by socket activation"),
        _ => tracing::info!("listening on {addr}"),
    };

    let listener =
        tokio_listener::Listener::bind(&addr, &tokio_listener::SystemOptions::default(), &tokio_listener::UserOptions::default()).await?;
    axum::serve(listener, app).with_graceful_shutdown(shutdown_signal()).await?;
    Ok(())
}

/// Resolves on SIGTERM or Ctrl-C. The server then stops accepting connections
/// and lets in-flight requests finish, so a rollout does not cut a download
/// short. The orchestrator's kill timeout bounds the wait.
async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sigterm) => {
                sigterm.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }
    tracing::info!("shutdown signal received, finishing requests in flight");
}
