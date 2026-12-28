//! The original look's frame, composed on the CPU (rev/menus.md "Original look (rendering, specific to the
//! original)", "Files and widget placement"): a 640x480 palette picture from the front end's files
//! (`pop3_format::fenew`), then turned to RGBA. Pure: the page's layout (`layout`) and the drawing (`compose`) only
//! read what they are given.

use super::pages::{Action, Page};
use pop3_format::Sprite;
use pop3_format::fenew::{Backdrop, FontRole, FrontEnd, HEIGHT, WIDTH};

pub const W: i32 = WIDTH as i32;
pub const H: i32 = HEIGHT as i32;
/// Main-menu and options rows: the first's top, then one every `ROW_STEP` (139 + 30k).
pub const ROW_TOP: i32 = 139;
pub const ROW_STEP: i32 = 30;
/// Back's top, on every page that has it.
pub const BACK_TOP: i32 = 454;
/// The options tabs' top and the centres of Game and Sound (the original's Graphics tab, at 470, is not ours).
pub const TABS_TOP: i32 = 420;
pub const GAME_TAB_X: i32 = 170;
pub const SOUND_TAB_X: i32 = 320;
/// A Yes/No page: its title's top, Yes and No below it.
pub const CONFIRM_TOP: i32 = 160;
/// A list page (the load page's layout): its title's top, the box's top-left and size in 16-pixel tiles, its rows.
pub const LIST_TITLE_TOP: i32 = 130;
pub const LIST_BOX: (i32, i32) = (80, 160);
pub const LIST_TILES: (i32, i32) = (30, 12);
pub const LIST_ROWS: usize = 9;
pub const LIST_PITCH: i32 = 20;
pub const BOX_PADDING: i32 = 6;
const TILE: i32 = 16;
/// The main menu's version string and its top-left (rev/menus.md "Files and widget placement"): ours with the
/// licence and that the project is not the original makers'.
pub const VERSION: &str = concat!(
    "v",
    env!("CARGO_PKG_VERSION"),
    "  AGPL-3.0  Not affiliated with Bullfrog or EA"
);
pub const VERSION_AT: (i32, i32) = (10, 460);
/// The logo's centre height.
pub const LOGO_Y: i32 = 60;
/// The slider's track and knob widths (`feslider.spr` sprites 0 and 1): the knob's left edge goes from the track's
/// left to `TRACK_W - KNOB_W` past it.
pub const TRACK_W: i32 = 308;
pub const KNOB_W: i32 = 23;
/// A slider value's full scale (the original's 0..0x10000).
pub const FULL: u32 = 0x10000;

/// Which of the two text sizes (the original's styles 2 and 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Big,
    Small,
}

/// Which font of its size a text is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Idle,
    Highlighted,
    Label,
    Title,
}

pub fn font_role(size: Size, state: State) -> FontRole {
    match (size, state) {
        (Size::Big, State::Idle) => FontRole::Idle33,
        (Size::Big, State::Highlighted) => FontRole::Highlighted33,
        (Size::Big, State::Label) => FontRole::Label33,
        (Size::Big, State::Title) => FontRole::Title33,
        (Size::Small, State::Idle) => FontRole::Idle20,
        (Size::Small, State::Highlighted) => FontRole::Highlighted20,
        (Size::Small, State::Label) => FontRole::Label20,
        (Size::Small, State::Title) => FontRole::Title20,
    }
}

fn shadow_role(size: Size) -> FontRole {
    match size {
        Size::Big => FontRole::Shadow33,
        Size::Small => FontRole::Shadow20,
    }
}

/// A text placed on the frame: its top-left, its size, and the entry it is (None: a title or a note).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub text: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub size: Size,
    pub state: State,
    pub entry: Option<usize>,
}

/// A slider row (rev/menus.md "Files and widget placement", Slider): the track's top-left, its entry, whether lit,
/// and its value out of `FULL` (set by the caller, 0 from `layout`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slider {
    pub x: i32,
    pub y: i32,
    pub entry: usize,
    pub lit: bool,
    pub value: u32,
}

/// The knob's left edge on a track at `x` for `value` (out of `FULL`, clamped).
pub fn knob_x(x: i32, value: u32) -> i32 {
    x + (((TRACK_W - KNOB_W) as i64 * value.min(FULL) as i64) >> 16) as i32
}

/// The value a pointer at `px` picks on a track at `x`: the knob centred on it, in percent.
pub fn percent_at(x: i32, px: i32) -> u32 {
    let span = TRACK_W - KNOB_W;
    (((px - x - KNOB_W / 2).clamp(0, span) * 100 + span / 2) / span) as u32
}

