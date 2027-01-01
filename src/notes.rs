//! Release notes ("WHAT'S NEW"), shown once on the first run after an update (2027-01-01).
//! Add an entry at the top with every version bump (Cargo.toml), newest first, short 8-bit-font lines (A-Z 0-9 . , : - / % ' + ! ?).
//! The last version seen is kept in `<config>/seen-version`; a fresh install with no history skips the screen.

pub const NOTES: &[(&str, &[&str])] = &[
    ("0.6.1", &[
        "ADD PICTURES + SONGS NOW WORKS ONLY ON THIS",
        "  COMPUTER: OPEN LOCALHOST:8151 IN A BROWSER, OR",
        "  COPY FILES INTO PICTURES/INBOX AND MUSIC",
        "THE PHONE CODE ON THE TITLE SCREEN IS GONE",
    ]),
    ("0.6.0", &[
        "WHAT'S NEW SHOWS HERE AFTER EVERY UPDATE",
        "LEADERBOARD TURNS PAGES LIKE THE ARCADE SCREEN:",
        "  BEST POINTS FOR EACH MODE, CROWNS, PLAY TIME",
        "  AND A NEW FUN FACTS PAGE. LEFT/RIGHT FLIPS",
    ]),
    ("0.5.0", &[
        "LEADERBOARD: GOOGLE PLAYERS FROM EVERY HOUSE,",
        "  RANKED BY BEST POINTS. SAME NAMES SHOW THEIR HOUSE",
        "VERSION AND BUILD DATE ON THE TITLE SCREEN",
        "SCORE IS NOW CALLED POINTS EVERYWHERE",
        "LAST STANDING: NO LEVELS, PANELS COUNT PIECES DROPPED",
        "POINTS GAMES HIDE LINES, LINES GAMES HIDE POINTS",
        "KID MODE: PIECES FALL AT 40% SPEED",
        "TIMED GAMES ALWAYS GO BY MOST POINTS",
    ]),
];

fn seen_path() -> Option<std::path::PathBuf> {
    Some(crate::stats::config_dir()?.join("seen-version"))
}

/// Notes of the versions newer than the last one seen, newest first. Empty if up to date, or on a fresh install
/// (no seen-version and no score history), which only records the version.
pub fn unseen() -> Vec<(&'static str, &'static [&'static str])> {
    let Some(p) = seen_path() else { return vec![] };
    let seen = std::fs::read_to_string(&p).ok().map(|s| s.trim().to_string());
    let cur = env!("CARGO_PKG_VERSION");
    match seen {
        Some(s) if s == cur => vec![],
        Some(s) => NOTES.iter().take_while(|n| n.0 != s).copied().collect(),
        None if crate::stats::path().is_some_and(|h| h.exists()) => NOTES.to_vec(),
        None => {
            mark_seen();
            vec![]
        }
    }
}

pub fn mark_seen() {
    if let Some(p) = seen_path() {
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        let _ = std::fs::write(p, env!("CARGO_PKG_VERSION"));
    }
}
