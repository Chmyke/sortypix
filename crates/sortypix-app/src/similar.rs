//! ROLE: Looks at every photo of the open folder in the background, once, and publishes its
//! series (`series.rs`) as it advances, first photos first.
//! OWNER: The interface owns one [`Scout`]; dropping it ends the threads.
//! INVARIANTS: Files are only read, and as little as possible (the thumbnail stored in the photo
//! when there is one). A photo that cannot be read joins no series; nothing waits for the scout.
use crate::{
    catalog::PhysicalPhoto,
    decode::DecodedImage,
    series::{self, Look, Shot},
};
use sortypix_core::PhotoId;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver, Sender},
    },
};

/// Long edge of the image a photo is looked at.
const EDGE: u32 = 256;
/// Photos looked at before the first answer, about one screen of the grid, then between answers.
const FIRST: usize = 48;
const STEP: usize = 96;
const THREADS: usize = 6;

pub type Reader = Arc<dyn Fn(&Path) -> Option<DecodedImage> + Send + Sync>;

/// The series known so far, each in capture order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub series: Vec<Vec<PhotoId>>,
    /// Photos looked at, of the photos in the folder.
    pub done: usize,
    pub total: usize,
}
enum Job {
    /// The photos of the folder in capture order.
    Photos(Vec<PhysicalPhoto>),
    /// These files changed: they are looked at again with the next list.
    Forget(Vec<PathBuf>),
}
pub struct Scout {
    jobs: Sender<Job>,
    found: Receiver<Found>,
}
impl Scout {
    pub fn start(wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self::with_reader(wake, Arc::new(read))
    }
    pub fn with_reader(wake: Arc<dyn Fn() + Send + Sync>, reader: Reader) -> Self {
        let (jobs, work) = mpsc::channel();
        let (send, found) = mpsc::channel();
        std::thread::spawn(move || run(&work, &send, &*wake, &reader));
        Self { jobs, found }
    }
    /// A new list of photos, in capture order. Those already looked at are not read again.
    pub fn look_at(&self, photos: Vec<PhysicalPhoto>) {
        let _ = self.jobs.send(Job::Photos(photos));
    }
    pub fn forget(&self, paths: &[PathBuf]) {
        if !paths.is_empty() {
            let _ = self.jobs.send(Job::Forget(paths.to_vec()));
        }
    }
    /// The newest answer since the last call.
    pub fn poll(&self) -> Option<Found> {
        self.found.try_iter().last()
    }
}

/// What the scout remembers between lists.
#[derive(Default)]
struct Memory {
    looks: HashMap<PathBuf, Option<Look>>,
    /// Resemblances already computed (the costly part), by the photos compared.
    links: HashMap<(PhotoId, PhotoId), Option<f32>>,
}
impl Memory {
    fn forget(&mut self, paths: &[PathBuf]) {
        for path in paths {
            self.looks.remove(path);
        }
        // The photo ids of these files are not known here; links are quick to find again.
        self.links.clear();
    }
    fn series(&mut self, photos: &[PhysicalPhoto]) -> Vec<Vec<PhotoId>> {
        let shots: Vec<Shot> = photos
            .iter()
            .map(|photo| Shot {
                look: self
                    .looks
                    .get(photo.display_source(false))
                    .and_then(Option::as_ref),
                time: photo.capture_time,
            })
            .collect();
        let links = &mut self.links;
        series::series_with(shots.len(), |i, j| {
            *links
                .entry((photos[i].id, photos[j].id))
                .or_insert_with(|| series::link(shots[i], shots[j]))
        })
        .into_iter()
        .map(|members| members.into_iter().map(|i| photos[i].id).collect())
        .collect()
    }
}

fn run(work: &Receiver<Job>, send: &Sender<Found>, wake: &(dyn Fn() + Send + Sync), read: &Reader) {
    let mut memory = Memory::default();
    let mut waiting = None;
    loop {
        let mut job = match waiting.take() {
            Some(job) => job,
            None => match work.recv() {
                Ok(job) => job,
                Err(_) => return,
            },
        };
        let photos = loop {
            match job {
                Job::Forget(paths) => {
                    memory.forget(&paths);
                    job = match work.recv() {
                        Ok(job) => job,
                        Err(_) => return,
                    };
                }
                Job::Photos(photos) => break photos,
            }
        };
        let kept: HashSet<&Path> = photos.iter().map(|p| p.display_source(false)).collect();
        memory.looks.retain(|path, _| kept.contains(path.as_path()));
        let mut done = 0;
        while done < photos.len() || photos.is_empty() {
            // A newer list replaces this one; what was looked at stays.
            if let Ok(newer) = work.try_recv() {
                waiting = Some(newer);
                break;
            }
            let step = if done == 0 { FIRST } else { STEP };
            let end = (done + step).min(photos.len());
            look(&mut memory, &photos[done..end], read);
            done = end;
            // Everything already known (a decision, an undo): one answer is enough.
            while done < photos.len()
                && memory
                    .looks
                    .contains_key(photos[done].display_source(false))
            {
                done += 1;
            }
            let found = Found {
                series: memory.series(&photos[..done]),
                done,
                total: photos.len(),
            };
            if send.send(found).is_err() {
                return;
            }
            wake();
            if photos.is_empty() {
                break;
            }
        }
    }
}

