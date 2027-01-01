//! Options sub-screens (2026-12-23): MY COLORS (make one- or two-colour player colours), EMOJI (turn single emoji
//! off, rename them), PICTURES (local upload page address, rename/delete), the MUSIC dropdown and the on-screen keyboard used to
//! name things. A child module of main.rs, so it uses App's fields directly.

use super::*;
use crate::custom;

/// What the on-screen keyboard is naming.
#[derive(Clone, Copy, PartialEq)]
pub enum KbFor {
    Color,
    Icon(usize), // custom icon index (emoji or picture)
}

pub struct Kb {
    pub text: String,
    pub x: usize,
    pub y: usize,
    pub target: KbFor,
}

const KB_ROWS: [&str; 3] = ["ABCDEFGHIJKLM", "NOPQRSTUVWXYZ", "0123456789-' "];
const KB_KEYS: [&str; 3] = ["SPACE", "DEL", "OK"]; // fourth row

/// A colour being made or changed in MY COLORS.
pub struct ColEdit {
    pub idx: Option<usize>, // which saved colour (None = new)
    pub a: Rgb,
    pub b: Option<Rgb>,
    pub name: String,
    pub row: usize,               // COLOR 1, COLOR 2, NAME, SAVE, DELETE, BACK
    pub grid: Option<(u8, usize)>, // picking colour 1 or 2: cursor in GRID
    pub confirm: bool,            // DELETE pressed once
}

#[derive(Default)]
pub struct Ex {
    pub kb: Option<Kb>,
    pub col_sel: usize,
    pub col: Option<ColEdit>,
    pub emoji: usize, // cursor: custom icon index of an emoji
    pub pic: usize,   // cursor among pictures
    pub pic_confirm: bool,
    pub music_pick: Option<usize>, // MUSIC dropdown cursor
    pub seen: u32,                 // upload::CHANGES last loaded
}

// ---------------------------------------------------------------- colour grid

const GRID_W: usize = 12;
const GRID_H: usize = 6;

/// 72 colours to make player colours from: 12 hues in 5 shades, then a grey row.
pub fn grid_color(i: usize) -> Rgb {
    let (col, row) = (i % GRID_W, i / GRID_W);
    if row == GRID_H - 1 {
        let v = (col as f32 / (GRID_W - 1) as f32 * 255.0) as u8;
        return (v, v, v);
    }
    let h = col as f32 / GRID_W as f32 * 6.0;
    let (s, v) = [(1.0, 0.45), (1.0, 0.75), (1.0, 1.0), (0.6, 1.0), (0.3, 1.0)][row];
    let c = v * s;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let (r, g, b) = match h as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    let f = |t: f32| ((t + m) * 255.0).round() as u8;
    (f(r), f(g), f(b))
}

fn nearest_grid(c: Rgb) -> usize {
    let d = |a: Rgb| (a.0 as i32 - c.0 as i32).pow(2) + (a.1 as i32 - c.1 as i32).pow(2) + (a.2 as i32 - c.2 as i32).pow(2);
    (0..GRID_W * GRID_H).min_by_key(|&i| d(grid_color(i))).unwrap_or(0)
}

/// Which way the stick/d-pad moved this frame on any controller: (dx, dy).
fn dirs(app: &App) -> (i32, i32) {
    let dx = if app.any_pressed(B_LEFT).is_some() { -1 } else if app.any_pressed(B_RIGHT).is_some() { 1 } else { 0 };
    let dy = if app.any_pressed(B_UP).is_some() { -1 } else if app.any_pressed(B_DOWN).is_some() { 1 } else { 0 };
    (dx, dy)
}

impl App {
    /// Reload colours/emoji/pictures; seats keep their icon (by name) and colour (by number).
    pub fn reload_custom(&mut self) {
        let names: Vec<Option<String>> = self.seats.iter().map(|s| s.icon.map(|i| icon_name(i).to_string())).collect();
        custom::load();
        for (s, n) in self.seats.iter_mut().zip(names) {
            s.icon = n.and_then(|n| icon_index(&n));
            if s.color as usize >= art::choices() {
                s.color = 0;
            }
        }
        self.ex.seen = crate::upload::CHANGES.load(std::sync::atomic::Ordering::Relaxed);
    }

