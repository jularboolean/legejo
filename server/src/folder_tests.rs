//! The library folder (folder.rs): files read where they lie.

use crate::folder::{scan, skipped_warning, Scan};
use crate::library_tests::epub;
use crate::settings::ImportDir;
use crate::testutil::{add_user, send, test_app};
use crate::AppState;
use axum::http::{Method, StatusCode};
use axum::Router;
use serde_json::json;
use sqlx::AnyPool;
use std::path::{Path, PathBuf};
use std::time::Duration;

struct Lab {
    app: Router,
    db: AnyPool,
    state: AppState,
    dir: PathBuf,
    config: ImportDir,
    carol: i64,
    cookie: String,
}

impl Lab {
    async fn new() -> Lab {
        let (app, db, state) = test_app().await;
        let (carol, cookie) = add_user(&db, "carol").await;
        let dir = std::env::temp_dir().join(format!("legejo-folder-{}", crate::books::new_uuid()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = ImportDir { dir: dir.clone(), user: Some("carol".into()), interval_secs: 60, delete: false };
        Lab { app, db, state, dir, config, carol, cookie }
    }

    fn put(&self, path: &str, bytes: &[u8]) {
        let path = self.dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    async fn scan(&self) -> Scan {
        scan(&self.state, &self.config, Duration::ZERO, false).await.unwrap()
    }

    /// (id, title, folder) of every book of carol's.
    async fn books(&self) -> Vec<(i64, String, Option<String>)> {
        sqlx::query_as("SELECT id, title, folder FROM books WHERE owner_id = $1 ORDER BY id")
            .bind(self.carol)
            .fetch_all(&self.db)
            .await
            .unwrap()
    }

    async fn call(&self, method: Method, uri: &str, body: Option<serde_json::Value>) -> (StatusCode, serde_json::Value) {
        send(&self.app, method, uri, Some(&self.cookie), body).await
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn found(added: usize, moved: usize, back: usize, missing: usize) -> Scan {
    Scan { added, moved, back, missing, ..Scan::default() }
}

/// Every file of the folder with its content and time.
fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
    let mut all = Vec::new();
    let mut dirs = vec![dir.to_path_buf()];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            if e.file_type().unwrap().is_dir() {
                dirs.push(e.path());
            } else {
                all.push((e.path(), std::fs::read(e.path()).unwrap(), e.metadata().unwrap().modified().unwrap()));
            }
        }
    }
    all.sort();
    all
}

#[tokio::test]
async fn a_moved_file_is_the_same_book_and_a_missing_one_stays() {
    let lab = Lab::new().await;
    lab.put("a/one.epub", &epub("One", "urn:1"));
    lab.put("b/two.EPUB", &epub("The second", "urn:2"));
    lab.put("@eaDir/thumb.epub", &epub("Not a book", "urn:3"));
    lab.put(".hidden/x.epub", &epub("Hidden", "urn:4"));
    lab.put("notes.txt", b"ignored");

    // A file being written waits.
    assert_eq!(scan(&lab.state, &lab.config, Duration::from_secs(3600), false).await.unwrap(), Scan::default());
    assert_eq!(lab.scan().await, found(2, 0, 0, 0));
    assert_eq!(lab.scan().await, Scan::default());
    let books = lab.books().await;
    assert_eq!(books.iter().map(|b| b.1.as_str()).collect::<Vec<_>>(), ["One", "The second"]);
    let (one, two) = (books[0].0, books[1].0);

    let (status, detail) = lab.call(Method::GET, &format!("/api/books/{one}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!((detail["folder"].as_str(), detail["folder_path"].as_str()), (Some("here"), Some("a/one.epub")));
    assert_eq!(lab.call(Method::GET, &format!("/api/books/{one}/file"), None).await.0, StatusCode::OK);

    // Moved and renamed, the folder of the other renamed.
    std::fs::rename(lab.dir.join("a/one.epub"), lab.dir.join("ett.epub")).unwrap();
    std::fs::rename(lab.dir.join("b"), lab.dir.join("c")).unwrap();
    assert_eq!(lab.scan().await, found(0, 2, 0, 0));
    assert_eq!(lab.books().await, books);
    let (_, detail) = lab.call(Method::GET, &format!("/api/books/{one}"), None).await;
    assert_eq!(detail["folder_path"], "ett.epub");
    assert_eq!(lab.call(Method::GET, &format!("/api/books/{one}/file"), None).await.0, StatusCode::OK);

    // Two files that change places keep their books.
    std::fs::rename(lab.dir.join("ett.epub"), lab.dir.join("tmp")).unwrap();
    std::fs::rename(lab.dir.join("c/two.EPUB"), lab.dir.join("ett.epub")).unwrap();
    std::fs::rename(lab.dir.join("tmp"), lab.dir.join("c/two.EPUB")).unwrap();
    lab.scan().await;
    assert_eq!(lab.books().await, books);
    let (_, detail) = lab.call(Method::GET, &format!("/api/books/{two}"), None).await;
    assert_eq!((detail["folder"].as_str(), detail["folder_path"].as_str()), (Some("here"), Some("ett.epub")));

    // Gone: the book stays, its file is not found, and it is said once.
    std::fs::rename(lab.dir.join("ett.epub"), lab.dir.join("ett.away")).unwrap();
    assert_eq!(lab.scan().await, found(0, 0, 0, 1));
    assert_eq!(lab.scan().await, Scan::default());
    assert_eq!(lab.books().await[1].2.as_deref(), Some("missing"));
    assert_eq!(lab.call(Method::GET, &format!("/api/books/{two}/file"), None).await.0, StatusCode::NOT_FOUND);
    std::fs::rename(lab.dir.join("ett.away"), lab.dir.join("ett.epub")).unwrap();
    assert_eq!(lab.scan().await, found(0, 0, 1, 0));
    assert_eq!(lab.books().await, books);
}

#[tokio::test]
async fn a_folder_that_is_not_mounted_empties_nothing() {
    let lab = Lab::new().await;
    lab.put("one.epub", &epub("One", "urn:1"));
    lab.put("two.epub", &epub("The second", "urn:2"));
    lab.scan().await;
    let books = lab.books().await;
    // Its text could not be read while the file was away.
    sqlx::query("UPDATE books SET text_sha256 = file_sha256, text_chars_sha256 = file_sha256, text_chars = 0")
        .execute(&lab.db)
        .await
        .unwrap();

    // The mount point is gone, then there but empty, then the share is back.
    let away = lab.dir.with_extension("away");
    std::fs::rename(&lab.dir, &away).unwrap();
    assert!(scan(&lab.state, &lab.config, Duration::ZERO, false).await.is_err());
    assert!(lab.books().await.iter().all(|b| b.2.as_deref() == Some("missing")));
    std::fs::create_dir(&lab.dir).unwrap();
    assert_eq!(lab.scan().await, Scan::default());
    assert_eq!(lab.books().await.len(), 2);
    std::fs::remove_dir(&lab.dir).unwrap();
    std::fs::rename(&away, &lab.dir).unwrap();
    assert_eq!(lab.scan().await, found(0, 0, 2, 0));
    assert_eq!(lab.books().await, books);
    let marked: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM books WHERE text_sha256 IS NOT NULL OR text_chars_sha256 IS NOT NULL")
        .fetch_one(&lab.db)
        .await
        .unwrap();
    assert_eq!(marked, 0, "the text is read again");
}

#[tokio::test]
async fn nothing_legejo_does_reaches_the_folder() {
    let lab = Lab::new().await;
    // No language and no cover: what an upload would have repaired.
    lab.put("one.epub", &epub("One", "urn:1"));
    lab.put("two.epub", &epub("The second", "urn:2"));
    lab.scan().await;
    let before = snapshot(&lab.dir);
    let books = lab.books().await;
    let (one, two) = (books[0].0, books[1].0);

    // Edited: the catalog has it, the file does not.
    let edit = json!({ "title": "Ett", "author": "Någon", "language": "sv" });
    let (status, detail) = lab.call(Method::PUT, &format!("/api/books/{one}"), Some(edit)).await;
    assert_eq!((status, detail["title"].as_str()), (StatusCode::OK, Some("Ett")));
    let (status, body) = lab.call(Method::POST, &format!("/api/books/{one}/repair"), None).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    let bulk = json!({ "ids": [one, two], "action": "repair" });
    assert_eq!(lab.call(Method::POST, "/api/books/bulk", Some(bulk)).await.0, StatusCode::OK);
    let png = {
        let mut out = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(4, 6).write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    };
    let user = crate::auth::AuthUser(crate::auth::UserInfo {
        id: lab.carol,
        username: "carol".into(),
        is_admin: false,
        locale: None,
        has_avatar: false,
    });
    let uuid: String = sqlx::query_scalar("SELECT uuid FROM books WHERE id = $1").bind(one).fetch_one(&lab.db).await.unwrap();
    let cover = crate::books::apply_cover(&lab.state, &user, one, &uuid, png, "image/png".into()).await.ok().unwrap();
    assert!(!cover.0.epub_updated && cover.0.book.has_cover.as_bool());
    assert_eq!(snapshot(&lab.dir), before);

    // Deleted: the file stays, and does not bring the book back, not even
    // from another place in the folder.
    assert_eq!(lab.call(Method::DELETE, &format!("/api/books/{two}"), None).await.0, StatusCode::NO_CONTENT);
    assert_eq!(snapshot(&lab.dir), before);
    assert_eq!(lab.scan().await, Scan::default());
    std::fs::rename(lab.dir.join("two.epub"), lab.dir.join("2.epub")).unwrap();
    assert_eq!(lab.scan().await, Scan::default());
    assert_eq!(lab.books().await.len(), 1);
}

#[tokio::test]
async fn a_copy_in_the_library_is_legejos_own() {
    let lab = Lab::new().await;
    lab.put("one.epub", &epub("One", "urn:1"));
    let file = lab.dir.join("one.epub");
    let mut readonly = std::fs::metadata(&file).unwrap().permissions();
    readonly.set_readonly(true);
    std::fs::set_permissions(&file, readonly).unwrap();
    lab.scan().await;
    let before = snapshot(&lab.dir);
    let id = lab.books().await[0].0;
    lab.call(Method::PUT, &format!("/api/books/{id}"), Some(json!({ "title": "Ett", "language": "sv" }))).await;

    assert_eq!(lab.call(Method::POST, &format!("/api/books/{id}/copy"), None).await.0, StatusCode::NO_CONTENT);
    let (_, detail) = lab.call(Method::GET, &format!("/api/books/{id}"), None).await;
    assert!(detail["folder"].is_null() && detail["folder_path"].is_null(), "{detail}");
    // The edit made before is in the copy, which can be repaired.
    let uuid: String = sqlx::query_scalar("SELECT uuid FROM books WHERE id = $1").bind(id).fetch_one(&lab.db).await.unwrap();
    let path = crate::books::book_path(&lab.state, &uuid, crate::formats::Format::Epub);
    lab.state.storage.fetch(&path).await;
    assert!(!crate::folder::is_link(&path));
    assert_ne!(std::fs::read(&path).unwrap(), before[0].1);
    assert_eq!(lab.call(Method::POST, &format!("/api/books/{id}/repair"), None).await.0, StatusCode::OK);
    assert_eq!(lab.call(Method::POST, &format!("/api/books/{id}/copy"), None).await.0, StatusCode::CONFLICT);

    // The file in the folder is as it was, and is not added a second time.
    assert_eq!(snapshot(&lab.dir), before);
    assert_eq!(lab.scan().await, Scan::default());
    assert_eq!(lab.books().await.len(), 1);
}

#[tokio::test]
async fn duplicates_changed_files_and_files_that_are_no_books() {
    let lab = Lab::new().await;
    lab.put("one.epub", &epub("One", "urn:1"));
    lab.put("sub/one again.epub", &epub("One", "urn:1"));
    lab.put("broken.epub", b"not a zip");
    assert_eq!(lab.scan().await, found(1, 0, 0, 0));
    let failed = || async {
        let n: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM activity_log WHERE action = 'book.library_failed'").fetch_one(&lab.db).await.unwrap();
        n
    };
    assert_eq!(failed().await, 1);
    // Tried again when the server starts, and logged once.
    assert_eq!(scan(&lab.state, &lab.config, Duration::ZERO, true).await.unwrap(), Scan::default());
    assert_eq!(failed().await, 1);

    // The copy takes over when the first is gone.
    let id = lab.books().await[0].0;
    std::fs::remove_file(lab.dir.join("one.epub")).unwrap();
    assert_eq!(lab.scan().await, found(0, 1, 0, 0));
    assert_eq!(lab.books().await, [(id, "One".to_string(), Some("here".to_string()))]);
    assert_eq!(lab.call(Method::GET, &format!("/api/books/{id}/file"), None).await.0, StatusCode::OK);

    // Other content under the same name is another book.
    lab.put("sub/one again.epub", &epub("Something else", "urn:9"));
    assert_eq!(lab.scan().await, found(1, 0, 0, 1));
    let books = lab.books().await;
    assert_eq!(books[0], (id, "One".to_string(), Some("missing".to_string())));
    assert_eq!((books[1].1.as_str(), books[1].2.as_deref()), ("Something else", Some("here")));

    // A missing book that was deleted is forgotten: its file is new again.
    assert_eq!(lab.call(Method::DELETE, &format!("/api/books/{id}"), None).await.0, StatusCode::NO_CONTENT);
    lab.put("back.epub", &epub("One", "urn:1"));
    assert_eq!(lab.scan().await, found(1, 0, 0, 0));
}

#[tokio::test]
async fn a_book_added_before_the_process_died_is_found_again() {
    let lab = Lab::new().await;
    lab.put("one.epub", &epub("One", "urn:1"));
    lab.scan().await;
    let books = lab.books().await;
    // The book was stored, the row not finished.
    sqlx::query("UPDATE library_files SET book_id = NULL, claimed_at = '2020-01-01T00:00:00.000Z'").execute(&lab.db).await.unwrap();
    lab.scan().await;
    assert_eq!(lab.books().await, books);
    assert_eq!(crate::folder::path_of(&lab.state, books[0].0).await.as_deref(), Some("one.epub"));
}

#[tokio::test]
async fn an_emptied_data_directory_gets_its_links_back() {
    let lab = Lab::new().await;
    lab.put("one.epub", &epub("One", "urn:1"));
    lab.scan().await;
    let id = lab.books().await[0].0;
    // A new disk in front of a bucket: the links are not in the bucket.
    std::fs::remove_dir_all(lab.state.data_dir.join("books")).unwrap();
    assert_eq!(lab.call(Method::GET, &format!("/api/books/{id}/file"), None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(lab.scan().await, Scan::default());
    assert_eq!(lab.call(Method::GET, &format!("/api/books/{id}/file"), None).await.0, StatusCode::OK);
}

#[tokio::test]
async fn the_folder_must_be_apart_from_legejos_own() {
    let lab = Lab::new().await;
    for dir in [lab.state.data_dir.clone(), lab.state.data_dir.join("books"), lab.state.data_dir.parent().unwrap().to_path_buf()] {
        let config = ImportDir { dir, ..lab.config.clone() };
        let err = scan(&lab.state, &config, Duration::ZERO, false).await.unwrap_err().to_string();
        assert!(err.contains("the data directory"), "{err}");
    }
}

#[tokio::test]
async fn another_reader_who_imports_the_book_gets_a_file_of_their_own() {
    let lab = Lab::new().await;
    lab.put("one.epub", &epub("One", "urn:1"));
    lab.scan().await;
    let id = lab.books().await[0].0;
    let shelf: i64 = sqlx::query_scalar("INSERT INTO shelves (owner_id, name, visibility) VALUES ($1, 'Open', 'instance') RETURNING id")
        .bind(lab.carol)
        .fetch_one(&lab.db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO shelf_books (shelf_id, book_id) VALUES ($1, $2)").bind(shelf).bind(id).execute(&lab.db).await.unwrap();
    let (_, dave) = add_user(&lab.db, "dave").await;
    let (status, book) = send(&lab.app, Method::POST, &format!("/api/public/books/{id}/import"), Some(&dave), None).await;
    assert_eq!(status, StatusCode::CREATED, "{book}");
    assert!(book["folder"].is_null());
    let path = crate::books::book_path(&lab.state, book["uuid"].as_str().unwrap(), crate::formats::Format::Epub);
    lab.state.storage.fetch(&path).await;
    assert!(!crate::folder::is_link(&path));
    std::fs::remove_file(lab.dir.join("one.epub")).unwrap();
    let (status, _) = send(&lab.app, Method::GET, &format!("/api/books/{}/file", book["id"]), Some(&dave), None).await;
    assert_eq!(status, StatusCode::OK);
}

/// What cannot be looked at is told of, and the rest is read all the same.
#[tokio::test]
async fn what_is_passed_over_is_reported() {
    use std::os::unix::fs::PermissionsExt;
    let lab = Lab::new().await;
    lab.put("Ada/one.epub", &epub("One", "Ada"));
    lab.put("Shut/two.epub", &epub("Two", "Bo"));
    lab.put("Ada/three.epub", &epub("Three", "Ada"));
    std::fs::create_dir(lab.dir.join("??")).unwrap();
    std::fs::create_dir(lab.dir.join("Empty")).unwrap();
    let (shut, file) = (lab.dir.join("Shut"), lab.dir.join("Ada/three.epub"));
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o000)).unwrap();
    // Root reads it anyway.
    let closed = std::fs::read_dir(&shut).is_err();
    let done = lab.scan().await;
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
    std::fs::remove_dir(lab.dir.join("??")).unwrap();
    if closed {
        assert_eq!(done.added, 1);
        assert_eq!(done.skipped, ["??", "Ada/three.epub", "Shut"].map(String::from).into());
        assert_eq!(lab.scan().await, found(2, 0, 0, 0));
    }
}

/// A share mounted with the wrong character set gives names that are not
/// UTF-8. (macOS has no such names.)
#[cfg(target_os = "linux")]
#[tokio::test]
async fn names_that_are_not_utf8_are_reported() {
    use std::os::unix::ffi::OsStrExt;
    let lab = Lab::new().await;
    lab.put("Ada/one.epub", &epub("One", "Ada"));
    let latin1 = |name: &[u8]| lab.dir.join(std::ffi::OsStr::from_bytes(name));
    std::fs::create_dir(latin1(b"F\xf6rf")).unwrap();
    std::fs::write(latin1(b"F\xf6rf/two.epub"), epub("Two", "Bo")).unwrap();
    std::fs::write(latin1(b"\xe5.epub"), epub("Three", "Bo")).unwrap();
    std::fs::write(latin1(b"\xe5.txt"), "not a book").unwrap();
    let done = lab.scan().await;
    assert_eq!(done.added, 1);
    assert_eq!(done.skipped, ["F\u{fffd}rf".to_string(), "\u{fffd}.epub".to_string()].into());
}

#[test]
fn what_is_passed_over_is_said_once() {
    let set = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<std::collections::HashSet<_>>();
    let warning = skipped_warning(&set(&[]), &set(&["b", "a"])).unwrap();
    assert!(warning.starts_with("passed over 2 of the files and folders, such as \"a\""), "{warning}");
    assert_eq!(skipped_warning(&set(&["a", "b"]), &set(&["a", "b"])), None);
    assert_eq!(skipped_warning(&set(&["a", "b"]), &set(&["a"])), None);
    assert!(skipped_warning(&set(&["a"]), &set(&["a", "b"])).unwrap().contains("\"b\""));
}
