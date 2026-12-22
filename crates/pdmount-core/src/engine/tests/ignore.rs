//! `.pdignore` rules of My Files and of a share (docs/design/07-write-path.md §7.7).

use super::support::*;

#[tokio::test]
async fn pdignore_keeps_new_entries_local() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    {
        let engine = running(&backend, dir.path()).await;
        engine.ensure_listed(ROOT_INO).await.expect("list");
        write_file(&engine, ROOT_INO, ".pdignore", b"*.log\nbuild/\n");
        // The rules are reloaded in the background.
        eventually("the ignore rules", || {
            engine.is_ignored(ROOT_INO, "x.log", false)
        })
        .await;
        write_file(&engine, ROOT_INO, "debug.log", b"noise");
        let build = engine.mkdir(ROOT_INO, b"build", 0o755).expect("mkdir");
        write_file(&engine, build.ino, "out.o", b"object");
        write_file(&engine, ROOT_INO, "keep.log", b"renamed later");
        engine
            .rename(
                ROOT_INO,
                b"keep.log",
                ROOT_INO,
                b"keep.txt",
                RenameMode::Replace,
            )
            .expect("rename to a synced name");
        settle(&engine).await;
        let tree = fake_tree(&backend).await;
        assert!(
            tree.contains_key("/.pdignore"),
            "the rules file itself syncs"
        );
        assert!(tree.contains_key("/keep.txt"));
        assert!(!tree.contains_key("/debug.log"));
        assert!(!tree.contains_key("/build"));
        engine.shutdown().await.expect("shutdown");
    }
    // Local-only content survives a remount and still never uploads.
    let engine = running(&backend, dir.path()).await;
    let log = found(hot(|| engine.lookup(ROOT_INO, b"debug.log")).expect("lookup")).ino;
    assert_eq!(read_file(&engine, log).await, b"noise");
    settle(&engine).await;
    assert!(!fake_tree(&backend).await.contains_key("/debug.log"));
}

/// D124: in a tree on another user's volume, the root's `/.pdignore` is an
/// ordinary file. Its `*` keeps nothing of the member's local-only, its
/// `!*` undoes none of the member's own rules; the file itself syncs.
#[tokio::test]
async fn a_share_tree_takes_no_rules_from_its_root_pdignore() {
    let backend = seeded().await;
    let root = backend.root().await.expect("root").link_id;
    remote_file(&backend, &root, ".pdignore", b"*\n").await;
    // The same rules do apply in a tree of the user's own volume.
    let own_dir = tempfile::tempdir().expect("tempdir");
    let own = running(&backend, own_dir.path()).await;
    own.ensure_listed(ROOT_INO).await.expect("list");
    eventually("the root's rules in an own tree", || {
        own.is_ignored(ROOT_INO, "a.txt", false)
    })
    .await;
    own.shutdown().await.expect("shutdown");

    let dir = tempfile::tempdir().expect("tempdir");
    let engine = share_engine(&backend, dir.path(), config(), b"*.env\n").await;
    engine.start_background();
    engine.ensure_listed(ROOT_INO).await.expect("list");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(
        !engine.is_ignored(ROOT_INO, "a.txt", false),
        "the share's `*`"
    );
    assert!(engine.is_ignored(ROOT_INO, "x.env", false), "the own rule");
    write_file(&engine, ROOT_INO, "a.txt", b"shared");
    let env = write_file(&engine, ROOT_INO, "x.env", b"secret");
    assert!(engine.tree.read().get(env).expect("x.env").local_only);
    // Another member turns the share's rules into `!*`.
    engine.unlink(ROOT_INO, b".pdignore").expect("unlink");
    write_file(&engine, ROOT_INO, ".pdignore", b"!*\n");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(
        engine.is_ignored(ROOT_INO, "y.env", false),
        "`!*` undoes nothing"
    );
    write_file(&engine, ROOT_INO, "y.env", b"secret too");
    settle(&engine).await;
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/a.txt"].content, b"shared");
    assert_eq!(tree["/.pdignore"].content, b"!*\n", "the rules file syncs");
    assert!(!tree.contains_key("/x.env"));
    assert!(!tree.contains_key("/y.env"));
    engine.shutdown().await.expect("shutdown");
}

/// D151 review round 4: a rename that reclassifies a nested tree walks it
/// once, from its topmost folder, into and out of a local-only folder;
/// each node is handed over once.
#[tokio::test]
async fn a_nested_tree_renamed_into_and_out_of_a_local_only_folder_is_walked_once() {
    use crate::engine::ignore::{moved_into_local_only, moved_out_of_local_only, topmost};
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    engine.journal.hold_all("held by the test");
    write_file(&engine, ROOT_INO, ".pdignore", b"build/\n");
    eventually("the ignore rules", || {
        engine.is_ignored(ROOT_INO, "build", true)
    })
    .await;
    let src = engine.mkdir(ROOT_INO, b"src", 0o755).expect("mkdir").ino;
    let a = engine.mkdir(src, b"a", 0o755).expect("mkdir").ino;
    let b = engine.mkdir(a, b"b", 0o755).expect("mkdir").ino;
    let file = write_file(&engine, b, "f.txt", b"deep");
    engine
        .rename(ROOT_INO, b"src", ROOT_INO, b"build", RenameMode::Replace)
        .expect("rename in");
    let folders = [src, a, b];
    {
        let tree = engine.tree.read();
        assert!(
            folders
                .iter()
                .all(|&ino| tree.get(ino).expect("node").local_only)
        );
        assert_eq!(topmost(&tree, &folders), [src]);
        let mut reclassified = folders.to_vec();
        reclassified.push(file);
        let mut want = vec![src, a, b, file];
        want.sort_unstable();
        assert_eq!(
            moved_into_local_only(&tree, src, false, &reclassified),
            want
        );
    }
    engine
        .rename(ROOT_INO, b"build", ROOT_INO, b"src", RenameMode::Replace)
        .expect("rename out");
    {
        let tree = engine.tree.read();
        assert!(
            folders
                .iter()
                .all(|&ino| !tree.get(ino).expect("node").local_only)
        );
        assert_eq!(topmost(&tree, &folders), [src]);
        let pending = moved_out_of_local_only(&tree, src, true, &folders);
        assert!(pending.contains(&file), "{pending:?}");
    }
    engine.shutdown().await.expect("shutdown");
}
