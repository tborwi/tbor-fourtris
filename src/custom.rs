//! Things players add (2026-12-23), loaded at runtime from the config dir (~/.config/fourtris):
//! - **Colours** (`colors.tsv`: name, colour 1, colour 2 or `-`): made in Options > COLOURS, one or two colours each,
//!   listed in the lobby after the built-in colours (two colours = every other block, like PACKERS).
//! - **Emoji** (every fully-qualified Unicode emoji, `assets/emoji.bin` built by `tools/emoji_build.py`): icons after
//!   the drawn ones and the photo faces. Options > EMOJI turns single ones off (`emoji-off.txt`, one emoji per line)
//!   and renames them (`emoji-names.tsv`: emoji, name).
//! - **Pictures** (`pictures/*.icon`, made by the auto 16-bit engine `pixelize.rs` from a phone upload or a picture
//!   dropped in `pictures/inbox/`): icons after the emoji.
//! Icon numbers: drawn icons, photo faces, emoji, pictures. Names are the score/profile key, as before.

use crate::art::Rgb;
use std::path::PathBuf;
use std::sync::RwLock;

pub const MAX_COLORS: usize = 32;
/// Palette index of custom colour k's first colour (second = +1).
pub const PAL_BASE: usize = 64;

pub struct Color {
    pub name: &'static str,
    pub a: Rgb,
    pub b: Option<Rgb>,
}

pub struct Icon {
    pub name: &'static str,
    pub big: &'static [u32],
    pub small: &'static [u32],
    /// Some(group) for emoji (the group index into `emoji_groups()`), None for a picture
    pub group: Option<u8>,
    /// emoji: its characters; picture: its file stem
    pub id: String,
    pub off: bool,
}

#[derive(Default)]
struct Reg {
    colors: Vec<Color>,
    icons: Vec<Icon>,
    groups: Vec<String>,
}

static REG: RwLock<Reg> = RwLock::new(Reg { colors: vec![], icons: vec![], groups: vec![] });

static EMOJI: &[u8] = include_bytes!("../assets/emoji.bin");

fn leak_str(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

fn leak(v: Vec<u32>) -> &'static [u32] {
    Box::leak(v.into_boxed_slice())
}

pub fn dir() -> Option<PathBuf> {
    crate::stats::config_dir()
}

/// Name as typed -> the form we keep (capitals, digits, space, - and '; at most 16 characters).
pub fn clean_name(s: &str) -> String {
    let s: String = s
        .to_uppercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '\'' { c } else { ' ' })
        .collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(16).collect()
}

// ---------------------------------------------------------------- loading

/// Load (or reload) everything. Cheap enough to call when a menu opens (~4k emoji decoded once per call).
pub fn load() {
    convert_inbox();
    let mut r = Reg::default();
    r.colors = load_colors();
    let (groups, mut icons) = load_emoji();
    r.groups = groups;
    icons.extend(load_pictures());
    r.icons = icons;
    *REG.write().unwrap() = r;
}

fn load_colors() -> Vec<Color> {
    let Some(t) = dir().and_then(|d| std::fs::read_to_string(d.join("colors.tsv")).ok()) else { return vec![] };
    t.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let name = clean_name(f.first()?);
            let a = parse_rgb(f.get(1)?)?;
            let b = f.get(2).and_then(|x| parse_rgb(x));
            (!name.is_empty()).then(|| Color { name: leak_str(&name), a, b })
        })
        .take(MAX_COLORS)
        .collect()
}

pub fn parse_rgb(s: &str) -> Option<Rgb> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

pub fn rgb_hex(c: Rgb) -> String {
    format!("{:02X}{:02X}{:02X}", c.0, c.1, c.2)
}

