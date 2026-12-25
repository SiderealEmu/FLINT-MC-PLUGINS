//! The files of the map, written on another core. A disk that is busy keeps whoever writes waiting,
//! at times for a fifth of a second and more, and the whole game would wait along. Tiles are packed
//! there too: that takes some milliseconds for each. The same job makes what comes of them (`far`).

use crate::far::Far;
use flint_plugin::prelude::*;
use flint_plugin::warn;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::rc::Rc;

/// The job that writes files.
pub const JOB: &str = "write";
/// The job that clears away the maps of a world that is gone.
pub const CLEAR: &str = "clear";
/// Where those lie until then.
const OLD: &str = "/old";
/// Files for one job, in bytes (one more may go over).
const MOST: usize = 4 << 20;
/// So many bytes may be on their way as they are (a flat tile has 115 KB). When the disk is far behind,
/// the rest is packed at once: a plugin has little memory.
const WAIT_MOST: usize = 8 << 20;
/// What waits is gathered for this many ticks, since each job starts a copy of the plugin.
const EVERY: u64 = 10;

type Waiting = BTreeMap<String, Rc<Vec<u8>>>;

/// What came of a job.
#[derive(Debug, PartialEq)]
pub struct Over {
    /// The files that changed.
    pub new: Vec<String>,
    /// What is still to be made, as the job failed.
    pub undone: Far,
}

fn in_place(batch: &Waiting, undone: Far, why: &str) -> Over {
    warn!("the map's files are written while the game waits: {why}");
    Over { new: write_all(batch), undone }
}

/// Files on their way to the disk. Until they are there they are read from here.
#[derive(Default)]
pub struct Files {
    waiting: Waiting,
    /// The job under way, what it writes, and what it makes.
    going: Option<(u32, Waiting, Far)>,
    clock: u64,
}

impl Files {
    pub fn put(&mut self, path: String, data: Vec<u8>) {
        let going = self.going.iter().flat_map(|g| g.1.values());
        let full = self.waiting.values().chain(going).map(|d| d.len()).sum::<usize>() + data.len() > WAIT_MOST;
        self.waiting.insert(path, Rc::new(if full { packed(&data).into_owned() } else { data }));
    }

    fn on_the_way(&self, path: &str) -> Option<&Rc<Vec<u8>>> {
        self.waiting.get(path).or_else(|| self.going.as_ref()?.1.get(path))
    }

    /// `there`: whether the disk has it. Even the question whether a file is there takes up to half a
    /// second while others are written, so it is never asked while the game waits.
    pub fn read(&self, path: &str, there: bool) -> Option<Rc<Vec<u8>>> {
        self.on_the_way(path).cloned().or_else(|| there.then(|| std::fs::read(path).ok())?.map(Rc::new))
    }

    /// Now and then a job can go: whether it is time.
    pub fn due(&mut self) -> bool {
        self.clock += 1;
        self.going.is_none() && self.clock % EVERY == 0
    }

    /// What the next job writes.
    pub fn next(&mut self) -> Waiting {
        if self.waiting.is_empty() { Waiting::new() } else { self.batch() }
    }

    /// Whether a file waits for a later job.
    pub fn waits(&self, path: &str) -> bool {
        self.waiting.contains_key(path)
    }

    /// What the job under way makes besides.
    pub fn making(&self) -> Option<&Far> {
        self.going.as_ref().map(|g| &g.2)
    }

    /// Send off a job. When there can be none, the files are written here and now.
    pub fn send(&mut self, batch: Waiting, far: Far) -> Option<Over> {
        if batch.is_empty() && far.is_empty() {
            return None;
        }
        match server::start_job(JOB, &pack(&batch, &far)) {
            Ok(job) => {
                self.going = Some((job, batch, far));
                None
            }
            Err(e) => Some(in_place(&batch, far, &e)),
        }
    }

    /// What goes next. The state of the drawing goes last, on its own: it says which files are
    /// done.
    fn batch(&mut self) -> Waiting {
        let mut batch = Waiting::new();
        let mut size = 0;
        while size < MOST {
            let Some(k) = self.waiting.keys().find(|k| *k != crate::render::STATE).cloned() else { break };
            let Some((k, data)) = self.waiting.remove_entry(&k) else { break };
            size += data.len();
            batch.insert(k, data);
        }
        if batch.is_empty() { std::mem::take(&mut self.waiting) } else { batch }
    }

    /// A job is over.
    pub fn done(&mut self, job: u32, end: Result<Vec<u8>, String>) -> Option<Over> {
        let (_, batch, far) = self.going.take_if(|g| g.0 == job)?;
        Some(match end {
            Ok(names) => Over { new: String::from_utf8_lossy(&names).lines().map(String::from).collect(), undone: Far::default() },
            Err(e) => in_place(&batch, far, &e),
        })
    }

    /// Write everything here and now: the plugin ends.
    pub fn finish(&mut self) {
        if let Some((job, batch, _)) = self.going.take() {
            server::cancel_job(job);
            write_all(&batch);
        }
        write_all(&std::mem::take(&mut self.waiting));
    }
}

/// The maps drawn so far show another world. They are out of the way at once, and drawn anew.
pub fn begin_anew(tiles: &str) {
    let _ = std::fs::remove_file(crate::render::STATE);
    if !std::fs::exists(tiles).unwrap_or(false) {
        return;
    }
    let to = (0..).map(|n| format!("{OLD}/{n}")).find(|p| !std::fs::exists(p).unwrap_or(false)).unwrap_or_default();
    if let Err(e) = std::fs::create_dir_all(OLD).and_then(|()| std::fs::rename(tiles, to)) {
        warn!("the map still shows the world before in places, as its files cannot be moved: {e}");
    }
}

