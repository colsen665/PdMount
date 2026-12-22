//! Attributes kept locally and the links of an unlinked open file.

use super::support::*;

#[tokio::test]
async fn atime_is_kept_locally_and_survives_a_remount() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let atime = UNIX_EPOCH + Duration::from_secs(1_900_000_000);
    let mtime = UNIX_EPOCH + Duration::from_secs(1_950_000_000);
    let ino = {
        let (engine, _inval) = open(&backend, dir.path()).await;
        engine.ensure_listed(ROOT_INO).await.expect("list");
        let ino = write_file(&engine, ROOT_INO, "times", b"t");
        let attr = engine.getattr(ino).expect("attr");
        assert_eq!(attr.atime, attr.mtime, "an unset atime follows mtime");
        let change = SetAttr {
            atime: Some(atime),
            mtime: Some(mtime),
            ..SetAttr::default()
        };
        let attr = engine.setattr(ino, &change).expect("utimensat");
        assert_eq!((attr.atime, attr.mtime), (atime, mtime));
        engine.shutdown().await.expect("shutdown");
        ino
    };
    let (engine, _inval) = open(&backend, dir.path()).await;
    let attr = engine.getattr(ino).expect("attr");
    assert_eq!((attr.atime, attr.mtime), (atime, mtime));
}

#[tokio::test]
async fn an_unlinked_open_file_has_no_links() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let ino = write_file(&engine, ROOT_INO, "gone", b"x");
    let (handle, _) = engine.open_file(ino, READ).expect("open");
    assert_eq!(engine.getattr(ino).expect("attr").nlink, 1);
    engine.unlink(ROOT_INO, b"gone").expect("unlink");
    assert_eq!(engine.getattr(ino).expect("fstat").nlink, 0);
    engine.release_file(handle);
}
