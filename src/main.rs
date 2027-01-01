// Windows: a GUI program (no console window behind the game).
#![cfg_attr(windows, windows_subsystem = "windows")]
//! Fourtris: up to four players side by side on one TV. Native SDL3, no crates.
//! Screens: Title (tower) -> Options | Lobby (pick screen + colour) -> Countdown -> Play <-> Paused -> Results.
//! Party flow is inspired by couch games like TowerFall: press to join, pick your spot, quick rounds, a crown for the
//! last one standing, instant rematch.

mod art;
mod custom;
mod extras;
mod notes;
mod faces;
mod game;
mod hub;
mod music;
mod pixelize;
mod sdl;
mod stats;
mod upload;

use art::{choice, glyph, icon_count, icon_face, icon_fixed, icon_index, icon_name, icon_on, pal, Rgb, Scheme, FIXED_ICONS, ICONS, SCHEMES, TOWER, TOWER_KINDS};
use game::{Ev, Input, Match, Paint, WinBy, HIDDEN, ROWS};
use sdl::*;
use std::ffi::c_void;
use std::ptr::{null, null_mut};

const LW: i32 = 640; // logical resolution, integer-scaled (3x on 1080p, 6x on 4K)
const LH: i32 = 360;
/// Wells sit on the bottom edge; their 2 hidden spawn rows use the space above. Block size = as big as fits:
/// 16 px (22 rows x 16 = 352 of 360), 15 px in 4-player versus where the width runs out.
const WELL_BOTTOM: i32 = LH - 3;
const MAX_CELL: i32 = 16;

// controller bits
const B_LEFT: u16 = 1;
const B_RIGHT: u16 = 2;
const B_UP: u16 = 4;
const B_DOWN: u16 = 8;
const B_A: u16 = 16; // button labelled A: accept / rotate clockwise
const B_B: u16 = 32; // button labelled B: cancel / rotate counter-clockwise
const B_START: u16 = 64;
const B_SELECT: u16 = 128;
const B_Y: u16 = 256; // button labelled Y: change colour (lobby and in game)
const B_X: u16 = 512; // button labelled X: auto-drop on/off (lobby and in game)
const B_LB: u16 = 2048; // left shoulder: menus jump (icon list letter, emoji group)
const B_RB: u16 = 4096; // right shoulder: menus jump
const B_GUIDE: u16 = 1024; // Home: held, the triggers are the TV volume (pad-remote), not a drop
const B_DROP: u16 = 8192; // keyboard Space: the drop key in game (Up rotates on the keyboard); nothing in menus

// ---------------------------------------------------------------- controllers

#[derive(Clone, Copy, PartialEq, Debug)]
enum Src {
    Pad(u32),
    Joy(u32), // a controller SDL has no gamepad mapping for: raw buttons/hat/axes, generic layout
    Key(u8),
}

/// What kind of controller a player holds: decides the button names shown to them (Xbox A, PlayStation ✕,
/// Switch +, keyboard ENTER...).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Xbox,
    PlayStation(u8), // 3, 4, 5
    Nintendo,
    Steam,
    Pad,      // another mapped gamepad (8BitDo etc. report as Xbox)
    Joystick, // unmapped: generic layout
    Key1,     // keyboard, standard keys
    Key2,     // keyboard, second player (WASD)
}

impl Kind {
    fn of_pad(pad: *mut Gamepad) -> Kind {
        let t = if pad.is_null() { 0 } else { unsafe { SDL_GetGamepadType(pad) } };
        match t {
            PAD_XBOX360 | PAD_XBOXONE => Kind::Xbox,
            PAD_PS3 => Kind::PlayStation(3),
            PAD_PS4 => Kind::PlayStation(4),
            PAD_PS5 => Kind::PlayStation(5),
            PAD_SWITCH_PRO..=PAD_JOYCON_PAIR | PAD_GAMECUBE => Kind::Nintendo,
            PAD_STEAM => Kind::Steam,
            _ => Kind::Pad,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Kind::Xbox => "XBOX",
            Kind::PlayStation(3) => "PS3",
            Kind::PlayStation(4) => "PS4",
            Kind::PlayStation(_) => "PS5",
            Kind::Nintendo => "SWITCH",
            Kind::Steam => "STEAM",
            Kind::Pad => "PAD",
            Kind::Joystick => "JOYSTICK",
            Kind::Key1 | Kind::Key2 => "KEYBOARD",
        }
    }
    /// The name of the control for one of our button bits, as printed on this controller (or the key).
    fn button(self, bit: u16) -> &'static str {
        match self {
            Kind::Key1 => match bit {
                B_A => "ENTER",
                B_B => "ESC",
                B_Y => "C",
                B_X => "V",
                B_START => "P",
                B_SELECT => "TAB",
                B_LB => ",",
                B_RB => ".",
                B_DROP => "SPACE",
                B_UP => "UP",
                _ => "?",
            },
            Kind::Key2 => match bit {
                B_A => "E",
                B_B => "Q",
                B_Y => "R",
                B_X => "F",
                B_START => "G",
                B_SELECT => "T",
                B_LB => "1",
                B_RB => "2",
                B_DROP | B_UP => "W",
                _ => "?",
            },
            Kind::PlayStation(v) => match bit {
                B_A => "×",
                B_B => "○",
                B_Y => "△",
                B_X => "□",
                B_START => "OPTIONS",
                B_SELECT => match v {
                    3 => "SELECT",
                    4 => "SHARE",
                    _ => "CREATE",
                },
                B_LB => "L1",
                B_RB => "R1",
                B_DROP => "L2/R2",
                B_UP => "UP",
                _ => "?",
            },
            Kind::Nintendo => match bit {
                B_A => "A",
                B_B => "B",
                B_Y => "Y",
                B_X => "X",
                B_START => "+",
                B_SELECT => "-",
                B_LB => "L",
                B_RB => "R",
                B_DROP => "ZL/ZR",
                B_UP => "UP",
                _ => "?",
            },
            _ => match bit {
                B_A => "A",
                B_B => "B",
                B_Y => "Y",
                B_X => "X",
                B_START => "START",
                B_SELECT => "SELECT",
                B_LB => "LB",
                B_RB => "RB",
                B_DROP => "LT/RT",
                B_UP => "UP",
                _ => "?",
            },
        }
    }
}

struct Ctrl {
    src: Src,
    kind: Kind,
    pad: *mut Gamepad,
    joy: *mut std::ffi::c_void, // Src::Joy only
    connected: bool,
    btn: u16,
    stick: u16,
    pressed: u16, // latched presses since the last game tick: a tap shorter than a frame is never lost
    trig: [u8; 2], // left/right trigger, 0..255
    keys: Vec<(u32, u16)>, // keyboard: keys held now and the button each one pressed (released by the same key)
    born: std::time::Instant, // when it connected: a pad waking from sleep reports junk presses for a moment
}

/// Button presses in the first moments after a pad (re)connects are ignored: an 8BitDo pad waking from sleep can
/// report Select+Start in its first reports, which quit the game to ES-DE (2026-12-28).
const SETTLE: std::time::Duration = std::time::Duration::from_millis(600);

impl Ctrl {
    fn new(src: Src, kind: Kind, pad: *mut Gamepad, joy: *mut std::ffi::c_void) -> Ctrl {
        Ctrl { src, kind, pad, joy, connected: true, btn: 0, stick: 0, pressed: 0, trig: [0, 0], keys: vec![], born: std::time::Instant::now() }
    }
    fn rumble(&self, lo: u16, hi: u16, ms: u32) {
        unsafe {
            if !self.pad.is_null() {
                SDL_RumbleGamepad(self.pad, lo, hi, ms);
            } else if !self.joy.is_null() {
                SDL_RumbleJoystick(self.joy, lo, hi, ms);
            }
        }
    }
    /// Left stick (or a joystick's first two axes): Up/Down/Left/Right with hysteresis, on past 60%, off under 35%.
    fn stick_axis(&mut self, x_axis: bool, v: i32) {
        let (neg, pos) = if x_axis { (B_LEFT, B_RIGHT) } else { (B_UP, B_DOWN) };
        let on_n = if self.stick & neg != 0 { v < -11500 } else { v < -19700 };
        let on_p = if self.stick & pos != 0 { v > 11500 } else { v > 19700 };
        for (bit, on) in [(neg, on_n), (pos, on_p)] {
            let was = self.stick & bit != 0;
            if on && !was {
                self.stick |= bit;
                if self.btn & bit == 0 {
                    self.pressed |= bit;
                }
            } else if !on && was {
                self.stick &= !bit;
            }
        }
    }
    fn held(&self) -> u16 {
        if self.connected {
            self.btn | self.stick
        } else {
            0
        }
    }
    /// Keyboard: a key went down (`bit` = the button it means now) or up. A key-up releases the button its own
    /// key-down pressed, even if the screen changed in between (Esc is B in menus but Start in game), and only once
    /// no other held key means the same button (Ctrl, Z and Backspace are all B).
    fn key(&mut self, sc: u32, bit: Option<u16>) {
        match bit {
            Some(bit) => {
                if !self.keys.iter().any(|k| k.0 == sc) {
                    self.keys.push((sc, bit));
                    self.press(bit, true);
                }
            }
            None => {
                let Some(i) = self.keys.iter().position(|k| k.0 == sc) else { return };
                let (_, bit) = self.keys.remove(i);
                if !self.keys.iter().any(|k| k.1 == bit) {
                    self.press(bit, false);
                }
            }
        }
    }
    fn press(&mut self, bit: u16, down: bool) {
        if down && !matches!(self.src, Src::Key(_)) && self.born.elapsed() < SETTLE {
            return;
        }
        if down {
            if self.btn & bit == 0 {
                self.pressed |= bit;
            }
            self.btn |= bit;
        } else {
            self.btn &= !bit;
        }
    }
    fn input(&self) -> Input {
        let h = self.held();
        let p = self.pressed;
        if self.kind == Kind::Key1 {
            // standard keyboard: Up (and X/Enter) rotate clockwise, Z/Ctrl the other way, Space drops: a tap sends
            // the piece to the floor, holding it drops at full speed (both need AUTO-DROP on, like Up/LT/RT on a pad)
            let a = B_A | B_UP;
            return Input {
                left: h & B_LEFT != 0,
                right: h & B_RIGHT != 0,
                down: h & B_DOWN != 0,
                a: h & a != 0,
                b: h & B_B != 0,
                left_pressed: p & B_LEFT != 0,
                right_pressed: p & B_RIGHT != 0,
                down_pressed: p & B_DOWN != 0,
                a_pressed: p & a != 0,
                b_pressed: p & B_B != 0,
                up_pressed: p & B_DROP != 0,
                trigger: if h & B_DROP != 0 { 255 } else { 0 },
            };
        }
        Input {
            left: h & B_LEFT != 0,
            right: h & B_RIGHT != 0,
            down: h & B_DOWN != 0,
            a: h & B_A != 0,
            b: h & B_B != 0,
            left_pressed: p & B_LEFT != 0,
            right_pressed: p & B_RIGHT != 0,
            down_pressed: p & B_DOWN != 0,
            a_pressed: p & B_A != 0,
            b_pressed: p & B_B != 0,
            up_pressed: p & B_UP != 0,
            // Home + trigger = TV volume (pad-remote): don't drop then
            trigger: if !self.connected || h & B_GUIDE != 0 { 0 } else { self.trig[0].max(self.trig[1]) }, // either trigger
        }
    }
}

/// Face buttons go by the letter printed on them (SDL knows each pad's layout): the 8BitDo Ultimate 2C is Xbox-style
/// (A bottom, B right, X left, Y top), a Switch pad has A on the right. Unknown layout: by position.
fn pad_bit(pad: *mut Gamepad, b: u8) -> u16 {
    match b {
        BTN_DPAD_LEFT => B_LEFT,
        BTN_DPAD_RIGHT => B_RIGHT,
        BTN_DPAD_UP => B_UP,
        BTN_DPAD_DOWN => B_DOWN,
        BTN_SOUTH | BTN_EAST | BTN_WEST | BTN_NORTH => {
            let label = if pad.is_null() { 0 } else { unsafe { SDL_GetGamepadButtonLabel(pad, b as i32) } };
            match label {
                LABEL_A | LABEL_CROSS => B_A,
                LABEL_B | LABEL_CIRCLE => B_B,
                LABEL_Y | LABEL_TRIANGLE => B_Y,
                LABEL_X | LABEL_SQUARE => B_X,
                _ => match b {
                    BTN_SOUTH => B_A,
                    BTN_EAST => B_B,
                    BTN_NORTH => B_Y,
                    _ => B_X,
                },
            }
        }
        BTN_START => B_START,
        BTN_GUIDE => B_GUIDE,
        BTN_LSHOULDER => B_LB,
        BTN_RSHOULDER => B_RB,
        BTN_BACK => B_SELECT,
        _ => 0,
    }
}

/// Keyboard, standard keys (K1): arrows move (Down soft drop, Up rotate clockwise), X / Enter rotate clockwise and
/// accept, Z / Ctrl / Backspace rotate the other way and cancel, Space drops, C / Shift colour, V auto-drop on/off,
/// P / F1 pause (lobby: options), Tab mode, , . or PgUp/PgDn vote; Esc = back in menus, pause in game, quit on the title.
/// Second keyboard player (K2): W A S D (W = drop, like Up on a pad), E (A), Q (B), R (Y), F (X), G (Start),
/// T (Select), 1/2 vote.
fn key_bit(sc: u32) -> Option<(u8, u16)> {
    Some(match sc {
        SC_LEFT => (0, B_LEFT),
        SC_RIGHT => (0, B_RIGHT),
        SC_UP => (0, B_UP),
        SC_DOWN => (0, B_DOWN),
        SC_X | SC_RETURN | SC_KP_ENTER => (0, B_A),
        SC_Z | SC_LCTRL | SC_RCTRL | SC_BACKSPACE => (0, B_B),
        SC_C | SC_LSHIFT | SC_RSHIFT => (0, B_Y),
        SC_V => (0, B_X),
        SC_SPACE => (0, B_DROP),
        SC_P | SC_F1 => (0, B_START),
        SC_TAB => (0, B_SELECT),
        SC_COMMA | SC_PAGEUP => (0, B_LB),
        SC_PERIOD | SC_PAGEDOWN => (0, B_RB),
        SC_A => (1, B_LEFT),
        SC_D => (1, B_RIGHT),
        SC_W => (1, B_UP),
        SC_S => (1, B_DOWN),
        SC_E => (1, B_A),
        SC_Q => (1, B_B),
        SC_R => (1, B_Y),
        SC_F => (1, B_X),
        SC_G => (1, B_START),
        SC_T => (1, B_SELECT),
        SC_1 => (1, B_LB),
        SC_2 => (1, B_RB),
        _ => return None,
    })
}

// ---------------------------------------------------------------- sound effects (square / triangle / noise)

struct Voice {
    wave: u8, // 0 square 50%, 1 square 25%, 2 triangle, 3 noise
    f0: f32,
    f1: f32,
    len: u32,
    t: u32,
    delay: u32,
    vol: f32,
    phase: f32,
}

struct Mixer {
    stream: *mut AudioStream,
    voices: Vec<Voice>,
    lfsr: u32,
    on: bool,
    buf: Vec<f32>,
}

const RATE: i32 = 48000;

impl Mixer {
    fn tone(&mut self, wave: u8, f0: f32, f1: f32, ms: u32, delay_ms: u32, vol: f32) {
        if !self.on || self.stream.is_null() {
            return;
        }
        let k = RATE as u32 / 1000;
        self.voices.push(Voice { wave, f0, f1, len: ms * k, t: 0, delay: delay_ms * k, vol, phase: 0.0 });
    }
    fn arp(&mut self, wave: u8, notes: &[f32], step_ms: u32, vol: f32) {
        for (i, &n) in notes.iter().enumerate() {
            self.tone(wave, n, n, step_ms + 20, i as u32 * step_ms, vol);
        }
    }
    fn game(&mut self, e: Ev) {
        match e {
            Ev::Move => self.tone(1, 1100.0, 1100.0, 14, 0, 0.06),
            Ev::Rotate => self.tone(0, 620.0, 930.0, 30, 0, 0.07),
            Ev::Lock => self.tone(3, 180.0, 60.0, 45, 0, 0.16),
            Ev::Clear(4) => {
                self.arp(0, &[523.0, 659.0, 784.0, 1047.0, 1319.0, 1568.0], 45, 0.10);
                self.tone(3, 900.0, 200.0, 300, 0, 0.12);
            }
            Ev::Clear(n) => {
                let notes = [523.0, 659.0, 784.0, 1047.0];
                self.arp(0, &notes[..(n as usize + 1).min(4)], 55, 0.10);
            }
            Ev::Bonus => self.arp(1, &[784.0, 988.0, 1175.0, 1568.0, 1175.0, 1568.0], 70, 0.09),
            Ev::Garbage(_) => self.tone(2, 200.0, 900.0, 120, 0, 0.12),
            Ev::GarbageIn(_) => self.tone(3, 120.0, 50.0, 160, 0, 0.18),
            Ev::TopOut => {
                self.tone(2, 440.0, 55.0, 700, 0, 0.25);
                self.tone(3, 300.0, 40.0, 500, 0, 0.12);
            }
        }
    }
    fn ui(&mut self, which: u8) {
        match which {
            0 => self.tone(1, 1250.0, 1250.0, 22, 0, 0.06),     // cursor
            1 => self.tone(0, 700.0, 1400.0, 70, 0, 0.08),      // confirm
            2 => self.tone(0, 700.0, 350.0, 70, 0, 0.08),       // back
            3 => self.tone(0, 440.0, 440.0, 140, 0, 0.09),      // countdown
            4 => self.arp(0, &[880.0, 1319.0], 90, 0.10),       // go
            _ => self.arp(1, &[523.0, 784.0, 1047.0], 60, 0.08), // join / ready
        }
    }
    /// Keep ~25 ms queued: enough to never underrun at 60 fps, small enough that effects feel instant.
    fn pump(&mut self) {
        if self.stream.is_null() {
            return;
        }
        let queued = unsafe { SDL_GetAudioStreamQueued(self.stream) } / 4;
        let target = 1200;
        if queued >= target {
            return;
        }
        let n = (target - queued) as usize;
        self.buf.clear();
        self.buf.resize(n, 0.0);
        for v in self.voices.iter_mut() {
            for s in self.buf.iter_mut() {
                if v.delay > 0 {
                    v.delay -= 1;
                    continue;
                }
                if v.t >= v.len {
                    break;
                }
                let k = v.t as f32 / v.len as f32;
                let f = v.f0 + (v.f1 - v.f0) * k;
                v.phase = (v.phase + f / RATE as f32).fract();
                let x = match v.wave {
                    0 => if v.phase < 0.5 { 1.0 } else { -1.0 },
                    1 => if v.phase < 0.25 { 1.0 } else { -1.0 },
                    2 => 4.0 * (v.phase - 0.5).abs() - 1.0,
                    _ => {
                        // NES-style noise: new LFSR bit every period
                        if v.phase < f / RATE as f32 {
                            let b = (self.lfsr ^ (self.lfsr >> 1)) & 1;
                            self.lfsr = (self.lfsr >> 1) | (b << 14);
                        }
                        if self.lfsr & 1 == 1 { 1.0 } else { -1.0 }
                    }
                };
                *s += x * v.vol * (1.0 - k);
                v.t += 1;
            }
        }
        self.voices.retain(|v| v.t < v.len);
        for s in self.buf.iter_mut() {
            *s = s.clamp(-1.0, 1.0);
        }
        unsafe {
            SDL_PutAudioStreamData(self.stream, self.buf.as_ptr() as *const c_void, (n * 4) as i32);
        }
    }
}

/// QR of the phone upload page (upload.rs), rebuilt every 30 s (the address changes at another house); empty
/// without a network or without `qrencode`.
struct UploadQr(std::sync::Arc<std::sync::Mutex<Vec<Vec<bool>>>>);

impl UploadQr {
    fn start() -> UploadQr {
        let make = || upload::url().and_then(|u| qr_matrix(&u)).unwrap_or_default();
        let cell = std::sync::Arc::new(std::sync::Mutex::new(make()));
        let c2 = cell.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(30));
            *c2.lock().unwrap() = make();
        });
        UploadQr(cell)
    }
    fn get(&self) -> Vec<Vec<bool>> {
        self.0.lock().map(|m| m.clone()).unwrap_or_default()
    }
}

