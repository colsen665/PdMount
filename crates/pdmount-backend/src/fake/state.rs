//! The fake drive's state: nodes, events, volumes and shares, its journal
//! records, and loading a persisted fake (split from `mod.rs`, D147).

use super::*;

fn default_page_size() -> usize {
    50
}

fn default_keep_revisions() -> usize {
    DEFAULT_KEEP_REVISIONS
}

/// Settings and counters, journaled as one record.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Meta {
    next_id: u64,
    quota_max: u64,
    block_size: usize,
    events_base: u64,
    changes_base: u64,
    keep_revisions: usize,
    /// The core event stream's position ([`FakeBackend::core_signal`]).
    #[serde(default)]
    core_events: u64,
}

/// One journaled delta.
#[derive(Debug, Clone, Serialize, Deserialize)]
enum Record {
    Node(Node),
    Removed(LinkId),
    Event(FakeEvent),
    Change(FakeChange),
    Meta(Meta),
    Volume(String, FakeVolume),
    Share(String, FakeShare),
}

/// One journal line: everything one operation changed.
#[derive(Debug, Serialize, Deserialize)]
struct Line {
    generation: u64,
    records: Vec<Record>,
}

/// What the current operation changed, for the journal.
#[derive(Debug, Default)]
pub(super) struct Delta {
    nodes: BTreeSet<LinkId>,
    events: usize,
    changes: usize,
    pub(super) meta: bool,
    pub(super) trashed: bool,
    pub(super) volumes: BTreeSet<String>,
    pub(super) shares: BTreeSet<String>,
}

impl Delta {
    fn is_empty(&self) -> bool {
        self.nodes.is_empty()
            && self.events == 0
            && self.changes == 0
            && !self.meta
            && self.volumes.is_empty()
            && self.shares.is_empty()
    }
}

#[derive(Serialize, Deserialize)]
pub(super) struct State {
    /// Persistence directory; `None` for an in-memory fake.
    #[serde(skip)]
    pub(super) dir: Option<PathBuf>,
    /// Bumped by every journaled change; the snapshot records the last one
    /// it contains.
    #[serde(default)]
    pub(super) generation: u64,
    /// Compaction count this process has loaded.
    #[serde(skip)]
    epoch: u64,
    /// Bytes of the journal this process has applied.
    #[serde(skip)]
    journal_offset: u64,
    pub(super) username: String,
    pub(super) root: LinkId,
    pub(super) nodes: BTreeMap<LinkId, Node>,
    pub(super) events: Vec<FakeEvent>,
    pub(super) changes: Vec<FakeChange>,
    /// Volumes other than [`MAIN_VOLUME`], by id.
    #[serde(default)]
    pub(super) volumes: BTreeMap<String, FakeVolume>,
    /// Shares by id.
    #[serde(default)]
    pub(super) shares: BTreeMap<String, FakeShare>,
    /// Absolute index of `events[0]` (event ids are absolute).
    #[serde(default)]
    pub(super) events_base: u64,
    /// Absolute index of `changes[0]`.
    #[serde(default)]
    pub(super) changes_base: u64,
    next_id: u64,
    pub(super) quota_max: u64,
    pub(super) block_size: usize,
    #[serde(default = "default_keep_revisions")]
    pub(super) keep_revisions: usize,
    /// `DriveShareRefresh` events sent on the core stream so far: each
    /// [`FakeBackend::core_signal`] adds one (M5.12).
    #[serde(default)]
    pub(super) core_events: u64,
    #[serde(skip, default = "default_page_size")]
    pub(super) event_page_size: usize,
    /// Volumes whose next poll answers `refresh`.
    #[serde(skip)]
    pub(super) refresh_pending: BTreeSet<String>,
    #[serde(skip)]
    pub(super) faults: VecDeque<(FakeOp, BackendError)>,
    /// Renames that take effect and then fail ([`FakeBackend::lose_rename_reply`]).
    #[serde(skip)]
    pub(super) lost_rename_replies: VecDeque<BackendError>,
    /// Nodes whose metadata "cannot be decrypted" ([`FakeBackend::set_degraded`]).
    #[serde(skip)]
    pub(super) degraded: HashSet<LinkId>,
    #[serde(skip)]
    pub(super) latency: Duration,
    #[serde(skip)]
    pub(super) pauses: Vec<PendingPause>,
    /// The server refuses a commit whose base revision is no longer active.
    #[serde(skip, default = "yes")]
    pub(super) commit_checks_revision: bool,
    /// The server refuses a rename whose name hash is stale.
    #[serde(skip, default = "yes")]
    pub(super) name_hash_enforced: bool,
    /// `faults.json` as last read: (modified, length) and its rules.
    #[serde(skip)]
    fault_cache: Option<((SystemTime, u64), Vec<FaultRule>)>,
    /// The network profile of this process's calls.
    #[serde(skip)]
    pub(super) profile: NetProfile,
    /// `profile.json` as last read: (modified, length).
    #[serde(skip)]
    profile_stamp: Option<(SystemTime, u64)>,
    /// Children that are not trashed, by parent and name; kept in step by
    /// [`State::put_node`] and [`State::remove_node`], rebuilt on load.
    #[serde(skip)]
    pub(super) children: HashMap<LinkId, BTreeMap<String, LinkId>>,
    /// Bytes of every kept revision (the quota's use), kept in step like
    /// `children`.
    #[serde(skip)]
    pub(super) used: u64,
    #[serde(skip)]
    pub(super) delta: Delta,
}

