//! `.pdignore` rules, reclassification, and the content of local-only files
//! that is still the drive's (docs/design/07-write-path.md §7.7, D151).

use super::*;
use pdmount_backend::BackendError;
use std::collections::BTreeSet;

/// Local-only files to look at whose content may still be a drive revision
/// (D151): a file kept by the conflict rule reads the revision it had,
/// which only the drive's trash holds, and a local-only file never
/// uploads, so its staging must hold all of its content. One task fetches
/// it ([`Engine::keep_local_content`]).
#[derive(Debug, Default)]
pub(super) struct LocalContent {
    /// Guards one field; takes nothing while held.
    pending: parking_lot::Mutex<BTreeSet<Ino>>,
    wake: tokio::sync::Notify,
    /// Files too large to stage whose warning was logged since the start:
    /// once each. Guards one field; takes nothing while held.
    too_large: parking_lot::Mutex<HashSet<Ino>>,
    /// Files looked at so far, done or not (for the tests).
    looked_at: AtomicU64,
}

impl LocalContent {
    #[cfg(test)]
    pub(super) fn looked_at(&self) -> u64 {
        self.looked_at.load(Ordering::Acquire)
    }
}

/// Whether the attached node `ino` is inside a local-only folder, at any
/// depth (docs/design/07-write-path.md §7.7, D121): the planner has nothing
/// to do for it, ever, so a node with a remote place keeps that place
/// remotely. An uploaded folder moved into a local-only folder is not
/// local-only itself (it has a remote), but what it holds is inside one.
pub(super) fn in_local_only_folder(tree: &Tree, ino: Ino) -> bool {
    let Some(node) = tree.get(ino).filter(|node| node.attached) else {
        return false;
    };
    let mut at = node.parent;
    while at != ino {
        let Some(folder) = tree.get(at).filter(|folder| folder.attached) else {
            return false;
        };
        if folder.local_only && folder.remote.is_none() {
            return true;
        }
        if at == ROOT_INO {
            return false;
        }
        at = folder.parent;
    }
    false
}

/// Whether what is below `ino` is inside a local-only folder: `ino` is in
/// one, or is a local-only folder itself.
pub(super) fn holds_local_only_subtree(tree: &Tree, ino: Ino) -> bool {
    in_local_only_folder(tree, ino)
        || tree
            .get(ino)
            .is_some_and(|node| node.is_dir() && node.local_only && node.remote.is_none())
}

/// The nodes at and below `top` with work for the journal that are not
/// inside a local-only folder, in one walk that skips what still is. After
/// a rename takes a subtree out of a local-only folder: while inside, the
/// planner dropped their entries (D151, second amendment), and nothing else
/// queues them again until a restart.
pub(super) fn pending_outside_local_only(tree: &Tree, top: Ino) -> Vec<Ino> {
    let mut pending = Vec::new();
    if in_local_only_folder(tree, top) {
        return pending;
    }
    let mut stack = vec![top];
    while let Some(ino) = stack.pop() {
        let Some(node) = tree.get(ino).filter(|node| node.attached) else {
            continue;
        };
        if node.local_only && node.remote.is_none() {
            // Local-only, and so is everything below it.
            continue;
        }
        if tree.has_pending_work(ino) {
            pending.push(ino);
        }
        stack.extend(node.children.values().copied());
    }
    pending
}

/// After a rename of `ino`: [`pending_outside_local_only`] of `ino` when
/// what it holds was inside a local-only folder (`was_inside`), and of
/// every folder among `reclassified` (the rename's [`Engine::reclassify`])
/// that stopped being local-only: an ancestor's rename can make a folder
/// below no longer match an anchored rule (`p/build/` after `p` became
/// `q`), and what was moved into it was dropped by the planner as well.
pub(super) fn moved_out_of_local_only(
    tree: &Tree,
    ino: Ino,
    was_inside: bool,
    reclassified: &[Ino],
) -> Vec<Ino> {
    let mut tops: Vec<Ino> = reclassified
        .iter()
        .copied()
        .filter(|&folder| {
            tree.get(folder)
                .is_some_and(|node| node.is_dir() && !node.local_only)
        })
        .collect();
    if was_inside {
        tops.push(ino);
    }
    // One walk per topmost folder (review round 4): a walk from a folder
    // reaches every one below it that is not inside a local-only folder,
    // and one that is has nothing to queue.
    let mut pending: Vec<Ino> = topmost(tree, &tops)
        .into_iter()
        .flat_map(|top| pending_outside_local_only(tree, top))
        .collect();
    pending.sort_unstable();
    pending.dedup();
    pending
}