/// Text -> QR modules (true = dark) via `qrencode`; None if qrencode is missing.
fn qr_matrix(text: &str) -> Option<Vec<Vec<bool>>> {
    let out = std::process::Command::new("qrencode").args(["-t", "ASCII", "-m", "0", "-l", "M", text]).output().ok()?;
    let txt = String::from_utf8(out.stdout).ok()?;
    let m: Vec<Vec<bool>> = txt
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| l.as_bytes().chunks(2).map(|c| c[0] == b'#').collect())
        .collect();
    if m.len() < 21 { None } else { Some(m) }
}

thread_local! {
    static SIGNIN_QR: std::cell::RefCell<(String, Vec<Vec<bool>>)> = std::cell::RefCell::new((String::new(), vec![]));
}

/// QR for a Google device-flow code: google.com/device with the code filled in (cached per code).
fn signin_qr(code: &str) -> Vec<Vec<bool>> {
    SIGNIN_QR.with(|c| {
        let mut c = c.borrow_mut();
        if c.0 != code {
            *c = (code.to_string(), qr_matrix(&format!("https://www.google.com/device?user_code={}", code)).unwrap_or_default());
        }
        c.1.clone()
    })
}

/// A QR on a white quiet zone; returns its side in logical px (0 if empty).
fn draw_qr(g: &Gfx, m: &[Vec<bool>], cx: i32, y: i32, px: i32) -> i32 {
    if m.is_empty() {
        return 0;
    }
    let side = m.len() as i32 * px + 4 * px;
    let x0 = cx - side / 2;
    g.rect(x0, y, side, side, WHITE);
    for (r, row) in m.iter().enumerate() {
        for (c, &dark) in row.iter().enumerate() {
            if dark {
                g.rect(x0 + 2 * px + c as i32 * px, y + 2 * px + r as i32 * px, px, px, BLACK);
            }
        }
    }
    side
}

fn draw_upload_qr(g: &Gfx, app: &App) {
    let m = app.qr.get();
    if m.is_empty() {
        return;
    }
    let px = if m.len() <= 29 { 3 } else { 2 };
    let side = m.len() as i32 * px + 4 * px;
    let cx = LW - 8 - 63;
    let y0 = LH - 16 - side;
    draw_qr(g, &m, cx, y0, px);
    g.text("ADD PICTURES + SONGS", cx - 60 + 1, LH - 11, 1, BLACK);
    g.text("ADD PICTURES + SONGS", cx - 60, LH - 12, 1, WHITE);
}

// ---------------------------------------------------------------- settings

struct Settings {
    scheme: usize,
    sfx: bool,
    garbage: u8, // game option: clears throw garbage rows at the other wells (GARBAGE_LEVELS)
    win_by: WinBy, // versus win rule (any mode with 2+ wells); picked with Select in the lobby since 2026-12-23
    length: usize, // TIMED length (LENGTHS), picked with Select
    music: music::Pick, // 2026-12-23: your own tracks during rounds (Options > MUSIC: OFF, RANDOM or one track)
}

/// GARBAGE option levels (settings word, shown, garbage block colour): each throws more rows (game::GARBAGE_SEND).
const GARBAGE_LEVELS: [(&str, &str, Rgb); 4] = [
    ("off", "OFF", (120, 120, 120)),
    ("crap", "CRAP", (125, 112, 95)),
    ("shit", "SHIT", (110, 68, 32)),
    ("diarrhea", "DIARRHEA", (150, 112, 40)),
];

/// TIMED WIN option values: rule, settings word, shown.

/// Timed game lengths (Select in the lobby rolls through them): name, seconds.
const LENGTHS: [(&str, u64); 4] = [("BULLET", 60), ("BLITZ", 180), ("RAPID", 300), ("MARATHON", 1800)];

fn clock_text(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// (rule, settings.txt key, Options label, lobby/results text)
const WIN_BY: [(WinBy, &str, &str, &str); 3] = [
    (WinBy::Standing, "standing", "LAST STANDING", "LAST ONE STANDING WINS"),
    (WinBy::Points, "points", "POINTS", "MOST POINTS WINS"),
    (WinBy::Lines, "lines", "LINES", "MOST LINES WINS"),
];

fn win_by_index(w: WinBy) -> usize {
    WIN_BY.iter().position(|x| x.0 == w).unwrap_or(0)
}

/// Remembered Google players (2026-12-23): ~/.config/fourtris/google.tsv = sub, name, last used (unix), last player
/// number (1-4). Only the account id + name: no tokens are kept, the sign-in just names the profile.
#[derive(Clone)]
struct Account {
    sub: String,
    name: String,
    last: u64,
    num: u8,
}

fn accounts_path() -> Option<std::path::PathBuf> {
    Some(stats::config_dir()?.join("google.tsv"))
}

fn load_accounts() -> Vec<Account> {
    let t = accounts_path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    let mut v: Vec<Account> = t
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.len() >= 4 && !f[0].is_empty()).then(|| Account {
                sub: f[0].into(),
                name: f[1].into(),
                last: f[2].parse().unwrap_or(0),
                num: f[3].parse().unwrap_or(0),
            })
        })
        .collect();
    v.sort_by(|a, b| b.last.cmp(&a.last));
    v
}

fn save_accounts(v: &[Account]) {
    if let Some(p) = accounts_path() {
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        let body: String = v.iter().map(|a| format!("{}\t{}\t{}\t{}\n", a.sub, a.name.replace('\t', " "), a.last, a.num)).collect();
        let _ = std::fs::write(p, body);
    }
}

/// Player options per profile (2026-12-23): ~/.config/fourtris/players.tsv = key (g:<sub> or icon:<NAME>), icon,
/// colour name, auto-drop, grid, drop key, shadow (added 2026-12-23; older lines lack it = off). Saved the moment they change in the lobby, so they come back next time
/// (scores.tsv only has them after a finished round).
type Prefs = std::collections::BTreeMap<String, (String, String, bool, bool, u8, bool)>;

fn prefs_path() -> Option<std::path::PathBuf> {
    Some(stats::config_dir()?.join("players.tsv"))
}

fn load_prefs() -> Prefs {
    let t = prefs_path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    t.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.len() >= 6).then(|| (f[0].to_string(), (f[1].into(), f[2].into(), f[3] == "1", f[4] == "1", f[5].parse().unwrap_or(DROP_BOTH), f.get(6) == Some(&"1"))))
        })
        .collect()
}

fn save_prefs(p: &Prefs) {
    if let Some(path) = prefs_path() {
        let _ = std::fs::create_dir_all(path.parent().unwrap());
        let body: String = p
            .iter()
            .map(|(k, v)| format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\n", k, v.0, v.1, v.2 as u8, v.3 as u8, v.4, v.5 as u8))
            .collect();
        let _ = std::fs::write(path, body);
    }
}

fn settings_path() -> Option<std::path::PathBuf> {
    Some(stats::config_dir()?.join("settings.txt"))
}

impl Settings {
    fn load() -> Self {
        let mut s = Settings { scheme: 0, sfx: true, garbage: 0, win_by: WinBy::Standing, length: 1, music: music::Pick::Random };
        if let Some(t) = settings_path().and_then(|p| std::fs::read_to_string(p).ok()) {
            for line in t.lines() {
                match line.split_once('=') {
                    Some(("scheme", v)) => s.scheme = SCHEMES.iter().position(|x| x.name.eq_ignore_ascii_case(v.trim())).unwrap_or(0),
                    Some(("sfx", v)) => s.sfx = v.trim() != "off",
                    Some(("soundtrack", v)) if v.trim() == "off" => s.music = music::Pick::Off, // before 2026-12-23
                    Some(("music", v)) => s.music = music::Pick::parse(v),
                    Some(("length", v)) => s.length = v.trim().parse::<usize>().unwrap_or(1).min(LENGTHS.len() - 1),
                    // "on" = the old on/off option, now the first level
                    Some(("garbage", v)) => {
                        s.garbage = if v.trim() == "on" { 1 } else { GARBAGE_LEVELS.iter().position(|x| x.0 == v.trim()).unwrap_or(0) as u8 }
                    }
                    Some(("win", v)) => {
                        if let Some(x) = WIN_BY.iter().find(|x| x.1 == v.trim()) {
                            s.win_by = x.0;
                        }
                    }
                    _ => {}
                }
            }
        }
        s
    }
    fn save(&self) {
        if let Some(p) = settings_path() {
            let _ = std::fs::create_dir_all(p.parent().unwrap());
            let onoff = |b: bool| if b { "on" } else { "off" };
            let _ = std::fs::write(
                p,
                format!(
                    "scheme={}\nsfx={}\nmusic={}\nlength={}\ngarbage={}\nwin={}\n",
                    SCHEMES[self.scheme].name,
                    onoff(self.sfx),
                    self.music.word(),
                    self.length,
                    GARBAGE_LEVELS[(self.garbage as usize).min(3)].0,
                    WIN_BY[win_by_index(self.win_by)].1
                ),
            );
        }
    }
}

// ---------------------------------------------------------------- app state

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Title,
    Attract, // title left alone: arcade-style high score pages until someone presses a button
    Scores,
    Options,
    Colors,   // Options > MY COLORS
    Emoji,    // Options > EMOJI
    Pictures, // Options > PICTURES
    Lobby,
    Countdown,
    Play,
    Paused,
    Results,
    News, // WHAT'S NEW: release notes once after an update (notes.rs)
}

/// Lobby modes (Select cycles).
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Versus, // everyone has a 10-wide well
    Pairs,  // Tengen co-op: screens 1+2 and 3+4 share a 12-wide well
    Big,    // DEMOLITION DERBY: everyone shares one giant well, 6 columns per player
    Timed,  // everyone gets a well; the round lasts the length picked with Select, a top out wipes the well (-25%)
}

impl Mode {
    fn next(self) -> Mode {
        match self {
            Mode::Versus => Mode::Pairs,
            Mode::Pairs => Mode::Big,
            Mode::Big => Mode::Timed,
            Mode::Timed => Mode::Versus,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Mode::Versus => "VERSUS",
            Mode::Pairs => "CO-OP PAIRS",
            Mode::Big => "DEMOLITION DERBY",
            Mode::Timed => "TIMED",
        }
    }
    fn blurb(self) -> &'static str {
        match self {
            Mode::Versus => "EVERYONE GETS A WELL",
            Mode::Pairs => "PAIRS SHARE A WIDE WELL: SCREENS 1+2 AND 3+4",
            Mode::Big => "EVERYONE SHARES ONE GIANT WELL",
            Mode::Timed => "EVERYONE GETS A WELL, AGAINST THE CLOCK",
        }
    }
    /// can garbage fly (more than one well possible)?
    fn has_garbage(self) -> bool {
        matches!(self, Mode::Versus | Mode::Pairs | Mode::Timed)
    }
}

struct Seat {
    ctrl: usize,
    slot: u8,
    color: u8,
    ready: bool,
    num: u8,
    crowns: u32,
    opts: PlayerOpts,
    menu: Option<usize>, // per-player options panel open (cursor row)
    pick: Option<usize>, // ICON/GOOGLE dropdown open on the menu row (cursor in its list)
    icon: Option<usize>, // 16-bit icon (art::ICONS) shown instead of "P1"; also the local profile
    google: Google,
}

/// Google sign-in (device flow through the fourtris-google helper): the player types a code at google.com/device.
enum Google {
    Off,
    Starting(std::process::Child),
    Code { user: String, device: String, interval: u64, next: u64, until: u64, child: Option<std::process::Child> },
    In { sub: String, name: String },
    Failed(String, u64),
}

impl Google {
    fn busy(&self) -> bool {
        matches!(self, Google::Starting(_) | Google::Code { .. })
    }
}

/// An entry in the ICON / GOOGLE dropdown (2026-12-23: lists are A-Z, replacing Left/Right cycling).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Pick {
    None,
    Icon(usize),
    Account(usize), // index into App::accounts
    NewSignIn,
    SignOut,
}

/// Rows the dropdown shows at once (it scrolls).
const PICK_ROWS: usize = 7;

/// Options panel rows: ICON, GOOGLE, then PLAYER_OPTS, then DONE.
const PANEL_FIXED: usize = 2;

/// The player's profile (key, display name): signed in with Google, else their icon, else none (not tracked).
fn seat_profile(s: &Seat) -> Option<(String, String)> {
    match &s.google {
        Google::In { sub, name } => Some((format!("g:{}", sub), name.clone())),
        _ => s.icon.map(|i| (format!("icon:{}", icon_name(i)), icon_name(i).to_string())),
    }
}

/// What to call a player on screen: Google name, icon name, or P1..P4.
fn seat_label(s: &Seat) -> String {
    seat_profile(s).map(|p| p.1).unwrap_or_else(|| format!("P{}", s.num))
}

fn google_conf() -> Option<std::path::PathBuf> {
    stats::path().map(|p| p.with_file_name("google-oauth.json"))
}

/// The sign-in helper, if a Google client is configured.
fn google_helper() -> Option<String> {
    if hub::conf().is_some() {
        return Some("hub".to_string()); // Fourtris Hub does the sign-in (hub.rs)
    }
    google_conf().filter(|p| p.exists())?;
    let h = std::env::var("FOURTRIS_GOOGLE").ok().filter(|p| !p.is_empty()).or_else(|| {
        let exe = std::env::current_exe().ok()?;
        let p = exe.parent()?.join("fourtris-google");
        p.exists().then(|| p.to_string_lossy().into_owned())
    })?;
    Some(h)
}

fn spawn_helper(args: &[&str]) -> Option<std::process::Child> {
    if hub::conf().is_some() {
        return hub::google(args);
    }
    std::process::Command::new(google_helper()?)
        .args(args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()
}

/// A finished helper's key=value output; None while it is still running.
fn helper_done(c: &mut std::process::Child) -> Option<Vec<(String, String)>> {
    use std::io::Read;
    match c.try_wait() {
        Ok(None) => None,
        _ => {
            let mut out = String::new();
            if let Some(o) = c.stdout.as_mut() {
                let _ = o.read_to_string(&mut out);
            }
            Some(out.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect())
        }
    }
}

fn kv<'a>(v: &'a [(String, String)], k: &str) -> Option<&'a str> {
    v.iter().find(|x| x.0 == k).map(|x| x.1.as_str())
}

/// Colour choice by name: this scheme's names and the extras first, then another scheme's name at the same index.
fn choice_by_name(sc: &Scheme, name: &str) -> Option<usize> {
    (0..art::choices()).find(|&i| choice(sc, i).0 == name).or_else(|| SCHEMES.iter().find_map(|x| x.blocks.iter().position(|b| b.0 == name)))
}

/// Per-player options (lobby: Start opens the panel). Add a field + a row in PLAYER_OPTS to add one.
#[derive(Clone, Copy)]
struct PlayerOpts {
    auto_drop: bool,
    grid: bool,   // dotted vertical column lines in this player's well
    drop_key: u8, // (below)
    kid: bool,    // KID MODE: pieces fall at half speed (not saved; per session)
    shadow: bool, // outline where the falling piece will land // auto-drop key: DROP_UP, DROP_TRIGGER (either trigger, harder = faster) or DROP_BOTH
}

const DROP_UP: u8 = 0;
const DROP_TRIGGER: u8 = 1;
const DROP_BOTH: u8 = 2;

impl Default for PlayerOpts {
    fn default() -> Self {
        PlayerOpts { auto_drop: false, grid: false, drop_key: DROP_BOTH, shadow: false, kid: false }
    }
}

/// Per-player options: (panel name, values, lobby-card tag per value ("" = no tag)).
const PLAYER_OPTS: [(&str, &[&str], &[&str]); 5] = [
    ("AUTO-DROP", &["OFF", "ON"], &["", "AUTO-DROP"]),
    ("GRID", &["OFF", "ON"], &["", "GRID"]),
    ("DROP KEY", &["UP", "TRIGGER", "BOTH"], &["UP", "TRIG", ""]),
    ("SHADOW", &["OFF", "ON"], &["", "SHADOW"]),
    ("KID MODE", &["OFF", "ON"], &["", "KID"]),
];

impl PlayerOpts {
    /// Value index of option i.
    fn get(&self, i: usize) -> usize {
        match i {
            0 => self.auto_drop as usize,
            1 => self.grid as usize,
            2 => self.drop_key as usize,
            3 => self.shadow as usize,
            4 => self.kid as usize,
            _ => 0,
        }
    }
    /// Next (dir 1) or previous (dir -1) value of option i.
    fn cycle(&mut self, i: usize, dir: i32) {
        let n = PLAYER_OPTS[i].1.len() as i32;
        let v = (self.get(i) as i32 + dir).rem_euclid(n);
        match i {
            0 => self.auto_drop = v == 1,
            1 => self.grid = v == 1,
            2 => self.drop_key = v as u8,
            3 => self.shadow = v == 1,
            4 => self.kid = v == 1,
            _ => {}
        }
    }
}

/// One well on screen: where it is and who plays in it.
struct Unit {
    x0: i32,
    width: i32,
    cell: i32,
}

struct App {
    pauser: usize, // controller that paused (the pause box names its buttons)
    screen: Screen,
    t: u32, // frames on this screen
    menu: usize,
    opt: usize,
    page: usize,   // LEADERBOARD page (attract_pages index)
    page_t: u32,   // frames on that page
    settings: Settings,
    ctrls: Vec<Ctrl>,
    seats: Vec<Seat>,
    mode: Mode,
    m: Option<Match>,
    seat_of: Vec<usize>, // player index -> seat index
    units: Vec<Unit>,
    rounds: u32,
    winner: Option<usize>, // well index
    toast: Vec<u16>, // per player: frames left of the "AUTO-DROP ON/OFF" note
    flash: Vec<u16>, // per well: a four flashes that well's frame (only that well)
    quit: bool,
    mixer: Mixer,
    music: Option<music::Music>,
    qr: UploadQr,
    ex: extras::Ex,
    evs: Vec<(usize, Ev)>,
    seed: u64,
    start_t: u32,
    clock: u64,                   // frames since start (never reset)
    stats: Vec<stats::Profile>,   // from scores.tsv
    accounts: Vec<Account>,       // remembered Google players, newest first
    prefs: Prefs,                 // saved player options per profile
    session_start: u64,           // unix time this run began (session crowns)
    new_best: Vec<bool>,          // per player, last round
    lost: Option<usize>,          // a seated controller that switched off during a round: pause for it
}