impl State {
    pub(super) fn empty() -> Self {
        let root = LinkId::new("root");
        let mut nodes = BTreeMap::new();
        nodes.insert(
            root.clone(),
            Node {
                link: root.clone(),
                parent: None,
                name: String::new(),
                kind: NodeKind::Folder,
                trashed: false,
                folder_mtime: None,
                revisions: Vec::new(),
                trashed_at: 0,
                volume: None,
                photo: None,
                unverified: BTreeMap::new(),
                keys: 0,
            },
        );
        Self {
            dir: None,
            generation: 0,
            epoch: 0,
            journal_offset: 0,
            username: "fake@example.test".into(),
            root,
            nodes,
            events: Vec::new(),
            changes: Vec::new(),
            volumes: BTreeMap::new(),
            shares: BTreeMap::new(),
            events_base: 0,
            changes_base: 0,
            next_id: 0,
            quota_max: 5 << 30,
            block_size: FakeBackend::DEFAULT_BLOCK_SIZE,
            keep_revisions: DEFAULT_KEEP_REVISIONS,
            core_events: 0,
            event_page_size: default_page_size(),
            refresh_pending: BTreeSet::new(),
            faults: VecDeque::new(),
            lost_rename_replies: VecDeque::new(),
            degraded: HashSet::new(),
            latency: Duration::ZERO,
            pauses: Vec::new(),
            commit_checks_revision: true,
            name_hash_enforced: true,
            fault_cache: None,
            profile: NetProfile::default(),
            profile_stamp: None,
            children: HashMap::new(),
            used: 0,
            delta: Delta::default(),
        }
    }

    pub(super) fn new_id(&mut self, prefix: &str) -> String {
        self.next_id += 1;
        self.delta.meta = true;
        format!("{prefix}{}", self.next_id)
    }

    pub(super) fn take_fault(&mut self, op: FakeOp) -> Result<()> {
        let position = self.faults.iter().position(|(o, _)| *o == op);
        match position.and_then(|i| self.faults.remove(i)) {
            Some((_, error)) => Err(error),
            None => Ok(()),
        }
    }

    /// Fails like the rules of `faults.json` say, for the calling client
    /// and a call of `op`.
    pub(super) fn check_fault_file(&mut self, client: Option<&str>, op: FakeOp) -> Result<()> {
        let Some(dir) = &self.dir else {
            return Ok(());
        };
        let path = dir.join("faults.json");
        let stamp = std::fs::metadata(&path)
            .and_then(|m| Ok((m.modified()?, m.len())))
            .ok();
        match (stamp, &self.fault_cache) {
            (None, _) => {
                self.fault_cache = None;
                return Ok(());
            }
            (Some(stamp), Some((cached, _))) if *cached == stamp => {}
            (Some(stamp), _) => self.fault_cache = Some((stamp, read_fault_file(&path))),
        }
        let now = unix_ms();
        let rules = self.fault_cache.iter().flat_map(|(_, rules)| rules);
        for rule in rules {
            let applies = rule.until_ms.is_none_or(|until| until > now)
                && rule.client.as_deref().is_none_or(|uid| Some(uid) == client)
                && (rule.kind != FaultKind::BrokenNodes || op == FakeOp::GetNodes);
            if applies {
                return Err(match rule.kind {
                    FaultKind::Offline => BackendError::Offline("injected".into()),
                    FaultKind::Unauthorized => BackendError::Unauthorized,
                    FaultKind::BrokenNodes => {
                        BackendError::Other("injected: a node cannot be decrypted".into())
                    }
                });
            }
        }
        Ok(())
    }