/// After a rename of `ino`: the nodes to hand to
/// [`Engine::hold_local_content`], each once: the ones it reclassified,
/// everything below it when it moved into a local-only folder
/// (`was_inside`: it was in one before; a file with no remote node in an
/// uploaded folder moved there is not reclassified: the folder has a
/// remote), and everything below a folder it made local-only (an anchored
/// rule now matches its path; a kept file below an uploaded folder inside
/// it is not reclassified, but is inside one now, review round 3). A
/// subtree is walked once, from its topmost such folder (review round 4).
pub(super) fn moved_into_local_only(
    tree: &Tree,
    ino: Ino,
    was_inside: bool,
    reclassified: &[Ino],
) -> Vec<Ino> {
    let mut tops: Vec<Ino> = reclassified
        .iter()
        .copied()
        .filter(|&folder| {
            tree.get(folder)
                .is_some_and(|node| node.is_dir() && node.local_only)
        })
        .collect();
    if !was_inside && in_local_only_folder(tree, ino) {
        tops.push(ino);
    }
    let mut inos = reclassified.to_vec();
    for top in topmost(tree, &tops) {
        inos.extend(tree.subtree(top));
    }
    inos.sort_unstable();
    inos.dedup();
    inos
}

/// The nodes among `tops` with no ancestor among them, each once: the
/// subtrees of the others are inside theirs.
pub(super) fn topmost(tree: &Tree, tops: &[Ino]) -> Vec<Ino> {
    let set: HashSet<Ino> = tops.iter().copied().collect();
    let mut out: Vec<Ino> = set
        .iter()
        .copied()
        .filter(|&top| {
            let mut at = top;
            // At most one step per node: a cycle cannot loop.
            for _ in 0..=tree.len() {
                let Some(node) = tree.get(at).filter(|node| node.attached) else {
                    return true;
                };
                if at == ROOT_INO {
                    return true;
                }
                at = node.parent;
                if set.contains(&at) {
                    return false;
                }
            }
            true
        })
        .collect();
    out.sort_unstable();
    out
}

/// Whether `ino` is a file with no remote node that is never uploaded:
/// local-only, or inside a local-only folder at any depth (an uploaded
/// file, or a file in an uploaded folder, moved there and then kept by the
/// conflict rule, D121).
pub(super) fn never_uploaded_file(tree: &Tree, ino: Ino) -> bool {
    tree.get(ino).is_some_and(|node| {
        node.kind == NodeKind::File
            && node.attached
            && !node.deleted
            && node.remote.is_none()
            && (node.local_only || in_local_only_folder(tree, ino))
    })
}

/// Every [`never_uploaded_file`] of the tree, in one walk that carries
/// "inside a local-only folder" down instead of walking each file's
/// ancestors.
pub(super) fn never_uploaded_files(tree: &Tree) -> Vec<Ino> {
    let mut files = Vec::new();
    let mut stack = vec![(ROOT_INO, false)];
    while let Some((ino, inside)) = stack.pop() {
        let Some(node) = tree.get(ino).filter(|node| node.attached) else {
            continue;
        };
        if node.kind == NodeKind::File {
            if !node.deleted && node.remote.is_none() && (node.local_only || inside) {
                files.push(ino);
            }
            continue;
        }
        let inside = inside || (node.local_only && node.remote.is_none());
        stack.extend(node.children.values().map(|&child| (child, inside)));
    }
    files
}

impl Engine {
    /// Drops the kernel's attributes for a subtree (mode bits changed).
    pub(super) fn invalidate_subtree(&self, ino: Ino) {
        let tree = self.tree.read();
        for current in tree.subtree(ino) {
            let _ = self
                .invalidations
                .send(Invalidation::Inode { ino: current });
        }
    }

    /// Whether a new entry `name` in `parent` stays local-only: matched by
    /// the rules, or inside a local-only folder.
    pub(super) fn is_ignored(&self, parent: Ino, name: &str, is_dir: bool) -> bool {
        let matcher = Arc::clone(&self.ignore.read());
        let tree = self.tree.read();
        if tree.get(parent).is_some_and(|dir| dir.local_only) {
            return true;
        }
        if matcher.is_empty() {
            return false;
        }
        let Some(dir) = tree.path(parent) else {
            return false;
        };
        matcher.is_ignored(&format!("{}/{name}", dir.trim_end_matches('/')), is_dir)
    }