impl App {
    fn scheme(&self) -> &'static Scheme {
        &SCHEMES[self.settings.scheme]
    }

    /// How this round is won: the WIN BY option; timed games by the TIMED WIN option (score or lines).
    fn win_rule(&self) -> WinBy {
        match self.mode {
            Mode::Timed => WinBy::Points, // most points (TIMED WIN option removed 2027-01-01)
            _ => self.settings.win_by,
        }
    }

    /// LEADERBOARD + attract pages (2027-01-01): Google-signed-in players only (the same people in every house via
    /// the hub), best points first (best of the normal and timed modes).
    fn board(&self) -> Vec<&stats::Profile> {
        let mut v: Vec<&stats::Profile> = self.stats.iter().filter(|p| p.key.starts_with("g:")).collect();
        v.sort_by(|a, b| b.best.max(b.best_timed).cmp(&a.best.max(a.best_timed)).then(b.last.cmp(&a.last)));
        v
    }
    fn board_owned(&self) -> Vec<stats::Profile> {
        self.board().into_iter().cloned().collect()
    }

    /// Which numbers the score panels and results show (see `Show`).
    fn show(&self) -> Show {
        match self.m.as_ref() {
            Some(m) if m.wells.len() > 1 => match self.win_rule() {
                WinBy::Standing => Show::Drops,
                WinBy::Points => Show::Points,
                WinBy::Lines => Show::Lines,
            },
            _ => Show::Both,
        }
    }

    /// The mode as saved with each round ("VERSUS", "TIMED BLITZ", ...): best scores are kept per mode.
    fn mode_key(&self) -> String {
        if self.mode == Mode::Timed {
            format!("TIMED {}", LENGTHS[self.length()].0)
        } else {
            self.mode.name().to_string()
        }
    }

    /// Timed game length (index into LENGTHS), picked with Select.
    fn length(&self) -> usize {
        self.settings.length.min(LENGTHS.len() - 1)
    }

    /// Select in the lobby (2026-12-23): VERSUS and CO-OP PAIRS once per WIN BY rule, DEMOLITION DERBY, then TIMED
    /// once per length, then round again. Remembered in settings.
    fn cycle_mode(&mut self) {
        let st = &mut self.settings;
        match self.mode {
            Mode::Versus | Mode::Pairs if win_by_index(st.win_by) + 1 < WIN_BY.len() => st.win_by = WIN_BY[win_by_index(st.win_by) + 1].0,
            Mode::Versus | Mode::Pairs => {
                st.win_by = WinBy::Standing;
                self.mode = self.mode.next();
            }
            Mode::Big => {
                st.length = 0;
                self.mode = Mode::Timed;
            }
            Mode::Timed if st.length + 1 < LENGTHS.len() => st.length += 1,
            Mode::Timed => {
                st.win_by = WinBy::Standing;
                self.mode = Mode::Versus;
            }
        }
        st.save();
    }

    fn go(&mut self, s: Screen) {
        self.screen = s;
        self.t = 0;
        let on = s == Screen::Play && self.settings.music != music::Pick::Off;
        if let Some(m) = self.music.as_mut() {
            m.set(on);
        }
        if matches!(s, Screen::Options | Screen::Title | Screen::Lobby) && self.uploads_pending() {
            self.reload_custom();
        }
    }

    fn any_pressed(&self, bits: u16) -> Option<usize> {
        self.ctrls.iter().position(|c| c.pressed & bits != 0)
    }

    /// Next free icon (or none) for a seat; a local player picking an icon gets that profile's colour and options.
    /// Save each tracked player's icon/colour/options when they changed (lobby; cheap compare every frame).
    fn sync_prefs(&mut self) {
        let sc = &SCHEMES[self.settings.scheme];
        let mut changed = false;
        for seat in &self.seats {
            if seat.google.busy() {
                continue;
            }
            let Some((key, _)) = seat_profile(seat) else { continue };
            let v = (
                seat.icon.map_or(String::new(), |i| icon_name(i).to_string()),
                choice(sc, seat.color as usize).0.to_string(),
                seat.opts.auto_drop,
                seat.opts.grid,
                seat.opts.drop_key,
                seat.opts.shadow,
            );
            if self.prefs.get(&key) != Some(&v) {
                self.prefs.insert(key, v);
                changed = true;
            }
        }
        if changed {
            save_prefs(&self.prefs);
        }
    }

    /// This seat's Google account becomes the newest and "last used as player N".
    fn remember_account(&mut self, si: usize) {
        let Google::In { sub, name } = &self.seats[si].google else { return };
        let (sub, name, num) = (sub.clone(), name.clone(), self.seats[si].num);
        self.accounts.retain(|a| a.sub != sub);
        for a in self.accounts.iter_mut().filter(|a| a.num == num) {
            a.num = 0; // one default per player number
        }
        self.accounts.insert(0, Account { sub, name, last: stats::now(), num });
        save_accounts(&self.accounts);
    }

    fn account_in_use(&self, sub: &str, except: usize) -> bool {
        self.seats.iter().enumerate().any(|(j, s)| j != except && matches!(&s.google, Google::In { sub: x, .. } if x == sub))
    }

    /// GOOGLE dropdown: SIGN IN (a new sign-in), remembered accounts not used by another player (A-Z), and SIGN OUT
    /// when signed in.
    fn account_choices(&self, si: usize) -> Vec<Pick> {
        let mut v: Vec<usize> = (0..self.accounts.len()).filter(|&i| !self.account_in_use(&self.accounts[i].sub, si)).collect();
        v.sort_by_key(|&i| self.accounts[i].name.to_uppercase());
        let mut out = vec![];
        if google_helper().is_some() {
            out.push(Pick::NewSignIn);
        }
        out.extend(v.into_iter().map(Pick::Account));
        if matches!(self.seats[si].google, Google::In { .. }) || out.is_empty() {
            out.push(Pick::SignOut);
        }
        out
    }

    /// ICON dropdown: NONE, then every icon no other player has (A-Z).
    fn icon_choices(&self, si: usize) -> Vec<Pick> {
        let mut v: Vec<usize> = (0..icon_count())
            .filter(|&i| (icon_on(i) || self.seats[si].icon == Some(i)) && !self.seats.iter().enumerate().any(|(j, s)| j != si && s.icon == Some(i)))
            .collect();
        v.sort_by_key(|&i| icon_name(i));
        let mut out = vec![Pick::None];
        out.extend(v.into_iter().map(Pick::Icon));
        out
    }

    fn choices(&self, si: usize, row: usize) -> Vec<Pick> {
        if row == 0 { self.icon_choices(si) } else { self.account_choices(si) }
    }

    fn pick_label(&self, p: Pick) -> String {
        match p {
            Pick::SignOut => "SIGN OUT".into(),
            Pick::None => "NONE".into(),
            Pick::Icon(i) => icon_name(i).chars().take(19).collect(),
            Pick::Account(i) => self.accounts[i].name.to_uppercase().chars().take(14).collect(),
            Pick::NewSignIn => "SIGN IN".into(),
        }
    }

    /// Where the dropdown opens: on the current value.
    fn pick_current(&self, si: usize, row: usize, list: &[Pick]) -> usize {
        let s = &self.seats[si];
        let cur = if row == 0 {
            s.icon.map_or(Pick::None, Pick::Icon)
        } else {
            match &s.google {
                Google::In { sub, .. } => self.accounts.iter().position(|a| &a.sub == sub).map_or(Pick::None, Pick::Account),
                _ => Pick::NewSignIn,
            }
        };
        list.iter().position(|p| *p == cur).unwrap_or(0)
    }

    fn apply_pick(&mut self, si: usize, p: Pick) {
        match p {
            Pick::None if self.seats[si].menu == Some(0) => {
                self.seats[si].icon = None;
                if !matches!(self.seats[si].google, Google::In { .. }) {
                    self.apply_profile(si);
                }
            }
            Pick::None | Pick::SignOut => self.seats[si].google = Google::Off,
            Pick::Icon(i) => {
                self.seats[si].icon = Some(i);
                if !matches!(self.seats[si].google, Google::In { .. }) {
                    self.apply_profile(si);
                }
            }
            Pick::Account(i) => {
                let a = &self.accounts[i];
                self.seats[si].google = Google::In { sub: a.sub.clone(), name: a.name.clone() };
                self.remember_account(si);
                self.apply_profile(si);
            }
            Pick::NewSignIn => {
                if let Some(c) = spawn_helper(&["start"]) {
                    self.seats[si].google = Google::Starting(c);
                    self.seats[si].menu = None;
                }
            }
        }
    }

    /// Bring back a profile's last colour, options and (for Google players) icon, where they are free.
    fn apply_profile(&mut self, si: usize) {
        let Some((key, _)) = seat_profile(&self.seats[si]) else { return };
        let saved = self.prefs.get(&key).cloned();
        let Some(p) = self.stats.iter().find(|p| p.key == key).cloned().map(|mut p| {
            if let Some(v) = &saved {
                (p.icon, p.color, p.auto_drop, p.grid, p.drop_key, p.shadow) = (v.0.clone(), v.1.clone(), v.2, v.3, v.4, v.5);
            }
            p
        }).or_else(|| saved.clone().map(|v| stats::Profile { icon: v.0, color: v.1, auto_drop: v.2, grid: v.3, drop_key: v.4, shadow: v.5, ..Default::default() })) else { return };
        if self.seats[si].icon.is_none() || matches!(self.seats[si].google, Google::In { .. }) && saved.is_some() {
            if let Some(i) = icon_index(&p.icon) {
                if !self.seats.iter().any(|s| s.icon == Some(i)) {
                    self.seats[si].icon = Some(i);
                }
            }
        }
        if let Some(c) = choice_by_name(self.scheme(), &p.color) {
            if !self.seats.iter().enumerate().any(|(j, s)| j != si && s.color as usize == c) {
                self.seats[si].color = c as u8;
            }
        }
        self.seats[si].opts.auto_drop = p.auto_drop;
        self.seats[si].opts.grid = p.grid;
        self.seats[si].opts.drop_key = p.drop_key.min(DROP_BOTH);
        self.seats[si].opts.shadow = p.shadow;
    }

    /// Advance every seat's Google sign-in (helper processes run in the background; nothing here blocks).
    fn tick_google(&mut self) {
        let clock = self.clock;
        for si in 0..self.seats.len() {
            let g = std::mem::replace(&mut self.seats[si].google, Google::Off);
            let mut signed_in = false;
            self.seats[si].google = match g {
                Google::Starting(mut c) => match helper_done(&mut c) {
                    None => Google::Starting(c),
                    Some(v) => match (kv(&v, "user_code"), kv(&v, "device_code")) {
                        (Some(u), Some(d)) => {
                            let interval = kv(&v, "interval").and_then(|x| x.parse().ok()).unwrap_or(5u64).max(1);
                            let exp = kv(&v, "expires_in").and_then(|x| x.parse().ok()).unwrap_or(900u64);
                            Google::Code {
                                user: u.to_string(),
                                device: d.to_string(),
                                interval,
                                next: clock + interval * 60,
                                until: clock + exp * 60,
                                child: None,
                            }
                        }
                        _ => Google::Failed(kv(&v, "error").unwrap_or("NO CONNECTION").to_string(), clock + 240),
                    },
                },
                Google::Code { user, device, mut interval, next, until, child } => {
                    if clock > until {
                        Google::Failed("CODE EXPIRED".into(), clock + 240)
                    } else if let Some(mut c) = child {
                        match helper_done(&mut c) {
                            None => Google::Code { user, device, interval, next, until, child: Some(c) },
                            Some(v) => match kv(&v, "status") {
                                Some("ok") => {
                                    signed_in = true;
                                    Google::In {
                                        sub: kv(&v, "sub").unwrap_or("").to_string(),
                                        name: kv(&v, "name").unwrap_or("PLAYER").to_string(),
                                    }
                                }
                                Some("pending") | Some("slow_down") | None => {
                                    if kv(&v, "status") == Some("slow_down") {
                                        interval += 5;
                                    }
                                    Google::Code { user, device, interval, next: clock + interval * 60, until, child: None }
                                }
                                _ => Google::Failed(kv(&v, "error").unwrap_or("SIGN-IN FAILED").to_string(), clock + 240),
                            },
                        }
                    } else if clock >= next {
                        let c = spawn_helper(&["poll", &device]);
                        Google::Code { user, device, interval, next, until, child: c }
                    } else {
                        Google::Code { user, device, interval, next, until, child: None }
                    }
                }
                Google::Failed(m, until) if clock < until => Google::Failed(m, until),
                Google::Failed(..) => Google::Off,
                other => other,
            };
            if signed_in {
                self.mixer.ui(5);
                self.remember_account(si);
                self.apply_profile(si);
            }
        }
    }

    /// A round just ended: one history line per tracked player (icon or Google), then reload the profiles.
    fn record_round(&mut self, win: Option<usize>) {
        let Some(m) = self.m.as_ref() else { return };
        let mut rows = vec![];
        self.new_best = vec![false; m.players.len()];
        let sc = &SCHEMES[self.settings.scheme];
        let mode = self.mode_key();
        for (pi, p) in m.players.iter().enumerate() {
            let seat = &self.seats[self.seat_of[pi]];
            let Some((key, name)) = seat_profile(seat) else { continue };
            let well = &m.wells[p.well];
            // NEW BEST! against the best in this same mode (timed games score only clears, so mixing them misleads)
            let old = self.stats.iter().find(|x| x.key == key).map_or(0, |x| x.best_in(&mode));
            self.new_best[pi] = p.score > old && p.score > 0;
            rows.push(stats::Row {
                time: stats::now(),
                key,
                name,
                icon: seat.icon.map_or(String::new(), |i| icon_name(i).to_string()),
                score: p.score,
                lines: p.lines,
                level: well.level(),
                frames: if well.over { well.over_at } else { m.frame },
                mode: mode.clone(),
                won: win == Some(p.well),
                color: choice(sc, seat.color as usize).0.to_string(),
                auto_drop: seat.opts.auto_drop,
                grid: seat.opts.grid,
                drop_key: seat.opts.drop_key,
                shadow: seat.opts.shadow,
                players: m.players.len().min(255) as u8,
            });
        }
        if !rows.is_empty() {
            stats::append(&rows);
            self.stats = stats::load(self.session_start);
            hub::sync();
        }
    }

    fn seat_of_ctrl(&self, ci: usize) -> Option<usize> {
        self.seats.iter().position(|s| s.ctrl == ci)
    }

    fn free_color(&self, from: u8, dir: i8, me: Option<usize>) -> u8 {
        let n = art::choices() as i8;
        let mut c = from as i8;
        for _ in 0..n {
            c = (c + dir).rem_euclid(n);
            if !self.seats.iter().enumerate().any(|(i, s)| Some(i) != me && s.color as i8 == c) {
                return c as u8;
            }
        }
        from
    }

    fn update(&mut self) {
        if hub::take_dirty() {
            self.stats = stats::load(self.session_start); // pooled rounds from other houses arrived
        }
        self.t += 1;
        self.clock += 1;
        self.tick_google();
        for f in self.flash.iter_mut().chain(self.toast.iter_mut()) {
            *f = f.saturating_sub(1);
        }
        // Select + Start anywhere: quit to the TV menu
        if let Some(c) = self.ctrls.iter().find(|c| c.held() & B_SELECT != 0 && c.pressed & B_START != 0) {
            quit_log(&format!("Select+Start on {:?} (connected {} ms)", c.src, c.born.elapsed().as_millis()));
            self.quit = true;
            return;
        }
        match self.screen {
            Screen::Title => {
                if self.t >= ATTRACT_AFTER && self.ctrls.iter().all(|c| c.held() == 0) {
                    self.stats = stats::load(self.session_start);
                    if !attract_pages(&self.board_owned()).is_empty() {
                        self.go(Screen::Attract);
                        return;
                    }
                }
                self.update_title()
            }
            Screen::Attract => {
                // any button = back to the title (the press is used up, so it doesn't pick a menu item too)
                let pages = ATTRACT_PAGE * attract_pages(&self.board_owned()).len() as u32;
                if self.ctrls.iter().any(|c| c.pressed != 0) || self.t >= pages {
                    self.go(Screen::Title);
                }
            }
            Screen::Scores => {
                // same pages as attract mode: turn by themselves every ATTRACT_PAGE frames, or Left/Right
                let n = attract_pages(&self.board_owned()).len().max(1);
                self.page_t += 1;
                if self.page_t >= ATTRACT_PAGE {
                    self.page = (self.page + 1) % n;
                    self.page_t = 0;
                }
                if self.any_pressed(B_RIGHT).is_some() {
                    self.page = (self.page + 1) % n;
                    self.page_t = 60; // rows already shown
                    self.mixer.ui(0);
                }
                if self.any_pressed(B_LEFT).is_some() {
                    self.page = (self.page + n - 1) % n;
                    self.page_t = 60;
                    self.mixer.ui(0);
                }
                if self.any_pressed(B_B | B_A | B_START).is_some() {
                    self.mixer.ui(2);
                    self.go(Screen::Title);
                }
            }
            Screen::News => {
                if self.t > 30 && self.any_pressed(B_A | B_B | B_START).is_some() {
                    notes::mark_seen();
                    self.mixer.ui(1);
                    self.go(Screen::Title);
                }
            }
            Screen::Options => self.update_options(),
            Screen::Colors => self.update_colors(),
            Screen::Emoji => self.update_emoji(),
            Screen::Pictures => self.update_pictures(),
            Screen::Lobby => {
                self.update_lobby();
                self.sync_prefs();
            }
            Screen::Countdown => {
                if self.t % 50 == 1 && self.t < 150 {
                    self.mixer.ui(3);
                }
                if self.t >= 150 {
                    self.mixer.ui(4);
                    self.go(Screen::Play);
                }
            }
            Screen::Play => self.update_play(),
            Screen::Paused => {
                if self.any_pressed(B_START | B_A).is_some() {
                    self.mixer.ui(1);
                    self.go(Screen::Play);
                } else if self.any_pressed(B_SELECT).is_some() {
                    self.mixer.ui(2);
                    self.to_lobby();
                }
            }
            Screen::Results => {
                if self.t > 30 {
                    if self.any_pressed(B_START | B_A).is_some() {
                        self.mixer.ui(1);
                        self.start_match();
                    } else if self.any_pressed(B_B).is_some() {
                        self.mixer.ui(2);
                        self.to_lobby();
                    }
                }
            }
        }
    }

    fn update_title(&mut self) {
        const ITEMS: usize = 4;
        if self.any_pressed(B_UP).is_some() {
            self.menu = (self.menu + ITEMS - 1) % ITEMS;
            self.mixer.ui(0);
        }
        if self.any_pressed(B_DOWN | B_SELECT).is_some() {
            self.menu = (self.menu + 1) % ITEMS;
            self.mixer.ui(0);
        }
        if self.any_pressed(B_A | B_START).is_some() {
            self.mixer.ui(1);
            match self.menu {
                0 => {
                    // whoever pressed joins straight away
                    let ci = self.any_pressed(B_A | B_START).unwrap();
                    self.go(Screen::Lobby);
                    self.join(ci);
                }
                1 => {
                    self.stats = stats::load(self.session_start);
                    self.opt = 0;
                    self.page = 0;
                    self.page_t = 0;
                    self.go(Screen::Scores);
                }
                2 => {
                    self.opt = 0;
                    self.go(Screen::Options);
                }
                _ => self.quit = true,
            }
        }
    }

    fn update_options(&mut self) {
        // rows: THEME, SOUND FX, MUSIC, GARBAGE, MY COLORS, EMOJI, PICTURES, BACK (win rule: lobby Select; TIMED WIN removed 2027-01-01)
        const ITEMS: usize = 8;
        if self.update_music_pick() {
            return;
        }
        if self.any_pressed(B_UP).is_some() {
            self.opt = (self.opt + ITEMS - 1) % ITEMS;
            self.mixer.ui(0);
        }
        if self.any_pressed(B_DOWN).is_some() {
            self.opt = (self.opt + 1) % ITEMS;
            self.mixer.ui(0);
        }
        let a = self.any_pressed(B_A).is_some();
        match self.opt {
            2 if a || self.any_pressed(B_LEFT | B_RIGHT).is_some() => return self.open_music_pick(),
            4 | 5 | 6 if a => {
                self.mixer.ui(1);
                self.reload_custom();
                self.go([Screen::Colors, Screen::Emoji, Screen::Pictures][self.opt - 4]);
                return;
            }
            _ => {}
        }
        let lr = if self.any_pressed(B_LEFT).is_some() {
            -1
        } else if self.any_pressed(B_RIGHT | B_A).is_some() {
            1
        } else {
            0
        };
        if lr != 0 && self.opt < 4 {
            match self.opt {
                0 => {
                    let n = SCHEMES.len() as i32;
                    self.settings.scheme = (self.settings.scheme as i32 + lr).rem_euclid(n) as usize;
                }
                1 => {
                    self.settings.sfx = !self.settings.sfx;
                    self.mixer.on = self.settings.sfx;
                }
                3 => self.settings.garbage = (self.settings.garbage as i32 + lr).rem_euclid(GARBAGE_LEVELS.len() as i32) as u8,
                _ => {}
            }
            self.settings.save();
            self.mixer.ui(0);
        }
        if self.any_pressed(B_B).is_some() || (self.opt == ITEMS - 1 && self.any_pressed(B_A | B_START).is_some()) {
            self.mixer.ui(2);
            self.go(Screen::Title);
        }
    }

    fn join(&mut self, ci: usize) {
        if self.seat_of_ctrl(ci).is_some() || self.seats.len() >= 4 {
            return;
        }
        let slot = (0..4u8).find(|s| !self.seats.iter().any(|x| x.slot == *s)).unwrap();
        let num = (1..=4u8).find(|n| !self.seats.iter().any(|x| x.num == *n)).unwrap();
        let color = if self.seats.iter().any(|s| s.color == slot) { self.free_color(slot, 1, None) } else { slot };
        // the standard keyboard drops with Space, which needs AUTO-DROP: on by default there
        let opts = PlayerOpts { auto_drop: self.ctrls[ci].kind == Kind::Key1, ..PlayerOpts::default() };
        self.seats.push(Seat { ctrl: ci, slot, color, ready: false, num, crowns: 0, opts, menu: None, pick: None, icon: None, google: Google::Off });
        // the Google player last used as this player number signs in by itself (Options > GOOGLE changes it)
        let si = self.seats.len() - 1;
        if let Some(a) = self.accounts.iter().find(|a| a.num == num && !self.account_in_use(&a.sub, si)).cloned() {
            self.seats[si].google = Google::In { sub: a.sub, name: a.name };
            self.apply_profile(si);
        }
        self.mixer.ui(5);
    }

    fn update_lobby(&mut self) {
        if self.any_pressed(B_SELECT).is_some() {
            self.cycle_mode();
            self.mixer.ui(0);
        }
        for ci in 0..self.ctrls.len() {
            let p = self.ctrls[ci].pressed;
            if p == 0 {
                continue;
            }
            match self.seat_of_ctrl(ci) {
                None => {
                    if p & (B_A | B_START) != 0 {
                        self.join(ci);
                    } else if p & B_B != 0 && self.seats.is_empty() && self.t > 10 {
                        self.mixer.ui(2);
                        self.go(Screen::Title);
                        return;
                    }
                }
                Some(si) => {
                    if self.seats[si].google.busy() {
                        // signing in: only B (cancel) does anything
                        if p & B_B != 0 {
                            if let Google::Starting(c) | Google::Code { child: Some(c), .. } = &mut self.seats[si].google {
                                let _ = c.kill();
                            }
                            self.seats[si].google = Google::Off;
                            self.mixer.ui(2);
                        }
                        continue;
                    }
                    if let (Some(row), Some(cur)) = (self.seats[si].menu, self.seats[si].pick) {
                        // dropdown: Up/Down move (Left/Right a page), A picks, B/Start closes it
                        let list = self.choices(si, row);
                        let n = list.len().max(1);
                        let cur = cur.min(n - 1);
                        if p & B_UP != 0 {
                            self.seats[si].pick = Some((cur + n - 1) % n);
                            self.mixer.ui(0);
                        } else if p & B_DOWN != 0 {
                            self.seats[si].pick = Some((cur + 1) % n);
                            self.mixer.ui(0);
                        } else if p & B_LEFT != 0 {
                            self.seats[si].pick = Some(cur.saturating_sub(PICK_ROWS));
                            self.mixer.ui(0);
                        } else if p & B_RIGHT != 0 {
                            self.seats[si].pick = Some((cur + PICK_ROWS).min(n - 1));
                            self.mixer.ui(0);
                        } else if p & (B_LB | B_RB) != 0 {
                            // next / previous first letter (the icon list has thousands of emoji)
                            let first = |i: usize| self.pick_label(list[i]).chars().next().unwrap_or(' ');
                            let c0 = first(cur);
                            let next = if p & B_RB != 0 {
                                (cur + 1..n).find(|&i| first(i) != c0)
                            } else {
                                let c1 = (0..cur).rev().find(|&i| first(i) != c0).map(first);
                                c1.and_then(|c| (0..cur).find(|&i| first(i) == c))
                            };
                            if let Some(i) = next {
                                self.seats[si].pick = Some(i);
                                self.mixer.ui(0);
                            }
                        } else if p & B_A != 0 {
                            self.seats[si].pick = None;
                            if let Some(&choice) = list.get(cur) {
                                self.apply_pick(si, choice);
                            }
                            self.mixer.ui(1);
                        } else if p & (B_B | B_START) != 0 {
                            self.seats[si].pick = None;
                            self.mixer.ui(2);
                        }
                        continue;
                    }
                    if let Some(row) = self.seats[si].menu {
                        // options panel: Up/Down pick a row, Left/Right/A change it, A on DONE or B/Start closes
                        let rows = PANEL_FIXED + PLAYER_OPTS.len() + 1;
                        if p & B_UP != 0 {
                            self.seats[si].menu = Some((row + rows - 1) % rows);
                            self.mixer.ui(0);
                        } else if p & B_DOWN != 0 {
                            self.seats[si].menu = Some((row + 1) % rows);
                            self.mixer.ui(0);
                        } else if row < PANEL_FIXED && p & (B_LEFT | B_RIGHT | B_A) != 0 {
                            // ICON / GOOGLE: open the A-Z dropdown on the current value
                            let list = self.choices(si, row);
                            self.seats[si].pick = Some(self.pick_current(si, row, &list));
                            self.mixer.ui(1);
                        } else if (PANEL_FIXED..PANEL_FIXED + PLAYER_OPTS.len()).contains(&row) && p & (B_LEFT | B_RIGHT | B_A) != 0 {
                            self.seats[si].opts.cycle(row - PANEL_FIXED, if p & B_LEFT != 0 { -1 } else { 1 });
                            self.mixer.ui(0);
                        } else if p & (B_B | B_START) != 0 || (row == rows - 1 && p & B_A != 0) {
                            self.seats[si].menu = None;
                            self.mixer.ui(2);
                        }
                        continue;
                    }
                    if p & B_Y != 0 {
                        self.seats[si].color = self.free_color(self.seats[si].color, 1, Some(si));
                        self.mixer.ui(0);
                    }
                    if p & B_X != 0 {
                        self.seats[si].opts.auto_drop = !self.seats[si].opts.auto_drop;
                        self.mixer.ui(if self.seats[si].opts.auto_drop { 1 } else { 2 });
                    }
                    if self.seats[si].ready {
                        if p & B_B != 0 {
                            self.seats[si].ready = false;
                            self.mixer.ui(2);
                        }
                        continue;
                    }
                    if p & (B_LEFT | B_RIGHT) != 0 {
                        // move to the next free screen position left/right
                        let dir: i32 = if p & B_LEFT != 0 { -1 } else { 1 };
                        let mut s = self.seats[si].slot as i32;
                        loop {
                            s += dir;
                            if !(0..4).contains(&s) {
                                break;
                            }
                            if !self.seats.iter().any(|x| x.slot as i32 == s) {
                                self.seats[si].slot = s as u8;
                                self.mixer.ui(0);
                                break;
                            }
                        }
                    }
                    if p & (B_UP | B_DOWN) != 0 {
                        let dir = if p & B_UP != 0 { -1 } else { 1 };
                        self.seats[si].color = self.free_color(self.seats[si].color, dir, Some(si));
                        self.mixer.ui(0);
                    }
                    if p & B_START != 0 {
                        self.seats[si].menu = Some(0);
                        self.mixer.ui(1);
                    } else if p & B_A != 0 {
                        self.seats[si].ready = true;
                        self.mixer.ui(5);
                    } else if p & B_B != 0 {
                        self.seats.remove(si);
                        self.mixer.ui(2);
                    }
                }
            }
        }
        // everyone ready: start after a one-second grace, so a friend can still press A to join
        let ctrls = &self.ctrls;
        if !self.seats.is_empty() && self.seats.iter().all(|s| s.ready && ctrls[s.ctrl].connected && s.menu.is_none() && !s.google.busy()) {
            self.start_t += 1;
            if self.start_t > 60 {
                self.start_t = 0;
                self.start_match();
            }
        } else {
            self.start_t = 0;
        }
    }

    fn to_lobby(&mut self) {
        for s in self.seats.iter_mut() {
            s.ready = false;
        }
        self.m = None;
        self.go(Screen::Lobby);
    }

    fn start_match(&mut self) {
        let mut order: Vec<usize> = (0..self.seats.len()).collect();
        order.sort_by_key(|&i| self.seats[i].slot);
        let mut groups: Vec<Vec<usize>> = vec![];
        let (coop, width) = match self.mode {
            Mode::Versus | Mode::Timed => {
                groups = order.iter().map(|&i| vec![i]).collect();
                (false, 10)
            }
            Mode::Pairs => {
                for pair in 0..2u8 {
                    let g: Vec<usize> = order.iter().copied().filter(|&i| self.seats[i].slot / 2 == pair).collect();
                    if !g.is_empty() {
                        groups.push(g);
                    }
                }
                (true, 12)
            }
            Mode::Big => {
                groups.push(order.clone());
                (true, (6 * order.len() as i32).max(12))
            }
        };
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(unsafe { SDL_GetTicksNS() } | 1);
        let colors: Vec<Vec<u8>> = groups.iter().map(|g| g.iter().map(|&i| self.seats[i].color).collect()).collect();
        let mut m = Match::with_width(&colors, coop, width, self.seed);
        m.garbage = self.settings.garbage;
        m.flood = self.win_rule() == WinBy::Standing && m.wells.len() > 1; // bedrock flood (2026-12-23)
        m.fixed_level = m.flood; // LAST STANDING: levels stay at 0 (2027-01-01)
        if self.mode == Mode::Timed {
            m.time_limit = Some(LENGTHS[self.length()].1 * 60);
        }
        self.m = Some(m);
        self.flash = vec![0; groups.len()];
        self.toast = vec![0; groups.iter().map(|g| g.len()).sum()];
        self.seat_of = groups.iter().flatten().copied().collect();
        if let Some(m) = self.m.as_mut() {
            for (pi, &si) in self.seat_of.iter().enumerate() {
                m.players[pi].auto_drop = self.seats[si].opts.auto_drop;
                m.players[pi].kid = self.seats[si].opts.kid;
                m.players[pi].paint = choice(&SCHEMES[self.settings.scheme], self.seats[si].color as usize).1;
            }
        }
        let n = groups.len() as i32;
        let uw = LW / n.max(1);
        let cell = MAX_CELL.min((uw - 10) / width);
        self.units = (0..n).map(|i| Unit { x0: uw * i, width: uw, cell }).collect();
        self.winner = None;
        self.rounds += 1;
        // "play again" with a pad that switched off on the results screen: pause as soon as the round starts
        self.lost = self.seats.iter().map(|s| s.ctrl).find(|&ci| !self.ctrls[ci].connected);
        self.go(Screen::Countdown);
    }

    fn update_play(&mut self) {
        if let Some(ci) = self.lost.take().filter(|_| self.winner.is_none()) {
            // a player's controller switched off mid-round: pause until it is back (or someone resumes anyway)
            self.pauser = ci;
            self.mixer.ui(1);
            self.go(Screen::Paused);
            return;
        }
        if let Some(ci) = self.any_pressed(B_START) {
            self.pauser = ci;
            self.mixer.ui(1);
            self.go(Screen::Paused);
            return;
        }
        if self.winner.is_some() {
            // round settled: freeze the wells for 1.5 s, then the results
            if self.t > 90 {
                if let Some(m) = self.music.as_mut() {
                    m.set(false);
                }
                self.go(Screen::Results);
            }
            return;
        }
        // Y in game: next free colour, from the falling piece on (the stack keeps the colours it was built with)
        for pi in 0..self.seat_of.len() {
            let si = self.seat_of[pi];
            if self.ctrls[self.seats[si].ctrl].pressed & B_Y != 0 {
                let c = self.free_color(self.seats[si].color, 1, Some(si));
                self.seats[si].color = c;
                if let Some(m) = self.m.as_mut() {
                    m.players[pi].paint = choice(&SCHEMES[self.settings.scheme], c as usize).1;
                }
                self.mixer.ui(0);
            }
            if self.ctrls[self.seats[si].ctrl].pressed & B_X != 0 {
                let on = !self.seats[si].opts.auto_drop;
                self.seats[si].opts.auto_drop = on;
                if let Some(m) = self.m.as_mut() {
                    m.players[pi].auto_drop = on;
                }
                if let Some(t) = self.toast.get_mut(pi) {
                    *t = 75;
                }
                self.mixer.ui(if on { 1 } else { 2 });
            }
        }
        // auto-drop key (player option DROP KEY): Up taps, or the right trigger, never both
        let inputs: Vec<Input> = self
            .seat_of
            .iter()
            .map(|&si| {
                let mut i = self.ctrls[self.seats[si].ctrl].input();
                match self.seats[si].opts.drop_key {
                    DROP_UP => i.trigger = 0,
                    DROP_TRIGGER => i.up_pressed = false,
                    _ => {}
                }
                i
            })
            .collect();
        let mut evs = std::mem::take(&mut self.evs);
        evs.clear();
        let m = self.m.as_mut().unwrap();
        m.step(&inputs, &mut evs);
        for &(pi, e) in &evs {
            self.mixer.game(e);
            let wi = m.players[pi].well;
            if let Ev::Clear(n) = e {
                if n == 4 {
                    self.flash[wi] = 12;
                }
                // rumble the clearing player's pad: harder and longer for more lines
                let (lo, hi, ms) = [(0x3000, 0x2000, 90), (0x6000, 0x4000, 150), (0x9800, 0x6800, 230), (0xFFFF, 0xC000, 420)]
                    [(n as usize).clamp(1, 4) - 1];
                self.ctrls[self.seats[self.seat_of[pi]].ctrl].rumble(lo, hi, ms);
            }
        }
        self.evs = evs;
        let m = self.m.as_ref().unwrap();
        if let Some(limit) = m.time_limit {
            // last 10 seconds of a timed game: a tick each second
            let left = limit.saturating_sub(m.frame);
            if left > 0 && left <= 600 && left % 60 == 0 {
                self.mixer.ui(0);
            }
        }
        // the round ends as soon as the winner is settled (WIN BY rule; game.rs Match::outcome)
        let rule = self.win_rule();
        if let Some(win) = m.outcome(rule) {
            if let Some(best) = win {
                for &pi in &m.wells[best].players {
                    self.seats[self.seat_of[pi]].crowns += 1;
                }
            }
            self.t = 0; // reuse t as the "game over" timer
            self.winner = Some(win.unwrap_or(usize::MAX));
            self.record_round(win);
        }
    }
}

