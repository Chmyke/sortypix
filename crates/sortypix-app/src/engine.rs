//! ROLE: Couples physical transactions to pure session state across folders.
//! OWNER: One engine lives on the application worker, never on the UI thread.
use crate::{
    catalog::{
        PhotoMetadata, PhysicalPhoto, photos_of, read_metadata, scan_names, scan_names_with,
    },
    storage::Storage,
};
use sortypix_core::{Choice, Decision, Photo, PhotoId, Session, Status, all};
use sortypix_i18n::{t, tf, tn};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
/// What is listed so far of a folder being opened, with ids and quarter turns.
pub struct Partial {
    pub root: PathBuf,
    pub photos: Vec<PhysicalPhoto>,
    pub turns: Vec<u8>,
    pub undo_count: usize,
}
/// What a refresh found in the open folder.
#[derive(Debug, Default)]
pub struct Refreshed {
    pub added: usize,
    pub removed: usize,
    /// Files of the photos that are new or whose files changed: whatever was kept under these
    /// paths (previews, analysis) may show an older file.
    pub read: Vec<PathBuf>,
}
/// Photo ids by key (first member). A file found under the name of a photo already sorted is
/// another photo: it gets an id of its own.
#[derive(Default)]
struct Identities {
    ids: BTreeMap<PathBuf, PhotoId>,
    next: u64,
}
impl Identities {
    fn of(&mut self, key: &Path, session: &Session) -> PhotoId {
        if let Some(&id) = self.ids.get(key)
            && session
                .photo(id)
                .is_none_or(|photo| photo.status == Status::Pending)
        {
            return id;
        }
        let id = PhotoId(self.next);
        self.next += 1;
        self.ids.insert(key.to_path_buf(), id);
        id
    }
}
struct Gesture {
    physical: bool,
    logical: bool,
    /// A file turned on disk (see [`crate::rotation`]).
    file: Option<FileTurn>,
}
struct FileTurn {
    path: PathBuf,
    turned: crate::rotation::Turned,
}
#[derive(Default)]
pub struct Engine {
    root: Option<PathBuf>,
    catalog: Vec<PhysicalPhoto>,
    ids: Identities,
    /// Sorting time of every photo read so far, by its key, so an undo can put a photo back
    /// in its place without listing the folder again.
    timestamps: BTreeMap<PathBuf, i64>,
    session: Session,
    storage: Storage,
    history: Vec<Gesture>,
    recovery_pending: bool,
    /// The open folder is on a read-only volume (locked card, disc, protected share).
    read_only: bool,
    /// Files whose image changed since the last call to [`Engine::take_changed`].
    changed: Vec<PathBuf>,
    /// Decisions the last [`Engine::sort`] carried out, so the interface lights a folder only
    /// for a move that happened.
    moved: Vec<Decision>,
}
/// Shown when the folder opens and when a gesture is refused.
pub fn read_only_message() -> String {
    t("This folder is read-only (locked card, disc or protected drive): its photos can be viewed, not sorted.").into()
}
impl Engine {
    pub fn open(&mut self, root: &Path) -> Result<(), String> {
        self.open_provisional(root)?;
        let metadata = read_metadata(&self.catalog);
        self.apply_metadata(metadata);
        Ok(())
    }
    pub fn open_provisional(&mut self, root: &Path) -> Result<(), String> {
        self.open_provisional_with(root, |_| {})
    }
    /// `open_provisional`, handing `partial` the photos listed so far while a large folder is
    /// read.
    pub fn open_provisional_with(
        &mut self,
        root: &Path,
        mut partial: impl FnMut(Partial),
    ) -> Result<(), String> {
        let root = root.canonicalize().map_err(|e| {
            tf(
                "Cannot open {folder}: {error}",
                &[("folder", &root.display()), ("error", &e)],
            )
        })?;
        let (ids, session, undo_count) = (&mut self.ids, &self.session, self.history.len());
        let mut photos = scan_names_with(&root, |mut photos| {
            for photo in &mut photos {
                photo.id = ids.of(&photo.members[0], session);
            }
            let turns = photos
                .iter()
                .map(|p| session.photo(p.id).map_or(0, |p| p.quarter_turns))
                .collect();
            partial(Partial {
                root: root.clone(),
                photos,
                turns,
                undo_count,
            });
        })?;
        self.read_only = crate::storage::read_only(&root);
        self.identify(&mut photos);
        self.root = Some(root);
        self.catalog = photos;
        self.timestamps.clear();
        Ok(())
    }
    /// Lists the open folder again: photos that arrived, left or changed since. The others
    /// keep their id, turns and metadata, the history is untouched, and only the new or
    /// changed photos are read. An unreachable folder changes nothing.
    pub fn refresh(&mut self) -> Result<Refreshed, String> {
        if self.recovery_pending {
            return Err(t("Finish the recovery with Undo first.").into());
        }
        let root = self.root.clone().ok_or(t("No folder is open"))?;
        let mut photos = scan_names(&root)?;
        self.identify(&mut photos);
        let mut known: BTreeMap<_, _> = std::mem::take(&mut self.catalog)
            .into_iter()
            .map(|photo| (photo.id, photo))
            .collect();
        let mut refreshed = Refreshed::default();
        let (mut unchanged, mut read) = (Vec::new(), Vec::new());
        for mut photo in photos {
            let before = known.remove(&photo.id);
            if before.is_none() {
                refreshed.added += 1;
            }
            match before.filter(|before| before.same_files(&photo)) {
                Some(before) => {
                    photo.aspect_ratio = before.aspect_ratio;
                    photo.capture_time = before.capture_time;
                    unchanged.push(photo);
                }
                None => read.push(photo),
            }
        }
        refreshed.removed = known.len();
        refreshed.read = read.iter().flat_map(|p| p.members.to_vec()).collect();
        let metadata = read_metadata(&read);
        Self::fill(&mut read, &mut self.timestamps, metadata);
        self.catalog = unchanged;
        self.catalog.extend(read);
        self.sort_catalog();
        Ok(refreshed)
    }
    fn identify(&mut self, photos: &mut [PhysicalPhoto]) {
        for photo in photos {
            photo.id = self.ids.of(&photo.members[0], &self.session);
            self.session.register(Photo {
                id: photo.id,
                status: Status::Pending,
                quarter_turns: 0,
            });
        }
    }
    /// Added to what is known: a photo a refresh or an undo read meanwhile keeps its time.
    pub fn apply_metadata(&mut self, metadata: Vec<PhotoMetadata>) {
        Self::fill(&mut self.catalog, &mut self.timestamps, metadata);
        self.sort_catalog();
    }
    fn fill(
        photos: &mut [PhysicalPhoto],
        timestamps: &mut BTreeMap<PathBuf, i64>,
        metadata: Vec<PhotoMetadata>,
    ) {
        let mut fields: BTreeMap<_, _> = metadata
            .into_iter()
            .map(|value| {
                timestamps.insert(value.key.clone(), value.timestamp);
                (value.key, (value.aspect_ratio, value.capture_time))
            })
            .collect();
        for photo in photos {
            if let Some((aspect_ratio, capture_time)) = fields.remove(&photo.members[0]) {
                photo.aspect_ratio = aspect_ratio;
                photo.capture_time = capture_time;
            }
        }
    }
    /// Oldest first, then by name: the order of the listing for photos of one time.
    fn sort_catalog(&mut self) {
        let timestamps = &self.timestamps;
        let timestamp = |photo: &PhysicalPhoto| timestamps.get(&photo.members[0]).copied();
        self.catalog.sort_by(|a, b| {
            timestamp(a)
                .unwrap_or(0)
                .cmp(&timestamp(b).unwrap_or(0))
                .then_with(|| a.members[0].cmp(&b.members[0]))
        });
    }
    /// Puts files an undo brought back into the catalog, at their place, reading only them.
    fn restore(&mut self, restored: Vec<PathBuf>) {
        if restored.is_empty() {
            return;
        }
        let files: Vec<_> = restored
            .into_iter()
            .map(|path| {
                let metadata = std::fs::metadata(&path).ok();
                crate::catalog::listed(path, metadata)
            })
            .collect();
        let present: BTreeSet<_> = self.catalog.iter().map(|p| p.id).collect();
        let mut photos = photos_of(&files);
        for photo in &mut photos {
            photo.id = self.ids.of(&photo.members[0], &self.session);
        }
        photos.retain(|photo| !present.contains(&photo.id));
        let metadata = read_metadata(&photos);
        Self::fill(&mut photos, &mut self.timestamps, metadata);
        self.catalog.extend(photos);
        self.sort_catalog();
    }
    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }
    pub fn photos(&self) -> Vec<PhysicalPhoto> {
        self.catalog.clone()
    }
    pub fn decide(&mut self, ids: &[PhotoId], decision: Decision) -> Result<(), String> {
        self.sort(&all(ids, decision))
    }
    /// Moves each photo where its decision says: one gesture, one undo.
    pub fn sort(&mut self, choices: &[Choice]) -> Result<(), String> {
        self.moved.clear();
        if self.recovery_pending {
            return Err(t("Finish the recovery with Undo first.").into());
        }
        let ids: BTreeSet<PhotoId> = choices.iter().map(|(id, _)| *id).collect();
        if choices.is_empty() || ids.len() != choices.len() {
            return Err(t("Nothing to sort").into());
        }
        if self.read_only {
            return Err(read_only_message());
        }
        let gone = self.forget_vanished(&ids);
        if gone.len() == choices.len() {
            return Err(vanished_message(gone.len()));
        }
        let lookup: BTreeMap<_, _> = self.catalog.iter().map(|p| (p.id, p)).collect();
        let photos = choices
            .iter()
            .filter(|(id, _)| !gone.contains(id))
            .map(|(id, decision)| {
                lookup
                    .get(id)
                    .map(|photo| ((*photo).clone(), *decision))
                    .ok_or(t("This photo is no longer available").to_owned())
            })
            .collect::<Result<Vec<_>, _>>()?;
        if photos.iter().any(|(photo, _)| {
            self.session
                .photo(photo.id)
                .is_none_or(|p| p.status != Status::Pending)
        }) {
            return Err(t("This photo is already sorted").into());
        }
        let before = self.storage.undo_count();
        let report = self.storage.apply(&photos);
        // The photos that moved are the first ones: a failure stops the gesture.
        let done: Vec<Choice> = photos[..report.completed.len()]
            .iter()
            .map(|(photo, decision)| (photo.id, *decision))
            .collect();
        self.moved = done.iter().map(|(_, decision)| *decision).collect();
        let logical = !done.is_empty();
        if logical {
            self.session.decide(&done)?;
        }
        if self.storage.undo_count() > before {
            self.history.push(Gesture {
                physical: true,
                logical,
                file: None,
            });
        }
        let completed: BTreeSet<_> = report.completed.into_iter().collect();
        self.catalog.retain(|p| !completed.contains(&p.id));
        self.recovery_pending = !report.errors.is_empty() && self.storage.undo_count() > before;
        let mut errors = report.errors;
        if !gone.is_empty() {
            errors.push(vanished_message(gone.len()));
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("\n"))
        }
    }
    pub fn read_only(&self) -> bool {
        self.read_only
    }
    /// Files removed by another program since the listing leave their photo; a photo with no
    /// file left leaves the folder (returned), without a gesture to undo.
    fn forget_vanished(&mut self, wanted: &BTreeSet<PhotoId>) -> BTreeSet<PhotoId> {
        let mut gone = BTreeSet::new();
        for photo in self.catalog.iter_mut().filter(|p| wanted.contains(&p.id)) {
            std::sync::Arc::make_mut(&mut photo.members)
                .retain(|m| std::fs::symlink_metadata(m).is_ok());
            if photo.members.is_empty() {
                gone.insert(photo.id);
            }
        }
        self.catalog.retain(|p| !gone.contains(&p.id));
        gone
    }
    /// Turns a photo a quarter. A JPEG, TIFF, PNG or BMP file is turned on disk, losslessly;
    /// other formats (camera RAW, HEIC...) are never written and turn only on screen.
    pub fn rotate(&mut self, id: PhotoId, clockwise: bool) -> Result<(), String> {
        if self.recovery_pending {
            return Err(t("Finish the recovery with Undo first.").into());
        }
        let photo = self
            .catalog
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or(t("This photo is no longer available"))?;
        let source = photo.display_source(false).to_path_buf();
        if crate::rotation::method(&source).is_some() {
            if self.read_only {
                return Err(read_only_message());
            }
            let turned = crate::rotation::turn(&source, clockwise)
                .map_err(|e| tf("Could not turn the photo: {error}", &[("error", &e)]))?;
            photo.aspect_ratio = 1. / photo.aspect_ratio;
            self.changed.push(source.clone());
            self.history.push(Gesture {
                physical: false,
                logical: false,
                file: Some(FileTurn {
                    path: source,
                    turned,
                }),
            });
            return Ok(());
        }
        self.session.rotate(id, clockwise)?;
        self.history.push(Gesture {
            physical: false,
            logical: true,
            file: None,
        });
        Ok(())
    }
    pub fn undo(&mut self) -> Result<(), String> {
        let last = self.history.last().ok_or(t("Nothing to undo"))?;
        let mut restored = Vec::new();
        if let Some(turn) = &last.file {
            crate::rotation::turn_back(&turn.path, &turn.turned)
                .map_err(|e| tf("Could not turn the photo back: {error}", &[("error", &e)]))?;
            if let Some(photo) = self
                .catalog
                .iter_mut()
                .find(|p| p.display_source(false) == turn.path)
            {
                photo.aspect_ratio = 1. / photo.aspect_ratio;
            }
            self.changed.push(turn.path.clone());
        }
        if last.physical {
            let report = self.storage.undo();
            if !report.errors.is_empty() {
                self.recovery_pending = true;
                return Err(report.errors.join("\n"));
            }
            restored = report.restored;
        }
        if last.logical {
            self.session.undo()?;
        }
        self.history.pop();
        self.recovery_pending = false;
        // Only the files that came back are read: the folder is not listed again.
        self.restore(restored);
        Ok(())
    }
    pub fn turns(&self, id: PhotoId) -> u8 {
        self.session.photo(id).map_or(0, |p| p.quarter_turns)
    }
    pub fn undo_count(&self) -> usize {
        self.history.len()
    }
    /// Files whose image changed (turned on disk) since the last call.
    pub fn take_changed(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.changed)
    }
    /// The last gesture moved a photo this way.
    pub fn moved(&self, decision: Decision) -> bool {
        self.moved.contains(&decision)
    }
}
fn vanished_message(count: usize) -> String {
    tn(
        count,
        "That photo was removed by another program: it has left the grid.",
        "{n} photos were removed by another program: they have left the grid.",
    )
}
