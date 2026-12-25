//! Your own music (2026-12-23; replaces the Wall-E Game Soundtrack / songs.tbor.ing streaming).
//!
//! Built in: three original Fourtris chiptunes (tools/chiptune.py -> assets/music, installed with the game).
//! Tracks are MP3 files in `<config>/music/` (~/.config/fourtris/music, or %APPDATA%\fourtris\music on Windows):
//! copy them in, or send them from a phone on the title screen's upload page (upload.rs). Options > MUSIC picks OFF,
//! RANDOM (a random track each time one ends, never the same twice in a row) or one track (on repeat).
//! Music plays only during rounds and pauses on menus, the pause screen and results, keeping its place.

use crate::sdl::{self, AudioSpec, AudioStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const RATE: i32 = 44100;

/// What to play (Settings::music).
#[derive(Clone, PartialEq, Debug)]
pub enum Pick {
    Off,
    Random,
    Track(String), // file name in the music folder
}

impl Pick {
    pub fn word(&self) -> String {
        match self {
            Pick::Off => "off".into(),
            Pick::Random => "random".into(),
            Pick::Track(f) => f.clone(),
        }
    }
    pub fn parse(s: &str) -> Pick {
        match s.trim() {
            "" | "off" => Pick::Off,
            "random" | "on" => Pick::Random, // "on" = the old soundtrack=on
            f => Pick::Track(f.to_string()),
        }
    }
}

/// Where added songs go (phone uploads, copies): <config>/music.
pub fn dir() -> Option<PathBuf> {
    Some(crate::stats::config_dir()?.join("music"))
}

/// Every folder songs are read from: <config>/music, then `music/` next to the program (the built-in tracks in the
/// Windows zip).
fn dirs() -> Vec<PathBuf> {
    let exe = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("music")));
    dir().into_iter().chain(exe).collect()
}

/// A track's file, wherever it is.
fn path_of(file: &str) -> Option<PathBuf> {
    dirs().into_iter().map(|d| d.join(file)).find(|p| p.is_file())
}