    /// Re-reads `profile.json` when it changed; a missing file is no cost.
    pub(super) fn check_profile_file(&mut self) {
        let Some(dir) = &self.dir else {
            return;
        };
        let path = dir.join("profile.json");
        let stamp = std::fs::metadata(&path)
            .and_then(|m| Ok((m.modified()?, m.len())))
            .ok();
        if stamp != self.profile_stamp {
            self.profile = if stamp.is_some() {
                read_profile_file(&path)
            } else {
                NetProfile::default()
            };
            self.profile_stamp = stamp;
        }
    }

    pub(super) fn node(&self, link: &LinkId) -> Result<&Node> {
        self.nodes
            .get(link)
            .filter(|n| !n.trashed)
            .ok_or(BackendError::NotFound)
    }

    pub(super) fn folder(&self, link: &LinkId) -> Result<&Node> {
        let node = self.node(link)?;
        match node.kind {
            NodeKind::Folder => Ok(node),
            NodeKind::File => Err(BackendError::Other(format!("{link} is not a folder"))),
        }
    }

    pub(super) fn child_named(&self, parent: &LinkId, name: &str) -> Option<&Node> {
        let link = self.children.get(parent)?.get(name)?;
        self.nodes.get(link)
    }

    /// Inserts or replaces a node, keeping the child index and the used
    /// total in step. Every change of a node goes through here.
    pub(super) fn put_node(&mut self, node: Node) {
        self.remove_node(&node.link);
        self.used += node.revisions.iter().map(|r| r.size).sum::<u64>();
        if !node.trashed
            && let Some(parent) = &node.parent
        {
            self.children
                .entry(parent.clone())
                .or_default()
                .insert(node.name.clone(), node.link.clone());
        }
        self.nodes.insert(node.link.clone(), node);
    }

    fn remove_node(&mut self, link: &LinkId) -> Option<Node> {
        let node = self.nodes.remove(link)?;
        self.used -= node.revisions.iter().map(|r| r.size).sum::<u64>();
        if let Some(parent) = &node.parent
            && let Some(children) = self.children.get_mut(parent)
            && children.get(&node.name) == Some(link)
        {
            children.remove(&node.name);
            if children.is_empty() {
                self.children.remove(parent);
            }
        }
        Some(node)
    }

    /// Changes a node through [`State::put_node`].
    pub(super) fn update_node(&mut self, link: &LinkId, change: impl FnOnce(&mut Node)) {
        if let Some(mut node) = self.remove_node(link) {
            change(&mut node);
            self.put_node(node);
        }
    }

    /// Rebuilds the child index and the used total from the nodes.
    fn reindex(&mut self) {
        let nodes = std::mem::take(&mut self.nodes);
        self.children.clear();
        self.used = 0;
        for node in nodes.into_values() {
            self.put_node(node);
        }
    }

    pub(super) fn ensure_name_free(
        &self,
        parent: &LinkId,
        name: &str,
        except: Option<&LinkId>,
    ) -> Result<()> {
        match self.child_named(parent, name) {
            Some(existing) if Some(&existing.link) != except => Err(BackendError::AlreadyExists {
                existing: Some(existing.link.clone()),
            }),
            _ => Ok(()),
        }
    }

    /// As the fork checks a write's nodes (P27, D146 amended): each of
    /// `nodes` that `keys` expects other key material of fails the write
    /// before anything is written, with the node as a fresh decode shows it
    /// (none when it is degraded).
    pub(super) fn check_keys(&self, keys: &KnownKeys, nodes: &[&LinkId]) -> Result<()> {
        for &link in nodes {
            let Some(expected) = keys.get(link) else {
                continue;
            };
            let Ok(node) = self.node(link) else {
                continue;
            };
            if node.key_material() != expected.as_str() {
                return Err(BackendError::KeyMaterialChanged {
                    node: link.clone(),
                    fresh: (!self.degraded.contains(link)).then(|| Box::new(node.to_remote())),
                });
            }
        }
        Ok(())
    }