    /// After a rename: entries never uploaded follow the rules of their new
    /// path. Returns the inodes whose flag changed.
    pub(super) fn reclassify(&self, ino: Ino) -> Vec<Ino> {
        let matcher = Arc::clone(&self.ignore.read());
        let updates: Vec<(Ino, bool)> = {
            let tree = self.tree.read();
            let mut updates = Vec::new();
            // Parents before children, so a folder's new flag is inherited.
            let mut queue = std::collections::VecDeque::from([(ino, false)]);
            while let Some((current, parent_local)) = queue.pop_front() {
                let Some(node) = tree.get(current) else {
                    continue;
                };
                let parent_local = parent_local
                    || (current == ino && tree.get(node.parent).is_some_and(|p| p.local_only));
                let local = if node.remote.is_some() {
                    false
                } else {
                    parent_local
                        || tree
                            .path(current)
                            .is_some_and(|path| matcher.is_ignored(&path, node.is_dir()))
                };
                if node.remote.is_none() && local != node.local_only {
                    updates.push((current, local));
                }
                queue.extend(node.children.values().map(|&child| (child, local)));
            }
            updates
        };
        let mut tree = self.tree.write();
        updates
            .into_iter()
            .filter_map(|(ino, local)| {
                tree.get_mut(ino).map(|node| {
                    node.local_only = local;
                    ino
                })
            })
            .collect()
    }

    pub(super) fn is_root_rules(&self, ino: Ino) -> bool {
        self.tree
            .read()
            .child(ROOT_INO, crate::pdignore::ROOT_FILE)
            .ok()
            .flatten()
            == Some(ino)
    }

    /// Asks for the rules to be recompiled (in the background: `/.pdignore`
    /// may have to be downloaded). Nothing to do in a tree that does not
    /// take the root's rules (D124): its matcher is the profile's file.
    pub(crate) fn refresh_ignore(&self) {
        if self.remote_ignore {
            self.ignore_changed.notify_one();
        }
    }

    pub(super) async fn keep_ignore_rules(self: Arc<Self>) {
        loop {
            self.ignore_changed.notified().await;
            // On another user's volume the root's `/.pdignore` is an
            // ordinary file (D124): its writers would decide what of the
            // user's stays local-only, and a `!` line would undo the user's
            // own rules.
            let root_rules = if self.remote_ignore {
                self.tree
                    .read()
                    .child(ROOT_INO, crate::pdignore::ROOT_FILE)
                    .ok()
                    .flatten()
            } else {
                None
            };
            let text = match root_rules {
                Some(ino) => match self.read_whole(ino, 1 << 20).await {
                    Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
                    Err(error) => {
                        tracing::warn!(%error, "cannot read /.pdignore; keeping the previous rules");
                        continue;
                    }
                },
                None => String::new(),
            };
            let matcher = IgnoreMatcher::new([self.local_ignore.as_str(), text.as_str()]);
            *self.ignore.write() = Arc::new(matcher);
            tracing::debug!("`.pdignore` rules reloaded");
        }
    }

    /// Hands the never-uploaded files among `inos` to
    /// [`Engine::keep_local_content`]. Takes the tree, so never inside a
    /// tree change.
    pub(super) fn hold_local_content(&self, inos: &[Ino]) {
        if inos.is_empty() {
            return;
        }
        let files: Vec<Ino> = {
            let tree = self.tree.read();
            inos.iter()
                .copied()
                .filter(|&ino| never_uploaded_file(&tree, ino))
                .collect()
        };
        if files.is_empty() {
            return;
        }
        self.local_content.pending.lock().extend(files);
        self.local_content.wake.notify_one();
    }

    /// After a rename of `ino`: [`Engine::hold_local_content`] of what
    /// [`moved_into_local_only`] finds. A rename within local-only folders
    /// walks nothing else: what is below was handed over when it moved in,
    /// by the tree change that kept it, or at the start.
    pub(super) fn hold_moved_local_content(
        &self,
        ino: Ino,
        was_inside: bool,
        reclassified: &[Ino],
    ) {
        let inos = moved_into_local_only(&self.tree.read(), ino, was_inside, reclassified);
        self.hold_local_content(&inos);
    }