    /// Something came in from the phone page since the last load.
    pub fn uploads_pending(&self) -> bool {
        crate::upload::CHANGES.load(std::sync::atomic::Ordering::Relaxed) != self.ex.seen
    }

    // ------------------------------------------------------------ keyboard

    pub fn open_kb(&mut self, target: KbFor, text: &str) {
        self.ex.kb = Some(Kb { text: custom::clean_name(text), x: 0, y: 0, target });
        self.mixer.ui(1);
    }

    /// Returns true while the keyboard is open (it takes all input).
    pub fn update_kb(&mut self) -> bool {
        let Some(mut kb) = self.ex.kb.take() else { return false };
        let (dx, dy) = dirs(self);
        let row_len = |y: usize| if y < 3 { KB_ROWS[y].len() } else { KB_KEYS.len() };
        let mut done = false;
        if dy != 0 {
            kb.y = (kb.y as i32 + dy).rem_euclid(4) as usize;
            kb.x = kb.x.min(row_len(kb.y) - 1);
            self.mixer.ui(0);
        }
        if dx != 0 {
            kb.x = (kb.x as i32 + dx).rem_euclid(row_len(kb.y) as i32) as usize;
            self.mixer.ui(0);
        }
        if self.any_pressed(B_A).is_some() {
            if kb.y < 3 {
                if kb.text.len() < 16 {
                    kb.text.push(KB_ROWS[kb.y].as_bytes()[kb.x] as char);
                }
            } else {
                match kb.x {
                    0 if kb.text.len() < 16 => kb.text.push(' '),
                    1 => {
                        kb.text.pop();
                    }
                    2 => done = true,
                    _ => {}
                }
            }
            self.mixer.ui(0);
        } else if self.any_pressed(B_X).is_some() {
            kb.text.pop();
            self.mixer.ui(0);
        } else if self.any_pressed(B_START).is_some() {
            done = true;
        } else if self.any_pressed(B_B).is_some() {
            self.mixer.ui(2);
            return true; // cancelled: dropped
        }
        if done {
            let name = custom::clean_name(&kb.text);
            match kb.target {
                KbFor::Color => {
                    if let Some(e) = self.ex.col.as_mut() {
                        e.name = name;
                    }
                }
                KbFor::Icon(k) => {
                    custom::rename(k, &name);
                    self.reload_custom();
                }
            }
            self.mixer.ui(1);
            return true;
        }
        self.ex.kb = Some(kb);
        true
    }

    // ------------------------------------------------------------ MY COLORS

