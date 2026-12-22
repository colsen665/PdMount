//! Nodes whose signatures do not verify (docs/design/06-read-path.md §6.3, D132 amended): the
//! tree's record of them, the refusals, and `pdmount signatures list`,
//! `accept` and `check`.

use super::*;
use crate::config::SignatureMode;
use crate::signatures::{CheckCounts, FoundView};
use pdmount_backend::{BackendError, KnownKeys, SignaturePart};

/// What a write does with a node's keys (D132, D146 amended).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyUse {
    /// It creates in or moves into the folder: what it writes is encrypted
    /// to the folder's key and hash key, which must verify.
    Into,
    /// It changes the node itself (a rename, a move, a revision): every
    /// part must verify, as for a change made here (D132).
    Itself,
}

/// A write the tree refuses (D132): a node it uses does not verify, in
/// `refuse` mode, and no accept covers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WriteRefused {
    /// The reason, for the journal.
    pub reason: String,
    /// The node that refuses it: an accept of it retries the parked entry
    /// (D146 amended, M7.0.7c).
    pub link: LinkId,
}

/// What `pdmount signatures accept <id>` did in a tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accepted {
    /// The node as `pdmount signatures list` shows it now.
    pub node: FoundView,
    /// Parked entries whose write the node refused, retried now.
    pub retried: usize,
}

/// The counts of a running `signatures check`, read while it runs.
#[derive(Debug, Default)]
pub struct CheckProgress {
    folders: AtomicU64,
    nodes: AtomicU64,
    unverified: AtomicU64,
    failed: AtomicU64,
}

impl CheckProgress {
    /// Adds counts found elsewhere (the Photos tree).
    pub fn add(&self, counts: CheckCounts) {
        self.folders.fetch_add(counts.folders, Ordering::Relaxed);
        self.nodes.fetch_add(counts.nodes, Ordering::Relaxed);
        self.unverified
            .fetch_add(counts.unverified, Ordering::Relaxed);
        self.failed.fetch_add(counts.failed, Ordering::Relaxed);
    }

    pub fn counts(&self) -> CheckCounts {
        CheckCounts {
            folders: self.folders.load(Ordering::Relaxed),
            nodes: self.nodes.load(Ordering::Relaxed),
            unverified: self.unverified.load(Ordering::Relaxed),
            failed: self.failed.load(Ordering::Relaxed),
        }
    }
}

impl Engine {
    /// Keeps the found nodes in step with rows being persisted (every
    /// change of the tree's remote states comes through here): a remote
    /// state with failed signatures is found, one without is not, and a
    /// link the tree no longer has goes. Announces the newly found ones.
    pub(super) fn observe_signatures(&self, rows: &[(Ino, Option<NodeRow>)]) {
        let mut found = 0;
        let mut unbound = false;
        for (_, row) in rows {
            match row.as_ref().and_then(|row| row.remote.as_ref()) {
                Some(remote) => {
                    if self
                        .signatures
                        .observe(&remote.link, remote.unverified.as_ref())
                    {
                        found += 1;
                    }
                }
                None => unbound = true,
            }
        }
        if unbound && self.signatures.count() > 0 {
            let tree = self.tree.read();
            self.signatures.sweep(|link| tree.by_link(link).is_some());
        }
        if found > 0 {
            tracing::info!(
                found,
                mode = self.signatures.mode().as_str(),
                "nodes whose signatures do not verify; see `pdmount signatures list`"
            );
            self.signatures.announce(found);
        }
    }

    /// The tree's mode for nodes whose signatures do not verify (D132).
    pub fn signature_mode(&self) -> SignatureMode {
        self.signatures.mode()
    }

    /// EACCES when the tree refuses `ino` (D132): in `refuse` mode, a node
    /// whose signatures do not verify, until accepted. For opening,
    /// renaming, moving, deleting and changing it.
    pub(super) fn ensure_verified(&self, ino: Ino) -> Result<()> {
        self.ensure_signatures(ino, false)
    }