/// A page's whole layout: its texts, sliders, the list box (top-left and size in tiles) if any, and whether the logo
/// shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub texts: Vec<Placed>,
    pub sliders: Vec<Slider>,
    pub list_box: Option<((i32, i32), (i32, i32))>,
    pub logo: bool,
}

/// Text sizes, from the fonts.
pub trait Metrics {
    fn width(&self, size: Size, text: &str) -> i32;
    fn height(&self, size: Size) -> i32;
}

/// A character's glyph index in a 224-glyph font: Latin-1 from 0x20, anything else as '?'.
pub fn glyph(c: char) -> usize {
    let code = c as u32;
    if (0x20..=0xFF).contains(&code) {
        code as usize - 0x20
    } else {
        '?' as usize - 0x20
    }
}

impl Metrics for FrontEnd {
    fn width(&self, size: Size, text: &str) -> i32 {
        let font = self.font(font_role(size, State::Idle));
        text.chars()
            .filter_map(|c| font.sprites.get(glyph(c)))
            .map(|s| s.width as i32)
            .sum()
    }

    fn height(&self, size: Size) -> i32 {
        let font = self.font(font_role(size, State::Idle));
        font.sprites
            .iter()
            .map(|s| s.height as i32)
            .max()
            .unwrap_or(0)
    }
}

/// Whether a page is drawn in the original look: all but the typed save name and the shortcuts list, which keep ours
/// [ours: no text field and no key list in the original's widgets].
pub fn drawn_original(page: Page) -> bool {
    !matches!(page, Page::NameSave | Page::Shortcuts | Page::Notice)
}

fn list_page(page: Page) -> bool {
    matches!(
        page,
        Page::Levels | Page::LoadGame | Page::SaveGame | Page::DeleteSave | Page::Credits
    )
}

/// The list box's room for a row of text, pixels.
const LIST_TEXT_W: i32 = LIST_TILES.0 * TILE - 2 * BOX_PADDING - 12;

