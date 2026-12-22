use super::*;

fn root_state() -> RemoteState {
    RemoteState {
        link: LinkId::new("root"),
        parent_link: None,
        name: String::new(),
        rev: None,
        size: 0,
        mtime: UNIX_EPOCH,
        mode: None,
        sha1: None,
        name_hash: None,
        unverified: None,
        key_material: None,
    }
}

fn remote_in(parent: &str, link: &str, name: &str, kind: NodeKind, size: u64) -> RemoteNode {
    RemoteNode {
        link_id: LinkId::new(link),
        parent_link_id: Some(LinkId::new(parent)),
        name: name.into(),
        kind,
        active_revision: (kind == NodeKind::File).then(|| RevisionId::new(format!("{link}-r1"))),
        size: Some(size),
        mtime: Some(UNIX_EPOCH + Duration::from_secs(1000)),
        mode: None,
        sha1: None,
        name_hash: None,
        trashed: false,
        unverified: None,
        key_material: None,
    }
}

fn remote(link: &str, name: &str, kind: NodeKind, size: u64) -> RemoteNode {
    remote_in("root", link, name, kind, size)
}

fn inos(range: std::ops::Range<Ino>) -> Vec<Ino> {
    range.rev().collect()
}

fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(5000)
}

#[test]
fn first_listing_creates_children_without_invalidations() {
    let mut tree = Tree::with_root(root_state());
    let listing = [
        remote("a", "a.txt", NodeKind::File, 3),
        remote("d", "dir", NodeKind::Folder, 0),
    ];
    let changes = tree
        .apply_listing(ROOT_INO, &listing, &mut inos(2..4))
        .expect("apply");
    assert!(changes.changed.contains(&2) && changes.changed.contains(&3));
    assert!(changes.invalidations.is_empty());
    assert_eq!(
        tree.lookup(ROOT_INO, "a.txt").expect("lookup"),
        Lookup::Found(tree.get(2).expect("a").attr())
    );
    assert_eq!(
        tree.lookup(ROOT_INO, "missing").expect("lookup"),
        Lookup::Negative
    );
    assert!(matches!(
        tree.lookup(3, "x"),
        Err(CoreError::NeedsListing(3))
    ));
}

#[test]
fn relisting_reports_renames_updates_and_removals() {
    let mut tree = Tree::with_root(root_state());
    let first = [
        remote("a", "a.txt", NodeKind::File, 3),
        remote("b", "b.txt", NodeKind::File, 3),
    ];
    tree.apply_listing(ROOT_INO, &first, &mut inos(2..4))
        .expect("apply");
    let mut renamed = remote("a", "renamed.txt", NodeKind::File, 5);
    renamed.active_revision = Some(RevisionId::new("a-r2"));
    let changes = tree
        .apply_listing(ROOT_INO, &[renamed], &mut Vec::new())
        .expect("apply");
    assert_eq!(
        changes.invalidations,
        [
            Invalidation::Entry {
                parent: ROOT_INO,
                name: "a.txt".into()
            },
            Invalidation::Delete {
                parent: ROOT_INO,
                child: 3,
                name: "b.txt".into()
            },
            Invalidation::Entry {
                parent: ROOT_INO,
                name: "renamed.txt".into()
            },
            Invalidation::Inode { ino: ROOT_INO },
            // New content and size.
            Invalidation::Inode { ino: 2 },
        ]
    );
    assert_eq!(changes.removed, vec![3]);
    // The inode number survives the rename.
    assert!(
        matches!(tree.lookup(ROOT_INO, "renamed.txt"), Ok(Lookup::Found(attr)) if attr.ino == 2 && attr.size == 5)
    );
}

#[test]
fn a_move_between_listed_directories_keeps_the_inode() {
    let mut tree = Tree::with_root(root_state());
    tree.apply_listing(
        ROOT_INO,
        &[
            remote("d1", "d1", NodeKind::Folder, 0),
            remote("d2", "d2", NodeKind::Folder, 0),
        ],
        &mut inos(2..4),
    )
    .expect("root");
    tree.apply_listing(
        2,
        &[remote_in("d1", "f", "f", NodeKind::File, 1)],
        &mut inos(4..5),
    )
    .expect("d1");
    tree.apply_listing(3, &[], &mut Vec::new()).expect("d2");
    let changes = tree
        .apply_listing(
            3,
            &[remote_in("d2", "f", "f", NodeKind::File, 1)],
            &mut Vec::new(),
        )
        .expect("move");
    // Both directories' cached pages go too.
    assert_eq!(
        changes.invalidations,
        [
            Invalidation::Entry {
                parent: 2,
                name: "f".into()
            },
            Invalidation::Inode { ino: 2 },
            Invalidation::Entry {
                parent: 3,
                name: "f".into()
            },
            Invalidation::Inode { ino: 3 },
        ]
    );
    assert_eq!(tree.lookup(2, "f").expect("old"), Lookup::Negative);
    assert!(matches!(tree.lookup(3, "f"), Ok(Lookup::Found(attr)) if attr.ino == 4));
}

#[test]
fn removed_nodes_with_kernel_references_live_until_forgotten() {
    let mut tree = Tree::with_root(root_state());
    tree.apply_listing(
        ROOT_INO,
        &[remote("a", "a", NodeKind::File, 1)],
        &mut inos(2..3),
    )
    .expect("apply");
    tree.lookup(ROOT_INO, "a").expect("lookup");
    tree.apply_listing(ROOT_INO, &[], &mut Vec::new())
        .expect("apply");
    assert!(tree.get(2).is_some_and(|node| !node.attached));
    assert!(tree.forget(2, 1));
}