    pub(super) fn ensure_quota(&self, extra: u64) -> Result<()> {
        if self.used + extra > self.quota_max {
            Err(BackendError::QuotaExceeded)
        } else {
            Ok(())
        }
    }

    /// Marks a node as changed by the current operation.
    pub(super) fn touch(&mut self, link: &LinkId) {
        self.delta.nodes.insert(link.clone());
    }

    pub(super) fn push_event(&mut self, kind: EventKind, link: &LinkId) {
        let volume = self.volume_of(link);
        let node = &self.nodes[link];
        self.events.push(FakeEvent {
            event: RemoteEvent {
                kind,
                link_id: link.clone(),
                parent_link_id: node.parent.clone(),
                trashed: node.trashed,
            },
            volume: (volume != MAIN_VOLUME).then_some(volume),
        });
        self.delta.events += 1;
    }

    /// The top folder above `link` (itself for a root).
    fn top_of(&self, link: &LinkId) -> LinkId {
        let mut current = link.clone();
        // Bounded: a cycle cannot form (moves into a descendant fail).
        for _ in 0..4096 {
            match self
                .nodes
                .get(&current)
                .and_then(|node| node.parent.clone())
            {
                Some(parent) => current = parent,
                None => break,
            }
        }
        current
    }

    /// The volume `link` is on: that of its top folder. My Files' root, and
    /// a root no volume claims, are on [`MAIN_VOLUME`].
    pub(super) fn volume_of(&self, link: &LinkId) -> String {
        let top = self.top_of(link);
        self.nodes
            .get(&top)
            .and_then(|node| node.volume.clone())
            .unwrap_or_else(|| MAIN_VOLUME.to_owned())
    }

    /// Shares `link` on `volume` with the drive's user as `role`; returns
    /// the share's id.
    pub(super) fn add_share(&mut self, volume: &str, link: &LinkId, role: FakeRole) -> String {
        let id = self.new_id("share-");
        let members = BTreeMap::from([(self.username.clone(), role)]);
        let created = self.next_id;
        self.shares.insert(
            id.clone(),
            FakeShare {
                volume: volume.to_owned(),
                root: link.clone(),
                members,
                created,
            },
        );
        self.delta.shares.insert(id.clone());
        id
    }

    pub(super) fn owner_of(&self, volume: &str) -> &str {
        match self.volumes.get(volume) {
            Some(volume) => &volume.owner,
            None => &self.username,
        }
    }

    /// The role `user` has on `link`: `None` for the owner of its volume
    /// (who may do anything), the best role of the shares above it
    /// otherwise; [`BackendError::NotFound`] when no share reaches it.
    fn role_of(&self, user: &str, link: &LinkId) -> Result<Option<FakeRole>> {
        let volume = self.volume_of(link);
        if self.owner_of(&volume) == user {
            return Ok(None);
        }
        self.shares
            .values()
            .filter(|share| share.volume == volume && self.is_descendant(link, &share.root))
            .filter_map(|share| share.members.get(user).copied())
            .max_by_key(|role| *role as u8)
            .map(Some)
            .ok_or(BackendError::NotFound)
    }

    /// Whether `user` may read `link`.
    pub(super) fn may_read(&self, user: &str, link: &LinkId) -> bool {
        self.role_of(user, link).is_ok()
    }

    /// `PermissionDenied` unless `user` may change `link`.
    pub(super) fn check_write(&self, user: &str, link: &LinkId) -> Result<()> {
        match self.role_of(user, link)? {
            None => Ok(()),
            Some(role) if role.may_write() => Ok(()),
            Some(_) => Err(BackendError::PermissionDenied),
        }
    }

    pub(super) fn push_change(&mut self, change: FakeChange) {
        self.changes.push(change);
        self.delta.changes += 1;
    }

    pub(super) fn latest_event(&self) -> u64 {
        self.events_base + self.events.len() as u64
    }

