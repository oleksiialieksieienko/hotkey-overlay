//! The "half / half" look of the Overlay: where each line of text goes.
//!
//! Highlights fill the upper half of the placement area at twice the base font
//! size, each with its long description; the other Shortcuts fill the lower
//! half in columns by Section. Nothing here draws: text is measured through
//! [`Measure`], so the layout is tested without fonts.

use std::collections::HashMap;

use crate::Rect;

/// An RGB colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub [u8; 3]);

/// The three colours of the Overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// Ordinary text.
    pub normal: Rgb,
    /// Highlights and error lines.
    pub highlight: Rgb,
    /// The outline and the shadow around all text.
    pub outline: Rgb,
}

impl Palette {
    /// The colour of text in `role`.
    pub fn color(&self, role: Role) -> Rgb {
        match role {
            Role::Normal => self.normal,
            Role::Highlight => self.highlight,
        }
    }
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            normal: Rgb([0xff, 0xff, 0xff]),
            highlight: Rgb([0xff, 0xd2, 0x3f]),
            outline: Rgb([0x00, 0x00, 0x00]),
        }
    }
}

/// What the Overlay shows, before it is laid out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Content {
    /// The error line, drawn in the highlight colour.
    pub error: Option<String>,
    /// For an App without a Cheat sheet: `No cheat sheet for <App id>`.
    pub notice: Option<String>,
    /// The name of the App or of the operating system.
    pub title: Option<String>,
    /// Sections in file order; none of them is empty.
    pub sections: Vec<SectionView>,
    pub palette: Palette,
}

/// A Section with the Shortcuts shown on this operating system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionView {
    pub name: String,
    pub shortcuts: Vec<ShortcutView>,
}

/// A Shortcut with the keys of this operating system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutView {
    pub keys: String,
    pub title: String,
    pub description: Option<String>,
    pub highlight: bool,
}

/// Measures text set in the Overlay's font.
pub trait Measure {
    /// The advance width of one line of `text` at `size` logical pixels, in logical pixels.
    fn width(&mut self, text: &str, size: f32) -> f32;
}

/// Which of the palette's text colours a line uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Normal,
    Highlight,
}

/// One line of text in place.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub text: String,
    /// Left edge and top of the line box, in logical pixels of the placement area.
    pub x: f32,
    pub y: f32,
    /// Font size in logical pixels; the line box is [`line_height`] of it tall.
    pub size: f32,
    pub width: f32,
    pub role: Role,
}

/// The laid-out Overlay.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub runs: Vec<Run>,
    /// The smallest rectangle inside the area that holds all text with its
    /// outline and shadow, in whole logical pixels.
    pub rect: Rect,
}

/// The height of a line box for a font of `size`.
pub fn line_height(size: f32) -> f32 {
    (size * 1.25).ceil()
}

/// Outline radius, shadow offset and shadow blur (per box pass, two passes),
/// in ems of a line's font size.
pub const OUTLINE: f32 = 0.06;
pub const SHADOW_OFFSET: (f32, f32) = (0.14, 0.16);
pub const SHADOW_BLUR: f32 = 0.12;

/// How far the outline and the shadow reach beyond a line box, for a font of
/// `size`, with a pixel to spare for rounding.
pub fn reach(size: f32) -> f32 {
    let ems = OUTLINE + SHADOW_OFFSET.0.max(SHADOW_OFFSET.1) + 2.0 * SHADOW_BLUR;
    (size * ems).ceil() + 1.0
}