    pub fn update_colors(&mut self) {
        if self.update_kb() {
            return;
        }
        let list = custom::colors_list();
        if let Some(mut e) = self.ex.col.take() {
            let (dx, dy) = dirs(self);
            if let Some((which, mut cur)) = e.grid {
                // the 12x6 colour grid
                if dx != 0 || dy != 0 {
                    let (x, y) = ((cur % GRID_W) as i32 + dx, (cur / GRID_W) as i32 + dy);
                    cur = (y.rem_euclid(GRID_H as i32) as usize) * GRID_W + x.rem_euclid(GRID_W as i32) as usize;
                    e.grid = Some((which, cur));
                    self.mixer.ui(0);
                } else if self.any_pressed(B_A).is_some() {
                    if which == 1 { e.a = grid_color(cur) } else { e.b = Some(grid_color(cur)) }
                    e.grid = None;
                    self.mixer.ui(1);
                } else if self.any_pressed(B_B).is_some() {
                    e.grid = None;
                    self.mixer.ui(2);
                }
                self.ex.col = Some(e);
                return;
            }
            const ROWS: usize = 6;
            if dy != 0 {
                e.row = (e.row as i32 + dy).rem_euclid(ROWS as i32) as usize;
                if e.row == 4 && e.idx.is_none() {
                    e.row = if dy > 0 { 5 } else { 3 };
                }
                e.confirm = false;
                self.mixer.ui(0);
            } else if self.any_pressed(B_Y).is_some() && e.row == 1 {
                e.b = None; // colour 2 off: one solid colour
                self.mixer.ui(0);
            } else if self.any_pressed(B_A).is_some() {
                match e.row {
                    0 => e.grid = Some((1, nearest_grid(e.a))),
                    1 => e.grid = Some((2, nearest_grid(e.b.unwrap_or(e.a)))),
                    2 => {
                        let n = e.name.clone();
                        self.ex.col = Some(e);
                        self.open_kb(KbFor::Color, &n);
                        return;
                    }
                    3 => {
                        let mut l = list.clone();
                        let mut name = if e.name.is_empty() { "MY COLOR".to_string() } else { e.name.clone() };
                        // names are how players keep a colour: make it unique among built-in and custom ones
                        let taken = |n: &str, l: &Vec<(String, Rgb, Option<Rgb>)>| {
                            l.iter().enumerate().any(|(i, x)| x.0 == n && Some(i) != e.idx)
                                || (0..art::BUILTIN).any(|i| choice(self.scheme(), i).0 == n)
                        };
                        let base = name.clone();
                        let mut k = 2;
                        while taken(&name, &l) {
                            name = custom::clean_name(&format!("{} {}", base.chars().take(13).collect::<String>(), k));
                            k += 1;
                        }
                        match e.idx {
                            Some(i) if i < l.len() => l[i] = (name, e.a, e.b),
                            _ if l.len() < custom::MAX_COLORS => l.push((name, e.a, e.b)),
                            _ => {}
                        }
                        custom::save_colors(&l);
                        self.reload_custom();
                        self.mixer.ui(1);
                        return; // closes the editor
                    }
                    4 => {
                        if !e.confirm {
                            e.confirm = true;
                            self.mixer.ui(0);
                        } else {
                            let mut l = list.clone();
                            if let Some(i) = e.idx.filter(|&i| i < l.len()) {
                                l.remove(i);
                                // seats on a later custom colour move down with it
                                for s in self.seats.iter_mut() {
                                    let c = s.color as usize;
                                    if c == art::BUILTIN + i {
                                        s.color = 0;
                                    } else if c > art::BUILTIN + i {
                                        s.color -= 1;
                                    }
                                }
                            }
                            custom::save_colors(&l);
                            self.reload_custom();
                            self.ex.col_sel = self.ex.col_sel.min(l.len());
                            self.mixer.ui(2);
                            return;
                        }
                    }
                    _ => {
                        self.mixer.ui(2);
                        return;
                    }
                }
                self.mixer.ui(1);
            } else if self.any_pressed(B_B).is_some() {
                self.mixer.ui(2);
                return;
            }
            self.ex.col = Some(e);
            return;
        }
        // the list: saved colours, then NEW COLOR (when there is room), then BACK
        let n = list.len() + usize::from(list.len() < custom::MAX_COLORS) + 1;
        let (_, dy) = dirs(self);
        if dy != 0 {
            self.ex.col_sel = (self.ex.col_sel as i32 + dy).rem_euclid(n as i32) as usize;
            self.mixer.ui(0);
        } else if self.any_pressed(B_A).is_some() {
            let s = self.ex.col_sel;
            if s == n - 1 {
                self.mixer.ui(2);
                self.go(Screen::Options);
            } else if s < list.len() {
                let (name, a, b) = list[s].clone();
                self.ex.col = Some(ColEdit { idx: Some(s), a, b, name, row: 0, grid: None, confirm: false });
                self.mixer.ui(1);
            } else {
                self.ex.col = Some(ColEdit { idx: None, a: grid_color(14), b: None, name: String::new(), row: 0, grid: None, confirm: false });
                self.mixer.ui(1);
            }
        } else if self.any_pressed(B_B).is_some() {
            self.mixer.ui(2);
            self.go(Screen::Options);
        }
    }