    /// The Photos root, if the drive has one.
    pub(super) fn photos_root_if_any(&self) -> Option<LinkId> {
        self.nodes
            .values()
            .find(|node| node.parent.is_none() && node.volume.as_deref() == Some(PHOTOS_VOLUME))
            .map(|node| node.link.clone())
    }

    /// The thumbnail of revision `revision` of photo `link`, when that
    /// revision is the photo's active one.
    pub(super) fn photo_thumbnail(
        &self,
        link: &LinkId,
        revision: &RevisionId,
    ) -> Result<Option<FakeThumbnail>> {
        let node = self.node(link)?;
        let photo = node.photo.as_ref().ok_or(BackendError::NotFound)?;
        if node.active().map(|rev| &rev.id) != Some(revision) {
            return Err(BackendError::NotFound);
        }
        Ok(photo.thumbnail)
    }

    /// The Photos root, made at the first use (named "root", as Proton's).
    pub(super) fn photos_root(&mut self) -> LinkId {
        if let Some(root) = self.photos_root_if_any() {
            return root;
        }
        let link = LinkId::new(self.new_id("photos-root-"));
        self.put_node(Node {
            link: link.clone(),
            parent: None,
            name: "root".into(),
            kind: NodeKind::Folder,
            trashed: false,
            folder_mtime: Some(SystemTime::now()),
            revisions: Vec::new(),
            trashed_at: 0,
            volume: Some(PHOTOS_VOLUME.to_owned()),
            photo: None,
            unverified: BTreeMap::new(),
            keys: 0,
        });
        self.touch(&link);
        link
    }

    /// The timeline: the photos that are no related photo and not trashed,
    /// newest first (ties by link, so pages are stable), each with its
    /// related photos.
    pub(super) fn timeline(&self) -> Vec<TimelineItem> {
        let Some(root) = self.photos_root_if_any() else {
            return Vec::new();
        };
        let in_root = |node: &&Node| {
            node.parent.as_ref() == Some(&root) && !node.trashed && node.photo.is_some()
        };
        let mut related: HashMap<&LinkId, Vec<RelatedPhoto>> = HashMap::new();
        for node in self.nodes.values().filter(in_root) {
            let photo = node.photo.as_ref().expect("filtered");
            if let Some(main) = &photo.main {
                related.entry(main).or_default().push(RelatedPhoto {
                    link: node.link.clone(),
                    capture_time: photo.capture_time,
                });
            }
        }
        let mut items: Vec<TimelineItem> = self
            .nodes
            .values()
            .filter(in_root)
            .filter(|node| {
                node.photo
                    .as_ref()
                    .is_some_and(|photo| photo.main.is_none())
            })
            .map(|node| {
                let photo = node.photo.as_ref().expect("filtered");
                TimelineItem {
                    link: node.link.clone(),
                    capture_time: photo.capture_time,
                    tags: photo.tags.clone(),
                    related: related.remove(&node.link).unwrap_or_default(),
                }
            })
            .collect();
        items.sort_by(|a, b| {
            b.capture_time
                .cmp(&a.capture_time)
                .then_with(|| b.link.cmp(&a.link))
        });
        items
    }

    pub(super) fn is_descendant(&self, node: &LinkId, ancestor: &LinkId) -> bool {
        let mut current = Some(node.clone());
        while let Some(link) = current {
            if &link == ancestor {
                return true;
            }
            current = self.nodes.get(&link).and_then(|n| n.parent.clone());
        }
        false
    }

    fn blob(&self, revision: &RevisionId) -> Option<PathBuf> {
        self.dir
            .as_ref()
            .map(|dir| dir.join("blobs").join(&revision.0))
    }

    /// Where `len` bytes of a revision from `start` are.
    fn locate(&self, revision: &Revision, start: u64, len: u64) -> Result<BlockRead> {
        if let Some(content) = &revision.content {
            let end = (start + len).min(content.len() as u64);
            return Ok(BlockRead::Memory(
                content.slice(start as usize..end as usize),
            ));
        }
        let path = self
            .blob(&revision.id)
            .ok_or_else(|| BackendError::Other(format!("no content for {}", revision.id)))?;
        Ok(BlockRead::Blob { path, start, len })
    }