fn emoji_prefs() -> (Vec<String>, Vec<(String, String)>) {
    let d = dir();
    let off = d
        .as_ref()
        .and_then(|d| std::fs::read_to_string(d.join("emoji-off.txt")).ok())
        .map(|t| t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default();
    let names = d
        .and_then(|d| std::fs::read_to_string(d.join("emoji-names.tsv")).ok())
        .map(|t| t.lines().filter_map(|l| l.split_once('\t')).map(|(a, b)| (a.to_string(), clean_name(b))).collect())
        .unwrap_or_default();
    (off, names)
}

fn load_emoji() -> (Vec<String>, Vec<Icon>) {
    let (off, names) = emoji_prefs();
    let b = EMOJI;
    let mut at = 4usize;
    if b.len() < 7 || &b[..4] != b"FEMO" {
        return (vec![], vec![]);
    }
    let n = u16::from_le_bytes([b[4], b[5]]) as usize;
    let ng = b[6] as usize;
    at += 3;
    let mut groups = vec![];
    for _ in 0..ng {
        let l = b[at] as usize;
        groups.push(String::from_utf8_lossy(&b[at + 1..at + 1 + l]).into_owned());
        at += 1 + l;
    }
    let mut icons = Vec::with_capacity(n);
    for _ in 0..n {
        let group = b[at];
        let nl = b[at + 1] as usize;
        let name = String::from_utf8_lossy(&b[at + 2..at + 2 + nl]).into_owned();
        at += 2 + nl;
        let sl = b[at] as usize;
        let seq = String::from_utf8_lossy(&b[at + 1..at + 1 + sl]).into_owned();
        at += 1 + sl;
        let mut big = Vec::with_capacity(1024);
        for k in 0..1024 {
            let v = u16::from_le_bytes([b[at + 2 * k], b[at + 2 * k + 1]]);
            big.push(if v & 0x8000 == 0 {
                0
            } else {
                let c = |s: u16| ((v >> s) & 31) as u32 * 255 / 31;
                0x0100_0000 | c(10) << 16 | c(5) << 8 | c(0)
            });
        }
        at += 2048;
        let small = half(&big);
        let name = names.iter().find(|(s, _)| *s == seq).map(|x| x.1.clone()).filter(|x| !x.is_empty()).unwrap_or(name);
        icons.push(Icon { name: leak_str(&name), big: leak(big), small: leak(small), group: Some(group), off: off.contains(&seq), id: seq });
    }
    (groups, icons)
}

/// 32x32 -> 16x16: each 2x2 block is solid when 2+ of it are, in the average of its solid pixels.
pub fn half(big: &[u32]) -> Vec<u32> {
    let mut out = vec![0u32; 256];
    for y in 0..16 {
        for x in 0..16 {
            let ps: Vec<u32> = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|&(dx, dy)| big[(2 * y + dy) * 32 + 2 * x + dx]).filter(|&p| p != 0).collect();
            if ps.len() >= 2 {
                let avg = |s: u32| ps.iter().map(|p| (p >> s) & 255).sum::<u32>() / ps.len() as u32;
                out[y * 16 + x] = 0x0100_0000 | avg(16) << 16 | avg(8) << 8 | avg(0);
            }
        }
    }
    out
}

fn pictures_dir() -> Option<PathBuf> {
    Some(dir()?.join("pictures"))
}

fn load_pictures() -> Vec<Icon> {
    let Some(d) = pictures_dir() else { return vec![] };
    let mut files: Vec<PathBuf> = std::fs::read_dir(&d)
        .map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|e| e == "icon")).collect())
        .unwrap_or_default();
    files.sort(); // file stems are numbered in the order they were added
    files
        .iter()
        .filter_map(|p| {
            let (name, big, small) = read_icon(&std::fs::read_to_string(p).ok()?)?;
            let id = p.file_stem()?.to_string_lossy().into_owned();
            Some(Icon { name: leak_str(&name), big: leak(big), small: leak(small), group: None, id, off: false })
        })
        .collect()
}

/// `.icon` file: line 1 = name, then 1024 + 256 hex pixels (0 = transparent, else 1RRGGBB).
fn read_icon(t: &str) -> Option<(String, Vec<u32>, Vec<u32>)> {
    let mut lines = t.lines();
    let name = clean_name(lines.next()?);
    let px: Vec<u32> = lines.flat_map(|l| l.split_whitespace()).filter_map(|w| u32::from_str_radix(w, 16).ok()).collect();
    if px.len() != 1024 + 256 || name.is_empty() {
        return None;
    }
    Some((name, px[..1024].to_vec(), px[1024..].to_vec()))
}

fn write_icon(name: &str, big: &[u32], small: &[u32]) -> String {
    let mut s = format!("{}\n", name);
    for row in big.chunks(32).chain(small.chunks(16)) {
        s += &row.iter().map(|p| format!("{:X}", p)).collect::<Vec<_>>().join(" ");
        s.push('\n');
    }
    s
}