    // ------------------------------------------------------------ EMOJI

    /// Custom icon indexes of every emoji in a group.
    fn group_list(&self, g: u8) -> Vec<usize> {
        (0..custom::icon_count()).filter(|&k| custom::icon_group(k) == Some(g)).collect()
    }

    pub fn update_emoji(&mut self) {
        if self.update_kb() {
            return;
        }
        let groups = custom::emoji_groups().len().max(1) as i32;
        let cur_g = custom::icon_group(self.ex.emoji).unwrap_or(0);
        let list = self.group_list(cur_g);
        let pos = list.iter().position(|&k| k == self.ex.emoji).unwrap_or(0) as i32;
        let (dx, dy) = dirs(self);
        let sw = if self.any_pressed(B_LB).is_some() { -1 } else if self.any_pressed(B_RB).is_some() { 1 } else { 0 };
        if sw != 0 {
            let g = (cur_g as i32 + sw).rem_euclid(groups) as u8;
            self.ex.emoji = self.group_list(g).first().copied().unwrap_or(0);
            self.mixer.ui(0);
        } else if (dx != 0 || dy != 0) && !list.is_empty() {
            let p = (pos + dx + dy * EMOJI_COLS as i32).clamp(0, list.len() as i32 - 1);
            self.ex.emoji = list[p as usize];
            self.mixer.ui(0);
        } else if self.any_pressed(B_A).is_some() {
            custom::set_off(self.ex.emoji, !custom::icon_off(self.ex.emoji));
            self.mixer.ui(0);
        } else if self.any_pressed(B_Y).is_some() {
            // the whole group: all off, or all on when it is already all off
            let all_off = list.iter().all(|&k| custom::icon_off(k));
            custom::set_group_off(cur_g, !all_off);
            self.mixer.ui(1);
        } else if self.any_pressed(B_X).is_some() {
            let k = self.ex.emoji;
            let n = custom::icon(k).map_or("", |x| x.0);
            self.open_kb(KbFor::Icon(k), n);
        } else if self.any_pressed(B_B).is_some() {
            self.mixer.ui(2);
            self.go(Screen::Options);
        }
    }

    // ------------------------------------------------------------ PICTURES

    fn pictures(&self) -> Vec<usize> {
        (0..custom::icon_count()).filter(|&k| custom::icon_group(k).is_none()).collect()
    }

    pub fn update_pictures(&mut self) {
        if self.update_kb() {
            return;
        }
        if self.uploads_pending() {
            self.reload_custom();
        }
        let list = self.pictures();
        let (dx, dy) = dirs(self);
        if (dx != 0 || dy != 0) && !list.is_empty() {
            self.ex.pic = (self.ex.pic as i32 + dx + dy * PIC_COLS as i32).clamp(0, list.len() as i32 - 1) as usize;
            self.ex.pic_confirm = false;
            self.mixer.ui(0);
        } else if self.any_pressed(B_A).is_some() && !list.is_empty() {
            let k = list[self.ex.pic.min(list.len() - 1)];
            let n = custom::icon(k).map_or("", |x| x.0);
            self.open_kb(KbFor::Icon(k), n);
        } else if self.any_pressed(B_X).is_some() && !list.is_empty() {
            if self.ex.pic_confirm {
                custom::delete_picture(list[self.ex.pic.min(list.len() - 1)]);
                self.reload_custom();
                self.ex.pic = self.ex.pic.saturating_sub(1);
                self.ex.pic_confirm = false;
                self.mixer.ui(2);
            } else {
                self.ex.pic_confirm = true;
                self.mixer.ui(0);
            }
        } else if self.any_pressed(B_B).is_some() {
            self.mixer.ui(2);
            self.go(Screen::Options);
        }
    }

    // ------------------------------------------------------------ MUSIC dropdown (Options row)

