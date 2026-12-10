//! The folders the workbench maps (see `crate::station::mapped`): a row for each thing a folder holds, its picture and
//! its name, how large it is where it is a file, scrolled through by the wheel; and over them, where the lane walked into
//! one of them, the row back out of it. A folder's row, pressed, walks into it; a file's, opens it.

use super::super::canvas::{fitted, Align, Canvas, Font, Point};
use super::super::icons::Icon;
use super::super::text::{self, Lang};
use super::{head, paint_app, plate_round, scroll_bar, Block, Hit, HitBox, List, Scene, GLASS_ROW_ROUND};
use crate::station::mapped;

/// A row's height, and how far its plate reaches past the lane's words at each end.
pub(super) const ROW: f32 = 26.0;
const REACH: f32 = 6.0;
/// A thing's picture, and the room before a name.
const PICTURE: f32 = 16.0;
const PICTURE_GAP: f32 = 8.0;
/// The most rows a lane shows before it is scrolled through, where the settings set none for it.
pub(crate) const ROWS_MOST: usize = 8;

/// A row: the number a press on it names it by, the name it is shown by, the path that opens it, whether it is a folder,
/// and how large it is (files only).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(super) struct Row {
    number: u64,
    name: String,
    path: String,
    folder: bool,
    bytes: Option<u64>,
}

/// The rows of what folder `folder` shows now.
pub(super) fn rows(folder: u32) -> Vec<Row> {
    mapped::entries(folder)
        .into_iter()
        .map(|entry| Row {
            number: mapped::number_of(&entry.path),
            name: entry.name,
            path: entry.path,
            folder: entry.folder,
            bytes: entry.bytes,
        })
        .collect()
}

/// How many rows are in view: as many as the settings keep room for the lane (or as many as there are, up to `ROWS_MOST`),
/// the row back out of one counting among them, one at the least.
pub(super) fn visible(folder: u32, rows: usize, back: bool) -> usize {
    let most = mapped::rows_of(folder).map_or(ROWS_MOST, |rows| rows as usize);
    (rows + usize::from(back)).min(most).max(1)
}

/// A mapped folder's lane (see `Block::Mapped`): what it is called, where it walked to said at its head's end, and its
/// rows.
pub(super) fn lane(folder: u32, full: bool, scene: &Scene) -> Vec<Block> {
    let lang = scene.lang;
    let name = mapped::name_of(folder, &format!("{} {folder}", lang.pick("文件夹", "Folder")));
    let trail = mapped::trail(folder);
    let aside = trail.join(" › ");
    let mut rows = rows(folder);
    // (A small lane shows one row of them alone, and none back out of one: its head says where it is.)
    if !full {
        rows.truncate(1);
    }
    let back = full && !trail.is_empty();
    let visible = if full { visible(folder, rows.len(), back) } else { 1 };
    vec![head(name, "", aside, false), Block::Mapped { folder, rows, visible, back }]
}

/// The rows from (`left`, `top`), `width` across, `visible` of them in view, scrolled through past them; over them, the
/// row back out of the folder walked into, where `back`.
pub(super) fn paint(frame: &dyn Canvas, scene: &Scene, (left, top, width): (f32, f32, f32), folder: u32, rows: &[Row], visible: usize, back: bool, hits: &mut Vec<HitBox>) {
    let theme = scene.theme;
    let lang = scene.lang;
    // (The row back out of one stays where it is: what the wheel scrolls is what the folder holds.)
    let back_row = if back { ROW } else { 0.0 };
    let room = visible as f32 * ROW - back_row;
    let most = (rows.len() as f32 * ROW - room).max(0.0);
    let scroll = scene.scrolls.at(List::Folder(folder)).clamp(0.0, most);
    let tiny = Font { size: theme.small.size - 1.0, ..theme.small };
    frame.clip(left - REACH, top, width + 2.0 * REACH, back_row + room);
    let down = top + back_row;
    if back {
        let hit = Hit::MappedBack(folder);
        let lit = scene.hover == Some(hit);
        if lit {
            frame.fill_rounded(theme.hover, left - REACH, top, width + 2.0 * REACH, ROW, plate_round(theme, GLASS_ROW_ROUND, 0.0));
        }
        frame.key("mapped.back");
        frame.icon(Icon::ChevronLeft, Point { x: left + 7.0, y: top + ROW / 2.0 }, 13.0, if lit { theme.text } else { theme.text3 });
        frame.text(lang.pick("返回上一级", "Back"), theme.small, if lit { theme.text } else { theme.text2 }, left + PICTURE + PICTURE_GAP, frame.line_in(theme.small, top, ROW), width - PICTURE - PICTURE_GAP, Align::Start);
        hits.push((left - REACH, top, width + 2.0 * REACH, ROW, hit));
    }
    for (at, row) in rows.iter().enumerate() {
        let y = down + at as f32 * ROW - scroll;
        if y + ROW <= down || y >= down + room {
            continue;
        }
        let hit = Hit::Mapped(folder, row.number);
        let lit = scene.hover == Some(hit);
        frame.key(&format!("mapped.{folder}.{}", row.number));
        if lit {
            frame.fill_rounded(theme.hover, left - REACH, y, width + 2.0 * REACH, ROW, plate_round(theme, GLASS_ROW_ROUND, 0.0));
        }
        if row.folder {
            frame.icon(Icon::Folder, Point { x: left + PICTURE / 2.0, y: y + ROW / 2.0 }, PICTURE, theme.text2);
        } else {
            paint_app(frame, theme, &row.name, &row.path, left, y + (ROW - PICTURE) / 2.0, PICTURE, false);
        }
        // (Its size at the end, where it is a file: what a folder holds is not told here.)
        let size = row.bytes.map(|bytes| text::bytes(bytes as f64)).unwrap_or_default();
        let size_wide = if size.is_empty() { 0.0 } else { frame.measure(&size, tiny) + 10.0 };
        if !size.is_empty() {
            frame.text(&size, tiny, theme.text3, left, frame.line_in(tiny, y, ROW), width, Align::End);
        }
        let name_left = left + PICTURE + PICTURE_GAP;
        let name_room = (width - PICTURE - PICTURE_GAP - size_wide).max(0.0);
        frame.text(&fitted(frame, &row.name, theme.small, name_room), theme.small, if lit { theme.text } else { theme.text2 }, name_left, frame.line_in(theme.small, y, ROW), name_room, Align::Start);
        // (Its part in view alone: the rest is under the row back out of one, or under the lane's edge.)
        let (from, till) = (y.max(down), (y + ROW).min(down + room));
        if till > from {
            hits.push((left - REACH, from, width + 2.0 * REACH, till - from, hit));
        }
    }
    if rows.is_empty() {
        frame.key("mapped.empty");
        frame.text(lang.pick("这个文件夹是空的", "This folder is empty"), theme.small, theme.text3, left, frame.line_in(theme.small, down, ROW), width, Align::Start);
    }
    frame.unclip();
    hits.push((left, top, width, back_row + room, Hit::MappedArea(folder)));
    if most > 0.0 {
        hits.push((left, down, width, room, Hit::List(List::Folder(folder), most.to_bits())));
        scroll_bar(frame, theme, List::Folder(folder), (left, down, width, room), scroll, most, hits);
    }
}