#[test]
fn unrepresentable_and_duplicate_names_are_skipped() {
    let mut tree = Tree::with_root(root_state());
    let listing = [
        remote("a", "ok", NodeKind::File, 1),
        remote("b", "ok", NodeKind::File, 1),
        remote("c", "..", NodeKind::File, 1),
        remote("d", &"x".repeat(256), NodeKind::File, 1),
    ];
    tree.apply_listing(ROOT_INO, &listing, &mut inos(2..6))
        .expect("apply");
    assert_eq!(tree.get(ROOT_INO).expect("root").children.len(), 1);
}

#[test]
fn missing_inode_numbers_are_requested_without_changes() {
    let mut tree = Tree::with_root(root_state());
    let listing = [
        remote("a", "a", NodeKind::File, 1),
        remote("b", "b", NodeKind::File, 1),
    ];
    assert_eq!(
        tree.apply_listing(ROOT_INO, &listing, &mut inos(2..3)),
        Err(ApplyError::NeedInos(1))
    );
    assert!(!tree.get(ROOT_INO).expect("root").listed);
}

#[test]
fn rows_round_trip_with_local_nodes_and_tombstones() {
    let mut tree = Tree::with_root(root_state());
    tree.apply_listing(
        ROOT_INO,
        &[
            remote("d", "d", NodeKind::Folder, 0),
            remote("f", "f", NodeKind::File, 1),
        ],
        &mut inos(2..4),
    )
    .expect("apply");
    tree.create(ROOT_INO, "new", NodeKind::File, 0o600, now(), 10)
        .expect("create");
    tree.remove_entry(ROOT_INO, "f", false, now())
        .expect("unlink");
    let mut rows: Vec<NodeRow> = tree.inos().filter_map(|ino| tree.row(ino)).collect();
    rows.push(NodeRow {
        ino: 9,
        kind: NodeKind::File,
        parent: Some(2), // d is not listed, so this row is stale
        name: Some("stale".into()),
        size: 0,
        mtime: UNIX_EPOCH,
        ctime: UNIX_EPOCH,
        atime: None,
        mode: 0o644,
        listed: false,
        local_only: false,
        deleted: false,
        gens: Gens::default(),
        deferred_error: None,
        remote_newer: false,
        remote: None,
        kept_content: None,
    });
    let (mut loaded, stale) = Tree::from_rows(rows);
    assert_eq!(stale, vec![9]);
    assert!(matches!(loaded.lookup(ROOT_INO, "d"), Ok(Lookup::Found(attr)) if attr.ino == 2));
    let new = loaded.get(10).expect("local node");
    assert!(new.remote.is_none() && new.attached && new.mode == 0o600);
    let tombstone = loaded.get(3).expect("tombstone");
    assert!(tombstone.deleted && !tombstone.attached);
    assert_eq!(loaded.by_link(&LinkId::new("f")), Some(3));
    assert_eq!(
        loaded.lookup(ROOT_INO, "f").expect("lookup"),
        Lookup::Negative
    );
}

#[test]
fn listings_keep_local_changes() {
    let mut tree = Tree::with_root(root_state());
    tree.apply_listing(
        ROOT_INO,
        &[
            remote("a", "a", NodeKind::File, 1),
            remote("b", "b", NodeKind::File, 1),
        ],
        &mut inos(2..4),
    )
    .expect("apply");
    tree.create(ROOT_INO, "new", NodeKind::File, 0o644, now(), 10)
        .expect("create");
    tree.rename(ROOT_INO, "a", ROOT_INO, "a2", RenameMode::Replace, now())
        .expect("rename");
    tree.remove_entry(ROOT_INO, "b", false, now())
        .expect("unlink");
    // The server still has a and b under their old names.
    tree.apply_listing(
        ROOT_INO,
        &[
            remote("a", "a", NodeKind::File, 1),
            remote("b", "b", NodeKind::File, 1),
        ],
        &mut Vec::new(),
    )
    .expect("relist");
    let root = tree.get(ROOT_INO).expect("root");
    let names: Vec<&str> = root.children.keys().map(String::as_str).collect();
    assert_eq!(names, ["a2", "new"]);
    assert!(tree.placement_pending(2));
    assert!(tree.get(3).expect("b").deleted);
}

#[test]
fn a_remote_removal_keeps_locally_changed_subtrees() {
    let mut tree = Tree::with_root(root_state());
    tree.apply_listing(
        ROOT_INO,
        &[remote("d", "d", NodeKind::Folder, 0)],
        &mut inos(2..3),
    )
    .expect("root");
    tree.apply_listing(2, &[], &mut Vec::new()).expect("d");
    tree.create(2, "pending", NodeKind::File, 0o644, now(), 10)
        .expect("create");
    let changes = tree
        .apply_listing(ROOT_INO, &[], &mut Vec::new())
        .expect("relist");
    // Kept as it is until the engine has looked at the server.
    assert_eq!(changes.vanished, [2]);
    assert!(tree.get(2).expect("d").remote.is_some());
    let resurrected = tree.resurrect_minimal(2);
    let d = tree.get(2).expect("d");
    assert!(d.attached && d.remote.is_none(), "kept for re-creation");
    assert_eq!(resurrected.kept, [2, 10]);
    assert_eq!(tree.child(2, "pending").expect("child"), Some(10));
    tree.check_invariants().expect("consistent");
}