    /// OFF, RANDOM, then every track A-Z.
    pub fn music_choices(&self) -> Vec<music::Pick> {
        let mut v = vec![music::Pick::Off, music::Pick::Random];
        v.extend(music::tracks().into_iter().map(music::Pick::Track));
        v
    }

    pub fn music_label(p: &music::Pick) -> String {
        match p {
            music::Pick::Off => "OFF".into(),
            music::Pick::Random => "RANDOM".into(),
            music::Pick::Track(f) => music::title(f).chars().take(22).collect(),
        }
    }

    pub fn set_music(&mut self, p: music::Pick) {
        if let Some(m) = &self.music {
            m.choose(p.clone());
        }
        self.settings.music = p;
        self.settings.save();
    }

    /// True while the dropdown is open (it takes all input).
    pub fn update_music_pick(&mut self) -> bool {
        let Some(cur) = self.ex.music_pick else { return false };
        let list = self.music_choices();
        let n = list.len();
        let (dx, dy) = dirs(self);
        if dy != 0 || dx != 0 {
            let step = if dx != 0 { dx * PICK_ROWS as i32 } else { dy };
            self.ex.music_pick = Some((cur as i32 + step).clamp(0, n as i32 - 1) as usize);
            self.mixer.ui(0);
        } else if self.any_pressed(B_A).is_some() {
            self.ex.music_pick = None;
            if let Some(p) = list.get(cur) {
                self.set_music(p.clone());
            }
            self.mixer.ui(1);
        } else if self.any_pressed(B_B | B_START).is_some() {
            self.ex.music_pick = None;
            self.mixer.ui(2);
        }
        true
    }

    pub fn open_music_pick(&mut self) {
        let list = self.music_choices();
        self.ex.music_pick = Some(list.iter().position(|p| *p == self.settings.music).unwrap_or(0));
        self.mixer.ui(1);
    }
}

const EMOJI_COLS: usize = 15;
const PIC_COLS: usize = 8;

// ---------------------------------------------------------------- drawing

fn hint2(g: &Gfx, sc: &Scheme, a: &str, b: &str) {
    g.textc(a, LW / 2, LH - 30, 1, sc.dim);
    g.textc(b, LW / 2, LH - 18, 1, sc.dim);
}

pub fn draw_kb(g: &Gfx, app: &App) {
    let Some(kb) = &app.ex.kb else { return };
    let sc = app.scheme();
    let (w, h) = (13 * 30 + 20, 160);
    let (x, y) = (LW / 2 - w / 2, 96);
    g.framed(x, y, w, h, sc, sc.well_bg);
    g.textc("NAME", LW / 2, y + 6, 1, sc.dim);
    let shown = format!("{}{}", kb.text, if (app.t / 20) % 2 == 0 { "_" } else { " " });
    g.textc(&shown, LW / 2, y + 18, 2, sc.accent);
    for (r, row) in KB_ROWS.iter().enumerate() {
        for (c, ch) in row.chars().enumerate() {
            let sel = kb.y == r && kb.x == c;
            let (kx, ky) = (x + 10 + c as i32 * 30, y + 44 + r as i32 * 24);
            if sel {
                g.rect(kx, ky - 3, 26, 20, sc.accent);
            }
            let label = if ch == ' ' { "_".to_string() } else { ch.to_string() };
            g.textc(&label, kx + 13, ky, 2, if sel { BLACK } else { sc.text });
        }
    }
    for (c, k) in KB_KEYS.iter().enumerate() {
        let sel = kb.y == 3 && kb.x == c;
        let (kx, ky, kw) = (x + 10 + c as i32 * 130, y + 44 + 3 * 24 + 4, 120);
        if sel {
            g.rect(kx, ky - 3, kw, 20, sc.accent);
        }
        g.textc(k, kx + kw / 2, ky, 2, if sel { BLACK } else { sc.text });
    }
    g.textc("A: TYPE   X: DELETE   START: OK   B: CANCEL", LW / 2, y + h - 12, 1, sc.dim);
}