/// `text` wrapped at spaces to lines no wider than `width` in `size` (a word wider than that alone on its line).
fn wrap(m: &impl Metrics, size: Size, text: &str, width: i32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if m.width(size, &format!("{line} {word}")) <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

/// The credits' lines wrapped to the list box's width, every row shown, and the box's height in tiles: it grows
/// down to fit them at `LIST_PITCH`, short of Back, then the rows close up [ours: our own page, nothing to select
/// in it to scroll to].
fn credit_rows(list: &[usize], labels: &[String], m: &impl Metrics) -> (Vec<Placed>, i32) {
    let rows: Vec<(usize, String)> = list
        .iter()
        .flat_map(|&i| {
            wrap(m, Size::Small, &labels[i], LIST_TEXT_W)
                .into_iter()
                .map(move |l| (i, l))
        })
        .collect();
    let n = rows.len().max(1) as i32;
    let tallest = (BACK_TOP - LIST_BOX.1) / TILE;
    let tiles = ((n * LIST_PITCH + 2 * BOX_PADDING + TILE - 1) / TILE).clamp(LIST_TILES.1, tallest);
    let h = m.height(Size::Small);
    let pitch = LIST_PITCH.min((tiles * TILE - 2 * BOX_PADDING) / n).max(h);
    let placed = rows
        .into_iter()
        .enumerate()
        .map(|(row, (i, text))| Placed {
            w: m.width(Size::Small, &text),
            text,
            x: LIST_BOX.0 + BOX_PADDING + 6,
            y: LIST_BOX.1 + BOX_PADDING + row as i32 * pitch,
            h,
            size: Size::Small,
            state: State::Label,
            entry: Some(i),
        })
        .collect();
    (placed, tiles)
}

/// Where a page's texts go. `labels` are the entries' texts as shown, `highlighted` the entry drawn lit, `focus`
/// the focused one (a list scrolls to keep it in view), `title` the page's, `note` the line under it, if any.
pub fn layout(
    page: Page,
    entries: &[(String, Action)],
    labels: &[String],
    highlighted: Option<usize>,
    focus: usize,
    title: &str,
    note: Option<&str>,
    m: &impl Metrics,
) -> Layout {
    let mut out = Layout {
        logo: page != Page::Paused,
        ..Layout::default()
    };
    let state_of = |i: usize| match entries[i].1 {
        Action::Label | Action::Inert => State::Label,
        _ if highlighted == Some(i) => State::Highlighted,
        _ => State::Idle,
    };
    let centred =
        |text: &str, cx: i32, top: i32, size: Size, state: State, entry: Option<usize>| {
            let w = m.width(size, text);
            Placed {
                text: text.to_string(),
                x: cx - w / 2,
                y: top,
                w,
                h: m.height(size),
                size,
                state,
                entry,
            }
        };
    if page == Page::Main {
        out.texts.push(Placed {
            text: VERSION.to_string(),
            x: VERSION_AT.0,
            y: VERSION_AT.1,
            w: m.width(Size::Small, VERSION),
            h: m.height(Size::Small),
            size: Size::Small,
            state: State::Label,
            entry: None,
        });
    }
    let mut rows = 0;
    let list: Vec<usize> = (0..entries.len())
        .filter(|&i| list_page(page) && entries[i].1 != Action::Back)
        .collect();
    if list_page(page) {
        out.texts.push(centred(
            title,
            W / 2,
            LIST_TITLE_TOP,
            Size::Big,
            State::Title,
            None,
        ));
        out.list_box = Some((LIST_BOX, LIST_TILES));
        let at = list.iter().position(|&i| i == focus).unwrap_or(0);
        let first = at
            .saturating_sub(LIST_ROWS / 2)
            .min(list.len().saturating_sub(LIST_ROWS));
        if page == Page::Credits {
            let (rows, tiles) = credit_rows(&list, labels, m);
            out.texts.extend(rows);
            out.list_box = Some((LIST_BOX, (LIST_TILES.0, tiles)));
        }
        let scrolled = if page == Page::Credits {
            &[][..]
        } else {
            &list[..]
        };
        for (row, &i) in scrolled.iter().skip(first).take(LIST_ROWS).enumerate() {
            let w = m.width(Size::Small, &labels[i]);
            out.texts.push(Placed {
                text: labels[i].clone(),
                x: LIST_BOX.0 + BOX_PADDING + 6,
                y: LIST_BOX.1 + BOX_PADDING + row as i32 * LIST_PITCH,
                w: w.max(LIST_TEXT_W),
                h: m.height(Size::Small),
                size: Size::Small,
                state: state_of(i),
                entry: Some(i),
            });
        }
    }
    if page.is_confirm() {
        out.texts.push(centred(
            title,
            W / 2,
            CONFIRM_TOP,
            Size::Big,
            State::Title,
            None,
        ));
    }
    if let Some(note) = note {
        out.texts.push(centred(
            note,
            W / 2,
            ROW_TOP - 26,
            Size::Small,
            State::Label,
            None,
        ));
    }
    for (i, (_, action)) in entries.iter().enumerate() {
        if list.contains(&i) {
            continue;
        }
        let text = &labels[i];
        let placed = match action {
            Action::Back => centred(text, W / 2, BACK_TOP, Size::Big, state_of(i), Some(i)),
            Action::Label | Action::Switch(_) if page.is_options() => {
                let game = matches!(action, Action::Switch(Page::OptionsGame))
                    || (*action == Action::Label && page == Page::OptionsGame);
                let x = if game { GAME_TAB_X } else { SOUND_TAB_X };
                centred(text, x, TABS_TOP, Size::Big, state_of(i), Some(i))
            }
            Action::Volume(_) if page.is_options() => {
                let top = ROW_TOP + ROW_STEP * rows;
                rows += 2;
                out.sliders.push(Slider {
                    x: W / 2 - TRACK_W / 2,
                    y: top + ROW_STEP,
                    entry: i,
                    lit: highlighted == Some(i),
                    value: 0,
                });
                centred(&entries[i].0, W / 2, top, Size::Big, state_of(i), Some(i))
            }
            _ if page.is_confirm() => {
                let top = CONFIRM_TOP + ROW_STEP * (rows + 1);
                rows += 1;
                centred(text, W / 2, top, Size::Big, state_of(i), Some(i))
            }
            _ => {
                let top = ROW_TOP + ROW_STEP * rows;
                rows += 1;
                centred(text, W / 2, top, Size::Big, state_of(i), Some(i))
            }
        };
        out.texts.push(placed);
    }
    out
}

/// The focused level's briefing under the list box, cut short of Back [ours].
pub fn place_briefing(out: &mut Layout, briefing: &str, m: &impl Metrics) {
    let (top, h) = (LIST_BOX.1 + LIST_TILES.1 * TILE + 8, m.height(Size::Small));
    let room = ((BACK_TOP - top) / LIST_PITCH).max(1) as usize;
    let paragraphs = briefing.lines().filter(|l| !l.trim().is_empty());
    let mut lines: Vec<String> = paragraphs
        .flat_map(|p| wrap(m, Size::Small, p, LIST_TEXT_W))
        .collect();
    if lines.len() > room {
        lines.truncate(room);
        lines[room - 1].push_str("...");
    }
    out.texts
        .extend(lines.into_iter().enumerate().map(|(row, text)| Placed {
            w: m.width(Size::Small, &text),
            text,
            x: LIST_BOX.0 + BOX_PADDING + 6,
            y: top + row as i32 * LIST_PITCH,
            h,
            size: Size::Small,
            state: State::Label,
            entry: None,
        }));
}

/// How a sprite's pixels meet the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blit {
    /// Palette indices, drawn as they are.
    Opaque,
    /// Light levels: the frame's pixel through that row of the fade table.
    Fade,
    /// Palette indices blended with the frame's pixel (the ghost table).
    Ghost,
}

