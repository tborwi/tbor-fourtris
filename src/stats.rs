//! Player profiles and score history: one line per player per finished round in
//! `~/.config/fourtris/scores.tsv` (tab separated, append only). Profiles are worked out from it:
//! best score, games, crowns (total + this session), minutes played, last colour/options/icon, recent scores.
//! A profile key is `icon:<ICON NAME>` (local player picked an 8-bit icon) or `g:<google sub>` (signed in).

use std::io::Write;

pub struct Row {
    pub time: u64, // unix seconds
    pub key: String,
    pub name: String,
    pub icon: String, // icon name or ""
    pub score: u64,
    pub lines: u32,
    pub level: u8,
    pub frames: u64, // 60 per second, time in the round
    pub mode: String,
    pub won: bool,
    pub color: String, // colour choice name
    pub auto_drop: bool,
    pub grid: bool,
    pub drop_key: u8, // 0 up, 1 trigger, 2 both
    pub shadow: bool,
    pub players: u8, // players in the round, tracked or not (0 = older line: worked out from the rows of that round)
}

#[derive(Clone, Default)]
pub struct Profile {
    pub key: String,
    pub name: String,
    pub icon: String,
    pub best: u64,       // best score in the modes that score every piece (VERSUS, CO-OP PAIRS, DERBY)
    pub best_timed: u64, // best TIMED score (only line clears score there, so it is kept apart)
    pub bests: Vec<(String, u64)>, // best score per mode as saved ("VERSUS", "TIMED BLITZ", ...)
    pub games: u32,
    pub crowns: u32,
    pub session_crowns: u32,
    pub frames: u64,
    pub color: String,
    pub auto_drop: bool,
    pub grid: bool,
    pub drop_key: u8, // 0 up, 1 trigger, 2 both
    pub shadow: bool,
    pub recent: Vec<u64>, // newest first, up to 5
    pub last: u64,
    pub first: u64,              // unix time of the first round
    pub solo_score: (u64, u64),  // best single-player score (not TIMED) and when
    pub solo_lines: (u32, u64),  // most lines in a single-player round (not TIMED) and when
    pub location: String,
    // odd facts for the leaderboard's FUN FACTS page (2027-01-01)
    pub total_lines: u64,
    pub total_points: u64,
    pub max_level: u8,
    pub longest: u64,     // frames, longest round
    pub night_games: u32, // rounds finished 22:00-04:59 local time        // hub house of their latest round ("" without a hub); shown for same-name players
}

/// TIMED games score only line clears: their scores are not comparable with the other modes'.
pub fn is_timed(mode: &str) -> bool {
    mode.starts_with("TIMED")
}

impl Profile {
    /// Best score in one mode (0 = never played it): what NEW BEST! and the lobby card compare against.
    pub fn best_in(&self, mode: &str) -> u64 {
        self.bests.iter().find(|b| b.0 == mode).map_or(0, |b| b.1)
    }
}

/// Where settings and scores live: $XDG_CONFIG_HOME/fourtris, else ~/.config/fourtris; on Windows
/// %APPDATA%\fourtris (XDG_CONFIG_HOME still wins if set).
pub fn config_dir() -> Option<std::path::PathBuf> {
    let xdg = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
    #[cfg(windows)]
    let base = xdg.or_else(|| std::env::var_os("APPDATA").map(std::path::PathBuf::from))?;
    #[cfg(not(windows))]
    let base = xdg.or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
    Some(base.join("fourtris"))
}

pub fn path() -> Option<std::path::PathBuf> {
    Some(config_dir()?.join("scores.tsv"))
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn clean(s: &str) -> String {
    s.chars().filter(|c| *c != '\t' && *c != '\n' && *c != '\r').collect()
}

fn line(r: &Row) -> String {
    format!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
        r.time,
        clean(&r.key),
        clean(&r.name),
        clean(&r.icon),
        r.score,
        r.lines,
        r.level,
        r.frames,
        clean(&r.mode),
        r.won as u8,
        clean(&r.color),
        r.auto_drop as u8,
        r.grid as u8,
        r.drop_key,
        r.shadow as u8,
        r.players
    )
}