    /// At start: every never-uploaded file, so content left in the drive's
    /// revision by a stop is fetched now. One walk of the whole tree, in
    /// one read lock, once per start; nothing is fetched under it.
    pub(super) fn hold_all_local_content(&self) {
        let files = never_uploaded_files(&self.tree.read());
        self.hold_local_content(&files);
    }

    /// The task that fetches the content of local-only files that is still
    /// a drive revision into their staging (D151). A file that fails is
    /// tried again after a backoff, and after the drive is reachable again;
    /// until then it reads from the revision, never as an empty file.
    pub(super) async fn keep_local_content(self: Arc<Self>) {
        let mut waiting: BTreeSet<Ino> = BTreeSet::new();
        let mut retry_at: Option<tokio::time::Instant> = None;
        let mut failures = 0;
        loop {
            if retry_at.is_some_and(|at| at <= tokio::time::Instant::now()) {
                self.local_content.pending.lock().append(&mut waiting);
                retry_at = None;
            }
            let batch = std::mem::take(&mut *self.local_content.pending.lock());
            if batch.is_empty() {
                match retry_at {
                    Some(at) => tokio::select! {
                        () = self.local_content.wake.notified() => {}
                        () = tokio::time::sleep_until(at) => {}
                    },
                    None => self.local_content.wake.notified().await,
                }
                continue;
            }
            self.health.wait_online().await;
            let mut failed = false;
            for ino in batch {
                if let Err(error) = self.fetch_local_content(ino).await {
                    tracing::debug!(ino, %error, "local-only content not fetched yet");
                    waiting.insert(ino);
                    failed = true;
                }
                self.local_content.looked_at.fetch_add(1, Ordering::AcqRel);
            }
            if failed {
                failures += 1;
                retry_at.get_or_insert_with(|| {
                    tokio::time::Instant::now() + crate::journal::backoff(failures)
                });
            } else if waiting.is_empty() {
                failures = 0;
            }
        }
    }

    /// Fetches what of `ino`'s content is still a drive revision into its
    /// staging, puts it on disk and records it complete
    /// ([`Engine::record_complete_staging`]), and only then marks the file
    /// staged and stores its row so. `Ok` also when there is nothing to do, or nothing
    /// that can be done: the revision is gone (the trash emptied), or the
    /// file is too large to stage; it then keeps its size and its reads
    /// fail.
    ///
    /// A file whose content is the revision gets a staging that leaves the
    /// node's content as it is ([`Engine::stage_unmarked`]): until the
    /// staging and its sidecar are on disk every row written for it, by
    /// whatever change, keeps the revision (`Tree::row`), so a power loss
    /// meanwhile finds the revision, not a row saying staged with no
    /// staging file or no sidecar. Reads meanwhile go to the revision; a
    /// write marks the file staged itself, as for any staging.
    async fn fetch_local_content(&self, ino: Ino) -> Result<()> {
        let unstaged = {
            let tree = self.tree.read();
            if !never_uploaded_file(&tree, ino) {
                return Ok(());
            }
            match tree.get(ino).map(|node| &node.content) {
                Some(Content::Remote { rev: Some(_), .. }) => true,
                Some(Content::Staged) => false,
                // No revision to read: nothing to fetch.
                Some(Content::Remote { rev: None, .. }) | None => return Ok(()),
            }
        };
        let staged = if unstaged {
            match self.stage_unmarked(ino) {
                Ok(staged) => staged,
                Err(CoreError::NotFound) => return Ok(()),
                Err(CoreError::FileTooLarge) => {
                    if self.local_content.too_large.lock().insert(ino) {
                        tracing::warn!(
                            ino,
                            "a local-only file is too large to stage; it reads from the drive's revision"
                        );
                    }
                    return Ok(());
                }
                Err(error) => return Err(error),
            }
        } else {
            match self.staged_entry(ino) {
                Some(staged) => staged,
                None => return Ok(()),
            }
        };
        let base = staged.lock().base().cloned();
        if let Some(base) = base {
            self.fetch_base(ino, &staged, &base).await?;
        } else if !unstaged {
            // All of its content is in the staging already.
            return Ok(());
        }
        if !self.is_current_staging(ino, &staged) {
            // Replaced meanwhile: look at the new one.
            self.local_content.pending.lock().insert(ino);
            return Ok(());
        }
        if staged.lock().base().is_some() {
            // The revision is gone (logged): it stays the file's content.
            return Ok(());
        }
        // Its only copy once the trash is emptied: on disk, the directory
        // entries too, and recorded so in its sidecar, before a row can say
        // so; a stop before the row is committed keeps it (review round 3).
        // Recorded, the file is marked staged and its row stored (review
        // round 4). A file a write marked staged meanwhile: its staging,
        // synced.
        if !self.record_complete_staging(ino, &staged).await? {
            self.sync_staging(ino).await?;
        }
        tracing::debug!(ino, "a local-only file's content is in its staging");
        Ok(())
    }