// ---------------------------------------------------------------- drawing

struct Gfx {
    r: *mut Renderer,
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    (f(a.0, b.0), f(a.1, b.1), f(a.2, b.2))
}

const BLACK: Rgb = (0, 0, 0);
const WHITE: Rgb = (255, 255, 255);

impl Gfx {
    fn rect(&self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        unsafe {
            SDL_SetRenderDrawColor(self.r, c.0, c.1, c.2, 255);
            SDL_RenderFillRect(self.r, &FRect { x: x as f32, y: y as f32, w: w as f32, h: h as f32 });
        }
    }
    fn rectf(&self, x: f32, y: f32, w: f32, h: f32, c: Rgb) {
        unsafe {
            SDL_SetRenderDrawColor(self.r, c.0, c.1, c.2, 255);
            SDL_RenderFillRect(self.r, &FRect { x, y, w, h });
        }
    }
    fn text(&self, s: &str, x: i32, y: i32, scale: i32, c: Rgb) {
        for (i, ch) in s.chars().enumerate() {
            let g = glyph(ch);
            for (row, bits) in g.iter().enumerate() {
                for col in 0..5 {
                    if (bits >> (4 - col)) & 1 == 1 {
                        self.rect(x + i as i32 * 6 * scale + col * scale, y + row as i32 * scale, scale, scale, c);
                    }
                }
            }
        }
    }
    /// Text with a hard 8-bit drop shadow so it reads on any background.
    fn texts(&self, s: &str, x: i32, y: i32, scale: i32, c: Rgb) {
        self.text(s, x + scale.max(1), y + scale.max(1), scale, BLACK);
        self.text(s, x, y, scale, c);
    }
    /// 16-bit player icon at `scale`: an 18x18 box (16x16 sprite + outline) from (x, y). The body takes the
    /// player's paint (patterns run across the pixels), lit on its top/left edge and shaded on its bottom/right.
    fn icon(&self, x: i32, y: i32, scale: i32, idx: usize, paint: Paint, sc: &Scheme) {
        if let Some((big, small)) = icon_face(idx) {
            // photo face: same 18x18 box, dark outline around the oval; 32x32 art on big tags, 16x16 on small ones
            let (n, px, pix): (i32, f32, &[u32]) =
                if scale >= 2 { (32, scale as f32 * 16.0 / 32.0, &big[..]) } else { (16, scale as f32, &small[..]) };
            let at = |cx: i32, cy: i32| -> u32 {
                if (0..n).contains(&cx) && (0..n).contains(&cy) { pix[(cy * n + cx) as usize] } else { 0 }
            };
            let ox = x as f32 + scale as f32;
            let oy = y as f32 + scale as f32;
            for cy in -1..=n {
                for cx in -1..=n {
                    let v = at(cx, cy);
                    let c = if v != 0 {
                        ((v >> 16 & 255) as u8, (v >> 8 & 255) as u8, (v & 255) as u8)
                    } else if [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| at(cx + dx, cy + dy) != 0) {
                        (15, 15, 25)
                    } else {
                        continue;
                    };
                    self.rectf(ox + cx as f32 * px, oy + cy as f32 * px, px, px, c);
                }
            }
            return;
        }
        let rows = &ICONS[idx % ICONS.len()].1;
        let at = |px: i32, py: i32| -> char {
            if (0..16).contains(&px) && (0..16).contains(&py) {
                rows[py as usize].as_bytes()[px as usize] as char
            } else {
                '.'
            }
        };
        let body = |px: i32, py: i32| at(px, py) == '#';
        for py in -1..17 {
            for px in -1..17 {
                let ch = at(px, py);
                let c = if ch == '.' {
                    let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| at(px + dx, py + dy) != '.');
                    if !edge {
                        continue;
                    }
                    (15, 15, 25)
                } else if let Some(f) = icon_fixed(ch) {
                    f
                } else {
                    // patterns in 4-pixel blocks (team checkerboards read at 18 px), kinds in 3-pixel bands
                    let base = pal(sc, paint.at(((py / 3).rem_euclid(7)) as u8, px.div_euclid(4), py.div_euclid(4)));
                    if ch == 'o' {
                        mix(base, BLACK, 0.55)
                    } else if !body(px, py + 1) || !body(px + 1, py) {
                        mix(base, BLACK, 0.3)
                    } else if !body(px, py - 1) || !body(px - 1, py) {
                        mix(base, WHITE, 0.35)
                    } else {
                        base
                    }
                };
                self.rect(x + (px + 1) * scale, y + (py + 1) * scale, scale, scale, c);
            }
        }
    }
    fn width(s: &str, scale: i32) -> i32 {
        s.chars().count() as i32 * 6 * scale - scale
    }
    fn textc(&self, s: &str, cx: i32, y: i32, scale: i32, c: Rgb) {
        self.texts(s, cx - Gfx::width(s, scale) / 2, y, scale, c);
    }
    /// NES-style block: light top-left edge, dark bottom-right edge, a shine pixel.
    fn block(&self, x: i32, y: i32, s: i32, c: Rgb) {
        self.rect(x, y, s, s, mix(c, BLACK, 0.45));
        self.rect(x, y, s - 1, s - 1, mix(c, WHITE, 0.45));
        self.rect(x + 1, y + 1, s - 2, s - 2, c);
        if s >= 6 {
            let k = (s / 6).max(1);
            self.rect(x + k, y + k, k, k, WHITE);
        }
    }
    fn background(&self, sc: &Scheme, _t: u32, sun_x: i32) {
        let bands = 30;
        for i in 0..bands {
            let c = mix(sc.bg_top, sc.bg_bottom, i as f32 / (bands - 1) as f32);
            self.rect(0, i * LH / bands, LW, LH / bands + 1, c);
        }
        if let Some((top, bot)) = sc.sun {
            // striped synthwave sun sitting on the horizon, perspective grid floor below
            let (cx, cy, r) = (sun_x, 250, 70);
            for dy in -r..0 {
                let w = (((r * r - dy * dy) as f32).sqrt()) as i32;
                let k = (dy + r) as f32 / r as f32;
                let below = dy + r / 2; // classic sun stripes: gaps in the lower half, wider toward the horizon
                let stripe = below > 0 && below % 8 < 1 + below / 10;
                if !stripe {
                    self.rect(cx - w, cy + dy, w * 2, 1, mix(top, bot, k));
                }
            }
            let hz = 250;
            self.rect(0, hz, LW, LH - hz, mix(sc.bg_bottom, BLACK, 0.6));
            let scroll = 0.0; // still (2026-12-23: no moving background)
            for i in 0..10 {
                let z = (i as f32 + scroll) / 10.0;
                let y = hz + ((z * z) * (LH - hz) as f32) as i32;
                self.rect(0, y, LW, 1, mix(sc.grid, BLACK, 0.5 - z * 0.4));
            }
            // lines fanning out from the vanishing point, drawn as horizontal runs per pixel row (no stair steps)
            let lc = mix(sc.grid, BLACK, 0.45);
            for y in hz..LH {
                let k = (y - hz) as f32 / (LH - hz) as f32;
                let step = 14.0 + (70.0 - 14.0) * k;
                let run = (step * 1.2 / (LH - hz) as f32 * 8.0).max(1.0) as i32;
                for i in -12i32..=12 {
                    let x = LW / 2 + (i as f32 * step) as i32;
                    let w = 1 + (run * i.abs() / 12);
                    self.rect(x - w / 2, y, w, 1, lc);
                }
            }
        } else if sc.stars {
            // classic: night sky with a few twinkling stars and a brick floor
            for i in 0..40u32 {
                let x = ((i * 7919) % LW as u32) as i32;
                let y = ((i * 104729) % 300) as i32;
                if i % 7 != 0 {
                    self.rect(x, y, 1, 1, if i % 3 == 0 { (252, 252, 252) } else { (120, 120, 160) });
                }
            }
        }
    }
    /// A box framed like this scheme's wells (bricks, neon double line or grey), filled with `fill`.
    /// x, y, w, h = the inside; the frame takes 4 px left/right and 3 px top/bottom outside it.
    fn framed(&self, x: i32, y: i32, w: i32, h: i32, sc: &Scheme, fill: Rgb) {
        if sc.bricks {
            self.bricks(x - 4, y - 3, w + 8, h + 6, sc);
        } else {
            self.rect(x - 3, y - 3, w + 6, h + 6, sc.frame_dark);
            self.rect(x - 2, y - 2, w + 4, h + 4, sc.frame);
        }
        self.rect(x, y, w, h, fill);
    }
    /// A box framed in a player's colours (the same footprint as `framed`): a 3 px border in 8 px segments that
    /// cycle through the paint's colours (one colour = solid; PACKERS = green, gold, green...), dark outer line.
    fn framed_paint(&self, x: i32, y: i32, w: i32, h: i32, sc: &Scheme, paint: Paint, fill: Rgb) {
        let cols: Vec<Rgb> = paint_colors(paint).iter().map(|&i| pal(sc, i)).collect();
        let (ox, oy, ow, oh) = (x - 4, y - 3, w + 8, h + 6);
        let seg = |g: &Gfx, k: i32, rx: i32, ry: i32, rw: i32, rh: i32| {
            g.rect(rx, ry, rw, rh, cols[k.rem_euclid(cols.len() as i32) as usize]);
        };
        self.rect(ox, oy, ow, oh, mix(cols[0], BLACK, 0.55));
        let mut k = 0;
        for xx in (ox..ox + ow).step_by(8) {
            let ww = 8.min(ox + ow - xx);
            seg(self, k, xx, oy + 1, ww, 2);
            seg(self, k + 1, xx, oy + oh - 3, ww, 2);
            k += 1;
        }
        let mut k = 0;
        for yy in (oy + 1..oy + oh - 1).step_by(8) {
            let hh = 8.min(oy + oh - 1 - yy);
            seg(self, k + 1, ox + 1, yy, 3, hh);
            seg(self, k, ox + ow - 4, yy, 3, hh);
            k += 1;
        }
        self.rect(x, y, w, h, fill);
    }
    fn bricks(&self, x: i32, y: i32, w: i32, h: i32, sc: &Scheme) {
        // classic grey brick frame strip
        self.rect(x, y, w, h, sc.frame_dark);
        let mut row = 0;
        let mut yy = y;
        while yy < y + h {
            let off = if row % 2 == 0 { 0 } else { 4 };
            let mut xx = x - off;
            while xx < x + w {
                let x1 = xx.max(x);
                let x2 = (xx + 7).min(x + w);
                if x2 > x1 {
                    self.rect(x1, yy, x2 - x1, (4).min(y + h - yy), sc.frame);
                }
                xx += 8;
            }
            yy += 5;
            row += 1;
        }
    }
}