/// A sample of a paint: an L piece and an S piece.
fn paint_sample(g: &Gfx, sc: &Scheme, paint: Paint, x: i32, y: i32) {
    for (i, kind) in [6u8, 4].iter().enumerate() {
        for (cx, cy) in game::cells(*kind, 0) {
            g.block(x + i as i32 * 60 + cx * 14, y + cy * 14, 14, pal(sc, paint.at(*kind, cx, cy)));
        }
    }
}

fn edit_paint(e: &ColEdit) -> (Paint, Vec<Rgb>) {
    // drawn with the real colours through a temporary palette: use plain rects instead
    let cols = match e.b {
        Some(b) => vec![e.a, b],
        None => vec![e.a],
    };
    (Paint::Solid(0), cols)
}

pub fn draw_colors(g: &Gfx, app: &App) {
    let sc = app.scheme();
    g.background(sc, 0, LW / 2);
    g.textc("MY COLORS", LW / 2, 30, 3, sc.accent);
    let list = custom::colors_list();
    if let Some(e) = &app.ex.col {
        let (_, cols) = edit_paint(e);
        // preview: two pieces, colours alternating block by block like the lobby does
        let mut k = 0;
        for (i, kind) in [6u8, 4].iter().enumerate() {
            for (cx, cy) in game::cells(*kind, 0) {
                g.block(LW / 2 - 70 + i as i32 * 70 + cx * 14, 66 + cy * 14, 14, cols[k % cols.len()]);
                k += 1;
            }
        }
        let rows: [(&str, String); 6] = [
            ("COLOR 1", String::new()),
            ("COLOR 2", if e.b.is_none() { "NONE".into() } else { String::new() }),
            ("NAME", if e.name.is_empty() { "(PICK A NAME)".into() } else { e.name.clone() }),
            ("SAVE", String::new()),
            ("DELETE", if e.confirm { "PRESS A AGAIN".into() } else { String::new() }),
            ("BACK", String::new()),
        ];
        for (i, (k, v)) in rows.iter().enumerate() {
            if i == 4 && e.idx.is_none() {
                continue;
            }
            let y = 120 + i as i32 * 22;
            let sel = e.row == i;
            let c = if sel { sc.accent } else { sc.text };
            g.texts(&if sel { format!("> {}", k) } else { k.to_string() }, 200, y, 2, c);
            match i {
                0 => g.block(340, y - 1, 16, e.a),
                1 if e.b.is_some() => g.block(340, y - 1, 16, e.b.unwrap()),
                _ => g.texts(v, 340, y, if i == 2 { 2 } else { 1 }, c),
            }
        }
        if let Some((which, cur)) = e.grid {
            let cell = 22;
            let (gx, gy) = (LW / 2 - GRID_W as i32 * cell / 2, 110);
            g.framed(gx - 6, gy - 20, GRID_W as i32 * cell + 12, GRID_H as i32 * cell + 26, sc, sc.well_bg);
            g.textc(if which == 1 { "COLOR 1" } else { "COLOR 2" }, LW / 2, gy - 14, 1, sc.dim);
            for i in 0..GRID_W * GRID_H {
                let (x, y) = (gx + (i % GRID_W) as i32 * cell, gy + (i / GRID_W) as i32 * cell);
                if i == cur {
                    g.rect(x, y, cell, cell, WHITE);
                }
                g.rect(x + 2, y + 2, cell - 4, cell - 4, grid_color(i));
            }
            hint2(g, sc, "ARROWS: MOVE   A: PICK   B: BACK", "");
        } else {
            let h = match e.row {
                1 => "A: PICK A SECOND COLOR (EVERY OTHER BLOCK)   Y: NONE",
                2 => "A: TYPE A NAME (IT SHOWS IN THE LOBBY)",
                3 => "A: SAVE. IT IS IN THE LOBBY COLORS (Y) AFTER THE BUILT-IN ONES",
                _ => "A: CHANGE   B: BACK",
            };
            hint2(g, sc, h, "");
        }
    } else {
        let n = list.len() + usize::from(list.len() < custom::MAX_COLORS) + 1;
        let top = app.ex.col_sel.saturating_sub(8);
        for i in top..n.min(top + 10) {
            let y = 74 + (i - top) as i32 * 22;
            let sel = app.ex.col_sel == i;
            let c = if sel { sc.accent } else { sc.text };
            let label = if i < list.len() {
                let (name, a, b) = &list[i];
                g.block(200, y - 1, 16, *a);
                g.block(218, y - 1, 16, b.unwrap_or(*a));
                name.clone()
            } else if i == n - 1 {
                "BACK".into()
            } else {
                "NEW COLOR".into()
            };
            g.texts(&if sel { format!("> {}", label) } else { label }, 244, y, 2, c);
        }
        if list.is_empty() {
            g.textc("NO COLORS YET: MAKE ONE WITH ONE OR TWO COLORS", LW / 2, 140, 1, sc.dim);
        }
        hint2(g, sc, "A: OPEN   B: BACK", "YOUR COLORS SHOW IN THE LOBBY (Y) LIKE THE BUILT-IN ONES");
        let _ = paint_sample;
    }
    draw_kb(g, app);
}

