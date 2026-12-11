//! The workbench's icons, in groups: each group a lane of the workbench of its own (its id `icons:<its number>`), what
//! it is called, and the icons in it, each by the name it is shown by and what opens it (a shortcut as the shortcut
//! itself: the shell reads what it points at). Icons are added to a group by hand, from Windows' own chooser over the
//! lane's "+", several at once; moved among them as they are dragged; opened as they are pressed.
//!
//! (The groups are kept in the settings, as what is kept at hand is: see `settings::Settings::icon_groups`.)

use std::sync::{Arc, Mutex};

/// One icon in a group: the name it is shown by (a shortcut's without its extension), and the path that opens it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Icon {
    pub name: String,
    pub target: String,
}

/// A group of icons: its number (its lane's id is `icons:<number>`), what it is called, its icons in their order, and how
/// many rows of them its lane keeps room for (`None`: as many as they take, up to the most a lane is given).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Group {
    pub id: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub icons: Vec<Icon>,
    #[serde(default)]
    pub rows: Option<u16>,
}

/// The most rows of icons a group's lane is kept room for (see `Group::rows`).
pub const ROWS_MOST: u16 = 8;

/// How many rows of them group `id`'s lane keeps room for: `None` where as many as they take (see `icons_rows`).
pub fn rows_of(id: u32) -> Option<u16> {
    group(id).and_then(|group| group.rows).map(|rows| rows.clamp(1, ROWS_MOST))
}

/// The workbench lane a group's number is shown by (`icons:<number>`), and back again (see `number_of_lane`).
pub fn lane(id: u32) -> String {
    format!("{LANE}:{id}")
}

/// The name every one of its lanes starts with (see `lane`).
pub const LANE: &str = "icons";

/// The group a workbench lane, `icons:<number>`, shows: none where the lane is another.
pub fn number_of_lane(lane: &str) -> Option<u32> {
    lane.strip_prefix(LANE)?.strip_prefix(':')?.parse().ok()
}

static SHOWN: Mutex<Option<Arc<Vec<Group>>>> = Mutex::new(None);
static NUMBERS: crate::numbered::Numbered = crate::numbered::Numbered::new();

/// The groups as the settings have them, read where the settings changed last (see `follow`).
pub fn shown() -> Arc<Vec<Group>> {
    SHOWN.lock().unwrap().clone().unwrap_or_default()
}

/// The groups the settings have now (see `App::change`).
pub fn follow(groups: &[Group]) {
    // (Told once, as Glance starts: what it read, so a workbench drawn empty can be told from one kept so.)
    static TOLD: std::sync::Once = std::sync::Once::new();
    TOLD.call_once(|| {
        let icons: usize = groups.iter().map(|group| group.icons.len()).sum();
        crate::journal::note(format_args!("workbench: {} groups of icons, {icons} icons", groups.len()));
    });
    *SHOWN.lock().unwrap() = Some(Arc::new(groups.to_vec()));
}

/// The group numbered `id`, as the settings have it (none where it is not made yet).
pub fn group(id: u32) -> Option<Group> {
    shown().iter().find(|group| group.id == id).cloned()
}

/// What group `id` is called (see `follow`): `fallback` where it is not made yet.
pub fn name_of(id: u32, fallback: &str) -> String {
    group(id).map(|group| group.name).filter(|name| !name.is_empty()).unwrap_or_else(|| fallback.to_string())
}

/// The icons of group `id`, each by its name and what opens it, in their order.
pub fn named_in(id: u32) -> Vec<(String, String)> {
    group(id).map(|group| group.icons.into_iter().map(|icon| (icon.name, icon.target)).collect()).unwrap_or_default()
}

/// The number a press on the icon opening `target` names it by (see `numbered_in`).
pub fn number_of(target: &str) -> u64 {
    NUMBERS.of(target)
}

/// The icon of group `id` that `number` stands for (see `number_of`): none where it is gone.
pub fn numbered_in(id: u32, number: u64) -> Option<Icon> {
    group(id)?.icons.into_iter().find(|icon| number_of(&icon.target) == number)
}