/// The frame being composed: palette indices, and which pixels are drawn (all of them over the background; over a
/// paused game, only what was drawn).
pub struct Canvas {
    pub px: Vec<u8>,
    pub drawn: Vec<bool>,
    /// Each drawn pixel's opacity, and the opacity opaque blits draw with now.
    pub alpha: Vec<u8>,
    pub opacity: u8,
}

impl Canvas {
    pub fn backdrop(b: &Backdrop) -> Self {
        Canvas {
            px: b.image.clone(),
            drawn: vec![true; WIDTH * HEIGHT],
            alpha: vec![255; WIDTH * HEIGHT],
            opacity: 255,
        }
    }

    pub fn clear() -> Self {
        Canvas {
            px: vec![0; WIDTH * HEIGHT],
            drawn: vec![false; WIDTH * HEIGHT],
            alpha: vec![0; WIDTH * HEIGHT],
            opacity: 255,
        }
    }

    /// `sprite` with its top-left at (`x`, `y`), clipped to the frame. Fade and blend need a pixel under them: over
    /// nothing drawn they are skipped.
    pub fn blit(&mut self, b: &Backdrop, sprite: &Sprite, x: i32, y: i32, mode: Blit) {
        for sy in 0..sprite.height as i32 {
            let py = y + sy;
            if !(0..H).contains(&py) {
                continue;
            }
            for sx in 0..sprite.width as i32 {
                let px = x + sx;
                if !(0..W).contains(&px) {
                    continue;
                }
                let Some(src) = sprite.pixels[(sy * sprite.width as i32 + sx) as usize] else {
                    continue;
                };
                let k = (py * W + px) as usize;
                match mode {
                    Blit::Opaque => {
                        self.px[k] = src;
                        self.drawn[k] = true;
                        self.alpha[k] = self.opacity;
                    }
                    Blit::Fade if self.drawn[k] => self.px[k] = b.faded(src, self.px[k]),
                    Blit::Ghost if self.drawn[k] => self.px[k] = b.blended(src, self.px[k]),
                    _ => {}
                }
            }
        }
    }

    /// RGBA through `palette`; pixels not drawn are clear.
    pub fn rgba(&self, palette: &[[u8; 3]]) -> Vec<u8> {
        let mut out = Vec::with_capacity(WIDTH * HEIGHT * 4);
        for ((&i, &drawn), &a) in self.px.iter().zip(&self.drawn).zip(&self.alpha) {
            let [r, g, b] = palette.get(i as usize).copied().unwrap_or([0, 0, 0]);
            out.extend_from_slice(&[r, g, b, if drawn { a } else { 0 }]);
        }
        out
    }
}

/// A shadow's top-left for something at `at` of size `size`, lit from `light`: pushed away from it by 1/32 of the
/// distance per axis (`shadow = glyph - ((light - centre) >> 5)`).
pub fn shadow_at(at: (i32, i32), size: (i32, i32), light: (i32, i32)) -> (i32, i32) {
    let centre = (at.0 + size.0 / 2, at.1 + size.1 / 2);
    (
        at.0 - ((light.0 - centre.0) >> 5),
        at.1 - ((light.1 - centre.1) >> 5),
    )
}

/// The box tile at (`col`, `row`) of a box `cols` x `rows` tiles: the original's whole-tile 9-slice.
pub fn box_tile(col: i32, row: i32, cols: i32, rows: i32) -> usize {
    let last_col = col == cols - 1;
    match (row, row == rows - 1) {
        (0, _) if col == 0 => 1,
        (0, _) if last_col => 4,
        (0, _) => {
            if col % 2 == 0 {
                3
            } else {
                2
            }
        }
        (_, true) if col == 0 => 6,
        (_, true) if last_col => 9,
        (_, true) => {
            if col % 2 == 0 {
                8
            } else {
                7
            }
        }
        _ if col == 0 => 10,
        _ if last_col => 5,
        _ => 0,
    }
}

