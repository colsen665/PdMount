//! Readahead and directory prefetch.

use super::*;

impl Engine {
    /// For a read of remote content: counts its bytes on the handle and,
    /// unless it is a scan read (D111), takes the blocks it uses out of the
    /// scan blocks and runs sequential readahead (docs/design/05-low-latency.md §5.3, D135): once the
    /// handle's reads in order cross into the next block, fetch the next
    /// blocks (2, then 4 once a second block is crossed) in the background.
    /// Scan reads get no readahead.
    pub(super) fn readahead(
        self: &Arc<Self>,
        handle: u64,
        link: &LinkId,
        rev: &RevisionId,
        layout: &Arc<Layout>,
        offset: u64,
        len: u64,
    ) {
        let (ahead, scan) = {
            let mut files = self.files.lock();
            let Some(open) = files.get_mut(&handle) else {
                return;
            };
            let scan = self.is_scan_read(open);
            open.read_bytes = open.read_bytes.saturating_add(len);
            (open.sequential.record(layout, offset, len), scan)
        };
        if scan {
            return;
        }
        self.scan_used(link, rev, layout, offset, len);
        if ahead > 0 {
            crate::readahead::fetch_ahead(
                &self.cache,
                &self.runtime,
                link,
                rev,
                layout,
                (offset, len),
                ahead,
            );
        }
    }

    /// Listing and small-file prefetch (docs/design/05-low-latency.md §5.3) for a directory the user
    /// opened. Runs once per directory per mount. One file after the other:
    /// its metadata in a background turn ([`Engine::prefetch_layout`]), then
    /// its blocks without one ([`Engine::prefetch_blocks`], D153).
    pub(super) fn prefetch_dir(self: &Arc<Self>, dir: Ino) {
        if !self.prefetched_dirs.lock().insert(dir) {
            return;
        }
        let small = self.config.cache.prefetch_small_files.0;
        let mut budget = self.config.cache.prefetch_dir_budget.0;
        let (files, subdirs) = {
            let tree = self.tree.read();
            let Some(node) = tree.get(dir) else { return };
            let mut files = Vec::new();
            let mut subdirs = Vec::new();
            for &child in node.children.values() {
                let Some(child) = tree.get(child) else {
                    continue;
                };
                match (&child.kind, &child.content) {
                    (NodeKind::Folder, _) if !child.listed => subdirs.push(child.ino),
                    (
                        NodeKind::File,
                        Content::Remote {
                            link,
                            rev: Some(rev),
                        },
                    ) if child.size > 0 && child.size <= small && child.size <= budget => {
                        budget -= child.size;
                        files.push((child.ino, link.clone(), rev.clone(), child.size));
                    }
                    _ => {}
                }
            }
            (files, subdirs)
        };
        if files.is_empty() && subdirs.is_empty() {
            return;
        }
        let this = Arc::clone(self);
        self.runtime.spawn(async move {
            for (ino, link, rev, size) in files {
                // No turn for a file that needs no request (D152).
                let wanted = || this.prefetch_wanted(ino, &link, &rev, size);
                let Some(turn) = this.gate.background_if(wanted).await else {
                    tokio::task::yield_now().await;
                    continue;
                };
                let layout = this.prefetch_layout(&link, &rev, size).await;
                drop(turn);
                let fetched = match layout {
                    Ok(layout) => this.prefetch_blocks(ino, &link, &rev, size, &layout).await,
                    Err(error) => Err(error),
                };
                if let Err(error) = fetched {
                    tracing::debug!(%error, "small-file prefetch failed");
                }
            }
            if !subdirs.is_empty() {
                this.prefetch_listings(subdirs).await;
            }
        });
    }