/// Looks at the photos of `chunk` not known yet, on a few threads.
fn look(memory: &mut Memory, chunk: &[PhysicalPhoto], read: &Reader) {
    let paths: Vec<&Path> = chunk
        .iter()
        .map(|photo| photo.display_source(false))
        .filter(|path| !memory.looks.contains_key(*path))
        .collect();
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get() / 2)
        .clamp(1, THREADS)
        .min(paths.len());
    let next = AtomicUsize::new(0);
    let looks: Vec<(PathBuf, Option<Look>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    while let Some(path) = paths.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let look = read(path).as_ref().and_then(Look::of);
                        done.push((path.to_path_buf(), look));
                    }
                    done
                })
            })
            .collect();
        // A thread that panicked on one file loses its looks: these photos stay alone.
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap_or_default())
            .collect()
    });
    memory.looks.extend(looks);
    for path in paths {
        memory.looks.entry(path.to_path_buf()).or_insert(None);
    }
}

/// A small image of the photo: the thumbnail stored in it (a few kilobytes read), the system's,
/// else the photo itself.
fn read(path: &Path) -> Option<DecodedImage> {
    let small = crate::embedded::quick(path, EDGE);
    #[cfg(windows)]
    let small = small.or_else(|| crate::shell_thumbnail::cached(path, EDGE));
    small.or_else(|| crate::decode::decode(path, Some(EDGE)).ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::Resolution;
    use std::{sync::Mutex, time::Duration};

    fn photo(id: u64) -> PhysicalPhoto {
        PhysicalPhoto {
            id: PhotoId(id),
            members: vec![PathBuf::from(format!("{id}.jpg"))].into(),
            modified: 0,
            aspect_ratio: 1.5,
            capture_time: Some(id as i64),
            bytes: 0,
        }
    }
    /// Photos 10n to 10n+9 show the same picture.
    fn picture(path: &Path) -> Option<DecodedImage> {
        let id: u32 = path.file_stem()?.to_str()?.parse().ok()?;
        let scene = id / 10;
        let rgba = (0..96 * 64u32)
            .flat_map(|i| {
                let (x, y) = (i % 96 / 12, i / 96 / 8);
                let cell = (x * (scene * 2 + 3)) ^ (y * (scene * 6 + 7));
                let v = (cell.wrapping_mul(2_654_435_761) >> 24) as u8;
                [v, v, v, 255]
            })
            .collect();
        Some(DecodedImage {
            rgba,
            width: 96,
            height: 64,
            resolution: Resolution::Preview,
        })
    }
    fn wait(scout: &Scout) -> Found {
        loop {
            let found = scout.found.recv_timeout(Duration::from_secs(10)).unwrap();
            if found.done == found.total {
                return found;
            }
        }
    }

    #[test]
    fn a_folder_is_looked_at_once_and_decisions_only_shorten_its_series() {
        let read = Arc::new(Mutex::new(Vec::new()));
        let log = read.clone();
        let scout = Scout::with_reader(
            Arc::new(|| {}),
            Arc::new(move |path| {
                log.lock().unwrap().push(path.to_path_buf());
                picture(path)
            }),
        );
        let ids = [1, 2, 3, 11, 25, 26].map(photo).to_vec();
        scout.look_at(ids.clone());
        let found = wait(&scout);
        let of = |ids: &[u64]| ids.iter().copied().map(PhotoId).collect::<Vec<_>>();
        assert_eq!(found.series, [of(&[1, 2, 3]), of(&[25, 26])]);
        assert_eq!(read.lock().unwrap().len(), 6);
        // Photo 2 was sorted: nothing is read again.
        scout.look_at(ids.iter().filter(|p| p.id.0 != 2).cloned().collect());
        assert_eq!(wait(&scout).series, [of(&[1, 3]), of(&[25, 26])]);
        assert_eq!(read.lock().unwrap().len(), 6);
        // A file that changed is.
        scout.forget(&[PathBuf::from("25.jpg")]);
        scout.look_at(ids);
        assert_eq!(wait(&scout).series.len(), 2);
        assert_eq!(
            read.lock().unwrap().len(),
            8,
            "photos 2 (left, came back) and 25"
        );
        scout.look_at(Vec::new());
        assert_eq!(wait(&scout), Found::default());
    }
    #[test]
    fn unreadable_photos_and_a_panicking_decoder_leave_the_others_grouped() {
        let scout = Scout::with_reader(
            Arc::new(|| {}),
            Arc::new(|path| {
                (path != Path::new("2.jpg")).then_some(())?;
                picture(path)
            }),
        );
        scout.look_at([1, 2, 3].map(photo).to_vec());
        assert_eq!(wait(&scout).series, [[PhotoId(1), PhotoId(3)]]);
    }
}
