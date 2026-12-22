//! Exporting the queued changes of a tree that goes away with them
//! (docs/design/14-cli-socket-operations.md §14.5; D080, D114, D124).
//!
//! A share that is revoked while changes to it are queued, or while it holds
//! staged content no entry uploads, leaves the mount, but nothing staged is
//! deleted (RQ3): before its engine stops, the daemon asks it to write the
//! content of every queued file and every other staged file the drive does
//! not have (a local-only file, or an edit of an uploaded file in a
//! local-only folder, docs/design/07-write-path.md §7.7: never in the journal, its content only in the
//! staging) to `orphaned/<tree>/files/<path in the tree>` and to list each
//! in [`MANIFEST`]. A file's content is read the way an upload reads it,
//! from the staging file and the base blocks it builds on (block cache, then
//! the server); one whose content cannot be written is listed with the
//! reason, and the daemon keeps the tree's raw state beside it. The folders
//! this device created on the path of an entry are listed too, so the list
//! does not depend on what noticed the tree's going first (D150).

use super::queue::{QueueKind, entry_path, kind_of};
use super::*;
use serde::{Deserialize, Serialize};

/// The list of an export, in its directory.
pub const MANIFEST: &str = "pdmount-orphaned.json";
/// The folder of an export that holds the files' content.
pub const FILES_DIR: &str = "files";
/// [`OrphanEntry::change`] of a local-only file (D124).
pub const LOCAL_ONLY: &str = "local-only";
/// [`OrphanEntry::change`] of a file inside a local-only folder whose
/// content was never queued, not local-only itself: the edit of an
/// uploaded file there (docs/design/07-write-path.md §7.7, M6.0.3 V-1), or
/// a file the conflict rule kept there, with no remote node left (D151).
pub const NOT_UPLOADED: &str = "not-uploaded";
const MANIFEST_VERSION: u64 = 1;
/// The fewest recorded folders at which [`Engine::record_created_folder`]
/// looks for those that left the tree.
const PRUNE_FROM: usize = 64;

/// The folders an engine created on the drive (D150), and when to drop
/// those that left the tree: when a recorded folder brings the set to
/// max([`PRUNE_FROM`], twice the count the last pruning kept). Folders that
/// leave the tree stay in it until a later record reaches that mark,
/// however many go at once. The pruning reads the tree with the set's lock
/// released, so records made meanwhile may take the set past the mark for
/// that while, and the next mark counts them among those kept. An inode is
/// never reused, so one left over names no other node meanwhile.
#[derive(Debug, Default)]
pub(crate) struct CreatedFolders {
    inos: HashSet<Ino>,
    prune_at: usize,
}

/// One queued change of an export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrphanEntry {
    /// Its path in the tree.
    pub path: String,
    /// What was queued: `upload`, `create-folder`, `move`, `trash`,
    /// `metadata`; or, for a file no entry uploads, [`LOCAL_ONLY`]
    /// (no remote: it was never to upload) or [`NOT_UPLOADED`] (inside a
    /// local-only folder: an uploaded file's edit that stayed local, or a
    /// file kept there by the conflict rule).
    pub change: String,
    /// Where its content is, relative to the export's directory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// Why its content could not be exported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// [`MANIFEST`]: what an export holds and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrphanManifest {
    pub version: u64,
    /// The tree's name in its mount.
    pub tree: String,
    /// Why it went, e.g. "the share was revoked".
    pub reason: String,
    /// Unix seconds of the export.
    pub time: u64,
    pub entries: Vec<OrphanEntry>,
}

impl OrphanManifest {
    pub fn new(tree: &str, reason: &str, entries: Vec<OrphanEntry>) -> Self {
        Self {
            version: MANIFEST_VERSION,
            tree: tree.to_owned(),
            reason: reason.to_owned(),
            time: SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_secs()),
            entries,
        }
    }

    /// Entries whose content could not be exported.
    pub fn incomplete(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.error.is_some())
            .count()
    }

    /// Reads the manifest of an export directory.
    pub fn read(dir: &Path) -> Option<Self> {
        let text = std::fs::read(dir.join(MANIFEST)).ok()?;
        serde_json::from_slice(&text).ok()
    }

    /// Writes it into `dir`.
    pub fn write(&self, dir: &Path) -> std::io::Result<()> {
        let text = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(dir.join(MANIFEST), text)
    }
}