    /// Creating in or moving into `dir` (D132): EACCES when its key or
    /// hash key did not verify, in `refuse` mode until accepted, since what
    /// is written there is encrypted to that key.
    pub(super) fn ensure_key_verified(&self, dir: Ino) -> Result<()> {
        self.ensure_signatures(dir, true)
    }

    fn ensure_signatures(&self, ino: Ino, key_only: bool) -> Result<()> {
        if self.signatures.mode() != SignatureMode::Refuse || self.signatures.count() == 0 {
            return Ok(());
        }
        let tree = self.tree.read();
        let Some(remote) = tree.get(ino).and_then(|node| node.remote.as_ref()) else {
            return Ok(());
        };
        let unverified = remote
            .unverified
            .as_ref()
            .filter(|unverified| !key_only || unverified.has(pdmount_backend::SignaturePart::Key));
        if self.signatures.refuses(&remote.link, unverified) {
            tracing::debug!(ino, "refused: its signatures do not verify (D132)");
            return Err(CoreError::AccessDenied);
        }
        Ok(())
    }

    /// The key material the tree knows of the nodes `uses` names, as a
    /// write expects it (D146 amended).
    pub(crate) fn known_keys(&self, uses: &[(LinkId, KeyUse)]) -> KnownKeys {
        let tree = self.tree.read();
        let mut keys = KnownKeys::none();
        for (link, _) in uses {
            let key_material = tree
                .by_link(link)
                .and_then(|ino| tree.get(ino))
                .and_then(|node| node.remote.as_ref())
                .filter(|remote| &remote.link == link)
                .and_then(|remote| remote.key_material.as_ref());
            keys.insert(link, key_material);
        }
        keys
    }

    /// Whether the tree refuses a write that uses the nodes of `uses` as
    /// they say: the refusal of a change made here (D132), asked again
    /// when the write runs, since a node can be refused after the change
    /// was queued.
    pub(crate) fn write_refusal(&self, uses: &[(LinkId, KeyUse)]) -> Option<WriteRefused> {
        if self.signatures.mode() != SignatureMode::Refuse || self.signatures.count() == 0 {
            return None;
        }
        let tree = self.tree.read();
        uses.iter().find_map(|(link, usage)| {
            let ino = tree.by_link(link)?;
            let remote = tree.get(ino)?.remote.as_ref()?;
            let unverified = remote.unverified.as_ref().filter(|unverified| {
                *usage == KeyUse::Itself || unverified.has(SignaturePart::Key)
            });
            self.signatures.refuses(link, unverified).then(|| {
                let what = match usage {
                    KeyUse::Into => "the folder it is written to",
                    KeyUse::Itself => "the node",
                };
                tracing::debug!(ino, %link, "a write refused: its signatures do not verify (D132)");
                WriteRefused {
                    reason: format!(
                        "refused: the signatures of {what} do not verify; see `pdmount signatures list`"
                    ),
                    link: link.clone(),
                }
            })
        })
    }

    /// Runs `write` with the key material the tree knows of the nodes of
    /// `uses` (D146 amended). A write the tree refuses is not sent
    /// ([`WriteRefused`]). When the backend finds a node's key material
    /// changed, nothing was sent: the node as the backend decoded it again
    /// gives the tree its key material and signatures (and the signatures
    /// table, through its row), and the write is refused if the node now
    /// is, or else sent once more with the new key material. A second
    /// change, or one whose node could not be read again, is returned as
    /// the backend's error.
    pub(crate) async fn keyed_write<T, F, Fut>(
        &self,
        uses: &[(LinkId, KeyUse)],
        mut write: F,
    ) -> std::result::Result<pdmount_backend::Result<T>, WriteRefused>
    where
        F: FnMut(KnownKeys) -> Fut,
        Fut: std::future::Future<Output = pdmount_backend::Result<T>>,
    {
        let mut retried = false;
        loop {
            if let Some(refused) = self.write_refusal(uses) {
                return Err(refused);
            }
            let result = write(self.known_keys(uses)).await;
            let fresh = match &result {
                Err(BackendError::KeyMaterialChanged { fresh, .. }) => fresh.clone(),
                _ => return Ok(result),
            };
            if let Some(fresh) = &fresh {
                self.adopt_key_state(fresh);
            }
            if fresh.is_none() || retried {
                return match self.write_refusal(uses) {
                    Some(refused) => Err(refused),
                    None => Ok(result),
                };
            }
            retried = true;
        }
    }

