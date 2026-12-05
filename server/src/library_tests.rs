//! API tests for want-to-read, bulk actions, zip archives, exports, account
//! deletion, publication dates, KOReader sync, OPDS auth and duplicate
//! detection on upload.

use crate::testutil::{add_book, add_user, send, test_app};
use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

pub(crate) fn epub(title: &str, identifier: &str) -> Vec<u8> {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    z.start_file("mimetype", stored).unwrap();
    z.write_all(b"application/epub+zip").unwrap();
    z.start_file("META-INF/container.xml", stored).unwrap();
    z.write_all(br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="c.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#).unwrap();
    z.start_file("c.opf", stored).unwrap();
    write!(z, r#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="2.0" unique-identifier="i"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{title}</dc:title><dc:identifier id="i">{identifier}</dc:identifier></metadata><manifest><item id="x" href="x.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="x"/></spine></package>"#).unwrap();
    z.start_file("x.xhtml", stored).unwrap();
    z.write_all(br#"<html xmlns="http://www.w3.org/1999/xhtml"><body><p>x</p></body></html>"#).unwrap();
    z.finish().unwrap().into_inner()
}

pub(crate) async fn upload(app: &axum::Router, cookie: &str, files: &[(&str, Vec<u8>)], query: &str) -> Value {
    let boundary = "legejo-test-boundary";
    let mut body = Vec::new();
    for (name, bytes) in files {
        body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"files\"; filename=\"{name}\"\r\nContent-Type: application/epub+zip\r\n\r\n").as_bytes());
        body.extend_from_slice(bytes);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    let req = Request::builder()
        .method(Method::POST)
        .uri(format!("/api/books{query}"))
        .header(header::COOKIE, cookie)
        .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
        .body(Body::from(body))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn duplicates_are_caught_on_upload() {
    let (app, db, _) = test_app().await;
    let (_, cookie) = add_user(&db, "alice").await;
    let a = epub("Röda rummet", "urn:isbn:9789100000001");
    let v = upload(&app, &cookie, &[("rr.epub", a.clone())], "").await;
    assert_eq!(v["added"].as_array().unwrap().len(), 1);
    assert_eq!(v["duplicates"].as_array().unwrap().len(), 0);
    let first = v["added"][0]["id"].as_i64().unwrap();

    // The same file again: not added, reported as same_file.
    let v = upload(&app, &cookie, &[("rr-igen.epub", a.clone())], "").await;
    assert_eq!(v["added"].as_array().unwrap().len(), 0);
    assert_eq!(v["duplicates"][0]["kind"], "same_file");
    assert_eq!(v["duplicates"][0]["existing_id"], first);

    // Another file with the same ISBN: added, but flagged.
    let b = epub("Röda rummet (annan utgåva)", "urn:isbn:9789100000001");
    let v = upload(&app, &cookie, &[("rr2.epub", b)], "").await;
    assert_eq!(v["added"].as_array().unwrap().len(), 1);
    assert_eq!(v["duplicates"][0]["kind"], "same_isbn");
    assert_eq!(v["duplicates"][0]["existing_id"], first);

    // "Upload anyway" overrides the same-file check.
    let v = upload(&app, &cookie, &[("rr-igen.epub", a)], "?allow_duplicates=1").await;
    assert_eq!(v["added"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn want_to_read_and_bulk_actions() {
    let (app, db, state) = test_app().await;
    let (alice, cookie) = add_user(&db, "alice").await;
    let (bob, _) = add_user(&db, "bob").await;
    let (b1, u1) = add_book(&db, alice, "Ett").await;
    let (b2, u2) = add_book(&db, alice, "Två").await;
    let (bobs, _) = add_book(&db, bob, "Bobs").await;
    for u in [&u1, &u2] {
        crate::testutil::put(&state, state.data_dir.join("books").join(format!("{u}.epub")), format!("bytes of {u}")).await;
    }

    let (status, _) = send(&app, Method::PUT, &format!("/api/books/{b1}/want"), Some(&cookie), Some(json!({ "want": true }))).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, list) = send(&app, Method::GET, "/api/books", Some(&cookie), None).await;
    let one = list.as_array().unwrap().iter().find(|b| b["id"] == b1).unwrap().clone();
    assert_eq!(one["want_to_read"], true);
    assert!(one["wanted_at"].is_string());
    let (status, _) = send(&app, Method::PUT, &format!("/api/books/{bobs}/want"), Some(&cookie), Some(json!({ "want": true }))).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "not someone else's book");

    // Shelve both (and try Bob's, which is ignored).
    let (_, shelf) = send(&app, Method::POST, "/api/shelves", Some(&cookie), Some(json!({ "name": "Hög" }))).await;
    let shelf = shelf["id"].as_i64().unwrap();
    let (status, v) = send(
        &app,
        Method::POST,
        "/api/books/bulk",
        Some(&cookie),
        Some(json!({ "ids": [b1, b2, bobs], "action": "add_to_shelf", "shelf_id": shelf })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert_eq!(v["done"], 2);
    let (_, s) = send(&app, Method::GET, &format!("/api/shelves/{shelf}"), Some(&cookie), None).await;
    assert_eq!(s["books"].as_array().unwrap().len(), 2);

    let (_, v) =
        send(&app, Method::POST, "/api/books/bulk", Some(&cookie), Some(json!({ "ids": [b1, b2], "action": "add_tag", "tag": "deckare" })))
            .await;
    assert_eq!(v["done"], 2);
    let (_, d) = send(&app, Method::GET, &format!("/api/books/{b2}"), Some(&cookie), None).await;
    assert_eq!(d["tags"], json!(["deckare"]));
    send(&app, Method::POST, "/api/books/bulk", Some(&cookie), Some(json!({ "ids": [b1, b2], "action": "add_tag", "tag": "Deckare" })))
        .await;
    let (_, d) = send(&app, Method::GET, &format!("/api/books/{b2}"), Some(&cookie), None).await;
    assert_eq!(d["tags"].as_array().unwrap().len(), 1, "case-insensitively once");

    // A series, numbered in the order given; then out of it again.
    let (status, v) = send(
        &app,
        Method::POST,
        "/api/books/bulk",
        Some(&cookie),
        Some(json!({ "ids": [b2, b1, bobs], "action": "set_series", "series": " Sagan ", "numbered": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert_eq!(v["done"], 2);
    let (_, d) = send(&app, Method::GET, &format!("/api/books/{b2}"), Some(&cookie), None).await;
    assert_eq!((d["series"].clone(), d["series_index"].clone()), (json!("Sagan"), json!(1.0)));
    let (_, d) = send(&app, Method::GET, &format!("/api/books/{b1}"), Some(&cookie), None).await;
    assert_eq!(d["series_index"], json!(2.0));
    send(&app, Method::POST, "/api/books/bulk", Some(&cookie), Some(json!({ "ids": [b1], "action": "set_series", "series": "Annan" })))
        .await;
    let (_, d) = send(&app, Method::GET, &format!("/api/books/{b1}"), Some(&cookie), None).await;
    assert_eq!((d["series"].clone(), d["series_index"].clone()), (json!("Annan"), json!(2.0)), "keeps its number");
    // "Ånger" and "ånger" are one series, also on SQLite.
    send(&app, Method::POST, "/api/books/bulk", Some(&cookie), Some(json!({ "ids": [b2], "action": "set_series", "series": "Ånger" })))
        .await;
    send(&app, Method::POST, "/api/books/bulk", Some(&cookie), Some(json!({ "ids": [b1], "action": "set_series", "series": "ånger" })))
        .await;
    let (_, list) = send(&app, Method::GET, "/api/series", Some(&cookie), None).await;
    assert_eq!(list, json!([{ "name": "ånger", "count": 2 }]), "the first book's spelling");
    let (_, books) = send(&app, Method::GET, "/api/series/%C3%85NGER", Some(&cookie), None).await;
    assert_eq!(books.as_array().unwrap().len(), 2);
    send(&app, Method::POST, "/api/books/bulk", Some(&cookie), Some(json!({ "ids": [b2], "action": "set_series", "series": "Sagan" })))
        .await;
    send(&app, Method::POST, "/api/books/bulk", Some(&cookie), Some(json!({ "ids": [b1], "action": "set_series", "series": "Annan" })))
        .await;
    let (_, list) = send(&app, Method::GET, "/api/series", Some(&cookie), None).await;
    assert_eq!(list, json!([{ "name": "Annan", "count": 1 }, { "name": "Sagan", "count": 1 }]));
    send(&app, Method::POST, "/api/books/bulk", Some(&cookie), Some(json!({ "ids": [b1, b2], "action": "set_series", "series": "" })))
        .await;
    let (_, d) = send(&app, Method::GET, &format!("/api/books/{b1}"), Some(&cookie), None).await;
    assert!(d["series"].is_null() && d["series_index"].is_null());

    let (_, v) =
        send(&app, Method::POST, "/api/books/bulk", Some(&cookie), Some(json!({ "ids": [b1, b2], "action": "want", "want": false }))).await;
    assert_eq!(v["done"], 2);

    // The archive holds both files.
    let req = Request::builder()
        .uri(format!("/api/books/archive?ids={b1},{b2},{bobs}"))
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let zip = zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).unwrap();
    assert_eq!(zip.len(), 2);

    // Delete both; Bob's survives.
    let (_, v) =
        send(&app, Method::POST, "/api/books/bulk", Some(&cookie), Some(json!({ "ids": [b1, b2, bobs], "action": "delete" }))).await;
    assert_eq!(v["done"], 2);
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM books").fetch_one(&db).await.unwrap();
    assert_eq!(left, 1);
    assert!(!crate::testutil::exists(&state, state.data_dir.join("books").join(format!("{u1}.epub"))).await);

    let (_, log) = send(&app, Method::GET, "/api/admin/log", Some(&cookie), None).await;
    let _ = log; // alice is not an admin; the audit log is tested in invite.rs
}

#[tokio::test]
async fn export_reading_as_goodreads_csv() {
    let (app, db, _) = test_app().await;
    let (alice, cookie) = add_user(&db, "alice").await;
    let (read, _) = add_book(&db, alice, "Gösta Berlings saga").await;
    let (reading, _) = add_book(&db, alice, "Röda rummet").await;
    let (wanted, _) = add_book(&db, alice, "Hemsöborna").await;
    let (untouched, _) = add_book(&db, alice, "Okänd bok").await;
    let (finished, _) = add_book(&db, alice, "Nils Holgersson").await;
    sqlx::query(
        "UPDATE books SET author = 'Lagerlöf, Selma', isbn = '978-91-0-012345-6', rating = 5, published = '1891',
                 created_at = '2026-01-02T03:04:05.000Z', read_at = '2026-03-04T10:00:00.000Z' WHERE id = ?",
    )
    .bind(read)
    .execute(&db)
    .await
    .unwrap();
    sqlx::query("UPDATE books SET author = 'Maj Sjöwall, Per Wahlöö', isbn = '9100123456' WHERE id = ?")
        .bind(reading)
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("UPDATE books SET want_to_read = 1 WHERE id = ?").bind(wanted).execute(&db).await.unwrap();
    sqlx::query("UPDATE books SET author = 'Selma Lagerlöf' WHERE id = ?").bind(finished).execute(&db).await.unwrap();
    for (book, percent, at) in [(reading, 0.4, "2026-05-01T08:00:00.000Z"), (finished, 1.0, "2026-06-07T08:00:00.000Z")] {
        sqlx::query("INSERT INTO reading_progress (user_id, book_id, cfi, percent, updated_at) VALUES (?, ?, 'epubcfi(/6/2)', ?, ?)")
            .bind(alice)
            .bind(book)
            .bind(percent)
            .bind(at)
            .execute(&db)
            .await
            .unwrap();
    }
    let shelf: i64 = sqlx::query_scalar("INSERT INTO shelves (owner_id, name) VALUES (?, 'Svenska klassiker') RETURNING id")
        .bind(alice)
        .fetch_one(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO shelf_books (shelf_id, book_id) VALUES (?, ?)").bind(shelf).bind(read).execute(&db).await.unwrap();
    let _ = untouched;

    let req = Request::builder().uri("/api/account/metadata?format=goodreads").header(header::COOKIE, &cookie).body(Body::empty()).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let disposition = res.headers()[header::CONTENT_DISPOSITION].to_str().unwrap().to_string();
    assert!(disposition.contains("legejo-reading.csv"), "{disposition}");
    let csv = String::from_utf8(axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap();
    let lines: Vec<&str> = csv.lines().collect();
    // No byte-order mark: importers read the header as the first column name.
    assert!(lines[0].starts_with("Book Id,Title,Author,Author l-f,Additional Authors,ISBN,ISBN13,My Rating"), "{}", lines[0]);
    assert_eq!(lines.len(), 5, "header and four books; the untouched one is left out:\n{csv}");
    assert!(!csv.contains("Okänd bok"));
    let row = |title: &str| lines.iter().find(|l| l.contains(title)).copied().unwrap_or_else(|| panic!("{title} missing:\n{csv}"));

    // Marked read by hand: the date is that of the mark, the shelf a Goodreads one.
    assert_eq!(
        row("Gösta Berlings saga"),
        ",Gösta Berlings saga,Selma Lagerlöf,\"Lagerlöf, Selma\",,,9789100123456,5,,,,,1891,,2026/03/04,2026/01/02,\"read, svenska-klassiker\",,read,,,,1,1"
    );
    // Being read: two authors, an ISBN-10, no date read.
    let r = row("Röda rummet");
    assert!(r.contains(",Maj Sjöwall,\"Sjöwall, Maj\",Per Wahlöö,9100123456,,0,"), "{r}");
    assert!(r.contains(",currently-reading,,currently-reading,"), "{r}");
    assert!(r.ends_with(",0,1"), "{r}");
    // Wanted, and finished by the position (dated by it).
    assert!(row("Hemsöborna").contains(",to-read,,to-read,"));
    let f = row("Nils Holgersson");
    assert!(f.contains(",2026/06/07,") && f.contains(",read,,read,"), "{f}");

    // Only one's own books.
    let (_, bob_cookie) = add_user(&db, "bob").await;
    let req =
        Request::builder().uri("/api/account/metadata?format=goodreads").header(header::COOKIE, &bob_cookie).body(Body::empty()).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let csv = String::from_utf8(axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap();
    assert_eq!(csv.lines().count(), 1);
}

#[tokio::test]
async fn export_metadata_and_whole_library() {
    let (app, db, state) = test_app().await;
    let (alice, cookie) = add_user(&db, "alice").await;
    let v = upload(&app, &cookie, &[("a.epub", epub("Röda rummet", "id-a")), ("b.epub", epub("Hemsöborna", "id-b"))], "").await;
    let first = v["added"][0]["id"].as_i64().unwrap();
    send(
        &app,
        Method::PUT,
        &format!("/api/books/{first}"),
        Some(&cookie),
        Some(json!({ "title": "Röda rummet", "author": "Strindberg, August", "tags": ["klassiker"] })),
    )
    .await;

    // The library listing carries each book's tags, for the tag filter.
    let (_, list) = send(&app, Method::GET, "/api/books", Some(&cookie), None).await;
    let tagged = list.as_array().unwrap().iter().find(|b| b["id"] == first).unwrap();
    assert_eq!(tagged["tags"], json!(["klassiker"]));
    let other = list.as_array().unwrap().iter().find(|b| b["id"] != first).unwrap();
    assert_eq!(other["tags"], json!([]));

    // Metadata export is synchronous.
    let req = Request::builder().uri("/api/account/metadata?format=csv").header(header::COOKIE, &cookie).body(Body::empty()).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let csv = String::from_utf8(axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap();
    assert!(csv.starts_with('\u{feff}'));
    assert!(csv.contains("\"Strindberg, August\""));
    assert!(csv.contains("books/Strindberg, August - Röda rummet.epub"));
    let (_, json) = send(&app, Method::GET, "/api/account/metadata?format=json", Some(&cookie), None).await;
    assert_eq!(json["books"].as_array().unwrap().len(), 2);
    assert_eq!(json["format"], "legejo-export-1");

    // The whole library: queued, built by the worker, downloadable in ranges.
    let (status, v) = send(&app, Method::POST, "/api/account/export", Some(&cookie), None).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(v["status"], "queued");
    let (status, _) = send(&app, Method::POST, "/api/account/export", Some(&cookie), None).await;
    assert_eq!(status, StatusCode::CONFLICT, "one at a time");
    crate::export::run_pending(&state, "test-worker").await;
    let (_, v) = send(&app, Method::GET, "/api/account/export", Some(&cookie), None).await;
    assert_eq!(v["status"], "done", "{v}");
    assert_eq!(v["done"], 2);
    let id = v["id"].as_i64().unwrap();
    let part = v["parts"][0]["name"].as_str().unwrap().to_string();
    let size = v["parts"][0]["size"].as_i64().unwrap();

    let req =
        Request::builder().uri(format!("/api/account/export/{id}/{part}")).header(header::COOKIE, &cookie).body(Body::empty()).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
    assert_eq!(bytes.len() as i64, size);
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).unwrap();
    let names: Vec<String> = (0..zip.len()).map(|i| zip.by_index(i).unwrap().name().unwrap().to_string()).collect();
    assert!(names.contains(&"README.txt".to_string()));
    assert!(names.contains(&"legejo.csv".to_string()));
    assert!(names.iter().filter(|n| n.starts_with("books/") && n.ends_with(".epub")).count() == 2, "{names:?}");

    // Resumable: a Range request gets 206 with just that slice.
    let req = Request::builder()
        .uri(format!("/api/account/export/{id}/{part}"))
        .header(header::COOKIE, &cookie)
        .header(header::RANGE, "bytes=10-19")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap().len(), 10);

    // Someone else can't fetch it.
    let (_, bob_cookie) = add_user(&db, "bob").await;
    let req =
        Request::builder().uri(format!("/api/account/export/{id}/{part}")).header(header::COOKIE, &bob_cookie).body(Body::empty()).unwrap();
    assert_eq!(app.clone().oneshot(req).await.unwrap().status(), StatusCode::NOT_FOUND);
    let _ = alice;
}

#[tokio::test]
async fn deleting_an_account_takes_everything() {
    let (app, db, state) = test_app().await;
    let hash = crate::db::hash_password("rätt lösenord").await.unwrap();
    let (alice, cookie) = add_user(&db, "alice").await;
    let (admin, admin_cookie) = add_user(&db, "chef").await;
    for id in [alice, admin] {
        sqlx::query("UPDATE users SET password_hash = ? WHERE id = ?").bind(&hash).bind(id).execute(&db).await.unwrap();
    }
    sqlx::query("UPDATE users SET is_admin = 1 WHERE id = ?").bind(admin).execute(&db).await.unwrap();
    let v = upload(&app, &cookie, &[("a.epub", epub("Röda rummet", "id-a"))], "").await;
    let uuid = v["added"][0]["uuid"].as_str().unwrap().to_string();
    send(&app, Method::POST, "/api/shelves", Some(&cookie), Some(json!({ "name": "Min hylla" }))).await;

    let (status, _) = send(&app, Method::DELETE, "/api/account", Some(&cookie), Some(json!({ "password": "fel" }))).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = send(&app, Method::DELETE, "/api/account", Some(&admin_cookie), Some(json!({ "password": "rätt lösenord" }))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "the last admin stays");

    let (status, _) = send(&app, Method::DELETE, "/api/account", Some(&cookie), Some(json!({ "password": "rätt lösenord" }))).await;
    assert_eq!(status, StatusCode::OK);
    for (table, col) in [("users", "id"), ("books", "owner_id"), ("shelves", "owner_id"), ("sessions", "user_id")] {
        let n: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {table} WHERE {col} = ?")).bind(alice).fetch_one(&db).await.unwrap();
        assert_eq!(n, 0, "{table}");
    }
    assert!(!crate::testutil::exists(&state, state.data_dir.join("books").join(format!("{uuid}.epub"))).await);
    let (status, _) = send(&app, Method::GET, "/api/books", Some(&cookie), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn an_admin_can_delete_another_users_account_with_everything_in_it() {
    let (app, db, state) = test_app().await;
    let (alice, cookie) = add_user(&db, "alice").await;
    let (admin, admin_cookie) = add_user(&db, "chef").await;
    let (_, bob_cookie) = add_user(&db, "bob").await;
    sqlx::query("UPDATE users SET is_admin = 1 WHERE id = ?").bind(admin).execute(&db).await.unwrap();
    let v = upload(&app, &cookie, &[("a.epub", epub("Röda rummet", "id-a"))], "").await;
    let uuid = v["added"][0]["uuid"].as_str().unwrap().to_string();
    send(&app, Method::POST, "/api/shelves", Some(&cookie), Some(json!({ "name": "Min hylla" }))).await;
    let uri = format!("/api/admin/users/{alice}");

    // Not by anyone, not oneself, not someone who is not there.
    let (status, _) = send(&app, Method::DELETE, &uri, Some(&bob_cookie), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = send(&app, Method::DELETE, &format!("/api/admin/users/{admin}"), Some(&admin_cookie), None).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "one's own account is deleted on the account page");
    let (status, _) = send(&app, Method::DELETE, "/api/admin/users/9999", Some(&admin_cookie), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = send(&app, Method::DELETE, &uri, Some(&admin_cookie), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    for (table, col) in [("users", "id"), ("books", "owner_id"), ("shelves", "owner_id"), ("sessions", "user_id")] {
        let n: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {table} WHERE {col} = ?")).bind(alice).fetch_one(&db).await.unwrap();
        assert_eq!(n, 0, "{table}");
    }
    assert!(!crate::testutil::exists(&state, state.data_dir.join("books").join(format!("{uuid}.epub"))).await);
    let (status, _) = send(&app, Method::GET, "/api/books", Some(&cookie), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "logged out everywhere");
    let (_, log) = send(&app, Method::GET, "/api/admin/log", Some(&admin_cookie), None).await;
    let entry = log["entries"].as_array().unwrap().iter().find(|e| e["action"] == "user.deleted_by_admin").expect("logged");
    assert_eq!(
        (entry["actor_name"].clone(), entry["details"]["username"].clone(), entry["details"]["books"].clone()),
        (json!("chef"), json!("alice"), json!(1))
    );
}

#[tokio::test]
async fn edition_date_and_first_published_year() {
    let (app, db, state) = test_app().await;
    let (alice, cookie) = add_user(&db, "alice").await;
    let (book, _) = add_book(&db, alice, "Röda rummet").await;
    let uri = format!("/api/books/{book}");

    // Normalized on the way in; nonsense refused.
    let (status, v) = send(
        &app,
        Method::PUT,
        &uri,
        Some(&cookie),
        Some(json!({ "title": "Röda rummet", "published": "[2013]", "first_published": 1879 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert_eq!(v["published"], "2013");
    assert_eq!(v["first_published"], 1879);
    let (status, _) =
        send(&app, Method::PUT, &uri, Some(&cookie), Some(json!({ "title": "Röda rummet", "published": "någon gång" }))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _) = send(&app, Method::PUT, &uri, Some(&cookie), Some(json!({ "title": "Röda rummet", "first_published": 3000 }))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    // Absent leaves the year alone; null clears it.
    let (_, v) = send(&app, Method::PUT, &uri, Some(&cookie), Some(json!({ "title": "Röda rummet", "published": "2013-10-25" }))).await;
    assert_eq!((v["published"].clone(), v["first_published"].clone()), (json!("2013-10-25"), json!(1879)));
    let (_, v) = send(&app, Method::PUT, &uri, Some(&cookie), Some(json!({ "title": "Röda rummet", "first_published": null }))).await;
    assert_eq!(v["first_published"], Value::Null);

    // The one-off backfill: normalize, guess the year unless after the author's death.
    let (a, _) = add_book(&db, alice, "Gammal").await;
    let (b, _) = add_book(&db, alice, "Postum").await;
    let (c, _) = add_book(&db, alice, "Platshållare").await;
    sqlx::query("UPDATE books SET published = '1891-01-01T00:00:00+00:00' WHERE id = ?").bind(a).execute(&db).await.unwrap();
    sqlx::query("UPDATE books SET published = '2013', author_death_year = 1912 WHERE id = ?").bind(b).execute(&db).await.unwrap();
    sqlx::query("UPDATE books SET published = '0101-01-01T00:00:00+00:00' WHERE id = ?").bind(c).execute(&db).await.unwrap();
    crate::pubdate::backfill(state.clone()).await;
    let row = |id: i64| {
        let db = db.clone();
        async move {
            sqlx::query_as::<_, (Option<String>, Option<i64>)>("SELECT published, first_published FROM books WHERE id = ?")
                .bind(id)
                .fetch_one(&db)
                .await
                .unwrap()
        }
    };
    assert_eq!(row(a).await, (Some("1891-01-01".into()), Some(1891)));
    assert_eq!(row(b).await, (Some("2013".into()), None), "edition after the author's death");
    assert_eq!(row(c).await, (None, None), "calibre's placeholder");
    // It runs once.
    sqlx::query("UPDATE books SET published = '[1999]' WHERE id = ?").bind(c).execute(&db).await.unwrap();
    crate::pubdate::backfill(state.clone()).await;
    assert_eq!(row(c).await.0.as_deref(), Some("[1999]"));
}

#[tokio::test]
async fn koreader_sync() {
    use md5::{Digest, Md5};
    let (app, db, _) = test_app().await;
    let (_, cookie) = add_user(&db, "alice").await;
    let v = upload(&app, &cookie, &[("a.epub", epub("Röda rummet", "id-a"))], "").await;
    let book = v["added"][0]["id"].as_i64().unwrap();
    let document: String = sqlx::query_scalar("SELECT koreader_md5 FROM books WHERE id = ?").bind(book).fetch_one(&db).await.unwrap();
    assert_eq!(document.len(), 32);

    let (_, k) = send(&app, Method::POST, "/api/account/kosync-key", Some(&cookie), None).await;
    let key = k["key"].as_str().unwrap().to_string();
    let auth_key: String = Md5::digest(key.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();

    let ko = |method: Method, uri: &str, user: &str, key: &str, body: Option<Value>| {
        let mut req = Request::builder()
            .method(method)
            .uri(format!("/api/kosync{uri}"))
            .header("accept", "application/vnd.koreader.v1+json")
            .header("x-auth-user", user)
            .header("x-auth-key", key);
        let body = match body {
            Some(b) => {
                req = req.header(header::CONTENT_TYPE, "application/json");
                Body::from(b.to_string())
            }
            None => Body::empty(),
        };
        let req = req.body(body).unwrap();
        let app = app.clone();
        async move {
            let res = app.oneshot(req).await.unwrap();
            let status = res.status();
            let bytes = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
            (status, serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null))
        }
    };

    assert_eq!(ko(Method::GET, "/users/auth", "Alice", &auth_key, None).await.0, StatusCode::OK);
    assert_eq!(ko(Method::GET, "/users/auth", "alice", "0123456789abcdef0123456789abcdef", None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(
        ko(Method::POST, "/users/create", "x", "y", Some(json!({ "username": "x", "password": "y" }))).await.0,
        StatusCode::PAYMENT_REQUIRED
    );

    // Nothing yet: an empty object, as koreader-sync-server answers.
    let (status, v) = ko(Method::GET, &format!("/syncs/progress/{document}"), "alice", &auth_key, None).await;
    assert_eq!((status, v), (StatusCode::OK, json!({})));

    let (status, v) = ko(
        Method::PUT,
        "/syncs/progress",
        "alice",
        &auth_key,
        Some(json!({
            "document": document, "progress": "/body/DocFragment[12]/body/p[3]/text().0", "percentage": 0.37,
            "device": "Boox Note Air", "device_id": "ABC123"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert!(v["timestamp"].as_i64().unwrap() > 0);

    let (_, v) = ko(Method::GET, &format!("/syncs/progress/{document}"), "alice", &auth_key, None).await;
    assert_eq!(v["progress"], "/body/DocFragment[12]/body/p[3]/text().0");
    assert_eq!(v["percentage"], 0.37);
    assert_eq!(v["device"], "Boox Note Air");

    // Legejo shows it as the book's progress; the web reader gets the percent, no CFI.
    let (_, list) = send(&app, Method::GET, "/api/books", Some(&cookie), None).await;
    let b = list.as_array().unwrap().iter().find(|b| b["id"] == book).unwrap().clone();
    assert_eq!(b["progress_percent"], 0.37);
    assert!(b["last_read_at"].is_string());
    let (_, p) = send(&app, Method::GET, &format!("/api/books/{book}/progress"), Some(&cookie), None).await;
    assert_eq!((p["cfi"].clone(), p["percent"].clone()), (Value::Null, json!(0.37)));

    // Reading on the web afterwards wins again.
    send(&app, Method::PUT, &format!("/api/books/{book}/progress"), Some(&cookie), Some(json!({ "cfi": "epubcfi(/6/4)", "percent": 0.5 })))
        .await;
    let (_, p) = send(&app, Method::GET, &format!("/api/books/{book}/progress"), Some(&cookie), None).await;
    assert_eq!((p["cfi"].clone(), p["percent"].clone()), (json!("epubcfi(/6/4)"), json!(0.5)));

    // A file Legejo doesn't know still syncs between KOReader devices.
    let other = "ffffffffffffffffffffffffffffffff";
    ko(Method::PUT, "/syncs/progress", "alice", &auth_key, Some(json!({ "document": other, "progress": "12", "percentage": 0.1 }))).await;
    let (_, v) = ko(Method::GET, &format!("/syncs/progress/{other}"), "alice", &auth_key, None).await;
    assert_eq!(v["percentage"], 0.1);

    // Removing the key ends access.
    send(&app, Method::DELETE, "/api/account/kosync-key", Some(&cookie), None).await;
    assert_eq!(ko(Method::GET, "/users/auth", "alice", &auth_key, None).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn opds_takes_the_account_password_and_app_passwords() {
    use base64::Engine;
    let (app, db, _) = test_app().await;
    let (alice, cookie) = add_user(&db, "alice").await;
    let hash = crate::db::hash_password("kontots lösenord").await.unwrap();
    sqlx::query("UPDATE users SET password_hash = ? WHERE id = ?").bind(&hash).bind(alice).execute(&db).await.unwrap();
    let opds = |user: &str, pass: &str| {
        let auth = base64::engine::general_purpose::STANDARD.encode(format!("{user}:{pass}"));
        let req = Request::builder().uri("/api/opds").header(header::AUTHORIZATION, format!("Basic {auth}")).body(Body::empty()).unwrap();
        let app = app.clone();
        async move { app.oneshot(req).await.unwrap().status() }
    };

    // The account password still works.
    assert_eq!(opds("alice", "kontots lösenord").await, StatusCode::OK);
    assert_eq!(opds("alice", "fel").await, StatusCode::UNAUTHORIZED);

    let (status, v) =
        send(&app, Method::POST, "/api/account/app-passwords", Some(&cookie), Some(json!({ "name": "KOReader på Boxen" }))).await;
    assert_eq!(status, StatusCode::CREATED);
    let secret = v["secret"].as_str().unwrap().to_string();
    let id = v["id"].as_i64().unwrap();
    assert_eq!(opds("alice", &secret).await, StatusCode::OK);
    // Forgiving about hyphens and case, as typed on an e-reader.
    assert_eq!(opds("Alice", &secret.replace('-', "").to_uppercase()).await, StatusCode::OK);
    // Only for its own account.
    let (bob, _) = add_user(&db, "bob").await;
    sqlx::query("UPDATE users SET password_hash = ? WHERE id = ?").bind(&hash).bind(bob).execute(&db).await.unwrap();
    assert_eq!(opds("bob", &secret).await, StatusCode::UNAUTHORIZED);

    let (_, list) = send(&app, Method::GET, "/api/account/app-passwords", Some(&cookie), None).await;
    assert_eq!(list[0]["name"], "KOReader på Boxen");
    assert!(list[0]["last_used_at"].is_string(), "use is recorded");
    assert!(list[0].get("secret").is_none(), "the secret is never shown again");

    send(&app, Method::DELETE, &format!("/api/account/app-passwords/{id}"), Some(&cookie), None).await;
    assert_eq!(opds("alice", &secret).await, StatusCode::UNAUTHORIZED);
    assert_eq!(opds("alice", "kontots lösenord").await, StatusCode::OK);
}

#[tokio::test]
async fn restricted_shelves_are_shared_with_chosen_users() {
    let (app, db, state) = test_app().await;
    let (alice, a) = add_user(&db, "alice").await;
    let (bob, b) = add_user(&db, "bob").await;
    let (_carol, c) = add_user(&db, "carol").await;
    let (book, uuid) = add_book(&db, alice, "Hemlig").await;
    crate::testutil::put(&state, state.data_dir.join("books").join(format!("{uuid}.epub")), "bytes").await;

    let (_, shelf) = send(&app, Method::POST, "/api/shelves", Some(&a), Some(json!({ "name": "Krets" }))).await;
    let shelf = shelf["id"].as_i64().unwrap();
    send(&app, Method::POST, "/api/books/bulk", Some(&a), Some(json!({ "ids": [book], "action": "add_to_shelf", "shelf_id": shelf })))
        .await;

    // The owner, an unknown id and a duplicate are left out of the list.
    let (status, v) = send(
        &app,
        Method::PUT,
        &format!("/api/shelves/{shelf}"),
        Some(&a),
        Some(json!({ "name": "Krets", "visibility": "restricted", "members": [bob, bob, alice, 9999] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(v["visibility"], "restricted");
    assert_eq!(v["is_public"], false);
    assert_eq!(v["members"].as_array().unwrap().len(), 1);
    assert_eq!(v["members"][0]["username"], "bob");
    // Stored as private, so a server without the flag keeps it hidden.
    let stored: String = sqlx::query_scalar("SELECT visibility FROM shelves WHERE id = ?").bind(shelf).fetch_one(&db).await.unwrap();
    assert_eq!(stored, "private");

    let shelf_url = "/api/public/alice/Krets";
    let import_url = format!("/api/public/books/{book}/import");
    let (_, list) = send(&app, Method::GET, "/api/public/shelves", Some(&b), None).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["restricted"], true);
    let (status, detail) = send(&app, Method::GET, shelf_url, Some(&b), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(detail["books"].as_array().unwrap().len(), 1);
    let (_, found) = send(&app, Method::GET, "/api/search?q=Krets", Some(&b), None).await;
    assert_eq!(found["shelves"].as_array().unwrap().len(), 1);
    // The search also looks among tags and categories, of own books and shared ones.
    sqlx::query("INSERT INTO book_tags (book_id, tag) VALUES (?, 'Polarforskning')").bind(book).execute(&db).await.unwrap();
    sqlx::query("UPDATE books SET category = 'Reseskildring' WHERE id = ?").bind(book).execute(&db).await.unwrap();
    for q in ["polar", "FORSKNING", "reseskildring"] {
        let (_, found) = send(&app, Method::GET, &format!("/api/search?q={q}"), Some(&a), None).await;
        assert_eq!(found["mine"].as_array().unwrap().len(), 1, "{q}: own");
        let (_, found) = send(&app, Method::GET, &format!("/api/search?q={q}"), Some(&b), None).await;
        assert_eq!(found["public"].as_array().unwrap().len(), 1, "{q}: shared");
        let (_, found) = send(&app, Method::GET, &format!("/api/search?q={q}"), Some(&c), None).await;
        assert_eq!(found["public"].as_array().unwrap().len(), 0, "{q}: not shared with carol");
    }
    let (_, found) = send(&app, Method::GET, "/api/search?q=pol_r", Some(&a), None).await;
    assert_eq!(found["mine"].as_array().unwrap().len(), 0, "wildcards match themselves");

    // Carol is not on the list: nothing of the shelf is reachable.
    let (_, list) = send(&app, Method::GET, "/api/public/shelves", Some(&c), None).await;
    assert_eq!(list.as_array().unwrap().len(), 0);
    let (status, _) = send(&app, Method::GET, shelf_url, Some(&c), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = send(&app, Method::GET, &format!("/api/public/alice/Krets/{uuid}"), Some(&c), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = send(&app, Method::POST, &import_url, Some(&c), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, found) = send(&app, Method::GET, "/api/search?q=Krets", Some(&c), None).await;
    assert_eq!(found["shelves"].as_array().unwrap().len(), 0);
    let (_, found) = send(&app, Method::GET, "/api/search?q=Hemlig", Some(&c), None).await;
    assert_eq!(found["public"].as_array().unwrap().len(), 0);

    let (status, _) = send(&app, Method::POST, &import_url, Some(&b), None).await;
    assert_eq!(status, StatusCode::CREATED);

    // Private again: Bob loses the shelf, and the list is not reported.
    let (_, v) =
        send(&app, Method::PUT, &format!("/api/shelves/{shelf}"), Some(&a), Some(json!({ "name": "Krets", "visibility": "private" })))
            .await;
    assert_eq!(v["visibility"], "private");
    assert_eq!(v["members"].as_array().unwrap().len(), 0);
    let (status, _) = send(&app, Method::GET, shelf_url, Some(&b), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Restricted without a new list keeps the earlier one; an empty list clears it.
    let (_, v) =
        send(&app, Method::PUT, &format!("/api/shelves/{shelf}"), Some(&a), Some(json!({ "name": "Krets", "visibility": "restricted" })))
            .await;
    assert_eq!(v["members"][0]["username"], "bob");
    let (_, v) = send(
        &app,
        Method::PUT,
        &format!("/api/shelves/{shelf}"),
        Some(&a),
        Some(json!({ "name": "Krets", "visibility": "restricted", "members": [] })),
    )
    .await;
    assert_eq!(v["members"].as_array().unwrap().len(), 0);
    let (status, _) = send(&app, Method::GET, shelf_url, Some(&b), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Shared with everyone: Carol sees it, not marked as restricted.
    send(&app, Method::PUT, &format!("/api/shelves/{shelf}"), Some(&a), Some(json!({ "name": "Krets", "visibility": "instance" }))).await;
    let (_, list) = send(&app, Method::GET, "/api/public/shelves", Some(&c), None).await;
    assert_eq!(list[0]["restricted"], false);

    // The user search needs two characters, leaves the caller out and treats
    // wildcards as text.
    let names = |v: Value| v.as_array().unwrap().iter().map(|u| u["username"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let (_, v) = send(&app, Method::GET, "/api/users/search?q=o", Some(&a), None).await;
    assert!(names(v).is_empty());
    let (_, v) = send(&app, Method::GET, "/api/users/search?q=BO", Some(&a), None).await;
    assert_eq!(names(v), ["bob"]);
    let (_, v) = send(&app, Method::GET, "/api/users/search?q=li", Some(&a), None).await;
    assert!(names(v).is_empty(), "the caller is not listed");
    let (_, v) = send(&app, Method::GET, "/api/users/search?q=%25%25", Some(&a), None).await;
    assert!(names(v).is_empty());
    let (status, _) = send(&app, Method::GET, "/api/users/search?q=bo", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn the_file_is_repaired_on_upload_and_follows_the_catalog() {
    let (app, db, state) = test_app().await;
    let (alice, cookie) = add_user(&db, "alice").await;
    let (_, bob) = add_user(&db, "bob").await;
    let codes = |v: &Value| v.as_array().unwrap().iter().map(|i| i["code"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let file_of = |uuid: &str| state.data_dir.join("books").join(format!("{uuid}.epub"));
    let opf_of = |data: Vec<u8>| {
        use std::io::Read;
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(data)).unwrap();
        let mut opf = String::new();
        archive.by_name("c.opf").unwrap().read_to_string(&mut opf).unwrap();
        opf
    };

    // The test file has no contents, language or cover. Contents can be made;
    // the other two are reported.
    let original = epub("Röda rummet", "urn:rr");
    let v = upload(&app, &cookie, &[("rr.epub", original.clone())], "").await;
    let book = v["added"][0]["id"].as_i64().unwrap();
    let uuid = v["added"][0]["uuid"].as_str().unwrap().to_string();
    assert_eq!(v["added"][0]["health_issues"], 2);
    assert_eq!(v["reports"][0]["filename"], "rr.epub");
    assert_eq!(v["reports"][0]["fixed"], json!(["no_toc"]));
    assert_eq!(codes(&v["reports"][0]["issues"]), ["no_language", "no_cover"]);
    assert!(opf_of(crate::testutil::read(&state, file_of(&uuid)).await).contains("application/x-dtbncx+xml"));
    // The stored file is not the uploaded one, but the upload is still recognized.
    let v = upload(&app, &cookie, &[("rr-igen.epub", original)], "").await;
    assert_eq!(v["duplicates"][0]["kind"], "same_file");

    let (first_md5, first_sha): (String, String) =
        sqlx::query_as("SELECT koreader_md5, file_sha256 FROM books WHERE id = ?").bind(book).fetch_one(&db).await.unwrap();

    // Saving the book writes title, author, language and series into the file.
    let uri = format!("/api/books/{book}");
    let (status, v) = send(
        &app,
        Method::PUT,
        &uri,
        Some(&cookie),
        Some(json!({
            "title": "Röda rummet & annat", "author": "August Strindberg", "language": "sv",
            "series": "Samlade verk", "series_index": 3.0
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert_eq!(codes(&v["health"]["issues"]), ["no_cover"]);
    assert_eq!(v["health"]["fixed"], json!(["no_toc"]));
    assert_eq!(v["health_issues"], 1);
    let opf = opf_of(crate::testutil::read(&state, file_of(&uuid)).await);
    assert!(opf.contains("<dc:title>Röda rummet &amp; annat</dc:title>"), "{opf}");
    assert!(opf.contains(">August Strindberg</dc:creator>") && opf.contains(">sv</dc:language>"));
    assert!(
        opf.contains("name=\"calibre:series\" content=\"Samlade verk\"") && opf.contains("name=\"calibre:series_index\" content=\"3\"")
    );
    let (md5, sha, size): (String, String, i64) =
        sqlx::query_as("SELECT koreader_md5, file_sha256, file_size FROM books WHERE id = ?").bind(book).fetch_one(&db).await.unwrap();
    assert!(md5 != first_md5 && sha != first_sha);
    assert_eq!(size as u64, (crate::testutil::read(&state, state.data_dir.join("books").join(format!("{uuid}.epub"))).await.len() as u64));
    assert_eq!(v["file_size"], size);
    // A KOReader that still has the earlier file finds the book by its old id.
    let known: Vec<String> =
        sqlx::query_scalar("SELECT md5 FROM book_file_ids WHERE book_id = ? ORDER BY md5").bind(book).fetch_all(&db).await.unwrap();
    assert!(known.contains(&first_md5) && known.contains(&md5));

    // Saving again without a change leaves the file alone.
    send(
        &app,
        Method::PUT,
        &uri,
        Some(&cookie),
        Some(json!({
            "title": "Röda rummet & annat", "author": "August Strindberg", "language": "sv",
            "series": "Samlade verk", "series_index": 3.0
        })),
    )
    .await;
    let again: String = sqlx::query_scalar("SELECT file_sha256 FROM books WHERE id = ?").bind(book).fetch_one(&db).await.unwrap();
    assert_eq!(again, sha);

    // A book from before the health check: the check runs in the background,
    // and the repair is the owner's to ask for.
    let (old, old_uuid) = add_book(&db, alice, "Gammal").await;
    crate::testutil::put(&state, state.data_dir.join("books").join(format!("{old_uuid}.epub")), epub("Gammal", "urn:old")).await;
    let (_, v) = send(&app, Method::GET, &format!("/api/books/{old}"), Some(&cookie), None).await;
    assert!(v["health"].is_null());
    crate::books::backfill_health(state.clone()).await;
    let (_, v) = send(&app, Method::GET, &format!("/api/books/{old}"), Some(&cookie), None).await;
    assert_eq!(codes(&v["health"]["issues"]), ["no_language", "no_cover", "no_toc"]);
    assert_eq!(v["health"]["issues"][2]["fixable"], true);
    let (status, _) = send(&app, Method::POST, &format!("/api/books/{old}/repair"), Some(&bob), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "not someone else's book");
    let (status, v) = send(&app, Method::POST, &format!("/api/books/{old}/repair"), Some(&cookie), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(codes(&v["health"]["issues"]), ["no_language", "no_cover"]);
    assert_eq!(v["health"]["fixed"], json!(["no_toc"]));

    // A cover chosen in the catalog while the file had nowhere to put it goes
    // into the file with the next repair, here for a whole selection.
    crate::testutil::put(&state, state.data_dir.join("covers").join(&old_uuid), b"jpeg bytes").await;
    sqlx::query("UPDATE books SET cover_mime = 'image/jpeg' WHERE id = ?").bind(old).execute(&db).await.unwrap();
    let (status, v) =
        send(&app, Method::POST, "/api/books/bulk", Some(&cookie), Some(json!({ "ids": [old, book], "action": "repair" }))).await;
    assert_eq!((status, v["done"].clone()), (StatusCode::OK, json!(2)));
    let (_, v) = send(&app, Method::GET, &format!("/api/books/{old}"), Some(&cookie), None).await;
    assert_eq!(codes(&v["health"]["issues"]), ["no_language"]);
    assert_eq!(v["health"]["fixed"], json!(["no_toc", "no_cover"]));
    let data = crate::testutil::read(&state, state.data_dir.join("books").join(format!("{old_uuid}.epub"))).await;
    let mut doc = epub::doc::EpubDoc::from_reader(std::io::Cursor::new(data)).unwrap();
    assert_eq!(doc.get_cover().unwrap().0, b"jpeg bytes");
}

#[tokio::test]
async fn copy_protected_files_are_refused_and_copyright_is_read_from_the_file() {
    use std::io::Write;
    let (app, db, state) = test_app().await;
    let (alice, cookie) = add_user(&db, "alice").await;
    // Rebuild the test EPUB with one more entry and a changed package document.
    let rebuilt = |extra: Option<(&str, &str)>, rights: &str| {
        let base = epub("Blood and Thunder", "urn:bt");
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(base)).unwrap();
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for i in 0..archive.len() {
            let name = archive.by_index_raw(i).unwrap().name().unwrap().to_string();
            if name == "c.opf" {
                let mut opf = String::new();
                std::io::Read::read_to_string(&mut archive.by_index(i).unwrap(), &mut opf).unwrap();
                z.start_file(&name, options).unwrap();
                z.write_all(opf.replace("</metadata>", &format!("{rights}</metadata>")).as_bytes()).unwrap();
            } else {
                z.raw_copy_file(archive.by_index_raw(i).unwrap()).unwrap();
            }
        }
        if let Some((name, content)) = extra {
            z.start_file(name, options).unwrap();
            z.write_all(content.as_bytes()).unwrap();
        }
        z.finish().unwrap().into_inner()
    };

    let drm = rebuilt(
        Some((
            "META-INF/encryption.xml",
            r#"<encryption><EncryptedData><EncryptionMethod Algorithm="http://www.w3.org/2001/04/xmlenc#aes128-cbc"/></EncryptedData></encryption>"#,
        )),
        "",
    );
    let v = upload(&app, &cookie, &[("skyddad.epub", drm)], "").await;
    assert_eq!(v["added"].as_array().unwrap().len(), 0);
    assert_eq!(v["errors"], json!(["skyddad.epub: copy-protected"]));

    let v = upload(&app, &cookie, &[("bt.epub", rebuilt(None, "<dc:rights>Copyright © 2006 by Hampton Sides</dc:rights>"))], "").await;
    assert_eq!(v["added"][0]["license"], "copyright");
    let v =
        upload(&app, &cookie, &[("fri.epub", rebuilt(None, "<dc:rights>Public domain in the USA.</dc:rights>"))], "?allow_duplicates=1")
            .await;
    assert!(v["added"][0]["license"].is_null());

    // Books from before: the background pass fills in a licence that is not
    // set, and leaves one the owner has chosen.
    let (unset, u1) = add_book(&db, alice, "Äldre").await;
    let (chosen, u2) = add_book(&db, alice, "Vald").await;
    for uuid in [&u1, &u2] {
        crate::testutil::put(
            &state,
            state.data_dir.join("books").join(format!("{uuid}.epub")),
            rebuilt(None, "<dc:rights>All rights reserved.</dc:rights>"),
        )
        .await;
    }
    sqlx::query("UPDATE books SET license = 'cc-by' WHERE id = ?").bind(chosen).execute(&db).await.unwrap();
    crate::books::backfill_health(state.clone()).await;
    let license = |id: i64| {
        let db = db.clone();
        async move { sqlx::query_scalar::<_, Option<String>>("SELECT license FROM books WHERE id = ?").bind(id).fetch_one(&db).await.unwrap() }
    };
    assert_eq!(license(unset).await.as_deref(), Some("copyright"));
    assert_eq!(license(chosen).await.as_deref(), Some("cc-by"));
}

/// A book taken from a shared shelf is the same bytes under a second name,
/// and the two part when either owner changes theirs.
#[tokio::test]
async fn a_shared_book_takes_space_once_until_one_owner_changes_it() {
    use std::os::unix::fs::MetadataExt;
    let (app, db, state) = test_app().await;
    let (_, a) = add_user(&db, "alice").await;
    let (_, b) = add_user(&db, "bob").await;
    let v = upload(&app, &a, &[("rr.epub", epub("Röda rummet", "urn:isbn:9789100000001"))], "").await;
    let book = v["added"][0]["id"].as_i64().unwrap();
    let alice_uuid = v["added"][0]["uuid"].as_str().unwrap().to_string();
    let (_, shelf) = send(&app, Method::POST, "/api/shelves", Some(&a), Some(json!({ "name": "Huset" }))).await;
    let shelf = shelf["id"].as_i64().unwrap();
    send(&app, Method::POST, "/api/books/bulk", Some(&a), Some(json!({ "ids": [book], "action": "add_to_shelf", "shelf_id": shelf })))
        .await;
    send(&app, Method::PUT, &format!("/api/shelves/{shelf}"), Some(&a), Some(json!({ "name": "Huset", "visibility": "instance" }))).await;

    let (status, copy) = send(&app, Method::POST, &format!("/api/public/books/{book}/import"), Some(&b), None).await;
    assert_eq!(status, StatusCode::CREATED, "{copy}");
    let bob_uuid = copy["uuid"].as_str().unwrap().to_string();
    let path = |uuid: &str| state.data_dir.join("books").join(format!("{uuid}.epub"));
    // On a disk the two share the bytes; in a bucket they are two objects.
    let on_disk = state.storage.remote_label().is_none();
    let inode = |uuid: &str| std::fs::metadata(path(uuid)).unwrap().ino();
    if on_disk {
        assert_eq!(inode(&alice_uuid), inode(&bob_uuid), "one file, two names");
    }
    let before = crate::testutil::read(&state, path(&bob_uuid)).await;

    // Alice corrects her title: her file is written anew, Bob's is as it was.
    let (status, v) =
        send(&app, Method::PUT, &format!("/api/books/{book}"), Some(&a), Some(json!({ "title": "Röda rummet (rättad)" }))).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    if on_disk {
        assert_ne!(inode(&alice_uuid), inode(&bob_uuid), "the copies have parted");
    }
    assert_eq!(crate::testutil::read(&state, path(&bob_uuid)).await, before, "Bob's bytes are untouched");
    assert!(crate::testutil::read(&state, path(&alice_uuid)).await != before, "Alice's file carries the new title");

    // Deleting one name leaves the other.
    send(&app, Method::DELETE, &format!("/api/books/{book}"), Some(&a), None).await;
    assert!(!crate::testutil::exists(&state, path(&alice_uuid)).await);
    assert!(crate::testutil::exists(&state, path(&bob_uuid)).await);
}

/// The book page points at the books before and after in the series.
#[tokio::test]
async fn the_book_page_knows_its_neighbours_in_the_series() {
    let (app, db, _) = test_app().await;
    let (alice, a) = add_user(&db, "alice").await;
    let (bob, _) = add_user(&db, "bob").await;
    let mut ids = Vec::new();
    for (title, series, index) in [
        ("Sommarboken", "Mumin", Some(1.0)),
        ("Farlig midsommar", "Mumin", Some(2.5)),
        ("Trollvinter", "mumin", Some(3.0)),
        ("Utan nummer", "Mumin", None),
        ("Annan serie", "Pippi", Some(2.0)),
    ] {
        let (id, _) = add_book(&db, alice, title).await;
        sqlx::query("UPDATE books SET series = ?, series_index = ? WHERE id = ?")
            .bind(series)
            .bind(index)
            .bind(id)
            .execute(&db)
            .await
            .unwrap();
        ids.push(id);
    }
    // Bob's book in the same series is not Alice's neighbour.
    let (other, _) = add_book(&db, bob, "Pappan och havet").await;
    sqlx::query("UPDATE books SET series = 'Mumin', series_index = 2.7 WHERE id = ?").bind(other).execute(&db).await.unwrap();

    let detail = |id: i64| {
        let (app, a) = (app.clone(), a.clone());
        async move { send(&app, Method::GET, &format!("/api/books/{id}"), Some(&a), None).await.1 }
    };
    let v = detail(ids[1]).await;
    assert_eq!(v["previous_in_series"]["title"], "Sommarboken");
    assert_eq!(v["next_in_series"]["title"], "Trollvinter", "the series name is matched without regard to case");
    assert_eq!(v["next_in_series"]["series_index"], 3.0);
    let v = detail(ids[0]).await;
    assert!(v["previous_in_series"].is_null());
    assert_eq!(v["next_in_series"]["id"], ids[1]);
    let v = detail(ids[2]).await;
    assert!(v["next_in_series"].is_null(), "a book without an index is nobody's neighbour");
    let v = detail(ids[3]).await;
    assert!(v["previous_in_series"].is_null() && v["next_in_series"].is_null());
    let v = detail(ids[4]).await;
    assert!(v["previous_in_series"].is_null() && v["next_in_series"].is_null());
}

/// The list of shared shelves carries a glimpse of each: a few of its books
/// that have a cover, the newest on the shelf first.
#[tokio::test]
async fn the_shared_shelf_list_shows_a_few_covers() {
    let (app, db, _) = test_app().await;
    let (alice, a) = add_user(&db, "alice").await;
    let (_, b) = add_user(&db, "bob").await;
    let (_, shelf) =
        send(&app, Method::POST, "/api/shelves", Some(&a), Some(json!({ "name": "Skyltfönster", "description": "Det bästa i huset." })))
            .await;
    let shelf = shelf["id"].as_i64().unwrap();
    let mut ids = Vec::new();
    for n in 1..=6 {
        let (id, _) = add_book(&db, alice, &format!("Bok {n}")).await;
        // Every book but the second has a cover.
        if n != 2 {
            sqlx::query("UPDATE books SET cover_mime = 'image/jpeg' WHERE id = ?").bind(id).execute(&db).await.unwrap();
        }
        ids.push(id);
    }
    send(&app, Method::POST, "/api/books/bulk", Some(&a), Some(json!({ "ids": ids, "action": "add_to_shelf", "shelf_id": shelf }))).await;
    send(
        &app,
        Method::PUT,
        &format!("/api/shelves/{shelf}"),
        Some(&a),
        Some(json!({ "name": "Skyltfönster", "description": "Det bästa i huset.", "visibility": "instance" })),
    )
    .await;

    let (status, list) = send(&app, Method::GET, "/api/public/shelves", Some(&b), None).await;
    assert_eq!(status, StatusCode::OK);
    let shelf = &list[0];
    assert_eq!(shelf["book_count"], 6);
    assert_eq!(shelf["description"], "Det bästa i huset.");
    let glimpse: Vec<i64> = shelf["cover_books"].as_array().unwrap().iter().map(|v| v.as_i64().unwrap()).collect();
    // Four at most, newest first, and only books with a cover.
    assert_eq!(glimpse, vec![ids[5], ids[4], ids[3], ids[2]]);
    // Each of them can be fetched as a cover by the viewer (the file is
    // missing here, so the answer is 404 rather than 403 or 500).
    for id in &glimpse {
        let (status, _) = send(&app, Method::GET, &format!("/api/public/books/{id}/cover"), Some(&b), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
}

/// An EPUB 3 file whose cover is named only by `<meta name="cover">`.
fn unmarked_cover_epub() -> Vec<u8> {
    use crate::epubfix::tests::{build, UNMARKED_COVER_OPF};
    let chapter = "<html xmlns=\"http://www.w3.org/1999/xhtml\"><head><title>T</title></head><body><p>Text.</p></body></html>";
    build(UNMARKED_COVER_OPF, &[("one.xhtml", chapter), ("nav.xhtml", chapter), ("images/cover.jpg", "jpeg bytes")], true)
}

#[tokio::test]
async fn an_epub3_cover_named_only_the_old_way_is_kept() {
    let (app, db, state) = test_app().await;
    let (alice, cookie) = add_user(&db, "alice").await;

    // On upload: the cover is read, and the file marked so readers find it.
    let v = upload(&app, &cookie, &[("misslyckas.epub", unmarked_cover_epub())], "").await;
    let book = &v["added"][0];
    assert_eq!(book["has_cover"], true, "{v}");
    let uuid = book["uuid"].as_str().unwrap();
    assert_eq!(crate::testutil::read(&state, state.data_dir.join("covers").join(uuid)).await, b"jpeg bytes");
    let stored = crate::testutil::read(&state, state.data_dir.join("books").join(format!("{uuid}.epub"))).await;
    let mut doc = epub::doc::EpubDoc::from_reader(std::io::Cursor::new(stored)).unwrap();
    assert_eq!(doc.get_cover().unwrap().0, b"jpeg bytes");

    // Uploaded before this version: no cover in the catalog, the file as it
    // came. The health check run after an upgrade finds the cover, offers
    // to mark it, and leaves a cover already in the catalog alone.
    let (old, old_uuid) = add_book(&db, alice, "Om att misslyckas").await;
    crate::testutil::put(&state, state.data_dir.join("books").join(format!("{old_uuid}.epub")), unmarked_cover_epub()).await;
    let (kept, kept_uuid) = add_book(&db, alice, "Med eget omslag").await;
    crate::testutil::put(&state, state.data_dir.join("books").join(format!("{kept_uuid}.epub")), unmarked_cover_epub()).await;
    crate::testutil::put(&state, state.data_dir.join("covers").join(&kept_uuid), b"chosen").await;
    sqlx::query("UPDATE books SET cover_mime = 'image/png' WHERE id = ?").bind(kept).execute(&db).await.unwrap();
    crate::books::backfill_health(state.clone()).await;

    let (mime, health): (Option<String>, Option<String>) =
        sqlx::query_as("SELECT cover_mime, health FROM books WHERE id = ?").bind(old).fetch_one(&db).await.unwrap();
    assert_eq!(mime.as_deref(), Some("image/jpeg"));
    assert_eq!(crate::testutil::read(&state, state.data_dir.join("covers").join(&old_uuid)).await, b"jpeg bytes");
    assert!(health.unwrap().contains("\"cover_unmarked\""));
    let mime: Option<String> = sqlx::query_scalar("SELECT cover_mime FROM books WHERE id = ?").bind(kept).fetch_one(&db).await.unwrap();
    assert_eq!(mime.as_deref(), Some("image/png"));
    assert_eq!(crate::testutil::read(&state, state.data_dir.join("covers").join(&kept_uuid)).await, b"chosen");

    // Repairing the file marks the cover; nothing is left to attend to.
    let (status, v) = send(&app, Method::POST, &format!("/api/books/{old}/repair"), Some(&cookie), None).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    let codes: Vec<&str> = v["health"]["issues"].as_array().unwrap().iter().map(|i| i["code"].as_str().unwrap()).collect();
    assert!(!codes.contains(&"cover_unmarked"), "{v}");
}

#[tokio::test]
async fn an_epub_with_a_void_tag_in_its_package_uploads() {
    use crate::epubfix::tests::build;
    let (app, db, _) = test_app().await;
    let (_, cookie) = add_user(&db, "alice").await;
    let chapter = "<html xmlns=\"http://www.w3.org/1999/xhtml\"><head><title>T</title></head><body><p>Text.</p></body></html>";
    let opf = r#"<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="i"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Void</dc:title><dc:identifier id="i">void-1</dc:identifier><meta name="cover" content="c"></metadata><manifest><item id="one" href="one.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="one"/></spine></package>"#;
    let file = build(opf, &[("one.xhtml", chapter)], true);
    // The request must answer, whatever it makes of the file (today the
    // epub crate refuses it, with a message): the reading runs off the
    // request threads, so a panic there is an error, not a dropped
    // connection.
    let v = upload(&app, &cookie, &[("void.epub", file)], "").await;
    let added = v["added"].as_array().map(|a| a.len()).unwrap_or(0);
    let errors = v["errors"].as_array().map(|a| a.len()).unwrap_or(0);
    assert_eq!(added + errors, 1, "{v}");
}

#[tokio::test]
async fn libris_is_off_until_an_admin_turns_it_on() {
    let (app, db, _) = test_app().await;
    let (_, cookie) = add_user(&db, "alice").await;
    let (_, config) = send(&app, Method::GET, "/api/config", Some(&cookie), None).await;
    assert_eq!(config["libris_enabled"], false);
    let (status, _) = send(&app, Method::GET, "/api/libris/search?q=x", Some(&cookie), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    sqlx::query("UPDATE users SET is_admin = 1 WHERE username = 'alice'").execute(&db).await.unwrap();
    let body = json!({ "libris_enabled": true, "registration_enabled": false });
    send(&app, Method::PUT, "/api/admin/settings", Some(&cookie), Some(body)).await;
    let (_, config) = send(&app, Method::GET, "/api/config", Some(&cookie), None).await;
    assert_eq!(config["libris_enabled"], true);
}

#[tokio::test]
async fn opds_lists_authors_as_people() {
    use base64::Engine;
    let (app, db, _) = test_app().await;
    let (alice, _) = add_user(&db, "alice").await;
    let hash = crate::db::hash_password("kontots lösenord").await.unwrap();
    sqlx::query("UPDATE users SET password_hash = ? WHERE id = ?").bind(&hash).bind(alice).execute(&db).await.unwrap();
    for (title, author) in [
        ("Gösta Berlings saga", "Selma Lagerlöf"),
        ("Kejsarn av Portugallien", "Lagerlöf, Selma, 1858-1940"),
        ("Roseanna", "Maj Sjöwall, Per Wahlöö"),
        ("Röda rummet", "August Strindberg"),
    ] {
        let (id, _) = add_book(&db, alice, title).await;
        sqlx::query("UPDATE books SET author = ? WHERE id = ?").bind(author).bind(id).execute(&db).await.unwrap();
    }
    let auth = base64::engine::general_purpose::STANDARD.encode("alice:kontots lösenord");
    let get = |uri: &str| {
        let req = Request::builder().uri(uri).header(header::AUTHORIZATION, format!("Basic {auth}")).body(Body::empty()).unwrap();
        let app = app.clone();
        async move {
            let res = app.oneshot(req).await.unwrap();
            let status = res.status();
            let bytes = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
            (status, String::from_utf8(bytes.to_vec()).unwrap())
        }
    };

    let (_, root) = get("/api/opds").await;
    assert!(root.contains(r#"href="/api/opds/authors""#), "the root leads to the authors");

    let (status, list) = get("/api/opds/authors").await;
    assert_eq!(status, StatusCode::OK);
    let titles: Vec<&str> =
        list.split("<entry>").skip(1).map(|e| e.split("<title>").nth(1).unwrap().split("</title>").next().unwrap()).collect();
    // By surname, each person once, the two of a pair apart.
    assert_eq!(titles, ["Selma Lagerlöf", "Maj Sjöwall", "August Strindberg", "Per Wahlöö"]);
    assert!(list.contains("<content type=\"text\">2 books</content>"));

    let (status, selma) = get("/api/opds/authors/selma%20lagerlof").await;
    assert_eq!(status, StatusCode::OK);
    assert!(selma.contains("<title>Selma Lagerlöf</title>"));
    assert!(selma.contains("Gösta Berlings saga") && selma.contains("Kejsarn av Portugallien"));
    assert!(!selma.contains("Roseanna"));

    let (_, per) = get("/api/opds/authors/per%20wahloo").await;
    assert!(per.contains("Roseanna"));
    assert_eq!(get("/api/opds/authors/nobody").await.0, StatusCode::NOT_FOUND);
}