fn parse(l: &str) -> Option<Row> {
    let f: Vec<&str> = l.split('\t').collect();
    if f.len() < 13 {
        return None;
    }
    Some(Row {
        time: f[0].parse().ok()?,
        key: f[1].to_string(),
        name: f[2].to_string(),
        icon: f[3].to_string(),
        score: f[4].parse().ok()?,
        lines: f[5].parse().ok()?,
        level: f[6].parse().ok()?,
        frames: f[7].parse().ok()?,
        mode: f[8].to_string(),
        won: f[9] == "1",
        color: f[10].to_string(),
        auto_drop: f[11] == "1",
        grid: f[12] == "1",
        drop_key: f.get(13).and_then(|v| v.parse().ok()).unwrap_or(2), // added 2026-12-22; older lines lack it (= BOTH)
        shadow: f.get(14) == Some(&"1"),                               // added 2026-12-23; older lines lack it (= off)
        players: f.get(15).and_then(|v| v.parse().ok()).unwrap_or(0),  // added 2026-12-28; 0 = unknown
    })
}

pub fn append(rows: &[Row]) {
    let Some(p) = path() else { return };
    let _ = std::fs::create_dir_all(p.parent().unwrap());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let s: String = rows.iter().map(line).collect();
        let _ = f.write_all(s.as_bytes());
    }
}

/// Profiles from the history, best score first. `session_start`: unix time this run began (session crowns).
pub fn profiles_from(text: &str, session_start: u64) -> Vec<Profile> {
    let mut out: Vec<Profile> = vec![];
    // hub cache (?house=1): "#house\t<this install's house>", and column 17 = the house of each other-house line
    let own = text.lines().find_map(|l| l.strip_prefix("#house\t")).unwrap_or("").to_string();
    let parsed: Vec<(Row, String)> = text
        .lines()
        .filter_map(|l| parse(l).map(|r| (r, l.split('\t').nth(16).filter(|h| !h.is_empty()).unwrap_or(&own).to_string())))
        .collect();
    let (rows, houses): (Vec<Row>, Vec<String>) = parsed.into_iter().unzip();
    for (r, house) in rows.iter().zip(houses.iter()) {
        // older lines have no player count: a round's lines share its time and mode (untracked players count as none)
        let players = if r.players > 0 { r.players as usize } else { rows.iter().filter(|o| o.time == r.time && o.mode == r.mode).count() };
        let i = match out.iter().position(|p| p.key == r.key) {
            Some(i) => i,
            None => {
                out.push(Profile { key: r.key.clone(), ..Default::default() });
                out.len() - 1
            }
        };
        let p = &mut out[i];
        p.name = r.name.clone();
        p.icon = r.icon.clone();
        if is_timed(&r.mode) {
            p.best_timed = p.best_timed.max(r.score);
        } else {
            p.best = p.best.max(r.score);
        }
        match p.bests.iter_mut().find(|b| b.0 == r.mode) {
            Some(b) => b.1 = b.1.max(r.score),
            None => p.bests.push((r.mode.clone(), r.score)),
        }
        p.games += 1;
        p.crowns += r.won as u32;
        if r.time >= session_start {
            p.session_crowns += r.won as u32;
        }
        p.frames += r.frames;
        p.color = r.color.clone();
        p.auto_drop = r.auto_drop;
        p.grid = r.grid;
        p.drop_key = r.drop_key;
        p.shadow = r.shadow;
        p.recent.insert(0, r.score);
        p.recent.truncate(5);
        p.total_lines += r.lines as u64;
        p.total_points += r.score;
        p.max_level = p.max_level.max(r.level);
        p.longest = p.longest.max(r.frames);
        let hour = ((r.time as i64 + crate::utc_offset()).rem_euclid(86400) / 3600) as u32;
        if hour >= 22 || hour < 5 {
            p.night_games += 1;
        }
        p.last = r.time;
        p.location = house.clone();
        if p.first == 0 {
            p.first = r.time;
        }
        if players == 1 && !is_timed(&r.mode) {
            if r.score > p.solo_score.0 {
                p.solo_score = (r.score, r.time);
            }
            if r.lines > p.solo_lines.0 {
                p.solo_lines = (r.lines, r.time);
            }
        }
    }
    out.sort_by(|a, b| b.best.cmp(&a.best).then(b.best_timed.cmp(&a.best_timed)).then(b.last.cmp(&a.last)));
    out
}