/// The upper half: the share of the area's width and height it may fill,
/// and its top margin.
const TOP_WIDTH: f32 = 0.92;
const TOP_HEIGHT: f32 = 0.47;
const TOP_MARGIN: f32 = 0.03;
/// The lower half: the share of the area's width and height it may fill,
/// and where it starts.
const BOTTOM_WIDTH: f32 = 0.9;
const BOTTOM_HEIGHT: f32 = 0.4;
const BOTTOM_TOP: f32 = 0.52;
/// Sizes relative to the base size.
const HIGHLIGHT_SIZE: f32 = 2.0;
const TITLE_SIZE: f32 = 1.15;
const SECTION_SIZE: f32 = 0.78;
const MORE_SIZE: f32 = 0.9;
/// The widest a long description gets before it wraps, in base sizes.
const DESCRIPTION_WIDTH: f32 = 40.0;
/// Gaps in ems of the font they sit next to.
const KEYS_GAP: f32 = 0.9;
const HIGHLIGHT_GAP: f32 = 0.25;
const SECTION_GAP: f32 = 0.9;
const COLUMN_GAP: f32 = 2.0;

/// Lays `content` out in an area of `width` × `height` logical pixels with
/// the base font size `base`.
pub fn layout(
    content: &Content,
    width: u32,
    height: u32,
    base: f32,
    measure: &mut impl Measure,
) -> Layout {
    let measure = &mut Cached {
        inner: measure,
        widths: HashMap::new(),
    };
    let (w, h) = (width as f32, height as f32);
    let all: Vec<&ShortcutView> = content
        .sections
        .iter()
        .flat_map(|section| &section.shortcuts)
        .collect();

    // Upper half.
    let top_box = (w * TOP_WIDTH, h * TOP_HEIGHT);
    let fits = |block: &Block| block.width <= top_box.0 && block.height <= top_box.1;
    let highlights: Vec<&ShortcutView> = all.iter().copied().filter(|s| s.highlight).collect();
    let (chosen, top) = if highlights.is_empty() {
        // No Highlights: the first Shortcuts that fit, shown as Highlights.
        let mut best = (
            0,
            top_block(
                content,
                &[],
                HIGHLIGHT_SIZE * base,
                base,
                top_box.0,
                measure,
            ),
        );
        for count in 1..=all.len() {
            let block = top_block(
                content,
                &all[..count],
                HIGHLIGHT_SIZE * base,
                base,
                top_box.0,
                measure,
            );
            if !fits(&block) {
                break;
            }
            best = (count, block);
        }
        (all[..best.0].to_vec(), best.1)
    } else {
        // Highlights shrink down to the base size, then the last ones move down.
        let mut size = HIGHLIGHT_SIZE * base;
        let mut count = highlights.len();
        loop {
            let block = top_block(
                content,
                &highlights[..count],
                size,
                base,
                top_box.0,
                measure,
            );
            if fits(&block) || count == 0 {
                break (highlights[..count].to_vec(), block);
            }
            if size > base {
                size = (size - 1.0).max(base);
            } else {
                count -= 1;
            }
        }
    };
    let (x, y) = (
        (w - top.width) / 2.0,
        h * TOP_MARGIN + (top_box.1 - top.height).max(0.0) / 2.0,
    );
    let mut runs = top.place(x, y);

    // Lower half: what the upper half did not take, in columns by Section.
    let rest: Vec<(&str, Vec<&ShortcutView>)> = content
        .sections
        .iter()
        .map(|section| {
            let shortcuts = section
                .shortcuts
                .iter()
                .filter(|s| !chosen.iter().any(|c| std::ptr::eq(*c, *s)))
                .collect();
            (section.name.as_str(), shortcuts)
        })
        .filter(|(_, shortcuts): &(_, Vec<_>)| !shortcuts.is_empty())
        .collect();
    let bottom = bottom_block(&rest, base, (w * BOTTOM_WIDTH, h * BOTTOM_HEIGHT), measure);
    let x = (w - bottom.width) / 2.0;
    runs.extend(bottom.place(x, h * BOTTOM_TOP));

    let rect = bounds(&runs, w, h);
    Layout { runs, rect }
}

/// Measures each text at each size once: fitting tries many layouts.
struct Cached<'a, M> {
    inner: &'a mut M,
    widths: HashMap<(String, u32), f32>,
}

impl<M: Measure> Measure for Cached<'_, M> {
    fn width(&mut self, text: &str, size: f32) -> f32 {
        let key = (text.to_owned(), size.to_bits());
        if let Some(width) = self.widths.get(&key) {
            return *width;
        }
        let width = self.inner.width(text, size);
        self.widths.insert(key, width);
        width
    }
}