#[test]
fn rename_follows_posix_rules() {
    let mut tree = Tree::with_root(root_state());
    tree.apply_listing(
        ROOT_INO,
        &[
            remote("d", "d", NodeKind::Folder, 0),
            remote("e", "e", NodeKind::Folder, 0),
            remote("f", "f", NodeKind::File, 1),
            remote("g", "g", NodeKind::File, 1),
        ],
        &mut inos(2..6),
    )
    .expect("apply");
    tree.apply_listing(2, &[], &mut Vec::new()).expect("d");
    tree.apply_listing(3, &[], &mut Vec::new()).expect("e");
    let rename = |tree: &mut Tree, from: &str, to: &str, mode| {
        tree.rename(ROOT_INO, from, ROOT_INO, to, mode, now())
    };
    assert!(matches!(
        rename(&mut tree, "f", "g", RenameMode::NoReplace),
        Err(CoreError::Exists)
    ));
    assert!(matches!(
        rename(&mut tree, "f", "d", RenameMode::Replace),
        Err(CoreError::IsADirectory)
    ));
    assert!(matches!(
        rename(&mut tree, "d", "f", RenameMode::Replace),
        Err(CoreError::NotADirectory)
    ));
    assert!(matches!(
        tree.rename(ROOT_INO, "d", 2, "x", RenameMode::Replace, now()),
        Err(CoreError::InvalidArgument)
    ));
    let same = rename(&mut tree, "f", "f", RenameMode::Replace).expect("same");
    assert_eq!(same.replaced, None);
    let over = rename(&mut tree, "f", "g", RenameMode::Replace).expect("over");
    assert_eq!(over.replaced, Some(5));
    assert!(tree.get(5).expect("g").deleted);
    let dir_over = rename(&mut tree, "d", "e", RenameMode::Replace).expect("dir over empty dir");
    assert_eq!(dir_over.replaced, Some(3));
    tree.create(3, "x", NodeKind::File, 0o644, now(), 10)
        .expect_err("e is detached");
}

#[test]
fn rmdir_needs_an_empty_listed_directory() {
    let mut tree = Tree::with_root(root_state());
    tree.apply_listing(
        ROOT_INO,
        &[remote("d", "d", NodeKind::Folder, 0)],
        &mut inos(2..3),
    )
    .expect("apply");
    assert!(matches!(
        tree.remove_entry(ROOT_INO, "d", true, now()),
        Err(CoreError::NeedsListing(2))
    ));
    tree.apply_listing(2, &[], &mut Vec::new()).expect("d");
    tree.create(2, "x", NodeKind::Folder, 0o755, now(), 10)
        .expect("mkdir");
    assert!(matches!(
        tree.remove_entry(ROOT_INO, "d", true, now()),
        Err(CoreError::NotEmpty)
    ));
    tree.remove_entry(2, "x", true, now()).expect("rmdir x");
    assert!(!tree.is_droppable(10), "x still has its lookup");
    tree.remove_entry(ROOT_INO, "d", true, now())
        .expect("rmdir d");
}

#[test]
fn name_validation() {
    assert!(validate_name(b"ok").is_ok());
    assert!(matches!(
        validate_name(&[0xff]),
        Err(CoreError::InvalidName)
    ));
    assert!(matches!(
        validate_name(&[b'x'; 256]),
        Err(CoreError::NameTooLong)
    ));
    assert!(validate_name(b"..").is_err());
}

#[test]
fn time_conversion_round_trips() {
    let time = UNIX_EPOCH + Duration::from_nanos(1_700_000_000_123_456_789);
    assert_eq!(ns_to_system_time(system_time_to_ns(time)), time);
    let before = UNIX_EPOCH - Duration::from_secs(5);
    assert_eq!(ns_to_system_time(system_time_to_ns(before)), before);
}

// ---- conflict resolution primitives ----

fn listed_tree(children: &[RemoteNode], first_ino: Ino) -> Tree {
    let mut tree = Tree::with_root(root_state());
    let last = first_ino + children.len() as Ino;
    tree.apply_listing(ROOT_INO, children, &mut inos(first_ino..last))
        .expect("apply");
    tree
}

fn make_dirty(tree: &mut Tree, ino: Ino) {
    let node = tree.get_mut(ino).expect("node");
    node.content = Content::Staged;
    node.gens.content = 1;
}

fn server_state(link: &str, parent: &str, name: &str) -> RemoteState {
    let mut node = remote_in(parent, link, name, NodeKind::File, 7);
    node.active_revision = Some(RevisionId::new(format!("{link}-r2")));
    RemoteState::from_remote(&node)
}

fn copy_name(name: &str, attempt: u32) -> String {
    crate::conflicts::conflict_name(name, "pdmount", UNIX_EPOCH, attempt)
}