    /// Block `index` (from 1) of a file's revision.
    pub(super) fn block(
        &self,
        file: &LinkId,
        revision: &RevisionId,
        index: u32,
    ) -> Result<BlockRead> {
        let node = self.nodes.get(file).ok_or(BackendError::NotFound)?;
        let rev = node.revision(revision)?;
        let block = self.block_size as u64;
        let start = u64::from(index)
            .checked_sub(1)
            .map(|i| i * block)
            .filter(|&start| start < rev.size)
            .ok_or(BackendError::NotFound)?;
        self.locate(rev, start, block.min(rev.size - start))
    }

    /// `len` bytes of a revision from `start`, read under the lock (test
    /// helpers only; calls read after releasing it).
    fn read_range(&self, revision: &Revision, start: u64, len: u64) -> Result<Bytes> {
        match self.locate(revision, start, len)? {
            BlockRead::Memory(bytes) => Ok(bytes),
            BlockRead::Blob { path, start, len } => read_blob(&path, start, len),
        }
    }

    pub(super) fn content(&self, revision: &Revision) -> Result<Bytes> {
        self.read_range(revision, 0, revision.size)
    }

    pub(super) fn new_revision(
        &mut self,
        mut staged: Staged,
        meta: &FileMeta,
        client: &FakeClient,
    ) -> Result<(RevisionId, Revision)> {
        if meta.sha1.is_some_and(|sha1| sha1 != staged.sha1) {
            return Err(BackendError::Integrity("content SHA-1 mismatch".into()));
        }
        let id = RevisionId::new(self.new_id("rev-"));
        let content = match staged.content.take() {
            Some(StagedContent::Memory(bytes)) => Some(bytes),
            Some(StagedContent::Blob(tmp)) => {
                let path = self
                    .blob(&id)
                    .expect("blobs are staged only when persisted");
                std::fs::rename(&tmp, &path).map_err(|e| io_error("store blob", e))?;
                None
            }
            None => None,
        };
        let revision = Revision {
            id: id.clone(),
            size: staged.size,
            sha1: staged.sha1,
            mtime: meta.mtime,
            mode: meta.mode.filter(|_| client.claims_mode),
            client_uid: client.uid.clone(),
            sha1_claimed: client.claims_sha1,
            seq: self.next_id,
            unverified: None,
            content,
        };
        Ok((id, revision))
    }

    fn meta(&self) -> Meta {
        Meta {
            next_id: self.next_id,
            quota_max: self.quota_max,
            block_size: self.block_size,
            events_base: self.events_base,
            changes_base: self.changes_base,
            keep_revisions: self.keep_revisions,
            core_events: self.core_events,
        }
    }

    /// Bounds growth after an operation. Returns the revisions whose blobs
    /// are no longer referenced.
    fn retain(&mut self) -> Vec<RevisionId> {
        let mut dropped = Vec::new();
        let keep = self.keep_revisions.max(1);
        for link in self.delta.nodes.clone() {
            if self
                .nodes
                .get(&link)
                .is_some_and(|node| node.revisions.len() > keep)
            {
                self.update_node(&link, |node| {
                    let excess = node.revisions.len() - keep;
                    dropped.extend(node.revisions.drain(..excess).map(|r| r.id));
                });
            }
        }
        if self.delta.trashed {
            let mut trashed: Vec<(u64, LinkId)> = self
                .nodes
                .values()
                .filter(|n| n.trashed)
                .map(|n| (n.trashed_at, n.link.clone()))
                .collect();
            if trashed.len() > KEEP_TRASHED * 2 {
                trashed.sort();
                for (_, link) in &trashed[..trashed.len() - KEEP_TRASHED] {
                    if let Some(node) = self.remove_node(link) {
                        dropped.extend(node.revisions.into_iter().map(|r| r.id));
                    }
                    self.delta.nodes.insert(link.clone());
                }
            }
        }
        if self.events.len() > KEEP_EVENTS * 3 / 2 {
            let cut = self.events.len() - KEEP_EVENTS;
            self.events.drain(..cut);
            self.events_base += cut as u64;
            self.delta.events = self.delta.events.min(self.events.len());
            self.delta.meta = true;
        }
        if self.changes.len() > KEEP_CHANGES * 3 / 2 {
            let cut = self.changes.len() - KEEP_CHANGES;
            self.changes.drain(..cut);
            self.changes_base += cut as u64;
            self.delta.changes = self.delta.changes.min(self.changes.len());
            self.delta.meta = true;
        }
        dropped
    }