/// Runs laid out relative to the top-left corner of their block.
struct Block {
    runs: Vec<Run>,
    width: f32,
    height: f32,
}

impl Block {
    fn place(self, x: f32, y: f32) -> Vec<Run> {
        self.runs
            .into_iter()
            .map(|run| Run {
                x: run.x + x,
                y: run.y + y,
                ..run
            })
            .collect()
    }
}

fn run(text: impl Into<String>, x: f32, y: f32, size: f32, width: f32, role: Role) -> Run {
    Run {
        text: text.into(),
        x,
        y,
        size,
        width,
        role,
    }
}

/// The upper half: the error line, the notice and the title, centred, over
/// `chosen` at `size` with their long descriptions at `base`.
fn top_block(
    content: &Content,
    chosen: &[&ShortcutView],
    size: f32,
    base: f32,
    max_width: f32,
    measure: &mut impl Measure,
) -> Block {
    let header: Vec<(&str, f32, Role)> = [
        content.error.as_deref().map(|t| (t, base, Role::Highlight)),
        content.notice.as_deref().map(|t| (t, base, Role::Normal)),
        content
            .title
            .as_deref()
            .map(|t| (t, base * TITLE_SIZE, Role::Normal)),
    ]
    .into_iter()
    .flatten()
    .collect();

    // The list: keys aligned right, then the short description, the long one under it.
    let keys_width = chosen
        .iter()
        .map(|s| measure.width(&s.keys, size))
        .fold(0.0, f32::max);
    let text_x = if chosen.is_empty() {
        0.0
    } else {
        keys_width + KEYS_GAP * size
    };
    let wrap = (DESCRIPTION_WIDTH * base)
        .min(max_width - text_x)
        .max(10.0 * base);
    let mut list = Vec::new();
    let mut list_width: f32 = 0.0;
    let mut y = 0.0;
    for (i, shortcut) in chosen.iter().enumerate() {
        if i > 0 {
            y += HIGHLIGHT_GAP * size;
        }
        let kw = measure.width(&shortcut.keys, size);
        list.push(run(
            &shortcut.keys,
            keys_width - kw,
            y,
            size,
            kw,
            Role::Highlight,
        ));
        let tw = measure.width(&shortcut.title, size);
        list.push(run(&shortcut.title, text_x, y, size, tw, Role::Highlight));
        list_width = list_width.max(text_x + tw);
        y += line_height(size);
        for line in wrap_words(
            shortcut.description.as_deref().unwrap_or(""),
            wrap,
            base,
            measure,
        ) {
            let lw = measure.width(&line, base);
            list.push(run(line, text_x, y, base, lw, Role::Highlight));
            list_width = list_width.max(text_x + lw);
            y += line_height(base);
        }
    }
    let list_height = y;

    let header: Vec<(&str, f32, Role, f32)> = header
        .into_iter()
        .map(|(text, size, role)| (text, size, role, measure.width(text, size)))
        .collect();
    let width = header.iter().map(|h| h.3).fold(list_width, f32::max);
    let mut runs = Vec::new();
    let mut y = 0.0;
    for (text, size, role, tw) in header {
        runs.push(run(text, (width - tw) / 2.0, y, size, tw, role));
        y += line_height(size);
    }
    if !chosen.is_empty() && y > 0.0 {
        y += 0.5 * base;
    }
    let list_x = (width - list_width) / 2.0;
    runs.extend(list.into_iter().map(|r| Run {
        x: r.x + list_x,
        y: r.y + y,
        ..r
    }));
    Block {
        runs,
        width,
        height: y + list_height,
    }
}

