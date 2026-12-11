//! The folders the workbench maps: each a lane of its own (its id `folder:<its number>`), showing what the folder holds,
//! a row each, and walked into as one of its folders is pressed, back out as the row over them is.
//!
//! (What is mapped is kept in the settings: see `settings::Settings::folder_maps`. Where a lane has walked to is kept
//! here alone, as what the panel shows, and starts at the folder mapped once Glance does.)

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// A folder the workbench maps: its number (its lane's id is `folder:<number>`), what it is called, where it is, and how
/// many rows of it its lane keeps room for (as many as it holds, up to `ROWS_MOST`, where that is not set).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Map {
    pub id: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub rows: Option<u32>,
}

/// One thing a folder holds: the name it is shown by, the path that opens it, whether it is a folder, and how large it is
/// (folders: not told).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub folder: bool,
    pub bytes: Option<u64>,
}

/// The workbench lane a folder's number is shown by (`folder:<number>`), and back again (see `number_of_lane`).
pub fn lane(id: u32) -> String {
    format!("{LANE}:{id}")
}

/// The name every one of its lanes starts with (see `lane`).
pub const LANE: &str = "folder";

/// The folder a workbench lane, `folder:<number>`, shows: none where the lane is another.
pub fn number_of_lane(lane: &str) -> Option<u32> {
    lane.strip_prefix(LANE)?.strip_prefix(':')?.parse().ok()
}

static SHOWN: Mutex<Option<Arc<Vec<Map>>>> = Mutex::new(None);
/// Where each lane has walked to (see `here`), by the folder's number.
static HERE: Mutex<Option<BTreeMap<u32, PathBuf>>> = Mutex::new(None);
static NUMBERS: crate::numbered::Numbered = crate::numbered::Numbered::new();
static STAMP: AtomicU64 = AtomicU64::new(1);

/// The folders mapped, as the settings have them, read where the settings changed last (see `follow`).
pub fn shown() -> Arc<Vec<Map>> {
    SHOWN.lock().unwrap().clone().unwrap_or_default()
}

/// The folders the settings have now (see `App::change`).
pub fn follow(maps: &[Map]) {
    // (Told once, as Glance starts: what it read, so a workbench drawn empty can be told from one kept so.)
    static TOLD: std::sync::Once = std::sync::Once::new();
    TOLD.call_once(|| crate::journal::note(format_args!("workbench: {} folders mapped", maps.len())));
    *SHOWN.lock().unwrap() = Some(Arc::new(maps.to_vec()));
    stamp();
}

/// The folder numbered `id`, as the settings have it (none where it is not made).
pub fn map(id: u32) -> Option<Map> {
    shown().iter().find(|map| map.id == id).cloned()
}

/// What folder `id` is called (see `follow`): `fallback` where it is not made, or not named.
pub fn name_of(id: u32, fallback: &str) -> String {
    map(id).map(|map| map.name).filter(|name| !name.is_empty()).unwrap_or_else(|| fallback.to_string())
}

/// Where folder `id` is mapped to: none where it is not made.
pub fn root(id: u32) -> Option<PathBuf> {
    map(id).map(|map| map.path).filter(|path| !path.is_empty()).map(PathBuf::from)
}

/// The most rows a lane keeps room for, set by hand (as many as it holds, where it is not).
pub const ROWS_MOST: u32 = 12;

/// How many rows folder `id`'s lane keeps room for, as set in the settings: none where it is not set (it holds as many as
/// it has, up to `ROWS_MOST`).
pub fn rows_of(id: u32) -> Option<u32> {
    map(id).and_then(|map| map.rows).filter(|rows| (1..=ROWS_MOST).contains(rows))
}

/// Where folder `id`'s lane shows now: the folder mapped, or the one it has walked into.
pub fn here(id: u32) -> Option<PathBuf> {
    HERE.lock().unwrap().as_ref().and_then(|walked| walked.get(&id).cloned()).or_else(|| root(id))
}

/// The folders `id`'s lane walked into, under the one mapped, by name: none where it shows the folder mapped itself.
pub fn trail(id: u32) -> Vec<String> {
    let (Some(here), Some(root)) = (here(id), root(id)) else { return Vec::new() };
    let Ok(under) = here.strip_prefix(&root) else { return Vec::new() };
    under.components().map(|part| part.as_os_str().to_string_lossy().into_owned()).collect()
}

/// Folder `id`'s lane walked into the folder at `path` (one of the things it shows): whether it did.
pub fn enter(id: u32, path: &str) -> bool {
    let Some(root) = root(id) else { return false };
    let walked = PathBuf::from(path);
    if !walked.is_dir() {
        return false;
    }
    let mut held = HERE.lock().unwrap();
    let folders = held.get_or_insert_with(BTreeMap::new);
    if walked == root {
        folders.remove(&id);
    } else {
        folders.insert(id, walked);
    }
    drop(held);
    stamp();
    true
}

/// Folder `id`'s lane back out of the folder it walked into: whether it did (it shows the one mapped itself already).
pub fn up(id: u32) -> bool {
    let (Some(here), Some(root)) = (here(id), root(id)) else { return false };
    if here == root {
        return false;
    }
    let mut held = HERE.lock().unwrap();
    let folders = held.get_or_insert_with(BTreeMap::new);
    // (Up to the one mapped itself where it would go past it.)
    match here.parent().filter(|parent| *parent != root && parent.starts_with(&root)) {
        Some(parent) => {
            folders.insert(id, parent.to_path_buf());
        }
        None => {
            folders.remove(&id);
        }
    }
    drop(held);
    stamp();
    true
}