pub fn draw_emoji(g: &Gfx, app: &App) {
    let sc = app.scheme();
    g.background(sc, 0, LW / 2);
    let groups = custom::emoji_groups();
    let gi = custom::icon_group(app.ex.emoji).unwrap_or(0);
    let list = app.group_list(gi);
    let on = list.iter().filter(|&&k| !custom::icon_off(k)).count();
    g.textc("EMOJI", LW / 2, 8, 2, sc.accent);
    let gname = groups.get(gi as usize).cloned().unwrap_or_default();
    g.textc(&format!("< LB  {} ({}/{})  {} ON  RB >", gname, gi + 1, groups.len(), on), LW / 2, 28, 1, sc.text);
    let cell = 38;
    let x0 = LW / 2 - EMOJI_COLS as i32 * cell / 2;
    let pos = list.iter().position(|&k| k == app.ex.emoji).unwrap_or(0);
    let rows_shown = 7;
    let row = pos / EMOJI_COLS;
    let top_row = row.saturating_sub(rows_shown - 1);
    let paint = Paint::Solid(0);
    for (j, &k) in list.iter().enumerate().skip(top_row * EMOJI_COLS).take(rows_shown * EMOJI_COLS) {
        let r = j / EMOJI_COLS - top_row;
        let (x, y) = (x0 + (j % EMOJI_COLS) as i32 * cell, 44 + r as i32 * cell);
        if k == app.ex.emoji {
            g.rect(x - 1, y - 1, cell - 1, cell - 1, sc.accent);
            g.rect(x + 1, y + 1, cell - 5, cell - 5, sc.well_bg);
        }
        g.icon(x + 1, y + 1, 2, FIXED_ICONS + k, paint, sc);
        if custom::icon_off(k) {
            // turned off: dimmed with a red cross
            for d in 4..cell - 6 {
                g.rect(x + d, y + d, 2, 2, (220, 40, 40));
                g.rect(x + cell - 6 - d, y + d, 2, 2, (220, 40, 40));
            }
        }
    }
    let name = custom::icon(app.ex.emoji).map_or("", |x| x.0);
    let off = custom::icon_off(app.ex.emoji);
    g.textc(&format!("{}: {}", name, if off { "OFF" } else { "ON" }), LW / 2, LH - 46, 1, if off { sc.dim } else { sc.accent });
    hint2(g, sc, "A: ON/OFF   Y: WHOLE GROUP ON/OFF   X: RENAME   LB/RB: GROUP   B: BACK", "OFF = NOT OFFERED IN THE LOBBY ICON LIST");
    draw_kb(g, app);
}