/// Splits `text` into lines no wider than `width` at `size`, between words;
/// a word wider than that gets a line of its own.
fn wrap_words(text: &str, width: f32, size: f32, measure: &mut impl Measure) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let candidate = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if !line.is_empty() && measure.width(&candidate, size) > width {
            lines.push(std::mem::replace(&mut line, word.to_owned()));
        } else {
            line = candidate;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// One row of the lower half.
enum Row<'a> {
    Section(String),
    Shortcut(&'a ShortcutView),
    More(usize),
}

/// The lower half: Sections in columns, filled top to bottom and left to
/// right; Shortcuts that do not fit are left out from the end, and a last row
/// says how many.
fn bottom_block(
    sections: &[(&str, Vec<&ShortcutView>)],
    base: f32,
    (max_width, max_height): (f32, f32),
    measure: &mut impl Measure,
) -> Block {
    let total: usize = sections.iter().map(|(_, s)| s.len()).sum();
    let mut try_keep = |kept: usize| {
        let mut rows = Vec::new();
        let mut left = kept;
        for (name, shortcuts) in sections {
            let take = left.min(shortcuts.len());
            if take == 0 {
                break;
            }
            left -= take;
            let mut section_rows = vec![Row::Section(name.to_uppercase())];
            section_rows.extend(shortcuts[..take].iter().map(|s| Row::Shortcut(s)));
            rows.push(section_rows);
        }
        if kept < total {
            rows.push(vec![Row::More(total - kept)]);
        }
        columns(&rows, base, max_width, max_height, measure)
    };
    if let Some(block) = try_keep(total) {
        return block;
    }
    // The most Shortcuts that fit: fewer never take more room.
    let (mut fit, mut over) = (None, total);
    let mut low = 0;
    while low < over {
        let mid = (low + over) / 2;
        match try_keep(mid) {
            Some(block) => {
                fit = Some(block);
                low = mid + 1;
            }
            None => over = mid,
        }
    }
    fit.unwrap_or(Block {
        runs: Vec::new(),
        width: 0.0,
        height: 0.0,
    })
}

fn section_size(base: f32) -> f32 {
    base * SECTION_SIZE
}

fn more_size(base: f32) -> f32 {
    base * MORE_SIZE
}

/// Flows the rows of each Section into columns no taller than `max_height`;
/// a Section moves to the next column whole when it fits in one. `None` when the
/// columns are wider than `max_width` or a row is taller than a column.
fn columns(
    sections: &[Vec<Row>],
    base: f32,
    max_width: f32,
    max_height: f32,
    measure: &mut impl Measure,
) -> Option<Block> {
    let row_height = |row: &Row| match row {
        Row::Section(_) => line_height(section_size(base)) + 0.2 * section_size(base),
        Row::Shortcut(_) => line_height(base),
        Row::More(_) => line_height(more_size(base)),
    };
    let section_gap = SECTION_GAP * base;

    // Which column and height each row gets.
    let mut placed: Vec<Vec<(&Row, f32)>> = vec![Vec::new()];
    let mut y = 0.0;
    for section in sections {
        let section_height: f32 = section.iter().map(row_height).sum();
        let gap = if y > 0.0 { section_gap } else { 0.0 };
        if y > 0.0 && y + gap + section_height > max_height && section_height <= max_height {
            placed.push(Vec::new());
            y = 0.0;
        } else {
            y += gap;
        }
        for (i, row) in section.iter().enumerate() {
            let mut needed = row_height(row);
            // A Section name stays with its first Shortcut.
            if let (Row::Section(_), Some(next)) = (row, section.get(i + 1)) {
                needed += row_height(next);
            }
            if needed > max_height {
                return None;
            }
            if y > 0.0 && y + needed > max_height {
                placed.push(Vec::new());
                y = 0.0;
            }
            placed.last_mut().expect("never empty").push((row, y));
            y += row_height(row);
        }
    }

    let gap = KEYS_GAP * base;
    let mut runs = Vec::new();
    let mut x = 0.0;
    let mut height: f32 = 0.0;
    for column in placed.iter().filter(|c| !c.is_empty()) {
        if x > 0.0 {
            x += COLUMN_GAP * base;
        }
        let keys_width = column
            .iter()
            .filter_map(|(row, _)| match row {
                Row::Shortcut(s) => Some(measure.width(&s.keys, base)),
                _ => None,
            })
            .fold(0.0, f32::max);
        let mut column_width: f32 = 0.0;
        for (row, y) in column {
            match row {
                Row::Section(name) => {
                    let size = section_size(base);
                    let w = measure.width(name, size);
                    runs.push(run(name, x, *y, size, w, Role::Normal));
                    column_width = column_width.max(w);
                }
                Row::Shortcut(s) => {
                    let role = if s.highlight {
                        Role::Highlight
                    } else {
                        Role::Normal
                    };
                    let kw = measure.width(&s.keys, base);
                    runs.push(run(&s.keys, x + keys_width - kw, *y, base, kw, role));
                    let tw = measure.width(&s.title, base);
                    runs.push(run(&s.title, x + keys_width + gap, *y, base, tw, role));
                    column_width = column_width.max(keys_width + gap + tw);
                }
                Row::More(n) => {
                    let size = more_size(base);
                    let text = format!("+{n} more");
                    let w = measure.width(&text, size);
                    runs.push(run(text, x, *y, size, w, Role::Normal));
                    column_width = column_width.max(w);
                }
            }
            height = height.max(y + row_height(row));
        }
        x += column_width;
    }
    (x <= max_width).then_some(Block {
        runs,
        width: x,
        height,
    })
}

/// The smallest whole-pixel rectangle inside the area that holds every run
/// with its outline and shadow.
fn bounds(runs: &[Run], width: f32, height: f32) -> Rect {
    let mut edges = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for r in runs {
        let reach = reach(r.size);
        edges.0 = edges.0.min(r.x - reach);
        edges.1 = edges.1.min(r.y - reach);
        edges.2 = edges.2.max(r.x + r.width + reach);
        edges.3 = edges.3.max(r.y + line_height(r.size) + reach);
    }
    if runs.is_empty() {
        return Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        };
    }
    let left = edges.0.max(0.0).floor();
    let top = edges.1.max(0.0).floor();
    let right = edges.2.min(width).ceil().max(left + 1.0);
    let bottom = edges.3.min(height).ceil().max(top + 1.0);
    Rect {
        x: left as u32,
        y: top as u32,
        width: (right - left) as u32,
        height: (bottom - top) as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character is half the font size wide.
    struct Fixed;

    impl Measure for Fixed {
        fn width(&mut self, text: &str, size: f32) -> f32 {
            text.chars().count() as f32 * size * 0.5
        }
    }

    const W: u32 = 1920;
    const H: u32 = 1080;
    const BASE: f32 = 17.0;

    fn shortcut(keys: &str, title: &str) -> ShortcutView {
        ShortcutView {
            keys: keys.into(),
            title: title.into(),
            description: None,
            highlight: false,
        }
    }

    fn highlight(keys: &str, title: &str, description: Option<&str>) -> ShortcutView {
        ShortcutView {
            description: description.map(Into::into),
            highlight: true,
            ..shortcut(keys, title)
        }
    }

    fn section(name: &str, shortcuts: Vec<ShortcutView>) -> SectionView {
        SectionView {
            name: name.into(),
            shortcuts,
        }
    }

    fn sheet(sections: Vec<SectionView>) -> Content {
        Content {
            title: Some("Blender".into()),
            sections,
            ..Content::default()
        }
    }

    fn run<'a>(layout: &'a Layout, text: &str) -> &'a Run {
        layout
            .runs
            .iter()
            .find(|r| r.text == text)
            .unwrap_or_else(|| panic!("no run {text:?} in {:#?}", layout.runs))
    }

    fn has(layout: &Layout, text: &str) -> bool {
        layout.runs.iter().any(|r| r.text == text)
    }

    #[test]
    fn highlights_go_to_the_upper_half_at_twice_the_size_and_the_rest_below() {
        let content = sheet(vec![section(
            "Modeling",
            vec![
                highlight("Ctrl+R", "Loop cut", Some("Adds an edge loop.")),
                shortcut("G", "Grab"),
            ],
        )]);
        let layout = layout(&content, W, H, BASE, &mut Fixed);

        let title = run(&layout, "Blender");
        assert!(title.y < H as f32 / 2.0);
        let keys = run(&layout, "Ctrl+R");
        assert_eq!(keys.size, 2.0 * BASE);
        assert_eq!(keys.role, Role::Highlight);
        assert!(keys.y > title.y && keys.y + line_height(keys.size) <= H as f32 / 2.0);
        let short = run(&layout, "Loop cut");
        assert_eq!(
            (short.size, short.y, short.role),
            (2.0 * BASE, keys.y, Role::Highlight)
        );
        assert!(
            short.x > keys.x + keys.width,
            "keys, then the short description"
        );
        let long = run(&layout, "Adds an edge loop.");
        assert_eq!(long.size, BASE);
        assert_eq!(
            long.x, short.x,
            "the long description sits under the short one"
        );
        assert!(long.y >= short.y + line_height(short.size));

        assert!(
            run(&layout, "MODELING").y >= H as f32 / 2.0,
            "Section names in capitals"
        );
        let grab = run(&layout, "G");
        assert_eq!((grab.size, grab.role), (BASE, Role::Normal));
        assert!(grab.y > run(&layout, "MODELING").y);
        assert_eq!(run(&layout, "Grab").y, grab.y);
        assert_eq!(layout.runs.iter().filter(|r| r.text == "Ctrl+R").count(), 1);
    }

    fn many(prefix: &str, count: usize, make: fn(&str, &str) -> ShortcutView) -> Vec<ShortcutView> {
        (0..count)
            .map(|i| make(&format!("{prefix}{i}"), &format!("Action {prefix}{i}")))
            .collect()
    }

    fn hl(keys: &str, title: &str) -> ShortcutView {
        highlight(keys, title, None)
    }

    #[test]
    fn highlights_that_do_not_fit_shrink_but_not_below_the_base_size() {
        // At 34 px a Highlight takes 34 × 1.25 + 8.5 ≈ 51 px; 507 px hold 9 of them.
        let layout = layout(
            &sheet(vec![section("S", many("H", 12, hl))]),
            W,
            H,
            BASE,
            &mut Fixed,
        );
        let size = run(&layout, "H0").size;
        assert!(size < 2.0 * BASE && size > BASE, "shrunk to {size}");
        for i in 0..12 {
            let r = run(&layout, &format!("H{i}"));
            assert_eq!(r.size, size, "all Highlights share one size");
            assert!(r.y + line_height(size) <= H as f32 / 2.0);
        }
    }

    #[test]
    fn highlights_that_do_not_fit_at_the_base_size_move_to_the_lower_half() {
        let layout = layout(
            &sheet(vec![section("S", many("H", 40, hl))]),
            W,
            H,
            BASE,
            &mut Fixed,
        );
        assert_eq!(run(&layout, "H0").size, BASE);
        let last = run(&layout, "H39");
        assert!(last.y >= H as f32 / 2.0);
        assert_eq!((last.size, last.role), (BASE, Role::Highlight));
    }

    #[test]
    fn without_highlights_the_first_shortcuts_that_fit_fill_the_upper_half() {
        let layout = layout(
            &sheet(vec![section("S", many("K", 30, shortcut))]),
            W,
            H,
            BASE,
            &mut Fixed,
        );
        let first = run(&layout, "K0");
        assert_eq!((first.size, first.role), (2.0 * BASE, Role::Highlight));
        let upper: Vec<usize> = (0..30)
            .filter(|i| run(&layout, &format!("K{i}")).y < H as f32 / 2.0)
            .collect();
        assert!(upper.len() > 3 && upper.len() < 30, "{upper:?}");
        assert_eq!(upper, (0..upper.len()).collect::<Vec<_>>(), "in file order");
        let next = run(&layout, &format!("K{}", upper.len()));
        assert_eq!((next.size, next.role), (BASE, Role::Normal));
    }

    #[test]
    fn sections_are_columns_in_file_order() {
        let mut sections = vec![section("Top", vec![hl("T", "Top")])];
        for name in ["One", "Two", "Three"] {
            sections.push(section(name, many(name, 10, shortcut)));
        }
        let layout = layout(&sheet(sections), W, H, BASE, &mut Fixed);
        let (one, two, three) = (
            run(&layout, "ONE"),
            run(&layout, "TWO"),
            run(&layout, "THREE"),
        );
        assert!(
            one.x < two.x && two.x < three.x,
            "side by side, left to right"
        );
        assert_eq!(
            (one.y, two.y),
            (three.y, three.y),
            "each at the top of its column"
        );
        assert_eq!(one.size, BASE * 0.78);
        assert!(
            !has(&layout, "TOP"),
            "a Section left empty below has no name"
        );
    }

    #[test]
    fn shortcuts_that_do_not_fit_are_left_out_from_the_end_with_a_count() {
        let sections = vec![
            section("Top", vec![hl("T", "Top")]),
            section("Long", many("L", 2000, shortcut)),
        ];
        let layout = layout(&sheet(sections), W, H, BASE, &mut Fixed);
        let shown = (0..2000).filter(|i| has(&layout, &format!("L{i}"))).count();
        assert!(shown > 20, "{shown}");
        assert!(
            has(&layout, &format!("L{}", shown - 1)),
            "the first ones are kept"
        );
        let more = run(&layout, &format!("+{} more", 2000 - shown));
        assert!(more.y + line_height(more.size) <= H as f32 * 0.92);
        for r in &layout.runs {
            assert!(r.x >= 0.0 && r.x + r.width <= W as f32, "{r:?}");
        }
    }

    #[test]
    fn the_rect_is_the_smallest_one_around_all_text_inside_the_area() {
        let content = sheet(vec![section(
            "S",
            vec![hl("Ctrl+R", "Loop cut"), shortcut("G", "Grab")],
        )]);
        let layout = layout(&content, W, H, BASE, &mut Fixed);
        let Rect {
            x,
            y,
            width,
            height,
        } = layout.rect;
        assert!(x + width <= W && y + height <= H);
        assert!(width < W / 2, "only as wide as the text: {width}");
        for r in &layout.runs {
            let reach = reach(r.size);
            assert!(
                r.x - reach >= x as f32 && r.x + r.width + reach <= (x + width) as f32,
                "{r:?}"
            );
            assert!(
                r.y - reach >= y as f32 && r.y + line_height(r.size) + reach <= (y + height) as f32
            );
        }
        let left = layout
            .runs
            .iter()
            .map(|r| r.x - reach(r.size))
            .fold(f32::MAX, f32::min);
        assert_eq!(x, left.floor() as u32, "no empty margin");
    }

    #[test]
    fn the_error_line_is_in_the_highlight_colour_above_the_title() {
        let content = Content {
            error: Some("bad.yaml:1:1 — oops".into()),
            ..sheet(vec![section("S", vec![shortcut("G", "Grab")])])
        };
        let layout = layout(&content, W, H, BASE, &mut Fixed);
        let error = run(&layout, "bad.yaml:1:1 — oops");
        assert_eq!((error.role, error.size), (Role::Highlight, BASE));
        assert!(error.y < run(&layout, "Blender").y);
    }

    #[test]
    fn long_descriptions_wrap() {
        let long = "word ".repeat(60);
        let content = sheet(vec![section("S", vec![highlight("A", "B", Some(&long))])]);
        let layout = layout(&content, W, H, BASE, &mut Fixed);
        let lines: Vec<&Run> = layout
            .runs
            .iter()
            .filter(|r| r.text.starts_with("word"))
            .collect();
        assert!(lines.len() >= 2);
        assert!(lines.iter().all(|r| r.width <= 40.0 * BASE));
        assert_eq!(
            lines
                .iter()
                .map(|r| r.text.split(' ').count())
                .sum::<usize>(),
            60
        );
    }
}