/// Folder `id`'s lane back at the folder mapped (its path changed under it, or it was let go of).
pub fn reset(id: u32) {
    if let Some(folders) = HERE.lock().unwrap().as_mut() {
        folders.remove(&id);
    }
    stamp();
}

/// As the lanes have walked, for what is drawn to tell one drawing from another.
pub fn stamp() -> u64 {
    STAMP.load(Ordering::Relaxed)
}

/// The number a press on the thing at `target` names it by (see `numbered`).
pub fn number_of(target: &str) -> u64 {
    NUMBERS.of(target)
}

/// What folder `id` shows now, folders first then files, each kind by name (nothing where none is mapped, or it is no
/// longer there).
pub fn entries(id: u32) -> Vec<Entry> {
    let Some(here) = here(id) else { return Vec::new() };
    let Ok(held) = std::fs::read_dir(&here) else { return Vec::new() };
    let (mut folders, mut files) = (Vec::new(), Vec::new());
    for thing in held.flatten() {
        let Ok(kind) = thing.file_type() else { continue };
        let path = thing.path();
        // (A shortcut shown by what it is called without its extension, as Explorer shows it.)
        let Some(name) = crate::station::desktop::name_of_path(&path) else { continue };
        // (A shortcut to a folder is a file, as Explorer has it: what it opens is opened, not walked into.)
        let folder = kind.is_dir();
        let bytes = if folder { None } else { thing.metadata().ok().map(|meta| meta.len()) };
        let entry = Entry { name, path: path.display().to_string(), folder, bytes };
        match folder {
            true => folders.push(entry),
            false => files.push(entry),
        }
    }
    let by_name = |a: &Entry, b: &Entry| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.name.cmp(&b.name));
    folders.sort_by(by_name);
    files.sort_by(by_name);
    folders.extend(files);
    folders
}

/// The thing folder `id` shows that `number` stands for (see `number_of`): none where it is gone.
pub fn numbered(id: u32, number: u64) -> Option<Entry> {
    entries(id).into_iter().find(|entry| number_of(&entry.path) == number)
}

/// For pictures: as if these were the folders mapped (see `follow`).
#[cfg(any(test, feature = "studio"))]
pub fn pretend(maps: Vec<Map>) {
    *SHOWN.lock().unwrap() = Some(Arc::new(maps));
    stamp();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (The folders mapped and where each lane walked are kept for the program as a whole: a test takes this for its
    /// own while it runs.)
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    /// A folder of its own for a test, taken away after it.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let path = std::env::temp_dir().join(format!("glance-mapped-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(path.join("内层")).unwrap();
            std::fs::write(path.join("note.txt"), b"words").unwrap();
            std::fs::write(path.join("内层").join("deep.txt"), b"more").unwrap();
            Scratch(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_lane_names_its_folder_and_back() {
        assert_eq!(lane(3), "folder:3");
        assert_eq!(number_of_lane("folder:3"), Some(3));
        assert_eq!(number_of_lane("icons:3"), None);
        assert_eq!(number_of_lane("folder:"), None);
    }

    #[test]
    fn a_lane_lists_folders_first_then_files_by_name() {
        let _one = ONE_AT_A_TIME.lock().unwrap();
        let scratch = Scratch::new("lists");
        pretend(vec![Map { id: 1, name: "测试".into(), path: scratch.0.display().to_string(), rows: None }]);
        let listed = entries(1);
        let names: Vec<&str> = listed.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["内层", "note.txt"]);
        assert!(listed[0].folder && listed[0].bytes.is_none());
        assert_eq!(listed[1].bytes, Some(5));
    }

    #[test]
    fn a_lane_walks_into_a_folder_and_back_out() {
        let _one = ONE_AT_A_TIME.lock().unwrap();
        let scratch = Scratch::new("walks");
        pretend(vec![Map { id: 1, name: "测试".into(), path: scratch.0.display().to_string(), rows: None }]);
        assert!(trail(1).is_empty());
        let inner = entries(1).into_iter().find(|entry| entry.folder).unwrap();
        assert!(enter(1, &inner.path));
        assert_eq!(trail(1), ["内层"]);
        let deep: Vec<String> = entries(1).into_iter().map(|entry| entry.name).collect();
        assert_eq!(deep, ["deep.txt"]);
        assert!(up(1));
        assert!(trail(1).is_empty());
        assert!(!up(1));
    }

    #[test]
    fn a_press_names_a_thing_by_the_same_number_each_time() {
        let _one = ONE_AT_A_TIME.lock().unwrap();
        let scratch = Scratch::new("numbers");
        pretend(vec![Map { id: 1, name: "测试".into(), path: scratch.0.display().to_string(), rows: None }]);
        let numbers: Vec<u64> = entries(1).iter().map(|entry| number_of(&entry.path)).collect();
        let again: Vec<u64> = entries(1).iter().map(|entry| number_of(&entry.path)).collect();
        assert_eq!(numbers, again);
        let first = entries(1).into_iter().next().unwrap();
        assert_eq!(numbered(1, number_of(&first.path)).map(|entry| entry.name), Some(first.name));
    }
}