pub fn draw_pictures(g: &Gfx, app: &App) {
    let sc = app.scheme();
    g.background(sc, 0, LW / 2);
    g.textc("PICTURES", 220, 20, 3, sc.accent);
    let list = app.pictures();
    let cell = 52;
    let x0 = 20;
    if list.is_empty() {
        g.textc("NO PICTURES YET", 220, 120, 2, sc.text);
        g.textc("ADD ONE ON THIS COMPUTER (SEE RIGHT):", 220, 150, 1, sc.dim);
        g.textc("ANY PHOTO BECOMES A 16-BIT PLAYER ICON", 220, 162, 1, sc.dim);
    }
    let top_row = (app.ex.pic / PIC_COLS).saturating_sub(4);
    for (j, &k) in list.iter().enumerate().skip(top_row * PIC_COLS).take(5 * PIC_COLS) {
        let r = j / PIC_COLS - top_row;
        let (x, y) = (x0 + (j % PIC_COLS) as i32 * cell, 56 + r as i32 * cell);
        if j == app.ex.pic {
            g.rect(x - 2, y - 2, 40, 40, sc.accent);
            g.rect(x, y, 36, 36, sc.well_bg);
        }
        g.icon(x, y, 2, FIXED_ICONS + k, Paint::Solid(0), sc);
    }
    if let Some(&k) = list.get(app.ex.pic) {
        let name = custom::icon(k).map_or("", |x| x.0);
        g.textc(name, 220, LH - 52, 2, sc.text);
    }
    // the upload page, this computer only (2027-01-01; was a phone QR): its address
    let u = crate::upload::url();
    g.textc("ADD PICTURES + SONGS", 530, 54, 1, sc.text);
    g.textc("ON THIS COMPUTER OPEN", 530, 72, 1, sc.dim);
    g.textc(&u.trim_start_matches("http://").to_uppercase(), 530, 86, 1, sc.accent);
    g.textc("IN A WEB BROWSER", 530, 100, 1, sc.dim);
    let a = if app.ex.pic_confirm { "PRESS X AGAIN TO DELETE IT" } else { "A: RENAME   X: DELETE   B: BACK" };
    hint2(g, sc, a, "OR COPY PICTURES INTO FOURTRIS/PICTURES/INBOX IN THE CONFIG FOLDER");
    draw_kb(g, app);
}

/// The MUSIC dropdown over the Options screen, under its row at `y`.
pub fn draw_music_pick(g: &Gfx, app: &App, x: i32, y: i32) {
    let Some(cur) = app.ex.music_pick else { return };
    let sc = app.scheme();
    let list = app.music_choices();
    let cur = cur.min(list.len().saturating_sub(1));
    let top = cur.saturating_sub(PICK_ROWS - 1).min(list.len().saturating_sub(PICK_ROWS));
    let shown = (list.len() - top).min(PICK_ROWS);
    let (w, h) = (260, 8 + 18 * shown as i32);
    g.framed(x, y, w, h, sc, sc.well_bg);
    for k in 0..shown {
        let i = top + k;
        let sel = i == cur;
        let t = App::music_label(&list[i]);
        g.texts(&if sel { format!("> {}", t) } else { t }, x + 8, y + 6 + 18 * k as i32, 1, if sel { sc.accent } else { sc.text });
    }
    if list.len() == 2 {
        g.texts("NO SONGS YET: ON THIS COMPUTER OPEN", x + 8, y + h + 10, 1, sc.dim);
        g.texts("LOCALHOST:8151 IN A BROWSER", x + 8, y + h + 22, 1, sc.dim);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_grid() {
        assert_eq!(grid_color(0), (115, 0, 0)); // dark red
        assert_eq!(grid_color(2 * GRID_W), (255, 0, 0)); // full red
        assert_eq!(grid_color(GRID_W * GRID_H - 1), (255, 255, 255));
        assert_eq!(grid_color(GRID_W * (GRID_H - 1)), (0, 0, 0));
        for i in 0..GRID_W * GRID_H {
            assert_eq!(nearest_grid(grid_color(i)), i, "grid colours are distinct");
        }
    }
}