/// For pictures: as if these were the groups (see `follow`).
#[cfg(any(test, feature = "studio"))]
pub fn pretend(groups: Vec<Group>) {
    *SHOWN.lock().unwrap() = Some(Arc::new(groups));
}

/// The name Explorer shows `path` by: a shortcut's (or a web address's) without its extension, a folder's or any other
/// file's whole.
pub fn name_of_path(path: &std::path::Path) -> Option<String> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    let extension = path.extension().map(|extension| extension.to_string_lossy().to_lowercase());
    match extension.as_deref() {
        Some("lnk" | "url") => path.file_stem().map(|stem| stem.to_string_lossy().into_owned()),
        _ => Some(name),
    }
}

/// The icons these `paths` make, each by the name it is shown by and the path that opens it (a shortcut as itself).
pub fn icons_of(paths: Vec<std::path::PathBuf>) -> Vec<Icon> {
    paths
        .into_iter()
        .filter_map(|path| {
            let name = name_of_path(&path)?;
            Some(Icon { name, target: path.display().to_string() })
        })
        .collect()
}

/// `icons` added to group `id` after what is in it, made where it is not yet (what opens one already there, however it
/// is named, not twice).
pub fn add(id: u32, icons: Vec<Icon>) {
    change(move |groups| {
        let group = made(groups, id);
        for icon in icons {
            if !group.icons.iter().any(|kept| kept.target.eq_ignore_ascii_case(&icon.target)) {
                group.icons.push(icon);
            }
        }
    });
}

/// The icon of group `id` opening `target` taken out of it.
pub fn remove(id: u32, target: String) {
    change(move |groups| {
        if let Some(group) = groups.iter_mut().find(|group| group.id == id) {
            group.icons.retain(|icon| icon.target != target);
        }
    });
}

/// The icon of group `id` opening `moving` put before the one opening `before` (none: last), each found where it is
/// now (what a group holds may have changed since they were shown): nothing where it is gone, or put before itself.
pub fn put_before(id: u32, moving: &str, before: Option<&str>) {
    let (moving, before) = (moving.to_string(), before.map(str::to_string));
    change(move |groups| {
        let Some(group) = groups.iter_mut().find(|group| group.id == id) else { return };
        if before.as_deref() == Some(moving.as_str()) {
            return;
        }
        let Some(from) = group.icons.iter().position(|icon| icon.target == moving) else { return };
        let icon = group.icons.remove(from);
        let to = before.and_then(|before| group.icons.iter().position(|icon| icon.target == before)).unwrap_or(group.icons.len());
        group.icons.insert(to, icon);
    });
}

/// Group `id` called `name` from now.
#[allow(dead_code)]
pub fn rename(id: u32, name: String) {
    change(move |groups| {
        made(groups, id).name = name;
    });
}

/// Group `id` kept room for `rows` rows of icons (`None`: as many as they take), its lane drawn so.
pub fn set_rows(id: u32, rows: Option<u16>) {
    let rows = rows.map(|rows| rows.clamp(1, ROWS_MOST));
    change(move |groups| {
        if made(groups, id).rows != rows {
            made(groups, id).rows = rows;
        }
    });
}

/// Group `id` taken away, its lane with it (off the settings window's own, which the settings then tell: see
/// `settings_window`).
#[allow(dead_code)]
pub fn discard(id: u32) {
    std::thread::spawn(move || {
        crate::app().change(|settings| {
            settings.icon_groups.retain(|group| group.id != id);
            let lane = lane(id);
            if let Some(list) = settings.view["workbench"].as_array_mut() {
                list.retain(|entry| entry["id"].as_str() != Some(lane.as_str()));
            }
        });
    });
}