#[test]
fn split_moves_the_local_inode_to_the_conflict_name_and_inserts_the_server_version() {
    let mut tree = listed_tree(&[remote("a", "a.txt", NodeKind::File, 1)], 2);
    make_dirty(&mut tree, 2);
    tree.get_mut(2).expect("a").remote_newer = true;
    let copy = copy_name("a.txt", 1);

    let (changes, note) = tree
        .split_conflict(2, server_state("a", "root", "a.txt"), 10, now())
        .expect("split");

    assert_eq!(changes.changed, [2, ROOT_INO, 10]);
    assert_eq!(
        changes.invalidations,
        [
            Invalidation::Entry {
                parent: ROOT_INO,
                name: "a.txt".into()
            },
            Invalidation::Entry {
                parent: ROOT_INO,
                name: copy.clone()
            },
            Invalidation::Inode { ino: ROOT_INO },
        ]
    );
    assert_eq!(note.kind, ConflictKind::EditEdit);
    assert_eq!((note.ino, note.other_ino), (2, Some(10)));
    assert_eq!(note.link, Some(LinkId::new("a")));
    assert_eq!(note.orig_name, "a.txt");
    assert_eq!(note.conflict_name.as_deref(), Some(copy.as_str()));
    assert_eq!(note.local_rev, Some(RevisionId::new("a-r1")));
    assert_eq!(note.remote_rev, Some(RevisionId::new("a-r2")));

    let x = tree.get(2).expect("x");
    assert_eq!((x.name.as_str(), x.parent), (copy.as_str(), ROOT_INO));
    assert!(x.remote.is_none() && !x.remote_newer && x.content_pending());
    assert_eq!(x.ctime, now());
    let y = tree.get(10).expect("y");
    assert_eq!(y.name, "a.txt");
    assert_eq!(
        y.content,
        Content::Remote {
            link: LinkId::new("a"),
            rev: Some(RevisionId::new("a-r2"))
        }
    );
    assert_eq!(y.size, 7);
    assert_eq!(tree.by_link(&LinkId::new("a")), Some(10));
    let root = tree.get(ROOT_INO).expect("root");
    assert_eq!(root.children.get("a.txt"), Some(&10));
    assert_eq!(root.children.get(&copy), Some(&2));
    assert_eq!(root.mtime, now());
    tree.check_invariants().expect("invariants");
}

#[test]
fn split_skips_the_server_version_when_its_folder_is_not_listed() {
    let mut tree = listed_tree(
        &[
            remote("u", "u", NodeKind::Folder, 0),
            remote("a", "a.txt", NodeKind::File, 1),
        ],
        2,
    );
    make_dirty(&mut tree, 3);
    let copy = copy_name("a.txt", 1);

    let (changes, note) = tree
        .split_conflict(3, server_state("a", "u", "a.txt"), 10, now())
        .expect("split");

    assert_eq!(changes.changed, [3, ROOT_INO]);
    assert_eq!(changes.invalidations.len(), 3);
    assert_eq!(note.other_ino, None);
    assert!(tree.get(10).is_none());
    assert_eq!(tree.by_link(&LinkId::new("a")), None);
    assert_eq!(tree.child(ROOT_INO, &copy).expect("child"), Some(3));
    tree.check_invariants().expect("invariants");

    // Not an attached file bound to the server's link: nothing happens.
    assert!(
        tree.split_conflict(2, server_state("a", "root", "u"), 11, now())
            .is_none()
    );
    assert!(
        tree.split_conflict(3, server_state("other", "root", "a.txt"), 11, now())
            .is_none()
    );
    tree.check_invariants().expect("invariants");
}

#[test]
fn resurrection_keeps_only_pending_items_and_their_folders() {
    let mut tree = listed_tree(&[remote("d", "d", NodeKind::Folder, 0)], 2);
    tree.apply_listing(
        2,
        &[
            remote_in("d", "clean", "clean", NodeKind::File, 1),
            remote_in("d", "sub", "sub", NodeKind::Folder, 0),
            remote_in("d", "p", "p", NodeKind::File, 1),
            remote_in("d", "sub2", "sub2", NodeKind::Folder, 0),
        ],
        &mut inos(3..7),
    )
    .expect("d");
    // 3 clean, 4 sub, 5 p, 6 sub2
    tree.apply_listing(
        4,
        &[
            remote_in("sub", "q", "q", NodeKind::File, 1),
            remote_in("sub", "r", "r", NodeKind::File, 1),
        ],
        &mut inos(7..9),
    )
    .expect("sub");
    tree.apply_listing(
        6,
        &[remote_in("sub2", "s", "s", NodeKind::File, 1)],
        &mut inos(9..10),
    )
    .expect("sub2");
    make_dirty(&mut tree, 5);
    // 7 (q) has only a metadata change and still reads from its revision.
    tree.get_mut(7).expect("q").gens.meta = 1;
    tree.get_mut(7).expect("q").remote_newer = true;

    let out = tree.resurrect_minimal(2);

    assert_eq!(out.kept, [2, 4, 7, 5]);
    assert!(out.removed_renamed.is_empty());
    for ino in &out.kept {
        let node = tree.get(*ino).expect("kept");
        assert!(node.remote.is_none() && node.attached && !node.remote_newer);
    }
    assert_eq!(
        tree.get(7).expect("q").gens.content,
        1,
        "staged from the old revision"
    );
    assert_eq!(tree.get(5).expect("p").gens.content, 1);
    let d = tree.get(2).expect("d");
    assert_eq!(d.children.keys().collect::<Vec<_>>(), ["p", "sub"]);
    assert_eq!(
        tree.get(4)
            .expect("sub")
            .children
            .keys()
            .collect::<Vec<_>>(),
        ["q"]
    );
    let mut removed = out.changes.removed.clone();
    removed.sort_unstable();
    assert_eq!(removed, [3, 6, 8, 9]);
    assert!(tree.get(3).is_none() && tree.get(9).is_none());
    // Only the tops of removed subtrees: s goes with sub2.
    let delete = |parent, child, name: &str| Invalidation::Delete {
        parent,
        child,
        name: name.into(),
    };
    assert_eq!(
        out.changes.invalidations,
        [
            delete(2, 6, "sub2"),
            delete(2, 3, "clean"),
            Invalidation::Inode { ino: 2 },
            delete(4, 8, "r"),
            Invalidation::Inode { ino: 4 },
        ]
    );
    assert_eq!(tree.by_link(&LinkId::new("d")), None);
    assert_eq!(tree.by_link(&LinkId::new("clean")), None);
    tree.check_invariants().expect("invariants");
}