/// Track file names, A-Z (one entry per name).
pub fn tracks() -> Vec<String> {
    if let Some(d) = dir() {
        let _ = std::fs::create_dir_all(&d);
    }
    let mut v: Vec<String> = dirs()
        .iter()
        .flat_map(|d| {
            std::fs::read_dir(d)
                .map(|r| {
                    r.filter_map(|e| e.ok())
                        .map(|e| e.file_name().to_string_lossy().into_owned())
                        .filter(|n| n.to_lowercase().ends_with(".mp3"))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
        .collect();
    v.sort_by_key(|n| n.to_uppercase());
    v.dedup();
    v
}

/// A track's name on screen: the file name without .mp3, capitals, what the font can draw.
pub fn title(file: &str) -> String {
    let stem = file.strip_suffix(".mp3").or_else(|| file.strip_suffix(".MP3")).unwrap_or(file);
    stem.to_uppercase().chars().map(|c| if c.is_ascii_alphanumeric() || " -'".contains(c) { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

pub struct Music {
    want: Arc<AtomicBool>,
    pick: Arc<Mutex<(Pick, u32)>>, // (choice, generation: bumped when it changes so the player restarts)
    on: Option<bool>,
}

struct Stream(*mut AudioStream);
unsafe impl Send for Stream {}

impl Music {
    /// None = no audio device (or --no-music).
    pub fn start(pick: Pick) -> Option<Music> {
        let spec = AudioSpec { format: sdl::AUDIO_S16, channels: 2, freq: RATE };
        let s = unsafe { sdl::SDL_OpenAudioDeviceStream(sdl::AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec, std::ptr::null(), std::ptr::null_mut()) };
        if s.is_null() {
            eprintln!("fourtris: music: no audio stream ({})", sdl::error());
            return None;
        }
        let want = Arc::new(AtomicBool::new(false));
        let pick = Arc::new(Mutex::new((pick, 0)));
        let (w, p, st) = (want.clone(), pick.clone(), Stream(s));
        std::thread::spawn(move || player(st, w, p));
        Some(Music { want, pick, on: None })
    }

    /// Play (a round is on) or pause (any menu).
    pub fn set(&mut self, on: bool) {
        if self.on != Some(on) {
            self.on = Some(on);
            self.want.store(on, Ordering::Relaxed);
        }
    }

    pub fn choose(&self, p: Pick) {
        let mut g = self.pick.lock().unwrap();
        if g.0 != p {
            *g = (p, g.1 + 1);
        }
    }
}

fn rand_below(n: usize, salt: u64) -> usize {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    let mut x = t ^ salt.wrapping_mul(0x9E3779B97F4A7C15);
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51afd7ed558ccd);
    x ^= x >> 33;
    (x % n.max(1) as u64) as usize
}

/// Next file to play for a pick (None = nothing to play).
pub fn next_track(p: &Pick, list: &[String], last: Option<&str>, salt: u64) -> Option<String> {
    match p {
        Pick::Off => None,
        Pick::Track(f) => list.iter().find(|x| *x == f).cloned(),
        Pick::Random => {
            let pool: Vec<&String> = list.iter().filter(|x| list.len() < 2 || Some(x.as_str()) != last).collect();
            (!pool.is_empty()).then(|| pool[rand_below(pool.len(), salt)].clone())
        }
    }
}

fn player(st: Stream, want: Arc<AtomicBool>, pick: Arc<Mutex<(Pick, u32)>>) {
    let s = st.0;
    let mut paused = true;
    let mut last: Option<String> = None;
    let mut salt = 0u64;
    unsafe { sdl::SDL_PauseAudioStreamDevice(s) };
    loop {
        if !want.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        let (p, gen) = pick.lock().unwrap().clone();
        salt += 1;
        let Some(file) = next_track(&p, &tracks(), last.as_deref(), salt) else {
            std::thread::sleep(Duration::from_millis(500));
            continue;
        };
        let Some(f) = path_of(&file).and_then(|p| std::fs::File::open(p).ok()) else {
            std::thread::sleep(Duration::from_millis(500));
            continue;
        };
        last = Some(file.clone());
        eprintln!("fourtris: music: {}", file);
        unsafe { sdl::SDL_ClearAudioStream(s) };
        let mut dec = minimp3::Decoder::new(std::io::BufReader::new(f));
        let finished = loop {
            let on = want.load(Ordering::Relaxed);
            if on == paused {
                paused = !on;
                unsafe {
                    if paused { sdl::SDL_PauseAudioStreamDevice(s) } else { sdl::SDL_ResumeAudioStreamDevice(s) };
                }
            }
            if pick.lock().unwrap().1 != gen {
                break false; // a different choice in Options
            }
            if paused || unsafe { sdl::SDL_GetAudioStreamQueued(s) } > RATE * 4 {
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
            match dec.next_frame() {
                Ok(fr) => {
                    let pcm: Vec<i16> = if fr.channels == 1 { fr.data.iter().flat_map(|&x| [x, x]).collect() } else { fr.data };
                    let spec = AudioSpec { format: sdl::AUDIO_S16, channels: 2, freq: fr.sample_rate };
                    unsafe {
                        sdl::SDL_SetAudioStreamFormat(s, &spec, std::ptr::null());
                        sdl::SDL_PutAudioStreamData(s, pcm.as_ptr() as *const _, (pcm.len() * 2) as i32);
                    }
                }
                Err(minimp3::Error::Eof) => break true,
                Err(minimp3::Error::SkippedData) => continue,
                Err(_) => break true,
            }
        };
        if finished {
            while unsafe { sdl::SDL_GetAudioStreamQueued(s) } > 0 && pick.lock().unwrap().1 == gen {
                std::thread::sleep(Duration::from_millis(50));
            }
        } else {
            unsafe { sdl::SDL_ClearAudioStream(s) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks() {
        assert_eq!(Pick::parse("off"), Pick::Off);
        assert_eq!(Pick::parse("on"), Pick::Random);
        assert_eq!(Pick::parse("a b.mp3"), Pick::Track("a b.mp3".into()));
        assert_eq!(Pick::parse(&Pick::Track("x.mp3".into()).word()), Pick::Track("x.mp3".into()));
        let l: Vec<String> = vec!["a.mp3".into(), "b.mp3".into()];
        assert_eq!(next_track(&Pick::Off, &l, None, 1), None);
        assert_eq!(next_track(&Pick::Track("b.mp3".into()), &l, None, 1), Some("b.mp3".into()));
        assert_eq!(next_track(&Pick::Track("gone.mp3".into()), &l, None, 1), None);
        for salt in 0..20 {
            assert_eq!(next_track(&Pick::Random, &l, Some("a.mp3"), salt), Some("b.mp3".into()), "never the same twice");
        }
        assert_eq!(next_track(&Pick::Random, &[], None, 1), None);
        assert_eq!(title("My_Song (live).mp3"), "MY SONG LIVE");
    }
}