/// A group made after all others, its lane put after the last of its lanes on the workbench: its number (off the
/// settings window's own, which the settings then tell: see `settings_window`).
#[allow(dead_code)]
pub fn create() -> u32 {
    let lang = crate::update::language();
    let mut made_id = 0;
    crate::app().change(|settings| {
        let id = settings.icon_groups.iter().map(|group| group.id).max().unwrap_or(0) + 1;
        made_id = id;
        settings.icon_groups.push(Group {
            id,
            name: format!("{} {id}", lang.pick("图标组", "Icons")),
            icons: Vec::new(),
            rows: None,
        });
        let lane = lane(id);
        let mut list: Vec<serde_json::Value> = settings.view["workbench"].as_array().cloned().unwrap_or_default();
        // (After the last of its lanes, of every module there already; else first of all.)
        let after = list.iter().rposition(|entry| entry["id"].as_str().is_some_and(|id| number_of_lane(id).is_some())).map_or(0, |at| at + 1);
        list.insert(after, serde_json::json!({ "id": lane, "on": true }));
        settings.view["workbench"] = serde_json::Value::Array(list);
    });
    made_id
}

/// One of a group's icons pressed and dragged among them (see `paint_icons`): put where it is let go, the others making
/// room as it goes; or opened, let go without moving (as a press on the desktop opens one).
#[derive(Debug)]
struct Drag {
    group: u32,
    /// What opens it, as it was pressed (its group may have changed since).
    target: String,
    /// Where the pointer pressed it (screen px), and whether it has gone far enough to be put elsewhere.
    from: windows::Win32::Foundation::POINT,
    moved: bool,
    /// The place among them the pointer is over (the one it would go to), none while it is over none; and where the
    /// pointer has it (DIPs from the panel's corner).
    over: Option<u16>,
    point: (f32, f32),
}

static DRAGGING: Mutex<Option<Drag>> = Mutex::new(None);
static DRAG_STAMP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// What one of a group's icons does as it is let go (see `drag_let_go`).
pub enum Let {
    Nothing,
    /// The icon opening the second put before the one opening the third (none: last) in group the first.
    Put(u32, String, Option<String>),
    /// Opened: let go on it, not moved.
    Open(crate::ui::view::Hit),
}

impl Let {
    /// Done: put where it goes (the group changed), or opened.
    pub fn act(self) {
        match self {
            Let::Nothing => {}
            Let::Put(group, moving, before) => put_before(group, &moving, before.as_deref()),
            Let::Open(hit) => {
                crate::station::pressed(hit);
            }
        }
    }
}

/// The icon of group `group` numbered `number` pressed at `from` (screen px): dragged among them as the pointer moves,
/// opened as it is let go where it was pressed. Whether it is one of the group's.
pub fn drag_press(group: u32, number: u64, from: windows::Win32::Foundation::POINT) -> bool {
    let Some(icon) = numbered_in(group, number) else { return false };
    *DRAGGING.lock().unwrap() = Some(Drag { group, target: icon.target, from, moved: false, over: None, point: (0.0, 0.0) });
    stamp();
    true
}

/// Whether one of a group's icons is pressed.
pub fn dragging() -> bool {
    DRAGGING.lock().unwrap().is_some()
}

/// The pointer at `now` (screen px) with one held, at `point` (DIPs from the panel's corner), over the place `over`:
/// far enough from where it was pressed, moved, and from then on held there. Whether it is moved.
pub fn drag_follow(now: windows::Win32::Foundation::POINT, point: (f32, f32), over: Option<(u32, u16)>) -> bool {
    let mut held = DRAGGING.lock().unwrap();
    let Some(drag) = held.as_mut() else { return false };
    let moved = drag.moved | crate::station::run::drag_begins(drag.from, now);
    let changed = moved != drag.moved || (moved && (drag.point != point || drag.over != over.map(|(.., slot)| slot)));
    drag.moved = moved;
    if !moved {
        return false;
    }
    drag.point = point;
    if let Some((group, slot)) = over {
        if group == drag.group {
            drag.over = Some(slot);
        }
    }
    if changed {
        stamp();
    }
    true
}

/// Whether one of a group's icons is pressed and has been moved far enough to be put elsewhere (see `drag_cancel`).
pub fn drag_moving() -> bool {
    DRAGGING.lock().unwrap().as_ref().is_some_and(|drag| drag.moved)
}

/// Nothing pressed any more (Esc), nothing done.
pub fn drag_cancel() {
    if DRAGGING.lock().unwrap().take().is_some() {
        stamp();
    }
}