#[test]
fn a_clean_renamed_node_under_a_removed_folder_is_removed() {
    let mut tree = listed_tree(&[remote("d", "d", NodeKind::Folder, 0)], 2);
    tree.apply_listing(
        2,
        &[
            remote_in("d", "f", "f", NodeKind::File, 1),
            remote_in("d", "g", "g", NodeKind::File, 1),
        ],
        &mut inos(3..5),
    )
    .expect("d");
    tree.rename(2, "f", 2, "f2", RenameMode::Replace, now())
        .expect("rename");
    assert!(tree.placement_pending(3));

    let out = tree.resurrect_minimal(2);

    assert!(out.kept.is_empty());
    assert_eq!(out.removed_renamed, [3]);
    assert_eq!(
        out.changes.invalidations,
        [
            Invalidation::Delete {
                parent: ROOT_INO,
                child: 2,
                name: "d".into()
            },
            Invalidation::Inode { ino: ROOT_INO },
        ]
    );
    assert!(tree.get(ROOT_INO).expect("root").children.is_empty());
    assert!(tree.get(2).is_none() && tree.get(3).is_none());
    tree.check_invariants().expect("invariants");
}

#[test]
fn a_node_renamed_into_a_removed_folder_goes_home_without_touching_the_folder() {
    let mut tree = listed_tree(
        &[
            remote("d", "d", NodeKind::Folder, 0),
            remote("f", "f", NodeKind::File, 1),
        ],
        2,
    );
    tree.apply_listing(2, &[], &mut Vec::new()).expect("d");
    tree.rename(ROOT_INO, "f", 2, "f", RenameMode::NoReplace, now())
        .expect("move f");

    let out = tree.resurrect_minimal(2);

    assert!(out.kept.is_empty());
    assert_eq!(tree.path(3).as_deref(), Some("/f"));
    // The entry f left in d goes with d.
    assert_eq!(
        out.changes.invalidations,
        [
            Invalidation::Entry {
                parent: ROOT_INO,
                name: "f".into()
            },
            Invalidation::Delete {
                parent: ROOT_INO,
                child: 2,
                name: "d".into()
            },
            Invalidation::Inode { ino: ROOT_INO },
        ]
    );
    tree.check_invariants().expect("invariants");
}

#[test]
fn unbinding_a_tombstone_frees_its_link() {
    let mut tree = listed_tree(&[remote("f", "f", NodeKind::File, 1)], 2);
    assert!(tree.unbind_tombstone(2).is_none(), "not a tombstone");
    tree.remove_entry(ROOT_INO, "f", false, now())
        .expect("unlink");
    assert_eq!(tree.by_link(&LinkId::new("f")), Some(2));

    let changes = tree.unbind_tombstone(2).expect("unbind");

    assert_eq!(changes.removed, [2]);
    assert_eq!(tree.by_link(&LinkId::new("f")), None);
    assert!(tree.get(2).is_none(), "dropped: nothing holds it");
    tree.check_invariants().expect("invariants");

    // A kernel reference keeps the detached node, without its link.
    let mut tree = listed_tree(&[remote("f", "f", NodeKind::File, 1)], 2);
    tree.add_lookup(2);
    tree.remove_entry(ROOT_INO, "f", false, now())
        .expect("unlink");
    tree.unbind_tombstone(2).expect("unbind");
    let node = tree.get(2).expect("kept for the kernel");
    assert!(!node.deleted && !node.attached && node.remote.is_none());
    assert_eq!(tree.by_link(&LinkId::new("f")), None);
    tree.check_invariants().expect("invariants");
}