/// Turn RGBA into a picture icon and save it; returns the name it got (made unique).
pub fn add_picture(rgba: &[u8], w: usize, h: usize, name: &str) -> Option<String> {
    let d = pictures_dir()?;
    std::fs::create_dir_all(&d).ok()?;
    let (big, small) = crate::pixelize::pixelize(rgba, w, h);
    if big.iter().all(|&p| p == 0) {
        return None;
    }
    // one save at a time (phone uploads run on their own threads, the inbox on the game's): no two pictures can
    // take the same name or file
    let _g = crate::upload::SAVE.lock().unwrap_or_else(|e| e.into_inner());
    let mut name = clean_name(name);
    if name.is_empty() {
        name = "PICTURE".into();
    }
    // names already in use: loaded icons, and pictures saved since the last reload (not loaded yet)
    let saved: Vec<String> = std::fs::read_dir(&d)
        .map(|r| {
            r.flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "icon"))
                .filter_map(|e| std::fs::read_to_string(e.path()).ok()?.lines().next().map(clean_name))
                .collect()
        })
        .unwrap_or_default();
    let base = name.clone();
    let mut k = 2;
    while crate::art::icon_index(&name).is_some() || saved.contains(&name) {
        name = clean_name(&format!("{} {}", base.chars().take(13).collect::<String>(), k));
        k += 1;
    }
    let stem = format!("{}", crate::stats::now() * 1000 + (std::process::id() as u64 % 1000));
    let mut path = d.join(format!("{}.icon", stem));
    let mut n = 0;
    while path.exists() {
        n += 1;
        path = d.join(format!("{}-{}.icon", stem, n));
    }
    std::fs::write(&path, write_icon(&name, &big, &small)).ok()?;
    Some(name)
}

/// Pictures dropped in `pictures/inbox/` (PNG or JPEG): converted, named after the file, the original moved to
/// `pictures/originals/`.
fn convert_inbox() {
    let Some(d) = pictures_dir() else { return };
    let inbox = d.join("inbox");
    let _ = std::fs::create_dir_all(&inbox);
    let Ok(rd) = std::fs::read_dir(&inbox) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(img) = image::open(&p) else { continue };
        let img = img.thumbnail(256, 256).to_rgba8();
        let name = p.file_stem().map(|s| s.to_string_lossy().replace(['_', '.'], " ")).unwrap_or_default();
        if add_picture(img.as_raw(), img.width() as usize, img.height() as usize, &name).is_some() {
            let done = d.join("originals");
            let _ = std::fs::create_dir_all(&done);
            let _ = std::fs::rename(&p, done.join(p.file_name().unwrap()));
        }
    }
}

// ---------------------------------------------------------------- reading

pub fn color_count() -> usize {
    REG.read().unwrap().colors.len()
}

/// Custom colour k: (name, colour 1, colour 2).
pub fn color(k: usize) -> Option<(&'static str, Rgb, Option<Rgb>)> {
    REG.read().unwrap().colors.get(k).map(|c| (c.name, c.a, c.b))
}

/// Palette index -> colour for custom indexes (PAL_BASE..).
pub fn pal(i: usize) -> Option<Rgb> {
    let k = i.checked_sub(PAL_BASE)?;
    let r = REG.read().unwrap();
    let c = r.colors.get(k / 2)?;
    Some(if k % 2 == 0 { c.a } else { c.b.unwrap_or(c.a) })
}

pub fn icon_count() -> usize {
    REG.read().unwrap().icons.len()
}

pub fn icon(k: usize) -> Option<(&'static str, &'static [u32], &'static [u32])> {
    REG.read().unwrap().icons.get(k).map(|i| (i.name, i.big, i.small))
}

/// Emoji turned off in Options > EMOJI (never offered in the lobby).
pub fn icon_off(k: usize) -> bool {
    REG.read().unwrap().icons.get(k).is_some_and(|i| i.off)
}

/// Some(group) for an emoji, None for a picture (or out of range).
pub fn icon_group(k: usize) -> Option<u8> {
    REG.read().unwrap().icons.get(k).and_then(|i| i.group)
}

pub fn emoji_groups() -> Vec<String> {
    REG.read().unwrap().groups.clone()
}

// ---------------------------------------------------------------- changing (Options menus)

pub fn save_colors(list: &[(String, Rgb, Option<Rgb>)]) {
    let Some(d) = dir() else { return };
    let _ = std::fs::create_dir_all(&d);
    let t: String = list.iter().map(|(n, a, b)| format!("{}\t{}\t{}\n", n, rgb_hex(*a), b.map_or("-".into(), rgb_hex))).collect();
    let _ = std::fs::write(d.join("colors.tsv"), t);
    load();
}