/// An attached file with content the drive does not have, if no journal
/// entry uploads it: local-only, or staged content not uploaded.
fn is_unqueued_content(node: &crate::vfs::Node) -> bool {
    node.kind == NodeKind::File
        && node.attached
        && !node.deleted
        && (node.local_only || node.content_pending())
}

/// A file that never uploads: local-only, attached, no remote (docs/design/07-write-path.md §7.7).
fn is_local_only_file(node: &crate::vfs::Node) -> bool {
    node.kind == NodeKind::File
        && node.local_only
        && node.remote.is_none()
        && node.attached
        && !node.deleted
}

/// Whether `ino` is local-only or below a local-only folder: a folder
/// there is not at that place on the drive (docs/design/07-write-path.md §7.7, D121).
fn local_only_here(tree: &Tree, ino: Ino) -> bool {
    let mut at = ino;
    while let Some(node) = tree.get(at).filter(|node| node.attached) {
        if node.local_only {
            return true;
        }
        if at == ROOT_INO {
            break;
        }
        at = node.parent;
    }
    false
}

/// `/a/b` as a relative path, or `None` for anything but plain names.
fn relative(path: &str) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for part in path.split('/').filter(|part| !part.is_empty()) {
        if part == "." || part == ".." {
            return None;
        }
        out.push(part);
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

impl Engine {
    /// Records a folder this engine's create-folder step made on the drive
    /// (D150), in a tree that records them; at [`CreatedFolders`]'s mark it
    /// first drops those no longer in the tree. Takes the tree lock only
    /// with the set's lock released.
    pub(super) fn record_created_folder(&self, ino: Ino) {
        let Some(created) = &self.created_folders else {
            return;
        };
        let recorded: Vec<Ino> = {
            let mut created = created.lock();
            created.inos.insert(ino);
            if created.inos.len() < created.prune_at.max(PRUNE_FROM) {
                return;
            }
            created.inos.iter().copied().collect()
        };
        self.prune_created_folders(recorded);
    }

    /// Drops the recorded folders among `recorded` that left the tree
    /// (removed after a delete, a trash or a remote change), and sets the
    /// next mark.
    pub(super) fn prune_created_folders(&self, recorded: Vec<Ino>) {
        let Some(created) = &self.created_folders else {
            return;
        };
        let gone: Vec<Ino> = {
            let tree = self.tree.read();
            recorded
                .into_iter()
                .filter(|ino| tree.get(*ino).is_none())
                .collect()
        };
        let mut created = created.lock();
        for ino in gone {
            created.inos.remove(&ino);
        }
        created.prune_at = created.inos.len() * 2;
    }

    /// The recorded folders (D150); `None` in a tree that records none.
    pub(crate) fn created_folders(&self) -> Option<HashSet<Ino>> {
        self.created_folders
            .as_ref()
            .map(|created| created.lock().inos.clone())
    }

    /// Files whose content no journal entry will upload (docs/design/07-write-path.md §7.7,
    /// D114): attached files, not in the journal, whatever the reason they
    /// are not queued (a local-only file, an edit in a local-only folder).
    /// Staged ones with a local-only flag or content not uploaded, and
    /// every file that never uploads (`ignore::never_uploaded_file`), staged
    /// or not: one the conflict rule kept whose content is still the
    /// drive's revision until `Engine::keep_local_content` fetched it
    /// (D151). The queue's counts leave them out; their content is only in
    /// the staging, or only in the drive's trash. Walks the whole tree.
    pub fn unqueued_staged(&self) -> Vec<Ino> {
        let queued: std::collections::HashSet<Ino> = self.journal.inos().into_iter().collect();
        let mut files: Vec<Ino> = self.staged.lock().keys().copied().collect();
        let tree = self.tree.read();
        files.retain(|ino| tree.get(*ino).is_some_and(is_unqueued_content));
        files.extend(super::ignore::never_uploaded_files(&tree));
        drop(tree);
        files.sort_unstable();
        files.dedup();
        files.retain(|ino| !queued.contains(ino));
        files
    }

    /// The changes a gone tree must not delete: the queued ones and
    /// [`Engine::unqueued_staged`]. With none, its state may go (docs/design/14-cli-socket-operations.md §14.5).
    pub fn changes_to_keep(&self) -> usize {
        let counts = self.queue_counts();
        counts.pending + counts.parked + self.unqueued_staged().len()
    }

    /// Writes the content of every queued file and every file no entry
    /// uploads ([`Engine::unqueued_staged`]) under `dir`/[`FILES_DIR`] at
    /// its path in the tree, makes the folders queued for creation, and
    /// returns every queued change and unqueued file, each once: a
    /// [`LOCAL_ONLY`] file is local-only, a [`NOT_UPLOADED`] one is inside a
    /// local-only folder. A file that never uploads whose content is still
    /// the drive's revision, not staged yet (D151), is read as an upload
    /// reads it. A file of the tree with content to export that could not
    /// be written has an [`OrphanEntry::error`]. Every folder this engine
    /// created on the drive (`Engine::created_folders`) on the path of an
    /// attached entry is
    /// listed as `create-folder` too, such a folder whose own queued change
    /// is a move or rename as well, at its current place (the drive's copy
    /// is in the gone tree; the folder is the device's own), and a file a
    /// remote delete kept with the drive's content as `metadata` (D150),
    /// unless its staging holds all of it (D151); the
    /// entries in inode order.
    /// Hold the queue first ([`Engine::withdraw_write_access`]), so no step
    /// runs meanwhile.
    pub async fn export_queued(self: &Arc<Self>, dir: &Path) -> Result<Vec<OrphanEntry>> {
        let files = dir.join(FILES_DIR);
        std::fs::create_dir_all(&files)?;
        let mut inos = self.journal.inos();
        let unqueued: std::collections::HashSet<Ino> = self.unqueued_staged().into_iter().collect();
        inos.extend(unqueued.iter().copied());
        let never_uploaded: std::collections::HashSet<Ino> =
            super::ignore::never_uploaded_files(&self.tree.read())
                .into_iter()
                .collect();
        inos.sort_unstable();
        inos.dedup();
        let created = self.created_folders().unwrap_or_default();
        let mut out = Vec::new();
        for ino in inos {
            let (path, mut kind, place, local_only, drive_content, created_folder) = {
                let tree = self.tree.read();
                let node = tree.get(ino);
                let present = node.is_some_and(|node| node.attached && !node.deleted);
                let place = tree
                    .path(ino)
                    .filter(|_| present)
                    .and_then(|path| relative(&path));
                (
                    entry_path(&tree, ino),
                    kind_of(&tree, ino),
                    present.then(|| (place, node.map(|node| node.kind))),
                    node.is_some_and(is_local_only_file),
                    node.is_some_and(|node| {
                        node.kind == NodeKind::File
                            && node.remote.is_none()
                            && matches!(node.content, Content::Remote { .. })
                    }),
                    present
                        && node.is_some_and(|node| node.kind == NodeKind::Folder)
                        && created.contains(&ino)
                        && !local_only_here(&tree, ino),
                )
            };
            // A kept file whose content is still the drive's has a staging
            // of its own only once all of the revision is in it, on disk
            // (D151, review round 3): a start keeps that one and drops any
            // other, so an export lists the same before and after one.
            let staged = self.staged_entry(ino).is_some()
                && (!drive_content || self.holds_complete_staging(ino));
            // A file that never uploads whose content is still the drive's
            // (D151): exported as an upload reads it, or with the error.
            let content = staged || never_uploaded.contains(&ino);
            if kind == QueueKind::Nothing && !content {
                continue;
            }
            // A file an event pass kept for re-creation when it found its
            // folder gone (docs/design/10-multi-device-conflicts.md §10.5)
            // queues an upload of the drive's revision, its content never
            // staged: the device changed only its attributes. Listed as
            // such, as when the listing notices the going first, with no
            // content of its own to export (D150); after a restart too, as
            // its row keeps the revision (D151). One whose staging holds all
            // of it (an upload or an export made it) is listed as the
            // upload, with that content.
            if kind == QueueKind::Upload && drive_content && !staged {
                kind = QueueKind::Metadata;
            }
            // A folder this device created, moved or renamed since: its
            // copy on the drive is in the gone tree, so it is listed as the
            // device's own new folder at its current place, as
            // `list_created_folders` lists one that stayed (D150).
            if kind == QueueKind::Move && created_folder {
                kind = QueueKind::CreateFolder;
            }
            let mut entry = OrphanEntry {
                path,
                change: if local_only {
                    LOCAL_ONLY.to_owned()
                } else if unqueued.contains(&ino) {
                    NOT_UPLOADED.to_owned()
                } else {
                    kind.as_str().to_owned()
                },
                file: None,
                error: None,
            };
            match place {
                Some((Some(place), Some(NodeKind::Folder))) if kind == QueueKind::CreateFolder => {
                    std::fs::create_dir_all(files.join(&place))?;
                    entry.file = Some(Path::new(FILES_DIR).join(&place).display().to_string());
                }
                Some((Some(place), Some(NodeKind::File))) if content => {
                    match self.export_file(ino, &files.join(&place)).await {
                        Ok(()) => {
                            entry.file =
                                Some(Path::new(FILES_DIR).join(&place).display().to_string());
                        }
                        Err(error) => entry.error = Some(error),
                    }
                }
                // A file of the tree with content and no plain path: its content
                // stays in the state the daemon keeps.
                Some((None, Some(NodeKind::File))) if content => {
                    entry.error = Some("it has no path to export it to".into());
                }
                _ => {}
            }
            out.push((ino, entry));
        }
        self.list_created_folders(&files, &mut out)?;
        out.sort_by_key(|(ino, _)| *ino);
        Ok(out.into_iter().map(|(_, entry)| entry).collect())
    }

    /// Adds to `out` the folders this engine created on the drive that hold
    /// an attached entry of `out` (any change, with content or not) and are
    /// not listed yet (D150), as `create-folder` with their place under
    /// `files`. Without it the export would depend on what noticed the
    /// share's going first: an event pass that finds such a folder gone with
    /// a queued change in it brings it back as a folder to create
    /// (`remote_delete_local_edit`), while the listing, or a refresh that
    /// finds the root gone, leaves it a folder with a remote and no queued
    /// change. A folder now local-only or below a local-only folder is left
    /// out: it is not at that place on the drive, and `files/` holds it as
    /// the parent of its files.
    fn list_created_folders(
        &self,
        files: &Path,
        out: &mut Vec<(Ino, OrphanEntry)>,
    ) -> std::io::Result<()> {
        let Some(created) = self.created_folders().filter(|set| !set.is_empty()) else {
            return Ok(());
        };
        let mut listed: HashSet<Ino> = out.iter().map(|(ino, _)| *ino).collect();
        let mut found = Vec::new();
        {
            let tree = self.tree.read();
            for (ino, _) in out.iter() {
                let mut at = *ino;
                while let Some(node) = tree.get(at).filter(|node| node.attached && !node.deleted) {
                    if at == ROOT_INO {
                        break;
                    }
                    if node.kind == NodeKind::Folder
                        && created.contains(&at)
                        && !local_only_here(&tree, at)
                        && listed.insert(at)
                    {
                        let place = tree.path(at).and_then(|path| relative(&path));
                        found.push((at, entry_path(&tree, at), place));
                    }
                    at = node.parent;
                }
            }
        }
        for (ino, path, place) in found {
            let file = match place {
                Some(place) => {
                    std::fs::create_dir_all(files.join(&place))?;
                    Some(Path::new(FILES_DIR).join(&place).display().to_string())
                }
                None => None,
            };
            out.push((
                ino,
                OrphanEntry {
                    path,
                    change: QueueKind::CreateFolder.as_str().to_owned(),
                    file,
                    error: None,
                },
            ));
        }
        Ok(())
    }

    /// One file's whole content to `dest`, with its mode and mtime.
    async fn export_file(&self, ino: Ino, dest: &Path) -> std::result::Result<(), String> {
        let (snapshot, mode, mtime) = self
            .snapshot_content(ino)
            .await
            .map_err(|error| format!("the content it builds on cannot be read: {error}"))?;
        let moved = (|| -> std::io::Result<()> {
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            if std::fs::rename(&snapshot, dest).is_err() {
                std::fs::copy(&snapshot, dest)?;
                let _ = std::fs::remove_file(&snapshot);
            }
            use std::os::unix::fs::PermissionsExt;
            // The time first: a read-only mode would refuse the open.
            std::fs::set_permissions(dest, std::fs::Permissions::from_mode(0o600))?;
            std::fs::File::options()
                .write(true)
                .open(dest)?
                .set_modified(mtime)?;
            std::fs::set_permissions(dest, std::fs::Permissions::from_mode(mode & 0o777))?;
            Ok(())
        })();
        moved.map_err(|error| format!("cannot write {}: {error}", dest.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_names_make_a_place() {
        assert_eq!(relative("/a/b"), Some(PathBuf::from("a/b")));
        assert_eq!(relative("/"), None);
        assert_eq!(relative("/a/../b"), None);
        assert_eq!(relative("(inode 7)"), Some(PathBuf::from("(inode 7)")));
    }
}