/// What the frame shows beyond the layout: the pointer in frame pixels (mouse mode), the light the shadows are cast
/// from, the cursor glow's frame, and whether it is over a paused game (no background, shadows or glow).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scene {
    pub mouse: Option<(i32, i32)>,
    /// Where the front end's own pointer is drawn (`fepointe.spr`, hotspot at its top-left), if it is.
    pub pointer: Option<(i32, i32)>,
    /// Over a paused game: the texts' fade-in so far (`fade_in`), 0..=255.
    pub fade: u8,
    pub light: (i32, i32),
    pub glow_frame: usize,
    pub over_game: bool,
    pub language: u32,
}

/// How far the pause menu's text has faded in `secs` after it opened (rev/menus.md "Front-end menus", the pause
/// menu [exe]): a sine's first quarter, 1000 of its 2048 steps a second, so full after 0.512 s; 0..=255.
pub fn fade_in(secs: f32) -> u8 {
    let phase = (secs.max(0.0) * 1000.0).min(512.0);
    (game_core::angle::sin(phase as u32) * 255 / game_core::angle::ONE) as u8
}

/// A text's opacity over a paused game for fade `a`: idle entries two fifths so the selected one stands out, titles
/// a third, the rest all of it.
pub fn text_opacity(a: u8, state: State) -> u8 {
    match state {
        State::Idle => (a as u32 * 2 / 5) as u8,
        State::Title => a / 3,
        _ => a,
    }
}

/// The state a text is drawn in: over a paused game, idle texts take the brighter label font (ours: the original
/// pulses its pause menus' text brightness instead, not traced).
pub fn drawn_state(state: State, over_game: bool) -> State {
    match state {
        State::Idle if over_game => State::Label,
        s => s,
    }
}

fn each_glyph(fe: &FrontEnd, p: &Placed, over_game: bool, mut f: impl FnMut(&Sprite, i32, i32)) {
    let font = fe.font(font_role(p.size, drawn_state(p.state, over_game)));
    let mut x = p.x;
    for c in p.text.chars() {
        if let Some(s) = font.sprites.get(glyph(c)) {
            f(s, x, p.y);
            x += s.width as i32;
        }
    }
}