fn draw_title_word(g: &Gfx, sc: &Scheme, word: &str, x: i32, y: i32, px: i32, t: u32) {
    // big block letters: every font pixel is a tiny block, letters cycle through the player colours
    for (i, ch) in word.chars().enumerate() {
        let c = sc.blocks[(i + (t as usize / 40)) % sc.blocks.len()].1;
        let gl = glyph(ch);
        let bob = if ((t / 8) as usize + i) % 16 == 0 { -1 } else { 0 };
        for (row, bits) in gl.iter().enumerate() {
            for col in 0..5 {
                if (bits >> (4 - col)) & 1 == 1 {
                    g.block(x + i as i32 * 6 * px + col * px, y + bob + row as i32 * px, px, c);
                }
            }
        }
    }
}

/// Title tower: pieces drop in one by one from the bottom up, then it stands.
fn draw_tower(g: &Gfx, sc: &Scheme, x: i32, bottom: i32, s: i32, t: u32) {
    let ids = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789@$%&*+=?";
    let rows = TOWER.len() as i32;
    let top = bottom - rows * s;
    let kinds: Vec<char> = TOWER_KINDS.chars().collect();
    // piece order: lowest pieces first
    let mut lowest: Vec<(usize, i32)> = (0..kinds.len()).map(|p| (p, -1)).collect();
    for (y, line) in TOWER.iter().enumerate() {
        for ch in line.chars() {
            if let Some(p) = ids.find(ch) {
                if p < lowest.len() {
                    lowest[p].1 = lowest[p].1.max(y as i32);
                }
            }
        }
    }
    let mut order = lowest.clone();
    order.sort_by_key(|&(p, low)| (-low, p));
    let mut rank = vec![0usize; kinds.len()];
    for (r, &(p, _)) in order.iter().enumerate() {
        rank[p] = r;
    }
    for (y, line) in TOWER.iter().enumerate() {
        for (cx, ch) in line.chars().enumerate() {
            let Some(p) = ids.find(ch) else { continue };
            if p >= kinds.len() {
                continue;
            }
            let start = rank[p] as i32 * 3;
            let age = t as i32 - start;
            if age < 0 {
                continue;
            }
            let fall = (lowest[p].1 + 4) * s; // starts above the top of the screen area
            let dy = (fall - age * 6).max(0);
            let kind = art_kind(kinds[p]);
            g.block(x + cx as i32 * s, top + y as i32 * s - dy, s, sc.tower[kind]);
        }
    }
}

fn art_kind(c: char) -> usize {
    game::KINDS.iter().position(|&k| k == c).unwrap_or(0)
}

fn draw_title(g: &Gfx, app: &App) {
    let sc = app.scheme();
    g.background(sc, app.t, 560);
    if sc.bricks {
        g.bricks(0, 330, LW, 30, sc);
    }
    draw_tower(g, sc, 40, if sc.sun.is_some() { 300 } else { 330 }, 10, app.t);
    draw_title_word(g, sc, "FOURTRIS", 216, 52, 7, app.t);
    g.textc("FOUR WELLS. ONE COUCH.", 216 + 165, 120, 1, sc.dim);
    let items = ["PLAY", "LEADERBOARD", "OPTIONS", "QUIT"];
    for (i, it) in items.iter().enumerate() {
        let y = 170 + i as i32 * 26;
        let sel = app.menu == i;
        let c = if sel { sc.accent } else { sc.text };
        let label = if sel { format!("> {} <", it) } else { it.to_string() };
        g.textc(&label, 216 + 165, y, 2, c);
    }
    if (app.t / 30) % 2 == 0 {
        g.textc("PRESS A (KEYBOARD: ENTER) TO PLAY", 216 + 165, 282, 1, sc.dim);
    }
    // version + build date at the bottom (2027-01-01)
    let ver = format!("V{}  BUILT {}", env!("CARGO_PKG_VERSION"), env!("FOURTRIS_BUILD_DATE"));
    g.textc(&ver, 216 + 165, 348, 1, sc.dim);
    draw_upload_qr(g, app);
}

fn draw_options(g: &Gfx, app: &App) {
    let sc = app.scheme();
    g.background(sc, app.t, LW / 2);
    g.textc("OPTIONS", LW / 2, 24, 4, sc.accent);
    let tracks = music::tracks().len();
    let rows = [
        ("THEME", SCHEMES[app.settings.scheme].name.to_string()),
        ("SOUND FX", if app.settings.sfx { "ON".to_string() } else { "OFF".to_string() }),
        ("MUSIC", App::music_label(&app.settings.music)),
        ("GARBAGE", GARBAGE_LEVELS[(app.settings.garbage as usize).min(3)].1.to_string()),
        ("MY COLORS", format!("{} >", custom::color_count())),
        ("EMOJI", format!("{} >", (0..custom::icon_count()).filter(|&k| custom::icon_group(k).is_some() && !custom::icon_off(k)).count())),
        ("PICTURES", format!("{} >", (0..custom::icon_count()).filter(|&k| custom::icon_group(k).is_none()).count())),
        ("BACK", String::new()),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        let y = 66 + i as i32 * 20;
        let sel = app.opt == i;
        let c = if sel { sc.accent } else { sc.text };
        if v.is_empty() {
            g.textc(if sel { "> BACK <" } else { "BACK" }, LW / 2, y, 2, c);
        } else {
            g.texts(k, 150, y, 2, c);
            let val = if sel && i < 4 { format!("< {} >", v) } else { v.clone() };
            g.texts(&val, 330, y, 2, c);
        }
    }
    // preview: the block colours of this scheme
    for (i, (_, c)) in sc.blocks.iter().enumerate() {
        g.block(LW / 2 - 4 * 18 + i as i32 * 18, 272, 14, *c);
    }
    let songs = format!("{} SONG{} IN THE MUSIC FOLDER. ADD MP3S FROM YOUR PHONE:", tracks, if tracks == 1 { "" } else { "S" });
    let hint: (&str, &str) = match app.opt {
        2 => (&songs, "SCAN THE CODE ON THE TITLE OR PICTURES SCREEN"),
        3 => match app.settings.garbage {
            0 => ("NO GARBAGE. CRAP, SHIT AND DIARRHEA THROW", "MORE AND MORE ROWS AT THE OTHER WELLS"),
            1 => ("CRAP: CLEAR 1/2/3/4 LINES, SEND 0/1/2/4 ROWS", "TO EVERY OTHER WELL (VERSUS, PAIRS, TIMED)"),
            2 => ("SHIT: CLEAR 1/2/3/4 LINES, SEND 1/2/3/6 ROWS", "TO EVERY OTHER WELL (VERSUS, PAIRS, TIMED)"),
            _ => ("DIARRHEA: CLEAR 1/2/3/4 LINES, SEND 2/3/5/8 ROWS", "TO EVERY OTHER WELL (VERSUS, PAIRS, TIMED)"),
        },
        4 => ("MAKE PLAYER COLORS FROM ONE OR TWO COLORS", "THEY SHOW IN THE LOBBY WITH THE BUILT-IN ONES"),
        5 => ("EVERY EMOJI IS A PLAYER ICON. TURN OFF THE ONES", "YOU DO NOT WANT IN THE LOBBY LIST, OR RENAME THEM"),
        6 => ("YOUR OWN PICTURES AS 16-BIT PLAYER ICONS", "SEND THEM FROM YOUR PHONE"),
        _ => ("", ""),
    };
    g.textc(hint.0, LW / 2, 296, 1, sc.dim);
    g.textc(hint.1, LW / 2, 308, 1, sc.dim);
    extras::draw_music_pick(g, app, 324, 66 + 2 * 20 + 18);
}

fn draw_lobby(g: &Gfx, app: &App) {
    let sc = app.scheme();
    g.background(sc, app.t, LW / 2);
    let title = if app.mode == Mode::Timed {
        let (name, secs) = LENGTHS[app.length()];
        format!("< TIMED: {} {} >", name, clock_text(secs))
    } else if app.mode.has_garbage() {
        format!("< {}: {} >", app.mode.name(), WIN_BY[win_by_index(app.settings.win_by)].2)
    } else {
        format!("< {} >", app.mode.name())
    };
    g.textc(&title, LW / 2, 10, 3, sc.accent);
    let garbage = if app.settings.garbage > 0 && app.mode.has_garbage() {
        format!("   GARBAGE: {}", GARBAGE_LEVELS[(app.settings.garbage as usize).min(3)].1)
    } else {
        String::new()
    };
    let blurb = if app.mode == Mode::Timed {
        format!("{}. TOP OUT: WELL WIPED, -25%", WIN_BY[win_by_index(app.win_rule())].3)
    } else if app.mode.has_garbage() {
        // multi-well modes: say how the round is won
        let first = app.mode.blurb().split(". ").next().unwrap_or("");
        let flood = if app.settings.win_by == WinBy::Standing { ". 3-4 LINES RAISE THEIR FLOOR" } else { "" };
        format!("{}. {}{}", first, WIN_BY[win_by_index(app.settings.win_by)].3, flood)
    } else {
        app.mode.blurb().to_string()
    };
    g.textc(&format!("{}{}", blurb, garbage), LW / 2, 38, 1, sc.text);
    for slot in 0..4u8 {
        let x = 10 + slot as i32 * 157;
        let (y, w, h) = (60, 150, 250);
        // each card is filled like a well in this scheme (OUTRUN: row lines); an empty one is framed like the wells
        // (neon, bricks, grey), a player's card in their own colour(s)
        let seat = app.seats.iter().find(|s| s.slot == slot);
        match seat {
            Some(s) => g.framed_paint(x + 4, y + 3, w - 8, h - 6, sc, choice(sc, s.color as usize).1, sc.well_bg),
            None => g.framed(x + 4, y + 3, w - 8, h - 6, sc, sc.well_bg),
        }
        if sc.sun.is_some() {
            for yy in (y + 3 + 15..y + h - 3).step_by(16) {
                g.rect(x + 4, yy, w - 8, 1, mix(sc.well_bg, sc.grid, 0.12));
            }
        }
        // who holds what: "SCREEN 1  PS5"; prompts below use that controller's button names
        let kind = seat.map(|s| app.ctrls[s.ctrl].kind);
        let screen = match kind {
            Some(k) => format!("SCREEN {}  {}", slot + 1, k.name()),
            None => format!("SCREEN {}", slot + 1),
        };
        g.textc(&screen, x + w / 2, y + 8, 1, sc.dim);
        let kind = kind.unwrap_or(Kind::Xbox);
        let bn = |bit: u16| kind.button(bit);
        match seat {
            None => {
                if (app.t / 30) % 2 == 0 {
                    g.textc("PRESS A", x + w / 2, y + 110, 2, sc.text);
                    g.textc("TO JOIN", x + w / 2, y + 132, 2, sc.text);
                }
                g.textc("KEYBOARD: ENTER", x + w / 2, y + 160, 1, sc.dim);
            }
            Some(s) => {
                let (name, paint) = choice(sc, s.color as usize);
                let pc = paint_text(sc, paint); // this player's colour for their menus
                draw_tag(g, sc, x + w / 2, if s.icon.is_some() { y + 20 } else { y + 26 }, 3, s, paint, true);
                // who: Google name or icon name, and their best score
                if let Some((key, name)) = seat_profile(s) {
                    // best in the mode picked now (Select changes it)
                    let mode = app.mode_key();
                    let best = app.stats.iter().find(|p| p.key == key).map(|p| p.best_in(&mode)).filter(|&b| b > 0);
                    let best = best.map_or(String::new(), |b| format!("  BEST {}", b));
                    let short: String = name.chars().take(10).collect();
                    g.textc(&format!("{}{}", short, best), x + w / 2, y + 60, 1, if matches!(s.google, Google::In { .. }) { sc.accent } else { sc.text });
                }
                // sample pieces in their colours (patterns need more than one piece to show)
                for (kind, ox) in [(2u8, -44), (3u8, 4)] {
                    for (cx, cy) in game::cells(kind, 2) {
                        g.block(x + w / 2 + ox + cx * 13, y + 70 + cy * 13, 13, pal(sc, paint.at(kind, cx, cy)));
                    }
                }
                g.textc(&format!("{}: {}", bn(B_Y), name), x + w / 2, y + 120, 1, pc);
                g.textc("< SCREEN >", x + w / 2, y + 138, 1, sc.dim);
                if s.crowns > 0 {
                    g.textc(&crown_str(s.crowns, 10), x + w / 2, y + 160, 2, sc.accent);
                }
                let on: Vec<&str> = PLAYER_OPTS.iter().enumerate().map(|(i, o)| o.2[s.opts.get(i)]).filter(|t| !t.is_empty()).collect();
                if !on.is_empty() {
                    g.textc(&on.join(" "), x + w / 2, y + 180, 1, pc);
                }
                if !app.ctrls[s.ctrl].connected {
                    // the pad switched off (or went to sleep): turning it on again gives it this seat back
                    if (app.t / 20) % 2 == 0 {
                        g.textc("CONTROLLER OFF", x + w / 2, y + 200, 1, sc.accent);
                    }
                    g.textc("TURN IT ON TO PLAY", x + w / 2, y + 214, 1, sc.dim);
                } else if s.ready {
                    g.textc("READY!", x + w / 2, y + 196, 3, pc);
                } else if (app.t / 20) % 2 == 0 {
                    g.textc(&format!("{}: READY", bn(B_A)), x + w / 2, y + 204, 1, sc.text);
                    let opt = if bn(B_START) == "OPTIONS" { "PRESS OPTIONS".to_string() } else { format!("{}: OPTIONS", bn(B_START)) };
                    g.textc(&opt, x + w / 2, y + 220, 1, sc.dim);
                }
                if !matches!(s.google, Google::Off | Google::In { .. }) {
                    // Google sign-in over the card
                    let ph = if matches!(s.google, Google::Code { .. }) { 166 } else { 120 };
                    let (px, py, pw) = (x + 9, y + 72, w - 18); // its frame sits just inside the card's
                    g.framed_paint(px, py, pw, ph, sc, paint, sc.well_bg);
                    g.textc("GOOGLE", x + w / 2, py + 8, 2, pc);
                    match &s.google {
                        Google::Starting(_) => g.textc("CONNECTING...", x + w / 2, py + 50, 1, sc.text),
                        Google::Code { user, .. } => {
                            // 2026-12-23: scan instead of typing; the code + address stay as the fallback
                            let side = draw_qr(g, &signin_qr(user), x + w / 2, py + 26, 2);
                            if side > 0 {
                                g.textc("SCAN WITH YOUR PHONE", x + w / 2, py + 30 + side, 1, sc.text);
                                g.textc("OR GOOGLE.COM/DEVICE:", x + w / 2, py + 42 + side, 1, sc.dim);
                                g.textc(user, x + w / 2, py + 54 + side, 2, sc.accent);
                            } else {
                                g.textc("ON YOUR PHONE GO TO", x + w / 2, py + 32, 1, sc.dim);
                                g.textc("GOOGLE.COM/DEVICE", x + w / 2, py + 46, 1, sc.text);
                                g.textc("AND ENTER", x + w / 2, py + 62, 1, sc.dim);
                                g.textc(user, x + w / 2, py + 76, 2, sc.accent);
                            }
                        }
                        Google::Failed(msg, _) => {
                            g.textc("COULD NOT SIGN IN", x + w / 2, py + 40, 1, sc.text);
                            g.textc(msg, x + w / 2, py + 56, 1, sc.dim);
                        }
                        _ => {}
                    }
                    if s.google.busy() {
                        g.textc(&format!("{}: CANCEL", bn(B_B)), x + w / 2, py + ph - 14, 1, sc.dim);
                    }
                }
                if let Some(row) = s.menu {
                    // per-player options panel over the card
                    let (px, py, pw) = (x + 9, y + 72, w - 18); // below the icon and its name, frame inside the card's
                    let ph = 40 + 18 * ((PANEL_FIXED + PLAYER_OPTS.len()) as i32 + 1);
                    g.framed_paint(px, py, pw, ph, sc, paint, sc.well_bg);
                    g.textc("OPTIONS", x + w / 2, py + 8, 2, pc);
                    let icon_v = s.icon.map_or("NONE".to_string(), |i| icon_name(i).to_string());
                    let google_v = match &s.google {
                        Google::In { name, .. } => name.chars().take(8).collect(),
                        _ if google_helper().is_none() => "NOT SET UP".to_string(),
                        _ => "SIGN IN".to_string(),
                    };
                    let mut rows: Vec<(&str, String)> = vec![("ICON", icon_v), ("GOOGLE", google_v)];
                    for (i, o) in PLAYER_OPTS.iter().enumerate() {
                        rows.push((o.0, o.1[s.opts.get(i)].into()));
                    }
                    for (i, (name, val)) in rows.iter().enumerate() {
                        let sel = row == i;
                        let col = if sel { pc } else { sc.text };
                        g.texts(name, px + 6, py + 34 + 18 * i as i32, 1, col);
                        let v = if sel { format!("<{}>", val) } else { val.clone() };
                        g.texts(&v, px + pw - 6 - Gfx::width(&v, 1), py + 34 + 18 * i as i32, 1, col);
                    }
                    let done_sel = row == rows.len();
                    g.textc(if done_sel { "> DONE <" } else { "DONE" }, x + w / 2, py + 34 + 18 * rows.len() as i32, 1,
                        if done_sel { pc } else { sc.text });
                    let hint: (String, String) = match row {
                        0 if s.pick.is_some() => ("LB/RB: JUMP A LETTER".into(), format!("{}: PICK  {}: BACK", bn(B_A), bn(B_B))),
                        1 if s.pick.is_some() => ("UP/DOWN: MOVE".into(), format!("{}: PICK  {}: BACK", bn(B_A), bn(B_B))),
                        0 => (format!("{}: PICK AN ICON", bn(B_A)), "IT KEEPS YOUR POINTS".into()),
                        1 if !app.accounts.is_empty() => (format!("{}: PICK A PLAYER", bn(B_A)), "OR A NEW SIGN-IN".into()),
                        1 => (format!("{}: SIGN IN WITH YOUR", bn(B_A)), "PHONE, KEEP POINTS".into()),
                        2 if kind == Kind::Key1 => ("SPACE DROPS".into(), "V TOGGLES IN GAME".into()),
                        2 => (format!("UP OR {} DROPS", bn(B_DROP)), format!("{} TOGGLES IN GAME", bn(B_X))),
                        4 if kind == Kind::Key1 => ("SPACE: TAP, TO THE FLOOR".into(), "HOLD: FAST".into()),
                        4 => ("UP: TAP, TO THE FLOOR".into(), format!("{}: HARDER=FASTER", bn(B_DROP))),
                        _ => (String::new(), String::new()),
                    };
                    if let Some(cur) = s.pick {
                        // the A-Z dropdown, just under its row, over the rest of the panel
                        let si = app.seats.iter().position(|x| x.slot == slot).unwrap();
                        let list = app.choices(si, row);
                        let cur = cur.min(list.len().saturating_sub(1));
                        let top = cur.saturating_sub(PICK_ROWS - 1).min(list.len().saturating_sub(PICK_ROWS));
                        let shown = (list.len() - top).min(PICK_ROWS);
                        let (dx, dy, dw) = (px + 4, py + 34 + 18 * row as i32 + 12, pw - 8);
                        let dh = 6 + 14 * shown as i32;
                        g.framed_paint(dx, dy, dw, dh, sc, paint, sc.well_bg);
                        for k in 0..shown {
                            let i = top + k;
                            let sel = i == cur;
                            let t = app.pick_label(list[i]);
                            let t = if sel { format!("> {}", t) } else { t };
                            g.texts(&t, dx + 6, dy + 5 + 14 * k as i32, 1, if sel { pc } else { sc.text });
                        }
                        if top > 0 {
                            g.texts("^", dx + dw - 12, dy + 5, 1, sc.dim);
                        }
                        if top + shown < list.len() {
                            g.texts("v", dx + dw - 12, dy + dh - 13, 1, sc.dim);
                        }
                    }
                    g.rect(px - 2, py + ph + 3, pw + 4, 24, sc.well_bg); // hides the card's text behind (not its frame)
                    g.textc(&hint.0, x + w / 2, py + ph + 8, 1, sc.dim);
                    g.textc(&hint.1, x + w / 2, py + ph + 18, 1, sc.dim);
                }
            }
        }
    }
    if app.mode == Mode::Pairs {
        for pair in 0..2 {
            let x = 10 + pair * 314;
            g.rect(x + 20, 316, 267, 2, sc.accent);
            g.textc(if pair == 0 { "WELL A" } else { "WELL B" }, x + 153, 322, 1, sc.accent);
        }
    } else if app.mode == Mode::Big {
        g.rect(30, 316, LW - 60, 2, sc.accent);
        g.textc("ONE WELL FOR EVERYONE", LW / 2, 322, 1, sc.accent);
    }
    if app.start_t > 0 {
        g.textc("STARTING...", LW / 2, 340, 1, sc.accent);
    } else {
        g.textc("Y COLOR  X AUTO-DROP  LEFT/RIGHT SCREEN  A READY  START OPTIONS  SELECT MODE  B LEAVE", LW / 2, 340, 1, sc.dim);
    }
}