    /// Retries the entries parked because `link` refused their write, as
    /// `queue retry` does, and lifts the EACCES their refusal left for the
    /// file's next `close` or `fsync` (D146 amended, user 2026-12-15):
    /// the refusal it reported no longer holds. Cleared before the retry,
    /// so a step refused again sets it anew. Returns how many.
    pub(crate) fn retry_refused_by(&self, link: &LinkId) -> usize {
        let refused = self.journal.refused_by(link);
        if refused.is_empty() {
            return 0;
        }
        let lifted: Vec<Ino> = {
            let mut tree = self.tree.write();
            refused
                .iter()
                .copied()
                .filter(|&ino| {
                    tree.get_mut(ino)
                        .filter(|node| node.deferred_error == Some(nix::libc::EACCES))
                        .map(|node| node.deferred_error = None)
                        .is_some()
                })
                .collect()
        };
        if !lifted.is_empty() {
            self.persist(&lifted);
        }
        self.journal.retry(&refused);
        refused.len()
    }

    /// Takes over the key material and the signatures of `fresh`, a node
    /// the backend decoded again (D146 amended), as of now: a listing
    /// fetched before leaves them alone.
    fn adopt_key_state(&self, fresh: &RemoteNode) {
        let changed = {
            let stamp = self.stamp();
            let mut tree = self.tree.write();
            let ino = tree.by_link(&fresh.link_id);
            ino.filter(|&ino| tree.set_key_state(ino, fresh))
                .inspect(|&ino| {
                    if let Some(node) = tree.get_mut(ino) {
                        node.remote_stamp = node.remote_stamp.max(stamp);
                    }
                })
        };
        if let Some(ino) = changed {
            self.persist(&[ino]);
        }
    }

    /// [`Engine::ensure_verified`] for `name` in `parent`, if it exists.
    pub(super) fn ensure_child_verified(&self, parent: Ino, name: &str) -> Result<()> {
        let child = self.tree.read().child(parent, name)?;
        match child {
            Some(ino) => self.ensure_verified(ino),
            None => Ok(()),
        }
    }

    /// Newly found nodes, a count per batch (the notification, D132).
    pub fn subscribe_signatures(&self) -> tokio::sync::broadcast::Receiver<u64> {
        self.signatures.subscribe()
    }

    /// Found nodes now, and how many of them are refused.
    pub fn signature_counts(&self) -> (u64, u64) {
        let (found, refused) = self.signatures.counts();
        (found as u64, refused as u64)
    }

    /// `pdmount signatures list`: the found nodes, with their paths now.
    pub async fn signatures_list(&self) -> Result<Vec<FoundView>> {
        // What was persisted until now is in the table.
        self.store.flush().await?;
        let stored = self.store.read(crate::signatures::load)?;
        let tree = self.tree.read();
        Ok(crate::signatures::views(&self.signatures, stored, |link| {
            tree.by_link(link).and_then(|ino| tree.path(ino))
        }))
    }