/// Let go, the button up (`up`; else the pointer taken from it) over `over`: moved to another place, put there (dropped
/// on a later one, after it; on an earlier one, before it); not moved, let go on it, opened. What it does (see
/// `Let::act`).
pub fn drag_let_go(up: bool, over: Option<crate::ui::view::Hit>) -> Let {
    let Some(drag) = DRAGGING.lock().unwrap().take() else { return Let::Nothing };
    stamp();
    let went = drag.over.filter(|_| drag.moved);
    let icons = named_in(drag.group);
    let from = icons.iter().position(|(_, target)| *target == drag.target);
    let hit = crate::ui::view::Hit::Icon(drag.group, number_of(&drag.target));
    match (up, drag.moved, went, from) {
        (true, true, Some(to), Some(from)) if usize::from(to) != from => {
            let to = usize::from(to).min(icons.len().saturating_sub(1));
            let before = icons.get(if to > from { to + 1 } else { to }).map(|(_, target)| target.clone());
            Let::Put(drag.group, drag.target, before)
        }
        (true, false, _, Some(_)) if over == Some(hit) => Let::Open(hit),
        _ => Let::Nothing,
    }
}

/// The icon of group `id` held and dragged, by what opens it, and where the pointer has it (DIPs from the panel's
/// corner); none where nothing of its is held, or it has not been moved.
pub fn held_in(id: u32) -> Option<(String, (f32, f32))> {
    DRAGGING.lock().unwrap().as_ref().filter(|drag| drag.group == id && drag.moved).map(|drag| (drag.target.clone(), drag.point))
}

/// The place among group `id`'s icons that the one held would go to.
pub fn over_in(id: u32) -> Option<u16> {
    DRAGGING.lock().unwrap().as_ref().filter(|drag| drag.group == id && drag.moved).and_then(|drag| drag.over)
}

/// As the icons are held: what was drawn of them serves again while it is the same, drawn anew as one is held
/// elsewhere (see `render::content_key`).
pub fn drag_stamp() -> u64 {
    DRAG_STAMP.load(std::sync::atomic::Ordering::Relaxed)
}

fn stamp() {
    DRAG_STAMP.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// What a row of an icon's menu does (see `icon_menu`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IconChoice {
    /// Opened, as a press on it opens it.
    Open,
    /// Taken out of its group.
    Remove,
    /// Windows' chooser opened, to add a folder to its group.
    Folder,
}

/// The menu of the icon of group `group` numbered `number` (a right click on it), at `point` on the screen: up, with
/// what its rows do, and the icon its rows were opened on.
pub fn icon_menu(group: u32, number: u64, point: windows::Win32::Foundation::POINT, over_the_panel: bool, look: crate::ui::menu::Look) -> Option<(crate::ui::menu::Menu, Vec<IconChoice>, u32, String)> {
    use crate::ui::icons::Icon;
    use crate::ui::menu::{Item, Menu};
    let icon = numbered_in(group, number)?;
    let lang = crate::update::language();
    let rows = [
        (IconChoice::Open, lang.pick("打开", "Open"), Icon::File, false),
        (IconChoice::Folder, lang.pick("添加文件夹到这一组", "Add a folder to this group"), Icon::Folder, true),
        (IconChoice::Remove, lang.pick("从这组移除", "Remove from this group"), Icon::PinOff, true),
    ];
    let items = rows.iter().map(|(_, label, icon, rule)| Item::new(*label, Some(crate::ui::menu::Mark::Icon(*icon)), false, *rule)).collect();
    let menu = Menu::open_at(items, look, point, false, over_the_panel)?;
    Some((menu, rows.into_iter().map(|(choice, ..)| choice).collect(), group, icon.target))
}

/// Group `id` as `groups` have it, made (empty) where it is not yet, its name as the new one's.
fn made<'a>(groups: &'a mut Vec<Group>, id: u32) -> &'a mut Group {
    if let Some(at) = groups.iter().position(|group| group.id == id) {
        return &mut groups[at];
    }
    let lang = crate::update::language();
    groups.push(Group { id, name: format!("{} {id}", lang.pick("图标组", "Icons")), icons: Vec::new(), rows: None });
    let at = groups.len() - 1;
    &mut groups[at]
}