    /// Whether prefetching `ino`'s revision takes a request: the file is
    /// still there with that revision as its content, and its block list or
    /// one of its blocks is not here. Reads the tree, the store and the
    /// cache's index, one after the other; counts nothing.
    fn prefetch_wanted(&self, ino: Ino, link: &LinkId, rev: &RevisionId, size: u64) -> bool {
        let current = self.tree.read().get(ino).is_some_and(|node| {
            node.attached
                && matches!(
                    &node.content,
                    Content::Remote { link: l, rev: Some(r) } if l == link && r == rev
                )
        });
        current
            && self
                .cache
                .layout_local(link, rev, size)
                .is_none_or(|layout| {
                    layout
                        .blocks
                        .iter()
                        .any(|span| !self.cache.contains(&BlockKey::new(link, rev, span.index)))
                })
    }

    /// What a small file's download needs to know, all in its turn: the
    /// layout, and the first missing block's page of the block listing with
    /// the storage URLs, which the download would list otherwise (D153). Of
    /// a file of more blocks than a page holds
    /// ([`pdmount_backend::block_lists::BLOCK_PAGE_SIZE`]; only with a
    /// raised `prefetch_small_files`), the downloads list the other pages.
    async fn prefetch_layout(
        &self,
        link: &LinkId,
        rev: &RevisionId,
        size: u64,
    ) -> Result<Arc<Layout>> {
        let layout = self.cache.layout(link, rev, size).await?;
        let missing = layout
            .blocks
            .iter()
            .map(|span| BlockKey::new(link, rev, span.index))
            .find(|key| !self.cache.contains(key));
        if let Some(key) = missing {
            self.cache.locate(&key).await?;
        }
        Ok(layout)
    }

    /// Downloads what is missing of a small file, after its turn: the turn
    /// must not cover a download or the wait for the prefetch slot, which
    /// every tree's event sync would wait for (D153). Each block waits until
    /// no request of a user is in flight, holding neither a turn nor a
    /// slot, and is fetched only if the file still needs it then. A request
    /// that starts later may overlap with the download or its wait for the
    /// slot. A block whose storage URL expired meanwhile (10 min) is listed
    /// again by its download.
    async fn prefetch_blocks(
        &self,
        ino: Ino,
        link: &LinkId,
        rev: &RevisionId,
        size: u64,
        layout: &Layout,
    ) -> Result<()> {
        for span in &layout.blocks {
            self.gate.quiet().await;
            if !self.prefetch_wanted(ino, link, rev, size) {
                break;
            }
            let key = BlockKey::new(link, rev, span.index);
            if !self.cache.contains(&key) {
                self.cache.get(&key, span.len, Priority::Prefetch).await?;
            }
        }
        Ok(())
    }

    /// Lists subdirectories to depth 2, at most 32 listings. A directory
    /// that is gone or was listed meanwhile takes no turn and does not count
    /// (D152); the walk goes on below a listed one. It ends: each directory
    /// is visited once, and only those at depth 1 add others.
    pub(super) async fn prefetch_listings(self: Arc<Self>, subdirs: Vec<Ino>) {
        let mut queue: std::collections::VecDeque<(Ino, u32)> =
            subdirs.into_iter().map(|d| (d, 1)).collect();
        let mut done = 0;
        while let Some((dir, depth)) = queue.pop_front() {
            if done >= LISTING_PREFETCH_LIMIT {
                break;
            }
            let unlisted = || {
                let tree = self.tree.read();
                tree.get(dir)
                    .is_some_and(|node| node.attached && node.is_dir() && !node.listed)
            };
            if let Some(turn) = self.gate.background_if(unlisted).await {
                let result = self.ensure_listed_now(dir).await;
                drop(turn);
                done += 1;
                if let Err(error) = result {
                    tracing::debug!(dir, %error, "listing prefetch failed");
                    continue;
                }
            } else {
                tokio::task::yield_now().await;
            }
            if depth < 2 {
                let tree = self.tree.read();
                if let Some(node) = tree.get(dir) {
                    for &child in node.children.values() {
                        if tree.get(child).is_some_and(|c| c.is_dir() && !c.listed) {
                            queue.push_back((child, depth + 1));
                        }
                    }
                }
            }
        }
    }
}