/// The frame, back to front: background, list box, text shadows, logo shadow, cursor glow, texts, logo and its mark.
pub fn compose(fe: &FrontEnd, layout: &Layout, scene: &Scene) -> Canvas {
    let b = &fe.backdrop;
    let mut c = if scene.over_game {
        Canvas::clear()
    } else {
        Canvas::backdrop(b)
    };
    if let Some(((bx, by), (cols, rows))) = layout.list_box {
        let blit = if scene.over_game {
            Blit::Opaque
        } else {
            Blit::Ghost
        };
        for row in 0..rows {
            for col in 0..cols {
                if let Some(t) = fe.boxes.sprites.get(box_tile(col, row, cols, rows)) {
                    c.blit(b, t, bx + col * TILE, by + row * TILE, blit);
                }
            }
        }
    }
    for sl in &layout.sliders {
        let track = if scene.over_game {
            Blit::Opaque
        } else {
            Blit::Ghost
        };
        if let Some(t) = fe.slider.sprites.first() {
            c.blit(b, t, sl.x, sl.y, track);
        }
        if let Some(k) = fe.slider.sprites.get(if sl.lit { 2 } else { 1 }) {
            c.blit(b, k, knob_x(sl.x, sl.value), sl.y, Blit::Opaque);
        }
    }
    let logo = fe
        .logo
        .sprites
        .first()
        .filter(|_| layout.logo && !scene.over_game);
    let logo_at = logo.map(|s| ((W - s.width as i32) / 2, LOGO_Y - s.height as i32 / 2));
    if !scene.over_game {
        for p in &layout.texts {
            let shadows = fe.font(shadow_role(p.size));
            let mut x = p.x;
            for ch in p.text.chars() {
                let g = glyph(ch);
                let main = fe.font(font_role(p.size, p.state)).sprites.get(g);
                if let (Some(s), Some(m)) = (shadows.sprites.get(g), main) {
                    let at = shadow_at((x, p.y), (m.width as i32, m.height as i32), scene.light);
                    c.blit(b, s, at.0, at.1, Blit::Fade);
                }
                x += main.map_or(0, |m| m.width as i32);
            }
        }
        if let (Some(shadow), Some(_)) = (fe.logo_shadow.sprites.first(), logo) {
            let base = (
                (W - shadow.width as i32) / 2,
                LOGO_Y - shadow.height as i32 / 2,
            );
            let at = shadow_at(
                base,
                (shadow.width as i32, shadow.height as i32),
                scene.light,
            );
            c.blit(b, shadow, at.0, at.1, Blit::Fade);
        }
        if let (Some((mx, my)), Some(glow)) = (
            scene.mouse,
            fe.glow
                .sprites
                .get(scene.glow_frame % fe.glow.sprites.len().max(1)),
        ) {
            c.blit(
                b,
                glow,
                mx - glow.width as i32 / 2,
                my - glow.height as i32 / 2,
                Blit::Fade,
            );
        }
    }
    for p in &layout.texts {
        c.opacity = if scene.over_game {
            text_opacity(scene.fade, p.state)
        } else {
            255
        };
        each_glyph(fe, p, scene.over_game, |s, x, y| {
            c.blit(b, s, x, y, Blit::Opaque)
        });
    }
    c.opacity = 255;
    if let (Some(logo), Some((lx, ly))) = (logo, logo_at) {
        c.blit(b, logo, lx, ly, Blit::Opaque);
        if scene.language != 11
            && let Some(mark) = fe.logo.sprites.get(1)
        {
            c.blit(b, mark, lx + logo.width as i32, ly, Blit::Opaque);
        }
    }
    if let (Some((px, py)), Some(p)) = (scene.pointer, fe.pointer.sprites.first()) {
        c.blit(b, p, px, py, Blit::Opaque);
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed;

    impl Metrics for Fixed {
        fn width(&self, size: Size, text: &str) -> i32 {
            text.len() as i32 * if size == Size::Big { 20 } else { 10 }
        }

        fn height(&self, size: Size) -> i32 {
            if size == Size::Big { 30 } else { 20 }
        }
    }

    fn entries(names: &[(&str, Action)]) -> (Vec<(String, Action)>, Vec<String>) {
        let e: Vec<(String, Action)> = names.iter().map(|(n, a)| (n.to_string(), *a)).collect();
        let labels = e.iter().map(|x| x.0.clone()).collect();
        (e, labels)
    }

    #[test]
    fn credit_lines_wrap_inside_the_list_box_and_all_fit() {
        let long = "word ".repeat(30);
        let (e, l) = entries(&[
            (long.trim(), Action::Inert),
            ("short", Action::Inert),
            ("Back", Action::Back),
        ]);
        let out = layout(Page::Credits, &e, &l, None, 2, "Credits", None, &Fixed);
        let rows: Vec<&Placed> = out
            .texts
            .iter()
            .filter(|p| p.entry.is_some_and(|i| i < 2))
            .collect();
        assert_eq!(
            rows.len(),
            5,
            "149 characters at 10 px into 456 px: 4 rows, then the short line"
        );
        assert!(
            rows.iter()
                .all(|p| p.w <= LIST_TEXT_W && p.x + p.w <= LIST_BOX.0 + LIST_TILES.0 * TILE)
        );
        assert_eq!(rows[4].text, "short");
        assert!(rows.windows(2).all(|w| w[1].y - w[0].y == LIST_PITCH));
        assert_eq!(
            out.list_box,
            Some((LIST_BOX, LIST_TILES)),
            "5 rows fit the usual box"
        );
    }

    #[test]
    fn the_credits_box_grows_to_back_then_its_rows_close_up() {
        let lines: Vec<String> = (0..20).map(|k| format!("line {k}")).collect();
        let named: Vec<(&str, Action)> =
            lines.iter().map(|t| (t.as_str(), Action::Inert)).collect();
        let (e, l) = entries(&named);
        struct Small;
        impl Metrics for Small {
            fn width(&self, _: Size, text: &str) -> i32 {
                text.len() as i32 * 8
            }
            fn height(&self, _: Size) -> i32 {
                12
            }
        }
        let out = layout(Page::Credits, &e, &l, None, 0, "Credits", None, &Small);
        let last = out.texts.iter().rfind(|p| p.entry.is_some()).unwrap();
        assert_eq!(out.texts.iter().filter(|p| p.entry.is_some()).count(), 20);
        let (_, (_, tiles)) = out.list_box.unwrap();
        assert!(
            LIST_BOX.1 + tiles * TILE <= BACK_TOP,
            "the box stops short of Back"
        );
        assert!(last.y + last.h <= LIST_BOX.1 + tiles * TILE - BOX_PADDING);
    }

    #[test]
    fn the_main_menu_shows_the_version_bottom_left_and_only_there() {
        let (e, l) = entries(&[("Quit", Action::Quit)]);
        let version = |page| {
            layout(page, &e, &l, None, 0, "", None, &Fixed)
                .texts
                .into_iter()
                .find(|p| p.text == VERSION)
        };
        let v = version(Page::Main).unwrap();
        assert_eq!(
            ((v.x, v.y), v.size, v.entry),
            (VERSION_AT, Size::Small, None)
        );
        assert!(version(Page::OptionsSound).is_none());
    }

    #[test]
    fn main_menu_rows_are_centred_from_139_every_30() {
        let (e, l) = entries(&[("New game", Action::NewGame), ("Quit", Action::Quit)]);
        let out = layout(Page::Main, &e, &l, Some(1), 0, "t", None, &Fixed);
        assert!(out.logo);
        let rows: Vec<(i32, i32, State)> = out
            .texts
            .iter()
            .filter(|p| p.entry.is_some())
            .map(|p| (p.x, p.y, p.state))
            .collect();
        assert_eq!(
            rows,
            [(240, 139, State::Idle), (280, 169, State::Highlighted)]
        );
    }

    #[test]
    fn options_tabs_sit_at_their_places_back_at_the_bottom() {
        let (e, l) = entries(&[
            ("Master", Action::Speed),
            ("Sound", Action::Label),
            ("Game", Action::Switch(Page::OptionsGame)),
            ("Back", Action::Back),
        ]);
        let out = layout(Page::OptionsSound, &e, &l, None, 0, "t", None, &Fixed);
        let at = |i: usize| {
            let p = out.texts.iter().find(|p| p.entry == Some(i)).unwrap();
            (p.x + p.w / 2, p.y, p.state)
        };
        assert_eq!(at(0), (320, 139, State::Idle));
        assert_eq!(
            at(1),
            (SOUND_TAB_X, TABS_TOP, State::Label),
            "the active tab in the label font"
        );
        assert_eq!(at(2), (GAME_TAB_X, TABS_TOP, State::Idle));
        assert_eq!(at(3), (320, BACK_TOP, State::Idle));
    }

    #[test]
    fn a_volume_takes_its_name_row_then_a_slider_row() {
        use crate::audio_mix::{Channel, Slot};
        let (e, mut l) = entries(&[
            ("Master", Action::Volume(Slot::Master)),
            ("Music", Action::Volume(Slot::Channel(Channel::Music))),
            ("Mute all", Action::ToggleMuteAll),
        ]);
        l[0] = "Master: 80%".into();
        let out = layout(Page::OptionsSound, &e, &l, Some(1), 0, "t", None, &Fixed);
        let name = out.texts.iter().find(|p| p.entry == Some(0)).unwrap();
        assert_eq!(
            (name.text.as_str(), name.y),
            ("Master", 139),
            "the name only"
        );
        assert_eq!(
            out.sliders
                .iter()
                .map(|s| (s.x, s.y, s.entry, s.lit))
                .collect::<Vec<_>>(),
            vec![(166, 169, 0, false), (166, 229, 1, true)]
        );
        let mute = out.texts.iter().find(|p| p.entry == Some(2)).unwrap();
        assert_eq!(mute.y, 139 + 4 * ROW_STEP);
    }

    #[test]
    fn the_knob_runs_along_the_track_and_the_pointer_picks_a_percent() {
        assert_eq!(knob_x(100, 0), 100);
        assert_eq!(knob_x(100, FULL), 100 + TRACK_W - KNOB_W);
        assert_eq!(knob_x(100, 2 * FULL), 100 + TRACK_W - KNOB_W, "clamped");
        assert_eq!(percent_at(100, 100), 0);
        assert_eq!(
            percent_at(100, 100 + KNOB_W / 2 + (TRACK_W - KNOB_W) / 2),
            50
        );
        assert_eq!(percent_at(100, 1000), 100);
    }

    #[test]
    fn a_long_list_shows_nine_rows_round_the_focus_in_its_box() {
        let names: Vec<(String, Action)> = (0..20)
            .map(|k| (format!("Level {k}"), Action::PlayLevel(k)))
            .chain([("Back".to_string(), Action::Back)])
            .collect();
        let labels: Vec<String> = names.iter().map(|n| n.0.clone()).collect();
        let out = layout(
            Page::Levels,
            &names,
            &labels,
            Some(15),
            15,
            "New game",
            None,
            &Fixed,
        );
        assert_eq!(out.list_box, Some((LIST_BOX, LIST_TILES)));
        let rows: Vec<usize> = out
            .texts
            .iter()
            .filter(|p| p.size == Size::Small)
            .filter_map(|p| p.entry)
            .collect();
        assert_eq!(rows, (11..20).collect::<Vec<_>>());
        assert!(
            out.texts
                .iter()
                .any(|p| p.entry == Some(20) && p.y == BACK_TOP)
        );
    }

    #[test]
    fn a_briefing_stands_between_the_list_and_back_cut_when_too_long() {
        let mut out = Layout::default();
        place_briefing(&mut out, "Cross.\n\nThen win.", &Fixed);
        let texts: Vec<&str> = out.texts.iter().map(|p| p.text.as_str()).collect();
        assert_eq!(texts, ["Cross.", "Then win."]);
        assert!(out.texts[0].y > LIST_BOX.1 + LIST_TILES.1 * TILE);
        let mut out = Layout::default();
        place_briefing(&mut out, &"word ".repeat(100), &Fixed);
        let last = out.texts.last().unwrap();
        assert!(last.text.ends_with("...") && last.y + last.h <= BACK_TOP);
    }

    #[test]
    fn the_pause_text_fades_in_over_half_a_second_titles_and_idle_texts_fainter() {
        assert_eq!(fade_in(0.0), 0);
        assert!(
            fade_in(0.25) > 150 && fade_in(0.25) < 200,
            "{}",
            fade_in(0.25)
        );
        assert_eq!(fade_in(0.512), 255);
        assert_eq!(fade_in(5.0), 255, "then holds");
        assert_eq!(text_opacity(255, State::Idle), 102);
        assert_eq!(text_opacity(255, State::Title), 85);
        assert_eq!(text_opacity(255, State::Highlighted), 255);
    }

    #[test]
    fn idle_texts_are_brighter_over_a_paused_game() {
        assert_eq!(drawn_state(State::Idle, true), State::Label);
        assert_eq!(drawn_state(State::Idle, false), State::Idle);
        assert_eq!(drawn_state(State::Highlighted, true), State::Highlighted);
    }

    #[test]
    fn shadows_fall_away_from_the_light() {
        assert_eq!(shadow_at((100, 100), (20, 20), (110, 110)), (100, 100));
        assert_eq!(shadow_at((100, 100), (20, 20), (110 + 320, 110)), (90, 100));
        assert_eq!(
            shadow_at((100, 100), (20, 20), (110 - 320, 110)),
            (110, 100)
        );
    }

    #[test]
    fn the_box_tiles_follow_the_nine_slice() {
        let row = |r: i32| (0..5).map(|c| box_tile(c, r, 5, 3)).collect::<Vec<_>>();
        assert_eq!(row(0), [1, 2, 3, 2, 4]);
        assert_eq!(row(1), [10, 0, 0, 0, 5]);
        assert_eq!(row(2), [6, 7, 8, 7, 9]);
    }

    #[test]
    fn blits_fade_and_blend_only_over_what_is_drawn() {
        let b = Backdrop {
            image: vec![5; WIDTH * HEIGHT],
            palette: vec![[0, 0, 0]; 256],
            fade: (0..64 * 256).map(|k| (k / 256) as u8).collect(),
            ghost: vec![9; 65536],
        };
        let s = Sprite {
            width: 2,
            height: 1,
            pixels: vec![Some(40), None],
        };
        let mut c = Canvas::backdrop(&b);
        c.blit(&b, &s, 0, 0, Blit::Fade);
        assert_eq!((c.px[0], c.px[1]), (40, 5));
        c.blit(&b, &s, 0, 1, Blit::Ghost);
        assert_eq!(c.px[W as usize], 9);
        let mut over = Canvas::clear();
        over.blit(&b, &s, 0, 0, Blit::Fade);
        assert!(!over.drawn[0]);
        over.blit(&b, &s, -1, -1, Blit::Opaque);
        assert!(!over.drawn[0], "clipped");
    }

    #[test]
    fn glyphs_from_space_unknown_as_a_question_mark() {
        assert_eq!(glyph(' '), 0);
        assert_eq!(glyph('A'), 33);
        assert_eq!(glyph('é'), 0xE9 - 0x20);
        assert_eq!(glyph('★'), glyph('?'));
    }
}
