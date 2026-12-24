//! The files of the map, written on another core. A disk that is busy keeps whoever writes waiting,
//! at times for a fifth of a second and more, and the whole game would wait along. Tiles are packed
//! there too: that takes some milliseconds for each.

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

/// Files on their way to the disk. Until they are there they are read from here.
#[derive(Default)]
pub struct Files {
    waiting: Waiting,
    /// The job under way, and what it writes.
    going: Option<(u32, Waiting)>,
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

    pub fn read(&self, path: &str) -> Option<Rc<Vec<u8>>> {
        self.on_the_way(path).cloned().or_else(|| std::fs::read(path).ok().map(Rc::new))
    }

    pub fn exists(&self, path: &str) -> bool {
        self.on_the_way(path).is_some() || std::fs::exists(path).unwrap_or(false)
    }

    /// Send off what waits, now and then. Files that had to be written here and now, because
    /// there can be no job: those that changed.
    pub fn tick(&mut self) -> Vec<String> {
        self.clock += 1;
        if self.going.is_some() || self.waiting.is_empty() || self.clock % EVERY != 0 {
            return Vec::new();
        }
        let batch = self.batch();
        match server::start_job(JOB, &pack(&batch)) {
            Ok(job) => {
                self.going = Some((job, batch));
                Vec::new()
            }
            Err(e) => {
                warn!("the map's files are written while the game waits: {e}");
                write_all(&batch)
            }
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

    /// A job is over: the files that changed.
    pub fn done(&mut self, job: u32, end: Result<Vec<u8>, String>) -> Vec<String> {
        let Some((_, batch)) = self.going.take_if(|g| g.0 == job) else { return Vec::new() };
        match end {
            Ok(names) => String::from_utf8_lossy(&names).lines().map(String::from).collect(),
            Err(e) => {
                warn!("the map's files are written while the game waits: {e}");
                write_all(&batch)
            }
        }
    }

    /// Write everything here and now: the plugin ends.
    pub fn finish(&mut self) {
        if let Some((job, batch)) = self.going.take() {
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

fn pack(files: &Waiting) -> Vec<u8> {
    let mut out = Vec::with_capacity(files.iter().map(|(k, d)| k.len() + d.len() + 8).sum());
    for part in files.iter().flat_map(|(k, d)| [k.as_bytes(), d.as_slice()]) {
        out.extend((part.len() as u32).to_le_bytes());
        out.extend(part);
    }
    out
}

fn unpack(mut from: &[u8]) -> Option<Waiting> {
    let mut part = || {
        let (len, rest) = from.split_first_chunk::<4>()?;
        let (part, rest) = rest.split_at_checked(u32::from_le_bytes(*len) as usize)?;
        from = rest;
        Some(part.to_vec())
    };
    let mut files = Waiting::new();
    while let Some(name) = part() {
        files.insert(String::from_utf8(name).ok()?, Rc::new(part()?));
    }
    from.is_empty().then_some(files)
}

/// What the job does: write the files, and say which changed, a line each.
pub fn run(input: &[u8]) -> Result<Vec<u8>, String> {
    let files = unpack(input).ok_or("these are no files")?;
    Ok(write_all(&files).join("\n").into_bytes())
}

/// A file as it goes to the disk: tiles are deflated, what is so already or is no tile stays.
pub fn packed(data: &[u8]) -> Cow<'_, [u8]> {
    if data.starts_with(b"FM") { Cow::Owned(miniz_oxide::deflate::compress_to_vec_zlib(data, 6)) } else { Cow::Borrowed(data) }
}

fn write_all(files: &Waiting) -> Vec<String> {
    let files = files.iter().map(|(path, data)| (path, packed(data)));
    // Often what changed in the world cannot be seen on the map.
    let new = files.filter(|(path, data)| std::fs::read(path).ok().as_deref() != Some(&**data));
    new.filter(|(path, data)| match write(path, data) {
        Ok(()) => true,
        Err(e) => {
            warn!("cannot write {path}: {e}");
            false
        }
    })
    .map(|(path, _)| path.clone())
    .collect()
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
        let packed = pack(&files);
        assert_eq!(unpack(&packed), Some(files.clone()));
        assert_eq!(unpack(&packed[..packed.len() - 1]), None);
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
        assert!(f.exists("/web/tiles/x.fmt") && !f.exists("/web/tiles/y.fmt"));
        let first = f.batch();
        assert_eq!(first.keys().collect::<Vec<_>>(), ["/web/tiles/x.fmt"]);
        f.going = Some((7, first));
        assert_eq!(f.read("/web/tiles/x.fmt").unwrap().as_slice(), [1]);
        f.put("/web/tiles/x.fmt".into(), vec![2]);
        assert_eq!(f.read("/web/tiles/x.fmt").unwrap().as_slice(), [2], "the newest");
        assert_eq!(f.done(6, Ok(b"z".to_vec())), Vec::<String>::new(), "some other job");
        assert_eq!(f.done(7, Ok(b"/web/tiles/x.fmt".to_vec())), ["/web/tiles/x.fmt"]);
        assert_eq!(f.batch().len(), 1);
        assert_eq!(f.batch().keys().collect::<Vec<_>>(), [crate::render::STATE]);
    }
}