/// Every palette index a paint uses (once each, in order).
fn paint_colors(p: Paint) -> Vec<u8> {
    let all: Vec<u8> = match p {
        Paint::Solid(c) => vec![c],
        Paint::Stripes(c, n) => c[..(n.max(1) as usize).min(6)].to_vec(),
        Paint::ByKind(k) => k.to_vec(),
    };
    let mut out = vec![];
    for c in all {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// The brightest of a player's colours: their text on the lobby card (navy+gold BREWERS reads in gold).
fn paint_text(sc: &Scheme, p: Paint) -> Rgb {
    let lum = |c: Rgb| 299 * c.0 as u32 + 587 * c.1 as u32 + 114 * c.2 as u32;
    paint_colors(p).iter().map(|&i| pal(sc, i)).max_by_key(|&c| lum(c)).unwrap_or(sc.accent)
}

/// The player's tag: their icon if they picked one, else "P1".."P4". Text is 7 px tall per scale; icons are
/// 18 px (36 px for text scale 3).
/// Returns the width used.
fn draw_tag(g: &Gfx, sc: &Scheme, x: i32, y: i32, scale: i32, seat: &Seat, paint: Paint, center: bool) -> i32 {
    match seat.icon {
        Some(i) => {
            let k = if scale >= 3 { 2 } else { 1 };
            let w = 18 * k;
            g.icon(if center { x - w / 2 } else { x }, y, k, i, paint, sc);
            w
        }
        None => {
            let t = format!("P{}", seat.num);
            let c = pal(sc, paint.main());
            if center {
                g.textc(&t, x, y, scale, c);
            } else {
                g.texts(&t, x, y, scale, c);
            }
            Gfx::width(&t, scale)
        }
    }
}


/// Title idle this long (frames) -> high score pages, each shown ATTRACT_PAGE frames, then back to the title.
const ATTRACT_AFTER: u32 = 20 * 60;
const ATTRACT_PAGE: u32 = 8 * 60;
const ATTRACT_ROWS: usize = 10;

/// High score pages: title, then (value text, date or none, profile) best first. Empty pages are left out.
/// One leaderboard / attract page (2027-01-01: the LEADERBOARD screen rotates through the same pages).
/// `facts`: FUN FACTS layout (each row = its own stat label + leader) instead of a top-10 table.
struct AttractPage<'a> {
    title: String,
    head: &'static str,
    facts: bool,
    rows: Vec<(String, String, Option<u64>, &'a stats::Profile)>, // (fact label, value, date, who)
}

/// Mode names in Select order, for the per-mode pages.
const MODE_ORDER: [&str; 7] = ["VERSUS", "CO-OP PAIRS", "DEMOLITION DERBY", "TIMED BULLET", "TIMED BLITZ", "TIMED RAPID", "TIMED MARATHON"];

fn attract_pages(stats: &[stats::Profile]) -> Vec<AttractPage<'_>> {
    fn page<'a>(title: &str, head: &'static str, mut v: Vec<(u64, String, Option<u64>, &'a stats::Profile)>) -> AttractPage<'a> {
        v.retain(|x| x.0 > 0);
        v.sort_by(|a, b| b.0.cmp(&a.0).then(a.2.cmp(&b.2)));
        let rows = v.into_iter().take(ATTRACT_ROWS).map(|x| (String::new(), x.1, x.2, x.3)).collect();
        AttractPage { title: title.to_string(), head, facts: false, rows }
    }
    let mut pages = vec![
        page("MOST POINTS - 1 PLAYER", "POINTS", stats.iter().map(|p| (p.solo_score.0, format!("{:07}", p.solo_score.0), Some(p.solo_score.1), p)).collect()),
    ];
    // best points per game mode (the modes anyone has played, in Select order, then any others)
    let mut modes: Vec<String> = MODE_ORDER.iter().map(|m| m.to_string()).collect();
    for p in stats {
        for (m, _) in &p.bests {
            if !modes.contains(m) {
                modes.push(m.clone());
            }
        }
    }
    for m in &modes {
        pages.push(page(&format!("BEST POINTS - {}", m), "POINTS", stats.iter().map(|p| (p.best_in(m), format!("{:07}", p.best_in(m)), None, p)).collect()));
    }
    pages.push(page("MOST LINES - 1 PLAYER", "LINES", stats.iter().map(|p| (p.solo_lines.0 as u64, format!("{} LINES", p.solo_lines.0), Some(p.solo_lines.1), p)).collect()));
    pages.push(page("MOST CROWNS", "TOTAL", stats.iter().map(|p| (p.crowns as u64, format!("{} ^", p.crowns), None, p)).collect()));
    pages.push(page("MOST PLAY TIME", "TOTAL", stats.iter().map(|p| (p.frames, play_time(p.frames), None, p)).collect()));
    // FUN FACTS: one leader per odd stat
    let mut facts: Vec<(String, String, Option<u64>, &stats::Profile)> = vec![];
    let mut fact = |label: &str, f: &dyn Fn(&stats::Profile) -> u64, show: &dyn Fn(u64) -> String| {
        if let Some(p) = stats.iter().filter(|p| f(p) > 0).max_by_key(|p| f(p)) {
            facts.push((label.to_string(), show(f(p)), None, p));
        }
    };
    fact("MOST LINES EVER", &|p| p.total_lines, &|v| v.to_string());
    fact("MOST POINTS EVER", &|p| p.total_points, &|v| v.to_string());
    fact("HIGHEST LEVEL", &|p| p.max_level as u64, &|v| format!("LEVEL {}", v));
    fact("LONGEST ROUND", &|p| p.longest, &|v| format!("{}:{:02}", v / 3600, v / 60 % 60));
    fact("AVERAGE POINTS", &|p| if p.games >= 5 { p.total_points / p.games as u64 } else { 0 }, &|v| format!("{} / GAME", v));
    fact("BEST WIN RATE", &|p| if p.games >= 5 { p.crowns as u64 * 100 / p.games as u64 } else { 0 }, &|v| format!("{}%", v));
    fact("MOST GAMES", &|p| p.games as u64, &|v| v.to_string());
    fact("NIGHT OWL 10PM-5AM", &|p| p.night_games as u64, &|v| format!("{} GAMES", v));
    fact("CROWNS TODAY", &|p| p.session_crowns as u64, &|v| format!("{} ^", v));
    pages.push(AttractPage { title: "FUN FACTS".into(), head: "", facts: true, rows: facts });
    pages.into_iter().filter(|p| !p.rows.is_empty()).collect()
}

fn play_time(frames: u64) -> String {
    let m = (frames + 1800) / 3600;
    if m >= 60 { format!("{}H {:02}M", m / 60, m % 60) } else { format!("{} MIN", m) }
}

/// The machine's UTC offset in seconds (`date +%z`, read once; 0 if that fails, e.g. on Windows).
fn utc_offset() -> i64 {
    static OFF: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| {
        let out = std::process::Command::new("date").arg("+%z").output().ok();
        let z = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        let n: i64 = z.get(1..).and_then(|v| v.parse().ok()).unwrap_or(0);
        let secs = (n / 100) * 3600 + (n % 100) * 60;
        if z.starts_with('-') { -secs } else { secs }
    })
}

/// Unix seconds -> local "12/28/26".
fn date_text(t: u64) -> String {
    let days = (t as i64 + utc_offset()).div_euclid(86400);
    // civil from days (Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    format!("{:02}/{:02}/{:02}", m, d, y % 100)
}

/// Attract mode and the LEADERBOARD screen: one arcade high score page at a time (same look, same pages).
/// Attract: pages change every ATTRACT_PAGE frames. Leaderboard: the same, or Left/Right (`App::page`).
fn draw_attract(g: &Gfx, app: &App) {
    let sc = app.scheme();
    g.background(sc, app.t, LW / 2);
    let board = app.board_owned();
    let pages = attract_pages(&board);
    let lb = app.screen == Screen::Scores;
    if pages.is_empty() {
        if lb {
            g.textc("LEADERBOARD", LW / 2, 22, 3, sc.accent);
            g.textc("NO PLAYERS YET", LW / 2, 140, 2, sc.text);
            g.textc("IN THE LOBBY PRESS START AND SIGN IN WITH GOOGLE:", LW / 2, 170, 1, sc.dim);
            g.textc("EVERY ROUND YOU PLAY IS KEPT HERE", LW / 2, 182, 1, sc.dim);
            g.textc("B: BACK", LW / 2, 334, 1, sc.dim);
        }
        return;
    }
    let (idx, page_t) = if lb { (app.page, app.page_t) } else { ((app.t / ATTRACT_PAGE) as usize, app.t % ATTRACT_PAGE) };
    let pg = &pages[idx % pages.len()];
    let tc = if (app.t / 20) % 2 == 0 { sc.accent } else { sc.text };
    let ts = [3, 2, 1].into_iter().find(|&k| Gfx::width(&pg.title, k) <= LW - 20).unwrap_or(1);
    g.textc(&pg.title, LW / 2, 22 + (3 - ts) * 3, ts, tc);
    let rank_c: [Rgb; 3] = [(255, 215, 0), (200, 200, 210), (205, 127, 50)];
    let ords = ["1ST", "2ND", "3RD", "4TH", "5TH", "6TH", "7TH", "8TH", "9TH", "10TH"];
    if pg.facts {
        g.texts("STAT", 40, 62, 1, sc.dim);
        g.texts("WHO", 250, 62, 1, sc.dim);
        g.texts("HOW MUCH", 440, 62, 1, sc.dim);
    } else {
        g.texts("RANK", 60, 62, 1, sc.dim);
        g.texts("NAME", 138, 62, 1, sc.dim);
        g.texts(pg.head, 300, 62, 1, sc.dim);
        if pg.rows.iter().any(|r| r.2.is_some()) {
            g.texts("DATE", 400, 62, 1, sc.dim);
        }
    }
    let n = pg.rows.len();
    for (i, (label, val, when, p)) in pg.rows.iter().enumerate() {
        // rows appear one by one, bottom first, like the cabinets
        if page_t < (n - i) as u32 * 6 {
            continue;
        }
        let y = 80 + i as i32 * 24;
        let paint = choice_by_name(sc, &p.color).map_or(Paint::Solid(0), |c| choice(sc, c).1);
        let name: String = p.name.chars().take(12).collect();
        if pg.facts {
            g.texts(label, 40, y + 4, 1, sc.accent);
            if let Some(ic) = icon_index(&p.icon) {
                g.icon(226, y - 4, 1, ic, paint, sc);
            }
            g.texts(&name, 250, y, 2, pal(sc, paint.main()));
            g.texts(val, 440, y, 2, sc.text);
            continue;
        }
        let rc = rank_c.get(i).copied().unwrap_or(sc.text);
        g.texts(ords[i], 60, y, 2, rc);
        if let Some(ic) = icon_index(&p.icon) {
            g.icon(114, y - 4, 1, ic, paint, sc);
        }
        g.texts(&name, 138, y, 2, pal(sc, paint.main()));
        g.texts(val, 300, y, 2, rc);
        if let Some(t) = when {
            g.texts(&date_text(*t), 400, y, 2, sc.dim);
        }
    }
    if lb {
        g.textc(&format!("PAGE {} OF {}   LEFT/RIGHT: PAGE   B: BACK", idx % pages.len() + 1, pages.len()), LW / 2, 334, 1, sc.dim);
    } else if (app.t / 30) % 2 == 0 {
        g.textc("PRESS START", LW / 2, 334, 2, sc.text);
    }
}

/// WHAT'S NEW: the notes of every version since the last one this install saw (newest first).
fn draw_news(g: &Gfx, app: &App) {
    let sc = app.scheme();
    g.background(sc, app.t, LW / 2);
    let tc = if (app.t / 20) % 2 == 0 { sc.accent } else { sc.text };
    g.textc("WHAT'S NEW", LW / 2, 22, 3, tc);
    let mut list = notes::unseen();
    if list.is_empty() {
        list = notes::NOTES.iter().take(1).copied().collect(); // --news on an up-to-date install
    }
    let mut y = 66;
    for (ver, lines) in list {
        if y > 300 {
            break;
        }
        g.texts(&format!("V{}", ver), 60, y, 2, sc.accent);
        y += 20;
        for l in lines.iter() {
            if y > 310 {
                break;
            }
            g.texts(l, 60, y, 1, sc.text);
            y += 13;
        }
        y += 8;
    }
    if app.t > 30 && (app.t / 30) % 2 == 0 {
        g.textc("PRESS A TO CONTINUE", LW / 2, 334, 2, sc.text);
    }
}

/// Score panel beside the well (when there is room): name, score, level, lines, next piece, top to bottom.
/// Timed game: the time left as text and its colour (red for the last 10 seconds). Drawn in every player's panel,
/// between their score and their next piece.
fn game_clock(m: &game::Match, sc: &Scheme) -> Option<(String, Rgb)> {
    let limit = m.time_limit?;
    let left = (limit.saturating_sub(m.frame) + 59) / 60;
    Some((clock_text(left), if left <= 10 { (255, 60, 60) } else { sc.accent }))
}

/// Which numbers a round shows (2027-01-01): POINTS rounds hide lines, LINES rounds hide points, LAST STANDING
/// (2+ wells, levels fixed) shows only the pieces dropped. Single-well rounds (solo, DERBY) show both as before.
#[derive(Clone, Copy, PartialEq)]
enum Show {
    Both,
    Points,
    Lines,
    Drops,
}

fn draw_side_panel(g: &Gfx, sc: &Scheme, x: i32, top: i32, seat: &Seat, p: &game::Player, level: u8, clock: &Option<(String, Rgb)>, show: Show) {
    draw_tag(g, sc, x, top, 2, seat, p.paint, false);
    if seat.crowns > 0 {
        g.texts(&crown_str(seat.crowns, 8), x, top + 22, 1, sc.accent);
    }
    match show {
        Show::Both | Show::Points => {
            g.texts("POINTS", x, top + 34, 1, sc.dim);
            g.texts(&format!("{:07}", p.score.min(9_999_999)), x, top + 44, 1, sc.text);
        }
        Show::Lines => {
            g.texts("LINES", x, top + 34, 1, sc.dim);
            g.texts(&format!("{}", p.lines.min(999)), x, top + 44, 2, sc.text);
        }
        Show::Drops => {
            g.texts("DROPPED", x, top + 34, 1, sc.dim);
            g.texts(&format!("{}", p.pieces.min(9999)), x, top + 44, 2, sc.text);
        }
    }
    if show != Show::Drops {
        g.texts("LEVEL", x, top + 62, 1, sc.dim);
        g.texts(&format!("{:02}", level), x, top + 72, 2, sc.text);
    }
    if show == Show::Both {
        g.texts("LINES", x, top + 94, 1, sc.dim);
        g.texts(&format!("{}", p.lines.min(999)), x, top + 104, 2, sc.text);
    }
    // timed game: TIME between the stats and NEXT (everything below moves down)
    let ny = if let Some((txt, c)) = clock {
        g.texts("TIME", x, top + 126, 1, sc.dim);
        g.texts(txt, x, top + 136, 2, *c);
        top + 160
    } else {
        top + 128
    };
    g.texts("NEXT", x, ny, 1, sc.dim);
    for (cx, cy) in game::cells(p.next, 0) {
        g.block(x + cx * 10, ny + 12 + cy * 10, 10, pal(sc, p.paint.at(p.next, cx, cy)));
    }
    if p.auto_drop {
        g.texts("AUTO-DROP", x, ny + 38, 1, sc.accent);
    }
}

/// Compact two-line header in the top corners of the well (4-player versus: no room at the sides). Spawning pieces
/// use the middle columns, so they never cover it.
fn draw_top_header(g: &Gfx, sc: &Scheme, wx: i32, ww: i32, seat: &Seat, p: &game::Player, level: u8, clock: &Option<(String, Rgb)>, show: Show) {
    // an icon spans both lines on the left; "P1" sits on the first line
    let (tx, lx) = if seat.icon.is_some() { (wx + 20, wx + 20) } else { (wx + 16, wx + 1) };
    draw_tag(g, sc, wx + 1, if seat.icon.is_some() { 1 } else { 2 }, 1, seat, p.paint, false);
    let first = match show {
        Show::Both | Show::Points => format!("{:07}", p.score.min(9_999_999)),
        Show::Lines => format!("{:03} LN", p.lines.min(999)),
        Show::Drops => format!("{:04} DR", p.pieces.min(9999)),
    };
    g.texts(&first, tx, 2, 1, sc.text);
    let crowns = if seat.crowns > 0 { format!(" {}", crown_str(seat.crowns, 3)) } else { String::new() };
    let second = match show {
        Show::Both => format!("L{:02} {:03}{}", level, p.lines.min(999), crowns),
        Show::Points | Show::Lines => format!("L{:02}{}", level, crowns),
        Show::Drops => crowns.trim_start().to_string(),
    };
    g.texts(&second, lx, 12, 1, sc.dim);
    // timed game: the clock between the score and the next piece (both lines tall)
    if let Some((txt, c)) = clock {
        let (l, r) = (tx + Gfx::width("0000000", 1) + 4, wx + ww - 27);
        let s = if r - l >= Gfx::width(txt, 2) { 2 } else { 1 };
        g.textc(txt, (l + r) / 2, if s == 2 { 3 } else { 7 }, s, *c);
    }
    for (cx, cy) in game::cells(p.next, 0) {
        g.block(wx + ww - 25 + cx * 6, 3 + cy * 6, 6, pal(sc, p.paint.at(p.next, cx, cy)));
    }
}

fn draw_play(g: &Gfx, app: &App) {
    let sc = app.scheme();
    g.background(sc, app.t + 1000, LW / 2);
    let m = app.m.as_ref().unwrap();
    let clock = game_clock(m, sc);
    let show = app.show();
    for (wi, well) in m.wells.iter().enumerate() {
        let u = &app.units[wi];
        let cell = u.cell;
        let ww = well.w * cell;
        let wx = u.x0 + (u.width - ww) / 2;
        let top = WELL_BOTTOM - 20 * cell;
        // frame + well (a four flashes this well's frame white, nobody else's)
        let flash = app.flash.get(wi).map_or(false, |&f| f > 0 && f % 4 < 2);
        if flash {
            g.rect(wx - 4, top - 3, ww + 8, 20 * cell + 6, WHITE);
            g.rect(wx, top, ww, 20 * cell, sc.well_bg);
        } else {
            g.framed(wx, top, ww, 20 * cell, sc, sc.well_bg);
        }
        if sc.sun.is_some() {
            for y in 0..20 {
                g.rect(wx, top + y * cell + cell - 1, ww, 1, mix(sc.well_bg, sc.grid, 0.12));
            }
        }
        // GRID player option: dotted column lines (a shared well shows them if any of its players turned GRID on)
        if well.players.iter().any(|&pi| app.seats[app.seat_of[pi]].opts.grid) {
            let dot = mix(sc.well_bg, sc.text, 0.3);
            for c in 1..well.w {
                let x = wx + c * cell - 1;
                for y in (top + 1..top + 20 * cell).step_by(3) {
                    g.rect(x, y, 1, 1, dot);
                }
            }
        }
        // score panels: beside the well if there is room, else in the top corners
        let side = (u.width - ww) / 2;
        // first half of the players on the left (outermost first), the rest on the right
        let np = well.players.len() as i32;
        let left = (np + 1) / 2;
        let per_side = left.max(np - left).max(1);
        for (k, &pi) in well.players.iter().enumerate() {
            let k = k as i32;
            let seat = &app.seats[app.seat_of[pi]];
            if side >= 64 * per_side {
                // hug the well on both sides (a lone left panel used to sit at the screen edge)
                let x = if k < left { wx + 2 - 64 * (left - k) } else { wx + ww + 8 + 64 * (k - left) };
                draw_side_panel(g, sc, x, top, seat, &m.players[pi], well.level(), &clock, show);
            } else if np == 1 {
                draw_top_header(g, sc, wx, ww, seat, &m.players[pi], well.level(), &clock, show);
            } else {
                // no room at the sides: share the top strip
                let zw = ww / np;
                draw_top_header(g, sc, wx + zw * k, zw, seat, &m.players[pi], well.level(), &clock, show);
            }
        }
        // incoming garbage meter (red, left edge of the well)
        if well.pending > 0 {
            let h = (well.pending as i32 * cell).min(20 * cell);
            g.rect(wx - 3, WELL_BOTTOM - h, 3, h, (255, 40, 40));
        }
        let wipe = (well.clear_len - well.clear_t) as i32; // line clear: cells vanish from the middle out
        for y in 0..ROWS {
            let clearing = well.clear_t > 0 && well.clearing.contains(&y);
            for x in 0..well.w {
                let v = well.get(x, y);
                if v == 0 || y < HIDDEN {
                    continue;
                }
                if clearing {
                    let d = (2 * x - (well.w - 1)).abs(); // distance from centre in half cells
                    if d < wipe * well.w / well.clear_len as i32 + 1 {
                        continue;
                    }
                }
                let mut c = if v == game::BEDROCK { (70, 64, 60) } else if v == game::GARBAGE { GARBAGE_LEVELS[(m.garbage as usize).min(3)].2 } else { pal(sc, v - 1) };
                if well.over {
                    c = mix(c, (80, 80, 80), 0.75);
                }
                g.block(wx + x * cell, top + (y - HIDDEN) * cell, cell, c);
            }
        }
        // SHADOW player option: a hollow outline (faint fill) where each falling piece would land; drawn first, so
        // the piece itself covers it once it gets there
        for &pi in &well.players {
            let (Some(a), Some(l)) = (m.players[pi].piece, m.landing(pi)) else { continue };
            if !app.seats[app.seat_of[pi]].opts.shadow || well.over {
                continue;
            }
            let t = if cell >= 16 { 2 } else { 1 };
            for (x, y) in l.cells() {
                if y < HIDDEN {
                    continue;
                }
                let c = pal(sc, m.players[pi].paint.at(a.kind, x - l.x, y - l.y));
                let (px, py) = (wx + x * cell, top + (y - HIDDEN) * cell);
                g.rect(px, py, cell, cell, mix(c, BLACK, 0.2));
                g.rect(px + t, py + t, cell - 2 * t, cell - 2 * t, mix(sc.well_bg, c, 0.22));
            }
        }
        // falling pieces (may poke above the well while in the 2 spawn rows)
        for &pi in &well.players {
            let p = &m.players[pi];
            if let Some(a) = p.piece {
                for (x, y) in a.cells() {
                    g.block(wx + x * cell, top + (y - HIDDEN) * cell, cell, pal(sc, p.paint.at(a.kind, x - a.x, y - a.y)));
                }
            }
        }
        // X toggled auto-drop: a short note over that player's part of the well
        let np = well.players.len() as i32;
        for (k, &pi) in well.players.iter().enumerate() {
            if app.toast.get(pi).copied().unwrap_or(0) > 0 {
                let on = m.players[pi].auto_drop;
                let cx = wx + ww * (2 * k as i32 + 1) / (2 * np);
                let txt = if on { "AUTO-DROP ON" } else { "AUTO-DROP OFF" };
                let w = Gfx::width(txt, 1) + 8;
                g.rect(cx - w / 2, top + 4 * cell - 3, w, 13, BLACK);
                g.textc(txt, cx, top + 4 * cell, 1, if on { sc.accent } else { sc.text });
            }
        }
        if well.wipe_t > 0 {
            g.textc("TOPPED OUT", wx + ww / 2, top + 8 * cell, 1, sc.accent);
            g.textc("-25%", wx + ww / 2, top + 8 * cell + 12, 2, sc.text);
        }
        if well.banner.1 > 0 && well.banner.0 > 0 {
            g.textc("LEVEL BONUS", wx + ww / 2, top + 8 * cell, 1, sc.accent);
            g.textc(&format!("+{}", well.banner.0), wx + ww / 2, top + 8 * cell + 12, 2, sc.text);
        }
        if app.winner == Some(wi) {
            g.textc("WINNER!", wx + ww / 2, top + 9 * cell, 2, sc.accent);
        } else if well.over {
            g.textc("OUT", wx + ww / 2, top + 9 * cell, 2, sc.text);
        }
    }

    match app.screen {
        Screen::Countdown => {
            let n = 3 - (app.t / 50).min(2);
            g.textc(&format!("{}", n), LW / 2, 180, 8, sc.accent);
            let mut lines: Vec<String> = vec![];
            if let Some(limit) = m.time_limit {
                lines.push(format!("{} {}", LENGTHS[app.length()].0, clock_text(limit / 60)));
            }
            if m.wells.len() > 1 {
                lines.push(WIN_BY[win_by_index(app.win_rule())].3.to_string());
            }
            for (i, txt) in lines.iter().enumerate() {
                let w = Gfx::width(txt, 2) + 16;
                let y = 248 + i as i32 * 26;
                g.rect(LW / 2 - w / 2, y, w, 26, BLACK);
                g.textc(txt, LW / 2, y + 6, 2, sc.text);
            }
        }
        Screen::Play if app.t < 40 && app.winner.is_none() => g.textc("GO!", LW / 2, 180, 6, sc.accent),
        Screen::Play if m.time_limit.is_some() && app.winner.is_some() => {
            g.rect(LW / 2 - 90, 160, 180, 50, BLACK);
            g.textc("TIME!", LW / 2, 166, 6, sc.accent);
        }
        Screen::Paused => {
            g.rect(LW / 2 - 130, 150, 260, 86, BLACK);
            g.textc("PAUSED", LW / 2, 160, 4, sc.accent);
            let k = app.ctrls.get(app.pauser).map_or(Kind::Xbox, |c| c.kind);
            let t = format!("{}/{}: RESUME   {}: LOBBY", k.button(B_A), k.button(B_START), k.button(B_SELECT));
            g.textc(&t, LW / 2, 200, 1, sc.text);
            // controllers of this round that are switched off
            let off: Vec<String> =
                app.seats.iter().filter(|s| app.ctrls.get(s.ctrl).is_some_and(|c| !c.connected)).map(|s| format!("P{}", s.num)).collect();
            if !off.is_empty() {
                g.textc(&format!("{} CONTROLLER OFF: TURN IT BACK ON", off.join(" ")), LW / 2, 218, 1, sc.accent);
            }
        }
        _ => {}
    }
}

fn draw_results(g: &Gfx, app: &App) {
    let sc = app.scheme();
    g.background(sc, app.t, LW / 2);
    let m = app.m.as_ref().unwrap();
    g.textc(&format!("ROUND {}", app.rounds), LW / 2, 14, 2, sc.dim);
    let headline = match app.winner {
        Some(w) if w != usize::MAX => {
            let names: Vec<String> = m.wells[w].players.iter().map(|&pi| seat_label(&app.seats[app.seat_of[pi]])).collect();
            format!("{} WINS!", names.join(" + "))
        }
        _ => "GAME OVER".to_string(),
    };
    let hs = [4, 3, 2, 1].into_iter().find(|&k| Gfx::width(&headline, k) <= LW - 20).unwrap_or(1);
    g.textc(&headline, LW / 2, 40 + (4 - hs) * 4, hs, sc.accent);
    if m.wells.len() > 1 {
        let sub = WIN_BY[win_by_index(app.win_rule())].3;
        let sub = if app.mode == Mode::Timed { format!("TIMED {}. {}", LENGTHS[app.length()].0, sub) } else { sub.to_string() };
        g.textc(&sub, LW / 2, 76, 1, sc.dim);
    }
    let show = app.show();
    let mut rows: Vec<usize> = (0..m.players.len()).collect();
    if show == Show::Drops {
        rows.sort_by_key(|&pi| std::cmp::Reverse(m.players[pi].pieces));
    } else if app.win_rule() == WinBy::Lines {
        rows.sort_by_key(|&pi| std::cmp::Reverse((m.players[pi].lines, m.players[pi].score)));
    } else {
        rows.sort_by_key(|&pi| std::cmp::Reverse(m.players[pi].score));
    }
    g.texts("PLAYER", 90, 100, 1, sc.dim);
    // columns by what this round counts (Show): the first at 190, level at 380
    let (first, second): (&str, Option<&str>) = match show {
        Show::Both => ("POINTS", Some("LINES")),
        Show::Points => ("POINTS", None),
        Show::Lines => ("LINES", None),
        Show::Drops => ("DROPPED", None),
    };
    g.texts(first, 210, 100, 1, sc.dim);
    if let Some(t) = second {
        g.texts(t, 310, 100, 1, sc.dim);
    }
    if show != Show::Drops {
        g.texts("LEVEL", 380, 100, 1, sc.dim);
    }
    g.texts("CROWNS", 450, 100, 1, sc.dim);
    for (r, &pi) in rows.iter().enumerate() {
        let p = &m.players[pi];
        let seat = &app.seats[app.seat_of[pi]];
        let y = 120 + r as i32 * 34;
        let c = pal(sc, p.paint.main());
        g.block(70, y, 14, c);
        let tw = draw_tag(g, sc, 90, y, 2, seat, p.paint, false);
        if let Some((_, name)) = seat_profile(seat) {
            let short: String = name.chars().take(12).collect();
            g.texts(&short, 90 + tw + 6, y + 4, 1, c);
        }
        let v = match show {
            Show::Both | Show::Points => format!("{:07}", p.score),
            Show::Lines => format!("{}", p.lines),
            Show::Drops => format!("{}", p.pieces),
        };
        g.texts(&v, if matches!(show, Show::Lines | Show::Drops) { 210 } else { 190 }, y, 2, sc.text);
        if app.new_best.get(pi).copied().unwrap_or(false) {
            g.texts("NEW BEST!", 190, y + 17, 1, sc.accent);
        }
        if show == Show::Both {
            g.texts(&format!("{}", p.lines), 310, y, 2, sc.text);
        }
        if show != Show::Drops {
            g.texts(&format!("{}", m.wells[p.well].level()), 380, y, 2, sc.text);
        }
        g.texts(&crown_str(seat.crowns, 10), 450, y, 2, sc.accent);
    }
    if app.t > 30 && (app.t / 30) % 2 == 0 {
        g.textc("A: PLAY AGAIN     B: LOBBY", LW / 2, 330, 1, sc.text);
    }
}

fn render(g: &Gfx, app: &App) {
    draw(g, app);
    unsafe {
        SDL_RenderPresent(g.r);
    }
}

fn draw(g: &Gfx, app: &App) {
    unsafe {
        SDL_SetRenderDrawColor(g.r, 0, 0, 0, 255);
        SDL_RenderClear(g.r);
    }
    match app.screen {
        Screen::Title => draw_title(g, app),
        Screen::Attract => draw_attract(g, app),
        Screen::Options => draw_options(g, app),
        Screen::Colors => extras::draw_colors(g, app),
        Screen::Emoji => extras::draw_emoji(g, app),
        Screen::Pictures => extras::draw_pictures(g, app),
        Screen::Scores => draw_attract(g, app),
        Screen::Lobby => draw_lobby(g, app),
        Screen::Countdown | Screen::Play | Screen::Paused => draw_play(g, app),
        Screen::Results => draw_results(g, app),
        Screen::News => draw_news(g, app),
    }
}

// ---------------------------------------------------------------- main loop

/// A new controller; one that drops out mid-game and comes back (new id) takes over its old seat.
fn add_ctrl(app: &mut App, new: Ctrl) {
    let orphan = app.seats.iter().map(|s| s.ctrl).find(|&ci| !app.ctrls[ci].connected);
    match orphan {
        Some(ci) => app.ctrls[ci] = new,
        None => app.ctrls.push(new),
    }
}

/// Unmapped joystick buttons, in the usual XInput-like order: 0 A, 1 B, 2 X, 3 Y, 4 LB, 5 RB, 6 Select, 7 Start.
/// (A pad with another order: put its line from the SDL controller database in gamecontrollerdb.txt.)
fn joy_bit(b: u8) -> u16 {
    match b {
        0 => B_A,
        1 => B_B,
        2 => B_X,
        3 => B_Y,
        4 => B_LB,
        5 => B_RB,
        6 => B_SELECT,
        7 => B_START,
        _ => 0,
    }
}

/// A controller is going away: if it belongs to a player in a round, that round pauses (`App::lost`).
/// Why the game quit, one line per quit in ~/.local/state/fourtris-quit.log (2026-12-28: finding unexplained quits).
fn quit_log(why: &str) {
    use std::io::Write;
    let Some(home) = std::env::var_os("HOME") else { return };
    let dir = std::path::Path::new(&home).join(".local/state");
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("fourtris-quit.log")) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "{t} {why}");
    }
}