#[test]
fn adopting_the_remote_placement_refuses_cycles_and_taken_names() {
    let mut tree = listed_tree(
        &[
            remote("d", "d", NodeKind::Folder, 0),
            remote("f", "f", NodeKind::File, 1),
        ],
        2,
    );
    tree.apply_listing(2, &[], &mut Vec::new()).expect("d");
    // 2 = d, 3 = f. Moved locally into d under another name.
    tree.rename(ROOT_INO, "f", 2, "f2", RenameMode::Replace, now())
        .expect("rename");
    // Another node took f's name at the root.
    tree.create(ROOT_INO, "f", NodeKind::File, 0o644, now(), 10)
        .expect("create");
    assert!(tree.adopt_remote_placement(3).is_none(), "name taken");
    assert_eq!(tree.path(3).as_deref(), Some("/d/f2"));
    tree.remove_entry(ROOT_INO, "f", false, now())
        .expect("unlink");

    let changes = tree.adopt_remote_placement(3).expect("adopt");

    assert_eq!(changes.changed, [3]);
    assert_eq!(
        changes.invalidations,
        [
            Invalidation::Entry {
                parent: 2,
                name: "f2".into()
            },
            Invalidation::Inode { ino: 2 },
            Invalidation::Entry {
                parent: ROOT_INO,
                name: "f".into()
            },
            Invalidation::Inode { ino: ROOT_INO },
        ]
    );
    assert_eq!(tree.path(3).as_deref(), Some("/f"));
    assert!(!tree.placement_pending(3));
    assert_eq!(
        tree.adopt_remote_placement(3),
        Some(Changes::default()),
        "already there"
    );
    tree.check_invariants().expect("invariants");

    // d moved into its own remote child's place: refused as a cycle.
    let mut tree = listed_tree(
        &[
            remote("a", "a", NodeKind::Folder, 0),
            remote("b", "b", NodeKind::Folder, 0),
        ],
        2,
    );
    tree.apply_listing(3, &[], &mut Vec::new()).expect("b");
    tree.apply_listing(2, &[], &mut Vec::new()).expect("a");
    tree.rename(ROOT_INO, "b", 2, "b", RenameMode::Replace, now())
        .expect("b under a");
    let mut state = tree.get(2).expect("a").remote.clone().expect("remote");
    state.parent_link = Some(LinkId::new("b"));
    tree.set_remote(2, Some(state));
    assert!(tree.adopt_remote_placement(2).is_none(), "cycle");
    // A directory that is not listed is refused too.
    let mut tree = listed_tree(
        &[
            remote("u", "u", NodeKind::Folder, 0),
            remote("f", "f", NodeKind::File, 1),
        ],
        2,
    );
    let mut state = tree.get(3).expect("f").remote.clone().expect("remote");
    state.parent_link = Some(LinkId::new("u"));
    tree.set_remote(3, Some(state));
    assert!(tree.adopt_remote_placement(3).is_none(), "not listed");
    tree.check_invariants().expect("invariants");
}

#[test]
fn a_local_only_occupant_yields_to_a_new_remote_node() {
    let mut tree = listed_tree(&[], 2);
    tree.create(ROOT_INO, "scratch.txt", NodeKind::File, 0o644, now(), 7)
        .expect("create");
    tree.get_mut(7).expect("scratch").local_only = true;
    let changes = tree
        .apply_listing(
            ROOT_INO,
            &[remote("s", "scratch.txt", NodeKind::File, 4)],
            &mut vec![8],
        )
        .expect("apply");
    assert_eq!(tree.child(ROOT_INO, "scratch.txt").expect("child"), Some(8));
    let yielded = tree.get(7).expect("scratch").name.clone();
    assert_eq!(yielded, copy_name("scratch.txt", 1));
    assert_eq!(tree.child(ROOT_INO, &yielded).expect("child"), Some(7));
    assert!(changes.clashes.is_empty());
    assert_eq!(changes.notes.len(), 1);
    assert_eq!(changes.notes[0].kind, ConflictKind::NameTaken);
    assert_eq!(
        (changes.notes[0].ino, changes.notes[0].other_ino),
        (7, Some(8))
    );
    tree.check_invariants().expect("consistent");
}

#[test]
fn a_pending_node_renamed_remotely_onto_a_used_name_becomes_a_new_local_node() {
    let mut tree = listed_tree(
        &[
            remote("a", "a.txt", NodeKind::File, 1),
            remote("c", "c.txt", NodeKind::File, 1),
        ],
        2,
    );
    make_dirty(&mut tree, 2);
    tree.create(ROOT_INO, "b.txt", NodeKind::File, 0o644, now(), 9)
        .expect("create");
    // Another device renamed a.txt to b.txt.
    let changes = tree
        .apply_listing(
            ROOT_INO,
            &[
                remote("a", "b.txt", NodeKind::File, 1),
                remote("c", "c.txt", NodeKind::File, 1),
            ],
            &mut Vec::new(),
        )
        .expect("apply");
    assert_eq!(changes.clashes, [9]);
    let a = tree.get(2).expect("a");
    assert!(a.remote.is_none(), "uploaded again as a new file");
    assert_eq!(a.name, "a.txt");
    assert_eq!(tree.child(ROOT_INO, "b.txt").expect("child"), Some(9));
    assert_eq!(tree.child(ROOT_INO, "a.txt").expect("child"), Some(2));
    assert_eq!(changes.notes[0].kind, ConflictKind::NameTaken);
    assert_eq!(changes.invalidations, [], "every name holds what it held");
    tree.check_invariants().expect("consistent");
}