pub fn colors_list() -> Vec<(String, Rgb, Option<Rgb>)> {
    REG.read().unwrap().colors.iter().map(|c| (c.name.to_string(), c.a, c.b)).collect()
}

/// Turn an emoji (custom icon k) on or off; saved at once.
pub fn set_off(k: usize, off: bool) {
    {
        let mut r = REG.write().unwrap();
        let Some(i) = r.icons.get_mut(k) else { return };
        if i.group.is_none() {
            return;
        }
        i.off = off;
    }
    save_emoji_off();
}

/// Every emoji in a group on or off.
pub fn set_group_off(group: u8, off: bool) {
    {
        let mut r = REG.write().unwrap();
        for i in r.icons.iter_mut().filter(|i| i.group == Some(group)) {
            i.off = off;
        }
    }
    save_emoji_off();
}

fn save_emoji_off() {
    let Some(d) = dir() else { return };
    let _ = std::fs::create_dir_all(&d);
    let t: String = REG.read().unwrap().icons.iter().filter(|i| i.off).map(|i| format!("{}\n", i.id)).collect();
    let _ = std::fs::write(d.join("emoji-off.txt"), t);
}

/// Rename custom icon k (emoji: emoji-names.tsv; picture: its file). Empty name = back to the emoji's own name.
pub fn rename(k: usize, name: &str) {
    let name = clean_name(name);
    let (group, id) = {
        let r = REG.read().unwrap();
        let Some(i) = r.icons.get(k) else { return };
        (i.group, i.id.clone())
    };
    let Some(d) = dir() else { return };
    if group.is_some() {
        let (_, mut names) = emoji_prefs();
        names.retain(|(s, _)| *s != id);
        if !name.is_empty() {
            names.push((id, name));
        }
        let t: String = names.iter().map(|(s, n)| format!("{}\t{}\n", s, n)).collect();
        let _ = std::fs::create_dir_all(&d);
        let _ = std::fs::write(d.join("emoji-names.tsv"), t);
    } else if !name.is_empty() {
        let p = d.join("pictures").join(format!("{}.icon", id));
        if let Some((_, big, small)) = std::fs::read_to_string(&p).ok().and_then(|t| read_icon(&t)) {
            let _ = std::fs::write(&p, write_icon(&name, &big, &small));
        }
    }
    load();
}

/// Delete a picture (custom icon k); emoji cannot be deleted, only turned off.
pub fn delete_picture(k: usize) {
    let id = {
        let r = REG.read().unwrap();
        match r.icons.get(k) {
            Some(i) if i.group.is_none() => i.id.clone(),
            _ => return,
        }
    };
    if let Some(d) = pictures_dir() {
        let _ = std::fs::remove_file(d.join(format!("{}.icon", id)));
    }
    load();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_colours() {
        assert_eq!(clean_name("  mr. bubbles!! "), "MR BUBBLES");
        assert_eq!(clean_name("a-b'c_d"), "A-B'C D");
        assert_eq!(clean_name("abcdefghijklmnopqrstuvwxyz").len(), 16);
        assert_eq!(parse_rgb("#FF8000"), Some((255, 128, 0)));
        assert_eq!(rgb_hex((1, 2, 255)), "0102FF");
        assert_eq!(parse_rgb("-"), None);
    }

    #[test]
    fn emoji_asset_loads() {
        let (groups, icons) = load_emoji();
        assert!(groups.len() >= 9, "{:?}", groups);
        assert!(icons.len() > 3000, "{} emoji", icons.len());
        let grin = icons.iter().find(|i| i.id == "\u{1F600}").expect("grinning face");
        assert_eq!(grin.name, "GRINNING FACE");
        assert!(grin.big.iter().filter(|&&p| p != 0).count() > 400);
        assert!(grin.small.iter().any(|&p| p != 0));
    }

    #[test]
    fn icon_files_round_trip() {
        let big: Vec<u32> = (0..1024).map(|i| if i % 3 == 0 { 0 } else { 0x01F80808 }).collect();
        let small = half(&big);
        let (n, b, s) = read_icon(&write_icon("DOG", &big, &small)).unwrap();
        assert_eq!((n.as_str(), b, s), ("DOG", big, small));
    }
}