pub fn load(session_start: u64) -> Vec<Profile> {
    let mut text = path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    // Other houses' rounds from Fourtris Hub (hub.rs), if this install has one.
    if let Some(h) = crate::hub::cache_path().and_then(|p| std::fs::read_to_string(p).ok()) {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&h);
    }
    profiles_from(&text, session_start)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(t: u64, key: &str, score: u64, won: bool, color: &str) -> Row {
        Row {
            time: t,
            key: key.into(),
            name: key.trim_start_matches("icon:").into(),
            icon: "DOG".into(),
            score,
            lines: 3,
            level: 0,
            frames: 1800,
            mode: "VERSUS".into(),
            won,
            color: color.into(),
            auto_drop: true,
            grid: false,
            drop_key: 2,
            shadow: false,
            players: 0,
        }
    }

    #[test]
    fn profiles_add_up_the_history() {
        let text: String = [
            row(100, "icon:DOG", 500, true, "RED"),
            row(200, "icon:CAT", 900, false, "BLUE"),
            row(300, "icon:DOG", 300, true, "PACKERS"),
            row(400, "icon:DOG", 700, false, "PACKERS"),
        ]
        .iter()
        .map(line)
        .collect::<String>()
            + "garbage line\n";
        let p = profiles_from(&text, 250);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].key, "icon:CAT"); // best 900 first
        let dog = &p[1];
        assert_eq!((dog.best, dog.games, dog.crowns, dog.session_crowns), (700, 3, 2, 1));
        assert_eq!(dog.frames, 3 * 30 * 60); // 3 x 30 s
        assert_eq!(dog.color, "PACKERS");
        assert_eq!(dog.recent, vec![700, 300, 500]);
    }

    #[test]
    fn timed_bests_are_kept_apart() {
        let mut t = row(500, "icon:DOG", 9000, false, "RED");
        t.mode = "TIMED BLITZ".into();
        let text: String = [row(100, "icon:DOG", 500, true, "RED"), t].iter().map(line).collect();
        let p = profiles_from(&text, 0);
        let dog = &p[0];
        assert_eq!((dog.best, dog.best_timed), (500, 9000));
        assert_eq!((dog.best_in("VERSUS"), dog.best_in("TIMED BLITZ"), dog.best_in("TIMED BULLET")), (500, 9000, 0));
    }

    #[test]
    fn solo_records_only_count_lone_rounds() {
        let mut solo = row(300, "icon:DOG", 400, false, "RED");
        solo.lines = 9;
        let mut said = row(400, "icon:DOG", 9999, false, "RED");
        said.players = 2; // new line: an untracked partner played too
        let text: String = [row(100, "icon:DOG", 800, true, "RED"), row(100, "icon:CAT", 50, false, "RED"), solo, said]
            .iter()
            .map(line)
            .collect();
        let p = profiles_from(&text, 0);
        let dog = p.iter().find(|x| x.key == "icon:DOG").unwrap();
        assert_eq!((dog.solo_score, dog.solo_lines, dog.first), ((400, 300), (9, 300), 100));
    }

    #[test]
    fn tabs_in_names_cannot_break_a_line() {
        let mut r = row(1, "g:123", 10, false, "RED");
        r.name = "AL\tICE\n".into();
        let p = profiles_from(&line(&r), 0);
        assert_eq!(p[0].name, "ALICE");
    }
}