    /// `pdmount signatures accept <id>`: the node is handled as verified on
    /// this device while its failures stay covered by the ones accepted
    /// now, and the parked entries whose write it refused are retried, as
    /// `queue retry` would (D146 amended, M7.0.7c). `None` when no node of
    /// this tree has the id.
    pub async fn signature_accept(&self, id: &str) -> Result<Option<Accepted>> {
        let links = self.signatures.links_of(id);
        let link = match links.as_slice() {
            [] => return Ok(None),
            [link] => link.clone(),
            _ => {
                return Err(CoreError::Refused(format!(
                    "the id {id} names {} nodes; nothing was accepted",
                    links.len()
                )));
            }
        };
        let (digest, ino) = {
            let tree = self.tree.read();
            let ino = tree.by_link(&link);
            let digest = ino
                .and_then(|ino| tree.get(ino))
                .and_then(|node| node.remote.as_ref())
                .and_then(|remote| remote.unverified.as_ref())
                .map(|unverified| unverified.digest.clone());
            (digest, ino)
        };
        let Some(digest) = digest else {
            return Ok(None);
        };
        let stored = (link.clone(), digest.clone());
        self.store
            .write_durable(move |conn| {
                crate::signatures::store_accept(conn, &stored.0, &stored.1).map(|_| ())
            })
            .await?;
        self.signatures.set_accepted(&link, &digest);
        // After the accept: a step refused before it parks with the link
        // and looks again (`step_refused`), so none is left behind.
        let retried = self.retry_refused_by(&link);
        tracing::info!(
            ino,
            id,
            retried,
            "a node whose signatures do not verify was accepted"
        );
        Ok(self
            .signatures_list()
            .await?
            .into_iter()
            .find(|view| view.link == link.0)
            .map(|node| Accepted { node, retried }))
    }

    /// `pdmount signatures check [<path>]`: lists every folder under
    /// `path` (or the whole tree) from the server, one listing per
    /// background turn as a refresh does (docs/design/09-sync-engine.md §9.4, D027), so every node in it
    /// is decoded and checked; the folders stay listed. A file's folder is
    /// listed for it. `progress` counts as it goes.
    pub async fn signatures_check(
        self: &Arc<Self>,
        path: Option<&str>,
        progress: &CheckProgress,
    ) -> Result<CheckCounts> {
        let start = match path {
            Some(path) => self.resolve(path).await?,
            None => ROOT_INO,
        };
        let only = {
            let tree = self.tree.read();
            let node = tree.get(start).ok_or(CoreError::NotFound)?;
            (!node.is_dir()).then_some((node.parent, start))
        };
        let mut queue = std::collections::VecDeque::from([only.map_or(start, |(dir, _)| dir)]);
        while let Some(dir) = queue.pop_front() {
            if self.is_retired() {
                break;
            }
            let listed = {
                let _turn = self.gate.background().await;
                self.list(dir).await
            };
            match listed {
                Ok(()) => {}
                // Removed by the listing of an ancestor, or meanwhile.
                Err(CoreError::NotFound) => continue,
                Err(error) => {
                    tracing::warn!(dir, %error, "signatures check: a folder could not be listed");
                    progress.failed.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
            }
            progress.folders.fetch_add(1, Ordering::Relaxed);
            let tree = self.tree.read();
            let Some(node) = tree.get(dir) else {
                continue;
            };
            for &child in node.children.values() {
                if only.is_some_and(|(_, file)| file != child) {
                    continue;
                }
                let Some(child_node) = tree.get(child) else {
                    continue;
                };
                let Some(remote) = child_node.remote.as_ref() else {
                    continue;
                };
                progress.nodes.fetch_add(1, Ordering::Relaxed);
                if remote.unverified.is_some() {
                    progress.unverified.fetch_add(1, Ordering::Relaxed);
                }
                if only.is_none() && child_node.is_dir() {
                    queue.push_back(child);
                }
            }
        }
        let counts = progress.counts();
        tracing::info!(
            folders = counts.folders,
            nodes = counts.nodes,
            unverified = counts.unverified,
            failed = counts.failed,
            "signatures check finished"
        );
        Ok(counts)
    }
}