/// Clears old maps away, if there are any. What a job does not manage is left to the next start.
pub fn clear_old() {
    if std::fs::exists(OLD).unwrap_or(false)
        && let Err(e) = server::start_job(CLEAR, &[])
    {
        warn!("the maps of another world stay on the disk for now: {e}");
    }
}

pub fn clear() -> Result<Vec<u8>, String> {
    std::fs::remove_dir_all(OLD).map(|()| Vec::new()).map_err(|e| e.to_string())
}

fn pack(files: &Waiting, far: &Far) -> Vec<u8> {
    let far = serde_json::to_vec(far).unwrap_or_default();
    let mut out = Vec::with_capacity(far.len() + 4 + files.iter().map(|(k, d)| k.len() + d.len() + 8).sum::<usize>());
    for part in std::iter::once(far.as_slice()).chain(files.iter().flat_map(|(k, d)| [k.as_bytes(), d.as_slice()])) {
        out.extend((part.len() as u32).to_le_bytes());
        out.extend(part);
    }
    out
}

fn unpack(mut from: &[u8]) -> Option<(Waiting, Far)> {
    let mut part = || {
        let (len, rest) = from.split_first_chunk::<4>()?;
        let (part, rest) = rest.split_at_checked(u32::from_le_bytes(*len) as usize)?;
        from = rest;
        Some(part.to_vec())
    };
    let far = serde_json::from_slice(&part()?).ok()?;
    let mut files = Waiting::new();
    while let Some(name) = part() {
        files.insert(String::from_utf8(name).ok()?, Rc::new(part()?));
    }
    from.is_empty().then_some((files, far))
}

/// What the job does: write the files, then make what comes of them, and say which files changed,
/// a line each.
pub fn run(input: &[u8]) -> Result<Vec<u8>, String> {
    let (files, far) = unpack(input).ok_or("these are no files")?;
    let mut new = write_all(&files);
    new.extend(far.make());
    Ok(new.join("\n").into_bytes())
}

/// A file as it goes to the disk: tiles are deflated, what is so already or is no tile stays.
pub fn packed(data: &[u8]) -> Cow<'_, [u8]> {
    if data.starts_with(b"FM") { Cow::Owned(miniz_oxide::deflate::compress_to_vec_zlib(data, 6)) } else { Cow::Borrowed(data) }
}

fn write_all(files: &Waiting) -> Vec<String> {
    files.iter().filter_map(|(path, data)| write_new(path, data)).collect()
}

/// Write a file, unless it is so already: its path, if it is new. Often what changed in the world
/// cannot be seen on the map.
pub fn write_new(path: &str, data: &[u8]) -> Option<String> {
    let data = packed(data);
    if std::fs::read(path).ok().as_deref() == Some(&*data) {
        return None;
    }
    write(path, &data).inspect_err(|e| warn!("cannot write {path}: {e}")).ok().map(|()| path.into())
}

fn write(path: &str, data: &[u8]) -> std::io::Result<()> {
    // Put in place whole, so that no browser reads half a file.
    let part = format!("{path}.part");
    std::fs::write(&part, data)
        .or_else(|_| {
            // The folder is not there yet.
            std::fs::create_dir_all(path.rsplit_once('/').map_or("/", |p| p.0))?;
            std::fs::write(&part, data)
        })
        .and_then(|()| std::fs::rename(&part, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_reach_a_job_whole_and_are_written_when_they_changed() {
        let dir = std::env::temp_dir().join(format!("maps-files-{}", std::process::id()));
        let path = |n: &str| dir.join(n).to_str().unwrap().to_string();
        let files: Waiting = [(path("a/1.fmt"), vec![1, 2, 3]), (path("b.fmt"), vec![])].map(|(k, d)| (k, Rc::new(d))).into();
        let far = Far { zooms: vec![((0, crate::render::Layer::Caves, 1, -2, 3), 5)], meshes: vec![((1, 0, -1), 7)], beside: vec![((1, 0, 0), 8)] };
        let packed = pack(&files, &far);
        assert_eq!(unpack(&packed), Some((files.clone(), far)));
        assert_eq!(unpack(&packed[..packed.len() - 1]), None);
        let packed = pack(&files, &Far::default());
        assert_eq!(run(&packed).unwrap(), format!("{}\n{}", path("a/1.fmt"), path("b.fmt")).into_bytes());
        assert_eq!(std::fs::read(path("a/1.fmt")).unwrap(), [1, 2, 3]);
        assert_eq!(run(&packed).unwrap(), b"", "nothing is new");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn what_waits_is_read_from_memory_and_the_state_goes_last() {
        let mut f = Files::default();
        f.put(crate::render::STATE.into(), vec![9]);
        f.put("/web/tiles/x.fmt".into(), vec![1]);
        assert_eq!((f.read("/web/tiles/x.fmt", false).unwrap()[0], f.read("/web/tiles/y.fmt", true)), (1, None));
        let first = f.batch();
        assert_eq!(first.keys().collect::<Vec<_>>(), ["/web/tiles/x.fmt"]);
        f.going = Some((7, first, Far::default()));
        assert_eq!(f.read("/web/tiles/x.fmt", false).unwrap().as_slice(), [1]);
        f.put("/web/tiles/x.fmt".into(), vec![2]);
        assert_eq!(f.read("/web/tiles/x.fmt", false).unwrap().as_slice(), [2], "the newest");
        assert_eq!(f.done(6, Ok(b"z".to_vec())), None, "some other job");
        assert_eq!(f.done(7, Ok(b"/web/tiles/x.fmt".to_vec())).unwrap().new, ["/web/tiles/x.fmt"]);
        assert_eq!(f.batch().len(), 1);
        assert_eq!(f.batch().keys().collect::<Vec<_>>(), [crate::render::STATE]);
    }
}