    /// Downloads into the cache the base's blocks that staging block
    /// `index` still reads, one after the other, each located right before
    /// its download ([`Engine::locate_paced`]), so a target that expired
    /// while the others downloaded is listed again in a turn. The staging
    /// block is then materialized from the cache. `started`: whether a
    /// download of the base has started, as for a pin; set by the first.
    /// `Ok(true)` once all of them are in the cache; `Ok(false)` when it
    /// stopped because `staged` is no longer `ino`'s staging (the file
    /// deleted or replaced), checked before each block's turns and its
    /// download.
    async fn fetch_base_blocks(
        &self,
        ino: Ino,
        staged: &Arc<StagingLock>,
        base: &Base,
        layout: &Layout,
        index: u64,
        started: &mut bool,
    ) -> Result<bool> {
        let current = || self.is_current_staging(ino, staged);
        let Some((start, end)) = staged.lock().base_range(index) else {
            return Ok(true);
        };
        for span in layout.spans(start, end - start) {
            let key = BlockKey::new(&base.link, &base.rev, span.index);
            if self.cache.contains(&key) {
                continue;
            }
            if !current() {
                return Ok(false);
            }
            self.locate_paced(&key, *started, current).await?;
            if !current() {
                return Ok(false);
            }
            self.cache.get(&key, span.len, Priority::Prefetch).await?;
            *started = true;
        }
        Ok(true)
    }

    /// Materializes all of `base` into `staged`. `Ok` also when the drive
    /// no longer has the revision (logged): the base then stays.
    async fn fetch_base(&self, ino: Ino, staged: &Arc<StagingLock>, base: &Base) -> Result<()> {
        // `materialize_into` returns nothing else for a revision the drive no
        // longer has; a staging gone meanwhile is `Ok`.
        let lost = |error: CoreError| -> Result<()> {
            match error {
                CoreError::Backend(BackendError::NotFound) => {
                    let path = self.tree.read().path(ino);
                    tracing::warn!(
                        ino,
                        path = path.as_deref().unwrap_or(""),
                        "a local-only file's content was only in the drive's trash, which no longer has it; its reads fail"
                    );
                    Ok(())
                }
                error => Err(error),
            }
        };
        // Every metadata request in background turns, one block page per
        // turn (D027, D155), the blocks at prefetch priority without one, as
        // pins fetch theirs.
        let current = || self.is_current_staging(ino, staged);
        let layout = match self
            .located_layout(&base.link, &base.rev, base.rev_size, current)
            .await
        {
            Ok(Some(layout)) => layout,
            // Deleted or replaced meanwhile.
            Ok(None) => return Ok(()),
            Err(error) => return lost(error),
        };
        let mut stalls = 0;
        let mut previous = Vec::new();
        let mut started = false;
        loop {
            if !current() {
                return Ok(());
            }
            let missing = staged
                .lock()
                .missing_blocks(super::journal::MATERIALIZE_BATCH);
            if missing.is_empty() {
                return Ok(());
            }
            if missing == previous {
                stalls += 1;
                if stalls == 8 {
                    return Err(CoreError::Internal(
                        "the staging changed while it was fetched".into(),
                    ));
                }
            }
            for &index in &missing {
                // Deleted or replaced during this round: none of its other
                // blocks is fetched.
                if !current() {
                    return Ok(());
                }
                let fetched = self
                    .fetch_base_blocks(ino, staged, base, &layout, index, &mut started)
                    .await;
                match fetched {
                    Ok(true) => {}
                    Ok(false) => return Ok(()),
                    Err(error) => return lost(error),
                }
                // Into `staged` only, from the blocks just fetched: a
                // staging that replaced it meanwhile has a base of its own,
                // which this fetch did not locate (its next fetch does).
                let materialized = self
                    .materialize_into(ino, staged, &[index], Priority::Prefetch)
                    .await;
                if let Err(error) = materialized {
                    return lost(error);
                }
            }
            previous = missing;
        }
    }
}
