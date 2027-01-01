//! Fourtris Hub (optional, 2026-12-30): pools score history between houses and does Google sign-in for installs
//! that have no OAuth client of their own. Configured by `hub.txt` next to scores.tsv (or next to the game):
//!   url=https://fourtris.example
//!   key=<this install's key>
//! No file = no hub (the game works as before). Talks to the hub with the system `curl` (Linux, Windows 10+), so the
//! game needs no HTTP crate. Other houses' rounds are cached in `hub-scores.tsv` and read by `stats::load`.

use std::sync::atomic::{AtomicBool, Ordering};

static DIRTY: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);

pub struct Conf {
    pub url: String,
    pub key: String,
}

pub fn conf() -> Option<Conf> {
    // hub.txt in the config folder, else next to the game (family zips ship it there)
    let next_to_exe = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("hub.txt")));
    let text = crate::stats::config_dir()
        .map(|d| d.join("hub.txt"))
        .into_iter()
        .chain(next_to_exe)
        .find_map(|p| std::fs::read_to_string(p).ok())?;
    let mut url = String::new();
    let mut key = String::new();
    for l in text.lines() {
        if let Some((k, v)) = l.trim().split_once('=') {
            match k.trim() {
                "url" => url = v.trim().trim_end_matches('/').to_string(),
                "key" => key = v.trim().to_string(),
                _ => {}
            }
        }
    }
    (!url.is_empty() && !key.is_empty()).then_some(Conf { url, key })
}

pub fn cache_path() -> Option<std::path::PathBuf> {
    Some(crate::stats::config_dir()?.join("hub-scores.tsv"))
}

/// A `curl` command with the key header; quiet, short timeouts, no console window on Windows.
pub fn curl(c: &Conf, path: &str) -> std::process::Command {
    let mut cmd = std::process::Command::new("curl");
    cmd.args(["-s", "-f", "--connect-timeout", "8", "-m", "30", "-H"]).arg(format!("X-Fourtris-Key: {}", c.key));
    cmd.arg(format!("{}{}", c.url, path));
    cmd.stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

/// In the background: send this install's whole scores.tsv (the hub keeps each line once) and fetch the other
/// houses' rounds. `take_dirty` turns true when new pooled rounds arrived.
pub fn sync() {
    let Some(c) = conf() else { return };
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        if let Some(p) = crate::stats::path().filter(|p| p.exists()) {
            let _ = curl(&c, "/v1/rounds")
                .args(["-X", "POST", "-H", "Content-Type: text/plain", "--data-binary"])
                .arg(format!("@{}", p.display()))
                .stdout(std::process::Stdio::null())
                .status();
        }
        if let Some(cache) = cache_path() {
            if let Ok(out) = curl(&c, "/v1/rounds?house=1").output() {
                if out.status.success() {
                    let old = std::fs::read(&cache).unwrap_or_default();
                    if old != out.stdout {
                        let tmp = cache.with_extension("part");
                        if std::fs::write(&tmp, &out.stdout).is_ok() && std::fs::rename(&tmp, &cache).is_ok() {
                            DIRTY.store(true, Ordering::SeqCst);
                        }
                    }
                }
            }
        }
        BUSY.store(false, Ordering::SeqCst);
    });
}

pub fn take_dirty() -> bool {
    DIRTY.swap(false, Ordering::SeqCst)
}

/// Google sign-in through the hub: same key=value output as scripts/fourtris-google.
pub fn google(args: &[&str]) -> Option<std::process::Child> {
    let c = conf()?;
    let path = match args {
        ["start"] => "/v1/google/start".to_string(),
        ["poll", code] => format!("/v1/google/poll?device_code={}", code.replace(|ch: char| !ch.is_ascii_alphanumeric() && ch != '-' && ch != '_' && ch != '/', "")),
        _ => return None,
    };
    let mut cmd = curl(&c, &path);
    cmd.stdout(std::process::Stdio::piped());
    cmd.spawn().ok()
}