#[test]
fn a_folder_renamed_remotely_onto_a_used_name_keeps_only_its_pending_items() {
    let mut tree = listed_tree(
        &[
            remote("d", "d", NodeKind::Folder, 0),
            remote("m", "m", NodeKind::File, 1),
        ],
        2,
    );
    tree.apply_listing(
        2,
        &[remote_in("d", "b", "b", NodeKind::File, 1)],
        &mut inos(4..5),
    )
    .expect("d");
    // 2 d, 3 m (moved into d here), 4 d/b (renamed to b2 here), 9 d/new,
    // 10 a
    tree.rename(ROOT_INO, "m", 2, "m", RenameMode::NoReplace, now())
        .expect("move m");
    tree.rename(2, "b", 2, "b2", RenameMode::NoReplace, now())
        .expect("rename b");
    tree.create(2, "new", NodeKind::File, 0o644, now(), 9)
        .expect("create");
    tree.create(ROOT_INO, "a", NodeKind::File, 0o644, now(), 10)
        .expect("create");
    // Another device renamed d to a.
    let changes = tree
        .apply_listing(
            ROOT_INO,
            &[
                remote("d", "a", NodeKind::Folder, 0),
                remote("m", "m", NodeKind::File, 1),
            ],
            &mut Vec::new(),
        )
        .expect("apply");

    assert_eq!(changes.clashes, [10]);
    let notes: Vec<_> = changes.notes.iter().map(|n| (n.kind, n.ino)).collect();
    assert_eq!(
        notes,
        [
            (ConflictKind::RenameRename, 4),
            (ConflictKind::NameTaken, 2)
        ],
        "the rename inside d lost"
    );
    let d = tree.get(2).expect("d");
    assert!(d.remote.is_none(), "created again");
    assert_eq!(d.children.keys().collect::<Vec<_>>(), ["m", "new"]);
    assert_eq!(tree.by_link(&LinkId::new("d")), None);
    // The child is still in the remote folder and comes back with it.
    assert_eq!(changes.removed, [4]);
    assert_eq!(
        changes.invalidations,
        [
            Invalidation::Delete {
                parent: 2,
                child: 4,
                name: "b2".into()
            },
            Invalidation::Inode { ino: 2 },
        ],
        "d keeps its name; only the lost rename's entry changes"
    );
    assert_eq!(tree.by_link(&LinkId::new("b")), None);
    // The node moved in keeps its link: its move goes to the new folder.
    assert_eq!(tree.by_link(&LinkId::new("m")), Some(3));
    assert!(tree.placement_pending(3));
    tree.check_invariants().expect("consistent");
}

/// A folder gone from the listing takes its subtree along, except a node
/// inside that the same listing shows here (moved out before the
/// folder was trashed). It used to be removed with the folder, and the
/// listing then needed an inode number it had not counted.
#[test]
fn a_node_moved_out_of_a_vanished_folder_survives_the_listing() {
    let mut tree = listed_tree(&[remote("d", "d", NodeKind::Folder, 0)], 2);
    tree.apply_listing(
        2,
        &[remote_in("d", "b", "b", NodeKind::Folder, 0)],
        &mut inos(3..4),
    )
    .expect("d");
    // Remotely: d/b was renamed to /a, then d was trashed.
    let changes = tree
        .apply_listing(
            ROOT_INO,
            &[remote("b", "a", NodeKind::Folder, 0)],
            &mut Vec::new(),
        )
        .expect("no new inode needed");
    assert_eq!(tree.child(ROOT_INO, "a").expect("child"), Some(3));
    assert_eq!(tree.child(ROOT_INO, "d").expect("child"), None);
    assert_eq!(changes.removed, [2]);
    // Nothing for the entries of the removed folder itself.
    assert_eq!(
        changes.invalidations,
        [
            Invalidation::Delete {
                parent: ROOT_INO,
                child: 2,
                name: "d".into()
            },
            Invalidation::Entry {
                parent: ROOT_INO,
                name: "a".into()
            },
            Invalidation::Inode { ino: ROOT_INO },
        ]
    );
    tree.check_invariants().expect("consistent");
}

/// D132: a child the server lists but cannot decrypt is not gone; a
/// child missing from the same listing is.
#[test]
fn a_degraded_child_stays_and_a_missing_one_goes() {
    let mut tree = listed_tree(
        &[
            remote("a", "a", NodeKind::File, 1),
            remote("b", "b", NodeKind::File, 1),
        ],
        2,
    );
    let listed = [remote("c", "c", NodeKind::File, 1)];
    let changes = tree
        .apply_listing_at(
            ROOT_INO,
            &listed,
            &[LinkId::new("a")],
            &mut inos(4..5),
            u64::MAX,
        )
        .expect("apply");
    assert_eq!(changes.removed, vec![3], "b is gone");
    assert_eq!(tree.child(ROOT_INO, "a").expect("dir"), Some(2), "a stays");
    assert_eq!(tree.child(ROOT_INO, "b").expect("dir"), None);
    assert_eq!(tree.child(ROOT_INO, "c").expect("dir"), Some(4));
    tree.check_invariants().expect("consistent");
}

#[test]
fn a_listing_fetched_before_a_stamp_leaves_the_node_alone() {
    let mut tree = listed_tree(&[remote("a", "a", NodeKind::File, 1)], 2);
    // The engine read the node fresh at stamp 5: it is now called b.
    let fresh = RemoteState::from_remote(&remote("a", "b", NodeKind::File, 1));
    tree.set_remote_at(2, Some(fresh.clone()), 5);
    let stale = [remote("a", "a", NodeKind::File, 1)];
    tree.apply_listing_at(ROOT_INO, &stale, &[], &mut Vec::new(), 4)
        .expect("apply");
    assert_eq!(tree.get(2).expect("a").remote.as_ref(), Some(&fresh));
    // A listing fetched after the stamp applies.
    tree.apply_listing_at(ROOT_INO, &stale, &[], &mut Vec::new(), 5)
        .expect("apply");
    let remote_name = tree
        .get(2)
        .and_then(|node| node.remote.as_ref())
        .map(|r| r.name.clone());
    assert_eq!(remote_name.as_deref(), Some("a"));
    tree.check_invariants().expect("consistent");
}