    /// Ends an operation: retention, then the journal line (persisted
    /// fakes), then the blobs nothing refers to any more.
    pub(super) fn finish(&mut self) -> Result<()> {
        if self.delta.is_empty() {
            return Ok(());
        }
        let dropped = self.retain();
        let delta = std::mem::take(&mut self.delta);
        let Some(dir) = self.dir.clone() else {
            return Ok(());
        };
        let mut records: Vec<Record> = delta
            .nodes
            .iter()
            .map(|link| match self.nodes.get(link) {
                Some(node) => Record::Node(node.clone()),
                None => Record::Removed(link.clone()),
            })
            .collect();
        records.extend(
            self.events[self.events.len() - delta.events..]
                .iter()
                .cloned()
                .map(Record::Event),
        );
        records.extend(delta.volumes.iter().filter_map(|id| {
            self.volumes
                .get(id)
                .map(|volume| Record::Volume(id.clone(), volume.clone()))
        }));
        records.extend(delta.shares.iter().filter_map(|id| {
            self.shares
                .get(id)
                .map(|share| Record::Share(id.clone(), share.clone()))
        }));
        records.extend(
            self.changes[self.changes.len() - delta.changes..]
                .iter()
                .cloned()
                .map(Record::Change),
        );
        records.push(Record::Meta(self.meta()));
        self.generation += 1;
        let mut line = serde_json::to_vec(&Line {
            generation: self.generation,
            records,
        })
        .map_err(|e| BackendError::Other(format!("fake backend: encode journal: {e}")))?;
        line.push(b'\n');
        let mut journal = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("journal.jsonl"))
            .map_err(|e| io_error("open journal", e))?;
        let length = journal
            .metadata()
            .map_err(|e| io_error("stat journal", e))?
            .len();
        if length > self.journal_offset {
            // A line torn by a killed writer: end it, so ours stays whole.
            line.insert(0, b'\n');
        }
        journal
            .write_all(&line)
            .map_err(|e| io_error("append journal", e))?;
        self.journal_offset = length + line.len() as u64;
        for revision in dropped {
            if let Some(path) = self.blob(&revision) {
                let _ = std::fs::remove_file(path);
            }
        }
        if self.journal_offset > COMPACT_BYTES {
            self.compact()?;
        }
        Ok(())
    }

    /// Writes the whole state as a new snapshot and starts an empty journal.
    /// A crash in between is harmless: journal lines at or below the
    /// snapshot's generation are skipped on load.
    pub(super) fn compact(&mut self) -> Result<()> {
        let Some(dir) = self.dir.clone() else {
            return Ok(());
        };
        let json = serde_json::to_vec(self)
            .map_err(|e| BackendError::Other(format!("fake backend: encode state: {e}")))?;
        write_replace(&dir.join("snapshot.json"), &json)
            .map_err(|e| io_error("save snapshot", e))?;
        write_replace(&dir.join("journal.jsonl"), b"").map_err(|e| io_error("reset journal", e))?;
        self.epoch += 1;
        write_replace(&dir.join("epoch"), self.epoch.to_string().as_bytes())
            .map_err(|e| io_error("save epoch", e))?;
        self.journal_offset = 0;
        Ok(())
    }

    fn apply(&mut self, record: Record) {
        match record {
            Record::Node(node) => self.put_node(node),
            Record::Removed(link) => {
                self.remove_node(&link);
            }
            Record::Event(event) => self.events.push(event),
            Record::Change(change) => self.changes.push(change),
            Record::Volume(id, volume) => {
                self.volumes.insert(id, volume);
            }
            Record::Share(id, share) => {
                self.shares.insert(id, share);
            }
            Record::Meta(meta) => {
                self.next_id = meta.next_id;
                self.quota_max = meta.quota_max;
                self.block_size = meta.block_size;
                self.keep_revisions = meta.keep_revisions;
                self.core_events = self.core_events.max(meta.core_events);
                if meta.events_base > self.events_base {
                    let cut =
                        ((meta.events_base - self.events_base) as usize).min(self.events.len());
                    self.events.drain(..cut);
                    self.events_base = meta.events_base;
                }
                if meta.changes_base > self.changes_base {
                    let cut =
                        ((meta.changes_base - self.changes_base) as usize).min(self.changes.len());
                    self.changes.drain(..cut);
                    self.changes_base = meta.changes_base;
                }
            }
        }
    }

    /// Applies journal lines from byte `from` on; returns the offset after
    /// the last complete line. A line torn by a killed writer is skipped.
    fn replay(&mut self, journal: &[u8], from: u64) -> u64 {
        let mut offset = from as usize;
        while let Some(end) = journal[offset..].iter().position(|b| *b == b'\n') {
            let line = &journal[offset..offset + end];
            offset += end + 1;
            match serde_json::from_slice::<Line>(line) {
                Ok(line) if line.generation > self.generation => {
                    for record in line.records {
                        self.apply(record);
                    }
                    self.generation = line.generation;
                }
                Ok(_) => {}
                Err(error) => {
                    tracing::warn!(%error, "fake backend: skipping a torn journal line");
                }
            }
        }
        offset as u64
    }

    /// Takes over another process's changes before an operation.
    pub(super) fn refresh(&mut self) -> Result<()> {
        let Some(dir) = self.dir.clone() else {
            return Ok(());
        };
        let epoch = read_epoch(&dir)?;
        let journal_len = std::fs::metadata(dir.join("journal.jsonl"))
            .map(|m| m.len())
            .unwrap_or(0);
        if epoch != self.epoch || journal_len < self.journal_offset {
            let loaded = load_state(&dir)?;
            self.take_persisted(loaded);
            return Ok(());
        }
        if journal_len > self.journal_offset {
            // Only the lines after ours: rereading the whole journal makes
            // buffers of growing size, which glibc keeps (D049).
            let mut tail = Vec::new();
            std::fs::File::open(dir.join("journal.jsonl"))
                .and_then(|mut file| {
                    file.seek(SeekFrom::Start(self.journal_offset))?;
                    file.read_to_end(&mut tail)
                })
                .map_err(|e| io_error("read journal", e))?;
            self.journal_offset += self.replay(&tail, 0);
        }
        Ok(())
    }

    /// Replaces the persisted part of the state, keeping what is per
    /// process (faults, latency, page size).
    fn take_persisted(&mut self, loaded: State) {
        let State {
            generation,
            epoch,
            journal_offset,
            username,
            root,
            nodes,
            events,
            changes,
            volumes,
            shares,
            events_base,
            changes_base,
            next_id,
            quota_max,
            block_size,
            keep_revisions,
            children,
            used,
            ..
        } = loaded;
        self.volumes = volumes;
        self.shares = shares;
        self.generation = generation;
        self.epoch = epoch;
        self.journal_offset = journal_offset;
        self.username = username;
        self.root = root;
        self.nodes = nodes;
        self.events = events;
        self.changes = changes;
        self.events_base = events_base;
        self.changes_base = changes_base;
        self.next_id = next_id;
        self.quota_max = quota_max;
        self.block_size = block_size;
        self.keep_revisions = keep_revisions;
        self.children = children;
        self.used = used;
    }
}

fn read_epoch(dir: &Path) -> Result<u64> {
    match std::fs::read_to_string(dir.join("epoch")) {
        Ok(text) => text
            .trim()
            .parse()
            .map_err(|_| BackendError::Other("fake backend: corrupt epoch file".into())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(error) => Err(io_error("read epoch", error)),
    }
}

/// The snapshot plus the journal.
pub(super) fn load_state(dir: &Path) -> Result<State> {
    let parse = |path: PathBuf| -> Result<State> {
        let json = std::fs::read(&path).map_err(|e| io_error("read state", e))?;
        serde_json::from_slice(&json).map_err(|e| {
            BackendError::Other(format!("fake backend: corrupt {}: {e}", path.display()))
        })
    };
    let mut state = if dir.join("snapshot.json").exists() {
        parse(dir.join("snapshot.json"))?
    } else {
        State::empty()
    };
    state.dir = Some(dir.to_owned());
    state.epoch = read_epoch(dir)?;
    state.reindex();
    match std::fs::read(dir.join("journal.jsonl")) {
        Ok(journal) => state.journal_offset = state.replay(&journal, 0),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(io_error("read journal", error)),
    }
    Ok(state)
}