fn lost_ctrl(app: &mut App, src: Src) {
    let Some(ci) = app.ctrls.iter().position(|c| c.src == src && c.connected) else { return };
    let in_round = matches!(app.screen, Screen::Play | Screen::Countdown);
    if in_round && app.seat_of.iter().any(|&si| app.seats.get(si).is_some_and(|s| s.ctrl == ci)) {
        app.lost = Some(ci);
    }
}

fn handle_event(app: &mut App, ev: &Event) {
    match ev.kind() {
        EVENT_QUIT => {
            quit_log("SDL quit event (window closed or SIGTERM, e.g. pad-exit / close-games)");
            app.quit = true
        }
        EVENT_KEY_DOWN | EVENT_KEY_UP => {
            let down = ev.kind() == EVENT_KEY_DOWN;
            if ev.key_repeat() {
                return;
            }
            let sc = ev.key_scancode();
            if !down {
                // release whatever this key pressed when it went down (the screen may have changed since)
                for c in app.ctrls.iter_mut().filter(|c| matches!(c.src, Src::Key(_))) {
                    c.key(sc, None);
                }
                return;
            }
            // Esc: quit on the title, pause/resume in game, back everywhere else (keyboard player 1's B)
            let key = if sc == SC_ESCAPE {
                match app.screen {
                    Screen::Title => {
                        quit_log("Esc on the title");
                        app.quit = true;
                        return;
                    }
                    Screen::Play | Screen::Paused | Screen::Countdown => Some((0, B_START)),
                    _ => Some((0, B_B)),
                }
            } else {
                key_bit(sc)
            };
            if let Some((k, bit)) = key {
                let ci = match app.ctrls.iter().position(|c| c.src == Src::Key(k)) {
                    Some(i) => i,
                    None => {
                        let kind = if k == 0 { Kind::Key1 } else { Kind::Key2 };
                        app.ctrls.push(Ctrl::new(Src::Key(k), kind, null_mut(), null_mut()));
                        app.ctrls.len() - 1
                    }
                };
                app.ctrls[ci].key(sc, Some(bit));
            }
        }
        EVENT_GAMEPAD_ADDED => {
            let id = ev.pad_which();
            if app.ctrls.iter().any(|c| c.src == Src::Pad(id)) {
                return;
            }
            let pad = unsafe { SDL_OpenGamepad(id) };
            add_ctrl(app, Ctrl::new(Src::Pad(id), Kind::of_pad(pad), pad, null_mut()));
        }
        EVENT_JOYSTICK_ADDED => {
            // every controller arrives here too; only the ones SDL cannot map are used raw
            let id = ev.pad_which();
            if unsafe { SDL_IsGamepad(id) } || app.ctrls.iter().any(|c| c.src == Src::Joy(id)) {
                return;
            }
            let joy = unsafe { SDL_OpenJoystick(id) };
            if !joy.is_null() {
                add_ctrl(app, Ctrl::new(Src::Joy(id), Kind::Joystick, null_mut(), joy));
            }
        }
        EVENT_JOYSTICK_REMOVED => {
            let id = ev.pad_which();
            lost_ctrl(app, Src::Joy(id));
            if let Some(c) = app.ctrls.iter_mut().find(|c| c.src == Src::Joy(id)) {
                if !c.joy.is_null() {
                    unsafe { SDL_CloseJoystick(c.joy) };
                    c.joy = null_mut();
                }
                c.connected = false;
                c.btn = 0;
                c.stick = 0;
            }
        }
        EVENT_JOYSTICK_BUTTON_DOWN | EVENT_JOYSTICK_BUTTON_UP => {
            let id = ev.pad_which();
            if let Some(c) = app.ctrls.iter_mut().find(|c| c.src == Src::Joy(id)) {
                let bit = joy_bit(ev.pad_button());
                if bit != 0 {
                    c.press(bit, ev.kind() == EVENT_JOYSTICK_BUTTON_DOWN);
                }
            }
        }
        EVENT_JOYSTICK_HAT_MOTION => {
            let id = ev.pad_which();
            if let Some(c) = app.ctrls.iter_mut().find(|c| c.src == Src::Joy(id)) {
                let v = ev.hat_value();
                for (hat, bit) in [(HAT_UP, B_UP), (HAT_DOWN, B_DOWN), (HAT_LEFT, B_LEFT), (HAT_RIGHT, B_RIGHT)] {
                    c.press(bit, v & hat != 0);
                }
            }
        }
        EVENT_JOYSTICK_AXIS_MOTION => {
            let id = ev.pad_which();
            let axis = ev.pad_axis();
            if axis < 2 {
                if let Some(c) = app.ctrls.iter_mut().find(|c| c.src == Src::Joy(id)) {
                    c.stick_axis(axis == 0, ev.pad_axis_value() as i32);
                }
            }
        }
        EVENT_GAMEPAD_REMOVED => {
            let id = ev.pad_which();
            lost_ctrl(app, Src::Pad(id));
            if let Some(c) = app.ctrls.iter_mut().find(|c| c.src == Src::Pad(id)) {
                if !c.pad.is_null() {
                    unsafe { SDL_CloseGamepad(c.pad) };
                    c.pad = null_mut();
                }
                c.connected = false;
                c.btn = 0;
                c.stick = 0;
                c.trig = [0, 0];
            }
        }
        EVENT_GAMEPAD_BUTTON_DOWN | EVENT_GAMEPAD_BUTTON_UP => {
            let id = ev.pad_which();
            if let Some(c) = app.ctrls.iter_mut().find(|c| c.src == Src::Pad(id)) {
                let bit = pad_bit(c.pad, ev.pad_button());
                if bit != 0 {
                    c.press(bit, ev.pad_down());
                }
            }
        }
        EVENT_GAMEPAD_AXIS_MOTION => {
            let id = ev.pad_which();
            let axis = ev.pad_axis();
            if axis == AXIS_LEFT_TRIGGER || axis == AXIS_RIGHT_TRIGGER {
                // 0..32767 -> 0..255 (auto-drop speed)
                let v = (ev.pad_axis_value() as i32).clamp(0, 32767) >> 7;
                if let Some(c) = app.ctrls.iter_mut().find(|c| c.src == Src::Pad(id)) {
                    c.trig[(axis == AXIS_RIGHT_TRIGGER) as usize] = v as u8;
                }
                return;
            }
            if axis != AXIS_LEFTX && axis != AXIS_LEFTY {
                return;
            }
            if let Some(c) = app.ctrls.iter_mut().find(|c| c.src == Src::Pad(id)) {
                c.stick_axis(axis == AXIS_LEFTX, ev.pad_axis_value() as i32);
            }
        }
        _ => {}
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    if has("--help") || has("-h") {
        println!("fourtris [--windowed] [--no-vsync] [--no-music] [--preview|--preview-pairs|--preview-big|--preview-coop|--preview-timed N] [--colors a,b,c,d] [--lobby [--google-demo]] [--scores] [--options] [--shot FILE.bmp [TICKS]]\n  --shot: run TICKS game ticks (default 900) headless, save one frame, exit (with SDL_VIDEO_DRIVER=offscreen)\n  music: MP3s in the config folder's music/ (Options > MUSIC); --no-music = silent");
        return;
    }
    let windowed = has("--windowed");
    let vsync = !has("--no-vsync");
    unsafe {
        SDL_SetHint(c"SDL_APP_ID".as_ptr(), c"fourtris".as_ptr());
        SDL_SetHint(c"SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS".as_ptr(), c"1".as_ptr());
        SDL_SetHint(c"SDL_VIDEO_MINIMIZE_ON_FOCUS_LOSS".as_ptr(), c"0".as_ptr());
        // extra controller mappings (SDL community database format): gamecontrollerdb.txt next to the program or in
        // the config folder; SDL's own built-in list covers the common pads
        let db = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("gamecontrollerdb.txt")))
            .filter(|p| p.exists())
            .or_else(|| stats::config_dir().map(|d| d.join("gamecontrollerdb.txt")).filter(|p| p.exists()));
        if let Some(p) = db.and_then(|p| std::ffi::CString::new(p.to_string_lossy().into_owned()).ok()) {
            SDL_SetHint(c"SDL_GAMECONTROLLERCONFIG_FILE".as_ptr(), p.as_ptr());
        }
        if !SDL_Init(INIT_VIDEO | INIT_GAMEPAD | INIT_AUDIO) {
            eprintln!("fourtris: SDL_Init failed: {}", sdl::error());
            std::process::exit(1);
        }
    }
    let flags = if windowed { WINDOW_RESIZABLE } else { WINDOW_FULLSCREEN };
    let win = unsafe { SDL_CreateWindow(c"Fourtris".as_ptr(), 1280, 720, flags) };
    if win.is_null() {
        eprintln!("fourtris: window: {}", sdl::error());
        std::process::exit(1);
    }
    let ren = unsafe { SDL_CreateRenderer(win, null()) };
    if ren.is_null() {
        eprintln!("fourtris: renderer: {}", sdl::error());
        std::process::exit(1);
    }
    unsafe {
        SDL_SetRenderVSync(ren, if vsync { 1 } else { 0 });
        SDL_SetRenderLogicalPresentation(ren, LW, LH, LOGICAL_PRESENTATION_INTEGER_SCALE);
        if !windowed {
            SDL_HideCursor();
        }
        SDL_RaiseWindow(win);
    }
    let spec = AudioSpec { format: AUDIO_F32, channels: 1, freq: RATE };
    let stream = unsafe { SDL_OpenAudioDeviceStream(AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec, null(), null_mut()) };
    if stream.is_null() {
        eprintln!("fourtris: no audio ({}), playing silent", sdl::error());
    } else {
        unsafe { SDL_ResumeAudioStreamDevice(stream) };
    }
    let settings = Settings::load();
    let session_start = stats::now();
    custom::load();
    if !has("--shot") {
        upload::start();
        hub::sync(); // Fourtris Hub: share + fetch pooled scores (no hub.txt = nothing)
    }
    let music = if has("--no-music") { None } else { music::Music::start(settings.music.clone()) };
    let mut app = App {
        pauser: 0,
        screen: Screen::Title,
        t: 0,
        menu: 0,
        opt: 0,
        page: 0,
        page_t: 0,
        mixer: Mixer { stream, voices: vec![], lfsr: 1, on: settings.sfx, buf: vec![] },
        settings,
        ctrls: vec![],
        seats: vec![],
        mode: Mode::Versus,
        m: None,
        seat_of: vec![],
        units: vec![],
        rounds: 0,
        winner: None,
        flash: vec![],
        toast: vec![],
        quit: false,
        music,
        qr: UploadQr::start(),
        ex: extras::Ex::default(),
        evs: vec![],
        seed: 0x9E3779B97F4A7C15,
        start_t: 0,
        clock: 0,
        stats: stats::load(session_start),
        accounts: load_accounts(),
        prefs: load_prefs(),
        session_start,
        new_best: vec![],
        lost: None,
    };
    // --preview[-pairs|-big|-coop] N: straight into a round with N idle players (layout screenshots, no pads needed)
    let preview = args.iter().position(|a| a.starts_with("--preview"));
    if let Some(i) = preview {
        let n: u8 = args.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(4).clamp(1, 4);
        // --colors a,b,c,d: lobby colour choice per preview player (0..7 scheme colours, 8.. art::SKINS)
        let colors: Vec<u8> = args
            .iter()
            .position(|a| a == "--colors")
            .and_then(|j| args.get(j + 1))
            .map(|v| v.split(',').filter_map(|x| x.parse().ok()).filter(|&c: &u8| (c as usize) < art::choices()).collect())
            .unwrap_or_default();
        // --pads xbox,ps5,switch,key: controller kind per preview player (button names on the cards)
        let kinds: Vec<Kind> = args
            .iter()
            .position(|a| a == "--pads")
            .and_then(|j| args.get(j + 1))
            .map(|v| {
                v.split(',')
                    .map(|x| match x {
                        "ps3" => Kind::PlayStation(3),
                        "ps4" => Kind::PlayStation(4),
                        "ps5" | "ps" => Kind::PlayStation(5),
                        "switch" => Kind::Nintendo,
                        "steam" => Kind::Steam,
                        "joy" => Kind::Joystick,
                        "key" | "key1" => Kind::Key1,
                        "key2" => Kind::Key2,
                        _ => Kind::Xbox,
                    })
                    .collect()
            })
            .unwrap_or_default();
        app.mode = match args[i].as_str() {
            "--preview-pairs" => Mode::Pairs,
            "--preview-big" => Mode::Big,
            "--preview-timed" => Mode::Timed,
            _ => Mode::Versus,
        };
        for k in 0..n {
            let kind = kinds.get(k as usize).copied().unwrap_or(Kind::Xbox);
            app.ctrls.push(Ctrl::new(Src::Key(10 + k), kind, null_mut(), null_mut()));
            app.seats.push(Seat {
                ctrl: app.ctrls.len() - 1,
                slot: k,
                color: colors.get(k as usize).copied().unwrap_or(k),
                ready: !has("--unready"), // --unready: cards show their prompts
                num: k + 1,
                crowns: k as u32,
                opts: PlayerOpts { auto_drop: k % 2 == 1, grid: k == 0 || k == 3, drop_key: (k % 3) as u8, shadow: k == 0 || k == 2, kid: false },
                menu: None,
                pick: None,
                icon: Some(std::env::var("FOURTRIS_PREVIEW_ICONS").ok().and_then(|v| v.split(',').nth(k as usize).and_then(|x| x.trim().parse().ok())).unwrap_or(k as usize * 7) % icon_count()),
                google: Google::Off,
            });
        }
        if has("--lobby") {
            // lobby with player 1's options panel open (on GRID)
            app.screen = Screen::Lobby;
            app.seats[0].ready = false;
            app.seats[0].menu = Some(0);
            if has("--pick") {
                app.seats[0].pick = Some(3); // ICON dropdown open
            }
            if has("--google-demo") && app.seats.len() > 1 {
                // what the sign-in card looks like (no helper runs)
                app.seats[1].google = Google::Code {
                    user: "ABCD-EFGH".into(),
                    device: String::new(),
                    interval: 5,
                    next: u64::MAX,
                    until: u64::MAX,
                    child: None,
                };
            }
        } else {
            app.start_match();
        }
    }
    // release notes once after an update (not in --shot runs unless --news)
    if (!has("--shot") && !notes::unseen().is_empty()) || has("--news") {
        app.screen = Screen::News;
    }
    if has("--scores") {
        app.screen = Screen::Scores; // --scores N = page N (0-based)
        app.page = args.iter().position(|a| a == "--scores").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(0);
    }
    if has("--attract") {
        app.screen = Screen::Attract; // with --shot N: N / 480 = which page
    }
    if has("--paused") {
        app.screen = Screen::Paused; // with --preview: the pause box
    }
    for (flag, scr) in [("--mycolors", Screen::Colors), ("--emoji", Screen::Emoji), ("--pictures", Screen::Pictures)] {
        if has(flag) {
            app.screen = scr;
            app.ex.emoji = (0..custom::icon_count()).find(|&k| custom::icon_group(k).is_some()).unwrap_or(0);
        }
    }
    if has("--kb") {
        app.open_kb(extras::KbFor::Color, "MY COLOR");
    }
    if has("--color-edit") {
        app.screen = Screen::Colors;
        app.ex.col = Some(extras::ColEdit { idx: None, a: (255, 41, 160), b: Some((0, 229, 255)), name: "NEON".into(), row: 1, grid: Some((2, 20)), confirm: false });
    }
    if has("--options") {
        app.screen = Screen::Options;
        app.opt = args.iter().position(|a| a == "--options").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(4);
    }
    // --shot FILE [TICKS]: deterministic layout check without a TV; garbage on shows the meter and grey rows
    if let Some(i) = args.iter().position(|a| a == "--shot") {
        let file = std::ffi::CString::new(args.get(i + 1).cloned().unwrap_or_else(|| "fourtris.bmp".into())).unwrap();
        let ticks: u32 = args.get(i + 2).and_then(|v| v.parse().ok()).unwrap_or(900);
        let feed = |app: &mut App, n: u32| {
            if let Some(m) = app.m.as_mut() {
                let on = m.garbage > 0 && m.wells.len() > 1;
                for w in m.wells.iter_mut() {
                    w.pending = if on { n } else { 0 };
                }
            }
        };
        for t in 0..ticks {
            app.update();
            if t == ticks / 2 {
                feed(&mut app, 2); // rises at that well's next lock
            }
        }
        feed(&mut app, 3); // shows the meter
        let g = Gfx { r: ren };
        draw(&g, &app);
        unsafe {
            let surf = SDL_RenderReadPixels(ren, null());
            if surf.is_null() || !SDL_SaveBMP(surf, file.as_ptr()) {
                eprintln!("fourtris: shot: {}", sdl::error());
                std::process::exit(1);
            }
            SDL_DestroySurface(surf);
            SDL_Quit();
        }
        return;
    }

    // Timing: with vsync on a ~60 Hz display we run exactly one game tick per displayed frame (lowest latency,
    // perfectly even motion). Otherwise a fixed 60 Hz accumulator drives the ticks.
    let hz = unsafe {
        let mode = SDL_GetCurrentDisplayMode(SDL_GetDisplayForWindow(win));
        if mode.is_null() {
            0.0
        } else {
            (*mode).refresh_rate
        }
    };
    let locked = vsync && (59.0..=61.0).contains(&hz);
    let tick_ns: u64 = 1_000_000_000 / 60;
    let mut acc: u64 = 0;
    let mut last = unsafe { SDL_GetTicksNS() };
    let g = Gfx { r: ren };
    let mut ev = Event::new();
    while !app.quit {
        // input is read right before the tick that uses it
        while unsafe { SDL_PollEvent(&mut ev) } {
            // F11 or Alt+Enter: full screen <-> window
            if ev.kind() == EVENT_KEY_DOWN
                && !ev.key_repeat()
                && (ev.key_scancode() == SC_F11 || (ev.key_scancode() == SC_RETURN && ev.key_mod() & KMOD_ALT != 0))
            {
                unsafe {
                    let full = SDL_GetWindowFlags(win) & WINDOW_FULLSCREEN == 0;
                    SDL_SetWindowFullscreen(win, full);
                    if full {
                        SDL_HideCursor();
                    } else {
                        SDL_ShowCursor();
                    }
                }
                continue;
            }
            handle_event(&mut app, &ev);
        }
        let now = unsafe { SDL_GetTicksNS() };
        let ticks = if locked {
            1
        } else {
            acc += now - last;
            let n = (acc / tick_ns).min(4);
            acc -= n * tick_ns;
            if acc > tick_ns * 4 {
                acc = 0;
            }
            n
        };
        last = now;
        for i in 0..ticks {
            app.update();
            if i == 0 {
                for c in app.ctrls.iter_mut() {
                    c.pressed = 0;
                }
            }
            if app.quit {
                break;
            }
        }
        render(&g, &app);
        app.mixer.pump();
        if !vsync {
            // no vsync: sleep most of the time left in this tick, never longer
            let spent = unsafe { SDL_GetTicksNS() } - now;
            if spent + 2_000_000 < tick_ns {
                unsafe { SDL_DelayNS(tick_ns - spent - 2_000_000) };
            }
        }
    }
    if let Some(m) = app.music.as_mut() {
        m.set(false);
    }
    // let the pause request go out before we exit
    std::thread::sleep(std::time::Duration::from_millis(300));
    unsafe {
        SDL_DestroyRenderer(ren);
        SDL_DestroyWindow(win);
        SDL_Quit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_keyboard_rotates_with_up_and_drops_with_space() {
        let mut c = Ctrl::new(Src::Key(0), Kind::Key1, null_mut(), null_mut());
        c.press(B_UP, true);
        let i = c.input();
        assert!(i.a && i.a_pressed && !i.up_pressed, "Up rotates on the keyboard");
        c.pressed = 0;
        c.press(B_UP, false);
        c.press(B_DROP, true);
        let i = c.input();
        assert!(i.up_pressed && i.trigger == 255 && !i.a, "Space drops (tap and hold)");
        // a pad's Up is still the drop
        let mut p = Ctrl::new(Src::Pad(1), Kind::Xbox, null_mut(), null_mut());
        p.born -= SETTLE;
        p.press(B_UP, true);
        assert!(p.input().up_pressed && !p.input().a);
    }

    #[test]
    fn a_pad_waking_up_cannot_press_for_a_moment() {
        // 8BitDo pads waking from sleep can report Select+Start at once: that quit the game (2026-12-28)
        let mut p = Ctrl::new(Src::Pad(2), Kind::Xbox, null_mut(), null_mut());
        p.press(B_SELECT, true);
        p.press(B_START, true);
        assert!(p.held() == 0 && p.pressed == 0);
        p.born -= SETTLE;
        p.press(B_START, true);
        assert!(p.held() & B_START != 0 && p.pressed & B_START != 0);
    }

    #[test]
    fn a_key_up_releases_what_its_key_down_pressed() {
        // Esc is B in a menu but nothing on the title screen: its key-up must still release B (it used to stick,
        // and a stuck B spun the piece every 15 frames)
        let mut c = Ctrl::new(Src::Key(0), Kind::Key1, null_mut(), null_mut());
        c.key(SC_ESCAPE, Some(B_B));
        assert!(c.input().b);
        c.key(SC_ESCAPE, None);
        assert!(!c.input().b, "B released");
        // two keys for one button: B stays held until both are up
        c.key(SC_LCTRL, Some(B_B));
        c.key(SC_Z, Some(B_B));
        c.key(SC_Z, None);
        assert!(c.input().b, "Ctrl still holds B");
        c.key(SC_LCTRL, None);
        assert!(!c.input().b);
        // a key-up with no key-down (Alt+Enter's Enter goes to the full screen switch) changes nothing
        c.key(SC_X, Some(B_A));
        c.key(SC_RETURN, None);
        assert!(c.input().a);
    }

    #[test]
    fn keys_and_prompts() {
        assert_eq!(key_bit(SC_SPACE), Some((0, B_DROP)));
        assert_eq!(key_bit(SC_RETURN), Some((0, B_A)));
        assert_eq!(key_bit(SC_LCTRL), Some((0, B_B)));
        assert_eq!(key_bit(SC_W), Some((1, B_UP)));
        assert_eq!(key_bit(SC_ESCAPE), None); // handled by screen (back / pause / quit)
        assert_eq!(Kind::PlayStation(5).button(B_A), "×");
        assert_eq!(Kind::PlayStation(4).button(B_SELECT), "SHARE");
        assert_eq!(Kind::Nintendo.button(B_START), "+");
        assert_eq!(Kind::Key1.button(B_A), "ENTER");
        for c in "×○□△".chars() {
            assert_ne!(glyph(c), [0; 7], "{} has a glyph", c);
        }
    }

    #[test]
    fn clock() {
        assert_eq!(clock_text(1800), "30:00");
        assert_eq!(clock_text(59), "0:59");
    }
}

/// Crown row: one `^` per crown while that fits in `room` (and under 10), else a single crown and the count ("^12").
fn crown_str(n: u32, room: u32) -> String {
    if n >= 10 || n > room { format!("^{}", n) } else { "^".repeat(n as usize) }
}