#[test]
fn a_folder_with_only_a_pending_rename_that_loses_its_name_is_invalidated() {
    let mut tree = listed_tree(&[remote("d", "d", NodeKind::Folder, 0)], 2);
    tree.apply_listing(
        2,
        &[remote_in("d", "b", "b", NodeKind::File, 1)],
        &mut inos(3..4),
    )
    .expect("d");
    // 2 d, 3 d/b (renamed to b2 here), 10 a
    tree.rename(2, "b", 2, "b2", RenameMode::NoReplace, now())
        .expect("rename b");
    tree.create(ROOT_INO, "a", NodeKind::File, 0o644, now(), 10)
        .expect("create");
    // Another device renamed d to a: the rename inside d loses, and d
    // with it.
    let changes = tree
        .apply_listing(
            ROOT_INO,
            &[remote("d", "a", NodeKind::Folder, 0)],
            &mut Vec::new(),
        )
        .expect("apply");

    assert_eq!(tree.child(ROOT_INO, "d").expect("child"), None);
    assert_eq!(
        changes.invalidations,
        [
            Invalidation::Delete {
                parent: ROOT_INO,
                child: 2,
                name: "d".into(),
            },
            Invalidation::Inode { ino: ROOT_INO },
        ],
        "the kernel forgets d"
    );
    tree.check_invariants().expect("consistent");
}

#[test]
fn a_folder_moved_into_a_folder_that_loses_its_name_keeps_its_subtree() {
    let mut tree = listed_tree(
        &[
            remote("d", "d", NodeKind::Folder, 0),
            remote("x", "x", NodeKind::Folder, 0),
        ],
        2,
    );
    tree.apply_listing(
        3,
        &[
            remote_in("x", "c", "c", NodeKind::File, 1),
            remote_in("x", "e", "e", NodeKind::File, 1),
        ],
        &mut inos(4..6),
    )
    .expect("x");
    tree.apply_listing(2, &[], &mut Vec::new()).expect("d");
    // 2 d, 3 x (moved into d here), 4 x/c (clean), 5 x/e (edited),
    // 9 d/new, 10 a
    tree.get_mut(5).expect("e").gens.content = 1;
    tree.rename(ROOT_INO, "x", 2, "x", RenameMode::NoReplace, now())
        .expect("move x");
    tree.create(2, "new", NodeKind::File, 0o644, now(), 9)
        .expect("create");
    tree.create(ROOT_INO, "a", NodeKind::File, 0o644, now(), 10)
        .expect("create");
    // Another device renamed d to a.
    let changes = tree
        .apply_listing(
            ROOT_INO,
            &[
                remote("d", "a", NodeKind::Folder, 0),
                remote("x", "x", NodeKind::Folder, 0),
            ],
            &mut Vec::new(),
        )
        .expect("apply");

    assert!(changes.removed.is_empty(), "removed {:?}", changes.removed);
    assert_eq!(tree.by_link(&LinkId::new("x")), Some(3));
    assert!(tree.placement_pending(3));
    // Both children are still in the remote folder x.
    assert_eq!(tree.by_link(&LinkId::new("c")), Some(4));
    assert_eq!(tree.by_link(&LinkId::new("e")), Some(5));
    assert_eq!(tree.get(5).expect("e").gens.content, 1, "still to upload");
    tree.check_invariants().expect("consistent");
}

#[test]
fn a_node_never_follows_the_remote_into_its_own_subtree() {
    let mut tree = listed_tree(&[remote("d", "d", NodeKind::Folder, 0)], 2);
    tree.apply_listing(
        2,
        &[remote_in("d", "s", "s", NodeKind::Folder, 0)],
        &mut inos(3..4),
    )
    .expect("d");
    // A stale or hostile listing of `s` shows `d` inside it.
    tree.apply_listing(
        3,
        &[remote_in("s", "d", "d", NodeKind::Folder, 0)],
        &mut Vec::new(),
    )
    .expect("s");
    assert_eq!(tree.child(ROOT_INO, "d").expect("child"), Some(2));
    assert_eq!(tree.child(3, "d").expect("child"), None);
    tree.check_invariants().expect("consistent");
}

#[test]
fn yield_name_picks_a_free_conflict_name() {
    let mut tree = listed_tree(&[remote("a", "a.txt", NodeKind::File, 1)], 2);
    tree.create(
        ROOT_INO,
        &copy_name("a.txt", 1),
        NodeKind::File,
        0o644,
        now(),
        10,
    )
    .expect("create");

    let (changes, from, to) = tree.yield_name(2, now()).expect("yield");

    assert_eq!(from, "a.txt");
    assert_eq!(to, copy_name("a.txt", 2));
    assert_eq!(changes.changed, [2, ROOT_INO]);
    assert_eq!(
        changes.invalidations,
        [
            Invalidation::Entry {
                parent: ROOT_INO,
                name: "a.txt".into()
            },
            Invalidation::Entry {
                parent: ROOT_INO,
                name: to.clone()
            },
            Invalidation::Inode { ino: ROOT_INO },
        ]
    );
    assert_eq!(tree.child(ROOT_INO, "a.txt").expect("child"), None);
    assert_eq!(tree.child(ROOT_INO, &to).expect("child"), Some(2));
    assert!(tree.placement_pending(2), "the rename is still to upload");
    assert!(tree.yield_name(ROOT_INO, now()).is_none());
    tree.check_invariants().expect("invariants");
}