/// The groups changed as `change` changes them (off the calling thread, which the settings then tell).
pub fn change(change: impl FnOnce(&mut Vec<Group>) + Send + 'static) {
    std::thread::spawn(move || crate::app().change(|settings| change(&mut settings.icon_groups)));
}

/// What is chosen on the PC, in Windows' own chooser: programs, shortcuts, files or folders, several at once; none
/// where it is closed.
pub fn choose_folders() -> Vec<std::path::PathBuf> {
    choose(true)
}

pub fn choose_files() -> Vec<std::path::PathBuf> {
    choose(false)
}

#[cfg(windows)]
fn choose(folders: bool) -> Vec<std::path::PathBuf> {
    use windows::core::HSTRING;
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM, FOS_NODEREFERENCELINKS, FOS_PICKFOLDERS, SIGDN_FILESYSPATH};
    let lang = crate::update::language();
    unsafe {
        let Ok(dialog) = CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) else { return Vec::new() };
        let Ok(options) = dialog.GetOptions() else { return Vec::new() };
        // (A shortcut chosen is kept as the shortcut, as one dropped is.)
        let mut options = options | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM | FOS_NODEREFERENCELINKS;
        if folders {
            options |= FOS_PICKFOLDERS;
        }
        let _ = dialog.SetOptions(options);
        let title = match folders {
            true => lang.pick("选择文件夹", "Choose folders"),
            false => lang.pick("选择程序或文件", "Choose programs or files"),
        };
        let _ = dialog.SetTitle(&HSTRING::from(title));
        if dialog.Show(None).is_err() {
            return Vec::new();
        }
        let Ok(chosen) = dialog.GetResults() else { return Vec::new() };
        let count = chosen.GetCount().unwrap_or(0);
        (0..count)
            .filter_map(|at| {
                let item = chosen.GetItemAt(at).ok()?;
                let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
                let path = name.to_string().ok().map(std::path::PathBuf::from);
                CoTaskMemFree(Some(name.0 as *const _));
                path
            })
            .collect()
    }
}

#[cfg(not(windows))]
fn choose(_: bool) -> Vec<std::path::PathBuf> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_is_named_without_its_extension() {
        assert_eq!(name_of_path(std::path::Path::new(r"C:\Users\me\Desktop\Chrome.lnk")).as_deref(), Some("Chrome"));
        assert_eq!(name_of_path(std::path::Path::new(r"C:\Users\me\Desktop\a.url")).as_deref(), Some("a"));
        assert_eq!(name_of_path(std::path::Path::new(r"C:\Users\me\Desktop\notes.md")).as_deref(), Some("notes.md"));
        assert_eq!(name_of_path(std::path::Path::new(r"C:\Users\me\Desktop\Projects")).as_deref(), Some("Projects"));
    }

    #[test]
    fn a_lane_names_its_group_and_back() {
        assert_eq!(number_of_lane(&lane(3)), Some(3));
        assert_eq!(number_of_lane("apps"), None);
        assert_eq!(number_of_lane("icons"), None);
    }

    #[test]
    fn a_press_names_a_thing_by_the_same_number_each_time() {
        assert_eq!(number_of(r"C:\a.lnk"), number_of(r"C:\a.lnk"));
        assert_ne!(number_of(r"C:\a.lnk"), number_of(r"C:\b.lnk"));
    }

    #[test]
    fn an_icon_is_put_before_another() {
        let mut groups = vec![Group { id: 1, name: "a".into(), rows: None, icons: vec![Icon { name: "a".into(), target: "a".into() }, Icon { name: "b".into(), target: "b".into() }, Icon { name: "c".into(), target: "c".into() }] }];
        let group = &mut groups[0];
        let from = group.icons.iter().position(|icon| icon.target == "c").unwrap();
        let icon = group.icons.remove(from);
        group.icons.insert(0, icon);
        assert_eq!(group.icons.iter().map(|icon| icon.name.as_str()).collect::<Vec<_>>(), ["c", "a", "b"]);
    }
}
