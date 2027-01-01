//! Fourtris rules: pure logic, no SDL. One `Match` = one round: 1..4 players in their own wells (Versus) or pairs
//! sharing a 12-wide well (Co-op).
//!
//! Rules = NES Tengen Tetris. Sources: TetrisWiki "Tetris (NES, Tengen)" (scoring, bonuses, levels) and our own
//! disassembly of the cartridge (owner's dump, 2026-12-22; addresses in ROM space $8000-$FFFF):
//! - gravity: frames per row from $9B36 (33 28 24 20 17 14 11 9 7 6 5 5 4 4 3 4 3 3); levels 10-16 alternate with the
//!   level below by the piece's row and mask $9B5A (1 0 1 0 3 1 3 0) = 5.5 5 4.5 4 3.75 3.5 3.25 3. Co-op uses its own
//!   whole-number table $9B48 (33 28 24 20 18 17 16 15 14 13 12 11 10 9 8 7 6 5). Code $9AEE.
//! - sideways ($8073): move on press; held: auto-repeat when a counter reaches 11 (10 frames after the press), then
//!   reload 5 (every 6 frames); blocked: counter 9 (retry every 2). No auto-repeat, and no fresh tap, while Down is held.
//! - rotation ($836B): B = index+1 = counter-clockwise, A = index-1 = clockwise; blocked -> try one column left, else
//!   no rotation. Held A/B auto-rotates every 15 frames ($80B9). Shapes ($86C3) match `cells()` below.
//! - soft drop ($80F1): only with Down held and Left/Right not held. Step delay starts at 5 frames and shrinks by 1 per
//!   step down to 1 (5,4,3,2,1,1,...); never slower than gravity. A piece scores double only if the soft drop was at
//!   full speed (delay < 2) when it landed ($9A17).
//! - spawn ($9929): next frame after a lock, first fall after 20 frames (48 for a game's first piece); pieces uniform
//!   random 1..7 ($993B). Lock = the moment a fall is blocked (no lock delay).
//! - line clear: the player freezes 29 frames ($87C4), 33 in co-op, where it freezes both players.
//! - top out: a piece locks while its top is still in the 2 hidden rows ($83CE).
//! - score per piece min(d*r*(r+h), 999), r = level+1, h = height (0 = floor) of the lowest point where the piece rests
//!   on the stack/floor ($8658); line bonuses 100/400/900/2500 paid at each level mark; levels every 30 lines x5, then 50.
//! Deliberate changes (owner: "no slow downs or glitchy drops"): no lag frames ever; holding Down never carries into
//! the next piece (the cart restarts it at a 20-frame delay); a sideways move does not add 2 frames to gravity
//! ($862E: in versus that delay can land on the *other* player's piece).

pub const ROWS: i32 = 22; // 2 hidden spawn rows + 20 visible
pub const HIDDEN: i32 = 2;
pub const MAX_LEVEL: u8 = 17;
pub const GRAV: [u8; 18] = [33, 28, 24, 20, 17, 14, 11, 9, 7, 6, 5, 5, 4, 4, 3, 4, 3, 3];
pub const GRAV_MASK: [u8; 18] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 3, 1, 3, 0];
pub const GRAV_COOP: [u8; 18] = [33, 28, 24, 20, 18, 17, 16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5];
pub const DAS_FIRST: u8 = 11;
pub const DAS_RELOAD: u8 = 5;
pub const DAS_BLOCKED: u8 = 9;
pub const ROT_REPEAT: u8 = 15;
pub const SOFT_START: u8 = 5;
pub const SPAWN_DELAY: u8 = 20;
pub const FIRST_SPAWN_DELAY: u8 = 48;
pub const CLEAR_FRAMES: u16 = 29;
pub const CLEAR_FRAMES_COOP: u16 = 33;
pub const LINE_BONUS: [u64; 4] = [100, 400, 900, 2500];
/// Per-player option "auto-drop" (not a Tengen rule; off by default, X toggles it in game): one tap of Up sends the
/// piece to the floor at 1.25 rows per frame (1.25x the cart's fastest soft drop), and the analog triggers drop it at
/// a speed set by how far they are squeezed (TRIGGER_MIN..1.25 rows per frame, pressure squared). Down stays the
/// cart's soft drop.
/// Garbage option levels CRAP, SHIT, DIARRHEA (1..=3, 0 = off): rows sent to every other well for a 1/2/3/4-line
/// clear (your own clears cancel incoming first). Each level throws more.
pub const GARBAGE_SEND: [[u32; 4]; 3] = [[0, 1, 2, 4], [1, 2, 3, 6], [2, 3, 5, 8]];
/// Timed games: frames a wiped well pauses after a top out.
pub const WIPE_FRAMES: u16 = 60;
/// Cell value of a garbage block (player colours are 1..=8).
pub const GARBAGE: u8 = 99;

/// Cell value of a bedrock block (2026-12-23, LAST STANDING): solid rows with no gap that never clear.
pub const BEDROCK: u8 = 98;

/// Bedrock flood: rows each other well's floor rises for a 1/2/3/4-line clear.
pub const BEDROCK_SEND: [u32; 4] = [0, 0, 1, 2];
pub const AUTO_DROP_NUM: u8 = 5;
pub const AUTO_DROP_DEN: u8 = 4;
/// Trigger drop speed in 1/256 rows per frame: TRIGGER_MIN at the lightest squeeze, + TRIGGER_SPAN x pressure².
pub const TRIGGER_MIN: u16 = 26; // ~0.1 rows/frame
pub const TRIGGER_SPAN: u16 = 294; // full squeeze: 26 + 294 = 320 = 1.25 rows/frame
/// Trigger readings below this (0..255) count as released.
pub const TRIGGER_DEAD: u8 = 20;

/// Trigger drop speed (1/256 rows per frame) for a trigger reading (0..255); 0 = released.
pub fn trigger_rate(t: u8) -> u16 {
    if t < TRIGGER_DEAD {
        return 0;
    }
    let f = (t - TRIGGER_DEAD) as u32 * 255 / (255 - TRIGGER_DEAD) as u32; // 0..255 past the dead zone
    TRIGGER_MIN + (TRIGGER_SPAN as u32 * f * f / (255 * 255)) as u16
}

/// Frames the piece stays on its current row (`y` in our rows; the cart's row is y+4, same parity mod 4).
pub fn speed(level: u8, y: i32, coop: bool) -> u8 {
    let l = level.min(MAX_LEVEL) as usize;
    if coop {
        return GRAV_COOP[l];
    }
    if l < 10 {
        return GRAV[l];
    }
    let row = ((y + 4) & 0xff) as u8;
    let hit = row & GRAV_MASK[l] != 0;
    let this = if l < 16 { !hit } else { hit };
    if this {
        GRAV[l]
    } else {
        GRAV[l - 1]
    }
}

/// Piece kinds, index = 0..7
pub const KINDS: [char; 7] = ['I', 'O', 'T', 'L', 'J', 'S', 'Z'];
const SPAWN: [&[&str]; 7] = [
    &["####"],
    &["##", "##"],
    &["###", ".#."],
    &["###", "#.."],
    &["###", "..#"],
    &[".##", "##."],
    &["##.", ".##"],
];

/// Cells (x, y) of `kind` in rotation state `rot` (0..3, clockwise), relative to the bounding box top-left.
pub fn cells(kind: u8, rot: u8) -> [(i32, i32); 4] {
    let mut c = [(0i32, 0i32); 4];
    let mut n = 0;
    for (y, row) in SPAWN[kind as usize].iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if ch == '#' {
                c[n] = (x as i32, y as i32);
                n += 1;
            }
        }
    }
    for _ in 0..(rot % 4) {
        let h = c.iter().map(|p| p.1).max().unwrap() + 1;
        for p in c.iter_mut() {
            *p = (h - 1 - p.1, p.0);
        }
    }
    let mx = c.iter().map(|p| p.0).min().unwrap();
    let my = c.iter().map(|p| p.1).min().unwrap();
    // Atari alignment: top-left, except the vertical I which sits in the 2nd column
    let shift = if kind == 0 && rot % 2 == 1 { 1 } else { 0 };
    for p in c.iter_mut() {
        *p = (p.0 - mx + shift, p.1 - my);
    }
    c
}

/// Level reached after `marks` level marks (30, 60, 90, 120, 150, 200, 250, ...).
pub fn mark_lines(marks: u32) -> u32 {
    if marks < 5 {
        30 * (marks + 1)
    } else {
        150 + 50 * (marks - 4)
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Input {
    pub left: bool,
    pub right: bool,
    pub down: bool,
    pub a: bool, // held (A = rotate clockwise)
    pub b: bool, // held (B = rotate counter-clockwise)
    pub left_pressed: bool,
    pub right_pressed: bool,
    pub down_pressed: bool,
    pub a_pressed: bool,
    pub b_pressed: bool,
    pub up_pressed: bool, // auto-drop: send the piece to the floor
    pub trigger: u8,      // auto-drop: analog trigger, 0 = released .. 255 = all the way
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Active {
    pub kind: u8,
    pub rot: u8,
    pub x: i32,
    pub y: i32,
}

impl Active {
    pub fn cells(&self) -> [(i32, i32); 4] {
        let mut c = cells(self.kind, self.rot);
        for p in c.iter_mut() {
            *p = (p.0 + self.x, p.1 + self.y);
        }
        c
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Fall {
    Moved,
    Wait,
    Locked,
}

/// Things that happened this frame, for sound and effects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev {
    Move,
    Rotate,
    Lock,
    Clear(u8),
    Bonus,
    TopOut,
    Garbage(u8),   // rows sent
    GarbageIn(u8), // rows that just rose in this player's well
}

/// How a player's blocks are coloured. Values are palette indices (main.rs/art.rs: 0..7 = the scheme's own colours,
/// 8.. = art::EXTRA). Stored per locked cell as index + 1, so a stack keeps its pattern.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Paint {
    Solid(u8),
    /// cycles through the first `n` colours along the piece's diagonals: n = 2 is a checkerboard (every other block)
    Stripes([u8; 6], u8),
    /// one colour per piece kind (I O T L J S Z)
    ByKind([u8; 7]),
}

impl Paint {
    /// Palette index of the cell at (lx, ly) inside the piece's box.
    pub fn at(&self, kind: u8, lx: i32, ly: i32) -> u8 {
        match *self {
            Paint::Solid(c) => c,
            Paint::Stripes(c, n) => c[(lx + ly).rem_euclid(n.max(1) as i32) as usize],
            Paint::ByKind(k) => k[kind as usize % 7],
        }
    }
    /// The colour that stands for this player (name, panels).
    pub fn main(&self) -> u8 {
        match *self {
            Paint::Solid(c) => c,
            Paint::Stripes(c, _) => c[0],
            Paint::ByKind(k) => k[2],
        }
    }
}

pub struct Player {
    pub paint: Paint,
    pub well: usize,
    pub spawn_x: i32,
    pub piece: Option<Active>,
    pub next: u8,
    pub seq_i: usize,
    pub score: u64,
    pub lines: u32,
    pub marks: u32, // level marks passed (own lines)
    pub das_l: u8,
    pub das_r: u8,
    pub rep_a: u8,
    pub rep_b: u8,
    pub grav: u8,       // frames left on this row
    pub soft_delay: u8, // current soft-drop step delay (5 -> 1)
    pub soft_t: u8,
    pub soft_ok: bool, // Down was pressed during this piece (never carries over)
    pub prev_down: bool,
    pub kid: bool,       // option KID MODE: gravity at 40% speed (2.5x the frames per row; soft drop unchanged)
    pub auto_drop: bool, // option: Up drops to the floor, triggers drop by pressure
    pub auto_fall: bool, // this piece is auto-dropping
    pub auto_acc: u8,
    pub trig_acc: u16,  // trigger drop: 1/256 rows carried between frames
    pub trig_fast: bool, // the trigger was at full soft-drop speed (>= 1 row/frame) on the last trigger row
    pub trig_armed: bool, // the trigger drops only after it went back to neutral since the last piece landed
    pub out: bool,
    pub pieces: u32,
    pub clears: [u32; 4],
}

/// Versus win rule (Options: WIN BY).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WinBy {
    Standing,
    Points,
    Lines,
}

pub struct Well {
    pub w: i32,
    pub coop: bool,
    pub cells: Vec<u8>, // 0 = empty, else color+1
    pub clearing: Vec<i32>,
    pub clear_t: u16,
    pub clear_len: u16,
    pub marks: u32,      // max of its players' marks
    pub tally: [u32; 4], // clears since the last bonus
    pub banner: (u64, u16),
    pub wipe_t: u16, // timed games: frames left of the "topped out" pause after the well was wiped
    pub pending: u32, // garbage rows waiting to rise (applied when this well's next piece locks without a clear)
    pub bedrock: u32, // bedrock rows waiting to rise (applied on this well's next tick that is not mid-clear)
    pub over: bool,
    pub over_at: u64,
    pub players: Vec<usize>,
}

impl Well {
    pub fn new(w: i32, coop: bool) -> Self {
        Well {
            w,
            coop,
            cells: vec![0; (w * ROWS) as usize],
            clearing: vec![],
            clear_t: 0,
            clear_len: if coop { CLEAR_FRAMES_COOP } else { CLEAR_FRAMES },
            marks: 0,
            tally: [0; 4],
            banner: (0, 0),
            wipe_t: 0,
            pending: 0,
            bedrock: 0,
            over: false,
            over_at: 0,
            players: vec![],
        }
    }
    pub fn get(&self, x: i32, y: i32) -> u8 {
        if x < 0 || x >= self.w || y >= ROWS {
            return 255;
        }
        if y < 0 {
            return 0;
        }
        self.cells[(y * self.w + x) as usize]
    }
    pub fn level(&self) -> u8 {
        self.marks.min(MAX_LEVEL as u32) as u8
    }
}

/// Shared piece sequence: everyone draws the same pieces in the same order (uniform random, like the cart).
pub struct Seq {
    state: u64,
    pieces: Vec<u8>,
}

impl Seq {
    pub fn new(seed: u64) -> Self {
        Seq { state: seed | 1, pieces: vec![] }
    }
    pub fn get(&mut self, i: usize) -> u8 {
        while self.pieces.len() <= i {
            // xorshift64*
            self.state ^= self.state >> 12;
            self.state ^= self.state << 25;
            self.state ^= self.state >> 27;
            let v = self.state.wrapping_mul(0x2545F4914F6CDD1D);
            self.pieces.push(((v >> 32) % 7) as u8);
        }
        self.pieces[i]
    }
}

pub struct Match {
    pub wells: Vec<Well>,
    pub players: Vec<Player>,
    pub seq: Seq,
    pub frame: u64,
    pub garbage: u8, // garbage level: 0 off, 1 CRAP, 2 SHIT, 3 DIARRHEA (GARBAGE_SEND)
    pub fixed_level: bool, // LAST STANDING with 2+ wells: levels never advance (2027-01-01)
    pub flood: bool, // bedrock flood (LAST STANDING with 2+ wells): 3 lines raise the others 1 bedrock row, 4 lines 2
    /// Timed game: the round ends at this frame, and a top out wipes the well (score -25%) instead of ending it.
    pub time_limit: Option<u64>,
    grng: u64, // garbage holes (separate from the piece sequence so everyone still gets the same pieces)
}

impl Match {
    /// `groups`: for each well, the colors of its players left to right. Versus wells are 10 wide, co-op wells 12.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn new(groups: &[Vec<u8>], coop: bool, seed: u64) -> Self {
        Match::with_width(groups, coop, if coop { 12 } else { 10 }, seed)
    }

    /// Wells of a given width. Players in a shared well get equal zones and spawn in the middle of theirs
    /// (12 wide, 2 players = columns 1 and 7 = the cart's co-op columns); a lone player in a 10-wide well spawns at 4.
    pub fn with_width(groups: &[Vec<u8>], coop: bool, width: i32, seed: u64) -> Self {
        let mut m = Match { wells: vec![], players: vec![], seq: Seq::new(seed), frame: 0, garbage: 0, fixed_level: false, flood: false, time_limit: None, grng: seed ^ 0x5DEECE66D };
        for g in groups {
            let wi = m.wells.len();
            let mut well = Well::new(width, coop);
            let n = g.len().max(1) as i32;
            for (k, &color) in g.iter().enumerate() {
                let spawn_x = if n == 1 {
                    (width - 4) / 2 + 1 // 10 wide: column 4, like the cart
                } else {
                    // piece centred in its zone; a half column rounds toward the middle so the spawns are symmetric
                    let zone = width / n;
                    let off = (width - zone * n) + 2 * zone * k as i32 + zone - 4; // 2 x left column
                    let x = if off % 2 == 0 { off / 2 } else if 2 * off + 8 < 2 * width { (off + 1) / 2 } else { (off - 1) / 2 };
                    x.clamp(0, width - 4)
                };
                well.players.push(m.players.len());
                let first = m.seq.get(0);
                m.players.push(Player {
                    paint: Paint::Solid(color),
                    well: wi,
                    spawn_x,
                    piece: None,
                    next: first,
                    seq_i: 0,
                    score: 0,
                    lines: 0,
                    marks: 0,
                    das_l: 0,
                    das_r: 0,
                    rep_a: 0,
                    rep_b: 0,
                    grav: 0,
                    soft_delay: SOFT_START,
                    soft_t: 0,
                    soft_ok: false,
                    prev_down: false,
                    kid: false,
                    auto_drop: false,
                    auto_fall: false,
                    auto_acc: 0,
                    trig_acc: 0,
                    trig_fast: false,
                    trig_armed: true,
                    out: false,
                    pieces: 0,
                    clears: [0; 4],
                });
            }
            m.wells.push(well);
        }
        m
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn done(&self) -> bool {
        self.wells.iter().all(|w| w.over)
    }

    /// A well's total for the POINTS / LINES win rules (co-op pairs add their players up).
    pub fn total(&self, wi: usize, by: WinBy) -> u64 {
        self.wells[wi]
            .players
            .iter()
            .map(|&pi| match by {
                WinBy::Lines => self.players[pi].lines as u64,
                _ => self.players[pi].score as u64,
            })
            .sum()
    }

    /// Is the round over, and who won? None = keep playing; Some(None) = over, no winner (one well, or a dead heat);
    /// Some(Some(w)) = well w wins. The round ends as soon as the result is settled:
    /// - Standing: when one well is left (if the last ones go out together, the one that lasted longer wins).
    /// - Points / Lines: when everyone is out (highest total, ties to whoever lasted longer), or earlier when only one
    ///   well is left and it is already strictly ahead of everyone who is out.
    pub fn outcome(&self, by: WinBy) -> Option<Option<usize>> {
        if let Some(limit) = self.time_limit {
            // timed: nothing is decided until the clock runs out; then the highest total (lines: ties on points)
            if self.frame < limit {
                return None;
            }
            if self.wells.len() < 2 {
                return Some(None);
            }
            let key = |w: usize| (self.total(w, by), self.total(w, WinBy::Points));
            let b = (0..self.wells.len()).max_by_key(|&w| key(w))?;
            let tie = (0..self.wells.len()).any(|w| w != b && key(w) == key(b));
            return Some(if tie { None } else { Some(b) });
        }
        let alive: Vec<usize> = (0..self.wells.len()).filter(|&w| !self.wells[w].over).collect();
        if self.wells.len() < 2 {
            return if alive.is_empty() { Some(None) } else { None };
        }
        // best by key, None on a tie
        let best = |key: &dyn Fn(usize) -> (u64, u64)| -> Option<usize> {
            let b = (0..self.wells.len()).max_by_key(|&w| key(w))?;
            let tie = (0..self.wells.len()).any(|w| w != b && key(w) == key(b));
            if tie { None } else { Some(b) }
        };
        match (by, alive.len()) {
            (_, 0) => Some(match by {
                WinBy::Standing => best(&|w| (self.wells[w].over_at, 0)),
                _ => best(&|w| (self.total(w, by), self.wells[w].over_at)),
            }),
            (WinBy::Standing, 1) => Some(Some(alive[0])),
            (_, 1) => {
                let a = alive[0];
                let lead = (0..self.wells.len()).filter(|&w| w != a).all(|w| self.total(a, by) > self.total(w, by));
                if lead { Some(Some(a)) } else { None }
            }
            _ => None,
        }
    }

    fn partner_hit(&self, wi: usize, me: usize, c: &[(i32, i32); 4]) -> bool {
        self.wells[wi].players.iter().any(|&o| {
            o != me && self.players[o].piece.map_or(false, |p| {
                let oc = p.cells();
                c.iter().any(|a| oc.contains(a))
            })
        })
    }

    fn stack_free(&self, wi: usize, c: &[(i32, i32); 4]) -> bool {
        c.iter().all(|&(x, y)| self.wells[wi].get(x, y) == 0)
    }

    /// SHADOW player option: where player `pi`'s falling piece would land if dropped straight down now (stack and
    /// floor only; partners' pieces keep moving, so they are ignored). None without a piece.
    pub fn landing(&self, pi: usize) -> Option<Active> {
        let mut a = self.players[pi].piece?;
        loop {
            let mut b = a;
            b.y += 1;
            if !self.stack_free(self.players[pi].well, &b.cells()) {
                return Some(a);
            }
            a = b;
        }
    }

    /// True if `cells` fit in well `wi` (walls, floor, stack and the other players' falling pieces).
    fn fits(&self, wi: usize, me: usize, c: &[(i32, i32); 4]) -> bool {
        self.stack_free(wi, c) && !self.partner_hit(wi, me, c)
    }

    /// Advance one frame (1/60 s). `inputs[i]` belongs to `players[i]`.
    pub fn step(&mut self, inputs: &[Input], evs: &mut Vec<(usize, Ev)>) {
        self.frame += 1;
        for wi in 0..self.wells.len() {
            if self.wells[wi].over {
                continue;
            }
            if self.wells[wi].banner.1 > 0 {
                self.wells[wi].banner.1 -= 1;
            }
            if self.wells[wi].wipe_t > 0 {
                self.wells[wi].wipe_t -= 1; // timed: topped out, short pause before playing on
                continue;
            }
            if self.wells[wi].clear_t > 0 {
                // line clear: everyone in this well is frozen until it is done (cart: $82D7)
                self.wells[wi].clear_t -= 1;
                if self.wells[wi].clear_t == 0 {
                    self.remove_rows(wi);
                }
                continue;
            }
            if self.wells[wi].bedrock > 0 {
                if let Some(&pi) = self.wells[wi].players.first() {
                    self.rise_bedrock(wi, pi, evs);
                    if self.wells[wi].over {
                        continue;
                    }
                }
            }
            let ps = self.wells[wi].players.clone();
            for pi in ps {
                self.step_player(pi, inputs.get(pi).copied().unwrap_or_default(), evs);
                // stop when the well ended, started a clear or (timed) was wiped: a partner must not spawn into the
                // wipe pause a frame ahead of the player who topped out
                if self.wells[wi].over || self.wells[wi].clear_t > 0 || self.wells[wi].wipe_t > 0 {
                    break;
                }
            }
        }
    }

    fn remove_rows(&mut self, wi: usize) {
        let well = &mut self.wells[wi];
        let w = well.w as usize;
        let mut rows = std::mem::take(&mut well.clearing);
        rows.sort();
        for &r in &rows {
            // shift everything above r down one row
            for y in (1..=r as usize).rev() {
                for x in 0..w {
                    well.cells[y * w + x] = well.cells[(y - 1) * w + x];
                }
            }
            for x in 0..w {
                well.cells[x] = 0;
            }
        }
        // co-op: a falling piece the stack moved into is pushed up until free
        self.lift_pieces(wi);
    }

    /// Falling pieces the stack moved into go up until they are free of the stack and of each other (shared wells:
    /// lowest piece first, so a piece pushed into a partner's pushes that one up too instead of overlapping it).
    fn lift_pieces(&mut self, wi: usize) {
        let mut ps: Vec<usize> = self.wells[wi].players.iter().copied().filter(|&o| self.players[o].piece.is_some()).collect();
        ps.sort_by_key(|&o| std::cmp::Reverse(self.players[o].piece.map_or(0, |a| a.cells().iter().map(|c| c.1).max().unwrap())));
        let mut placed: Vec<[(i32, i32); 4]> = vec![];
        for o in ps {
            let mut a = self.players[o].piece.unwrap();
            let mut n = 0;
            while n < ROWS && (!self.stack_free(wi, &a.cells()) || placed.iter().any(|pc| a.cells().iter().any(|c| pc.contains(c)))) {
                a.y -= 1;
                n += 1;
            }
            placed.push(a.cells());
            self.players[o].piece = Some(a);
        }
    }

    /// Reload the row timer (cart $9AEE): soft drop is never slower than gravity.
    fn reload(&mut self, pi: usize, y: i32) {
        let wi = self.players[pi].well;
        let sp = speed(self.wells[wi].level(), y, self.wells[wi].coop);
        let p = &mut self.players[pi];
        p.grav = if p.kid { (sp as u16 * 5 / 2).min(255) as u8 } else { sp }; // kid: 40% speed
        if sp < p.soft_delay {
            p.soft_delay = sp;
        }
    }

    fn try_move(&mut self, pi: usize, a: &mut Active, dx: i32) -> bool {
        let wi = self.players[pi].well;
        let t = Active { x: a.x + dx, ..*a };
        if self.fits(wi, pi, &t.cells()) {
            *a = t;
            true
        } else {
            false
        }
    }

    fn try_rotate(&mut self, pi: usize, a: &mut Active, d: u8) -> bool {
        let wi = self.players[pi].well;
        let rot = (a.rot + d) % 4;
        for dx in [0, -1] {
            let t = Active { rot, x: a.x + dx, ..*a };
            if self.fits(wi, pi, &t.cells()) {
                *a = t;
                return true;
            }
        }
        false
    }

    fn step_player(&mut self, pi: usize, inp: Input, evs: &mut Vec<(usize, Ev)>) {
        let wi = self.players[pi].well;
        if self.players[pi].out {
            return;
        }
        let Some(mut a) = self.players[pi].piece else {
            // spawn (the frame after a lock); the new piece does nothing else this frame
            let kind = self.players[pi].next;
            let a = Active { kind, rot: 0, x: self.players[pi].spawn_x, y: 0 };
            let c = a.cells();
            if !self.stack_free(wi, &c) {
                self.top_out(wi, pi, evs);
                return;
            }
            if self.partner_hit(wi, pi, &c) {
                return; // co-op partner's piece is in the way: wait
            }
            let p = &mut self.players[pi];
            p.seq_i += 1;
            p.next = self.seq.get(p.seq_i);
            p.piece = Some(a);
            p.grav = if p.pieces == 0 { FIRST_SPAWN_DELAY } else { SPAWN_DELAY };
            p.soft_delay = SPAWN_DELAY;
            p.soft_t = 0;
            p.soft_ok = false;
            p.pieces += 1;
            p.prev_down = inp.down;
            p.auto_fall = false;
            p.auto_acc = 0;
            p.trig_acc = 0;
            p.trig_fast = false;
            return;
        };

        // --- input -> actions (cart $8050)
        let p = &mut self.players[pi];
        let side_taps = !p.prev_down; // a fresh Left/Right tap is ignored while Down was held
        let mut go_left = inp.left_pressed && side_taps;
        let mut go_right = inp.right_pressed && side_taps;
        if inp.left && !inp.down {
            p.das_l += 1;
            if p.das_l >= DAS_FIRST {
                go_left = true;
                p.das_l = DAS_RELOAD;
            }
        } else {
            p.das_l = 0;
        }
        if inp.right && !inp.down {
            p.das_r += 1;
            if p.das_r >= DAS_FIRST {
                go_right = true;
                p.das_r = DAS_RELOAD;
            }
        } else {
            p.das_r = 0;
        }
        let mut rot_b = inp.b_pressed;
        let mut rot_a = inp.a_pressed;
        if inp.b {
            p.rep_b += 1;
            if p.rep_b >= ROT_REPEAT {
                rot_b = true;
                p.rep_b = 0;
            }
        } else {
            p.rep_b = 0;
        }
        if inp.a {
            p.rep_a += 1;
            if p.rep_a >= ROT_REPEAT {
                rot_a = true;
                p.rep_a = 0;
            }
        } else {
            p.rep_a = 0;
        }
        if inp.down_pressed {
            p.soft_ok = true;
        }
        if inp.up_pressed && p.auto_drop {
            p.auto_fall = true;
        }
        if !p.auto_drop {
            p.auto_fall = false; // toggled off mid-drop
        }
        // trigger drop: rows this frame from the trigger's pressure (auto-drop players only). After a piece lands
        // the trigger has to go back to neutral (under the dead zone) before it drops the next one.
        if trigger_rate(inp.trigger) == 0 {
            p.trig_armed = true;
        }
        let rate = if p.auto_drop && p.trig_armed { trigger_rate(inp.trigger) } else { 0 };
        let mut trig_rows = 0u16;
        if rate > 0 {
            p.trig_acc += rate;
            trig_rows = p.trig_acc >> 8;
            p.trig_acc &= 255;
            p.trig_fast = rate >= 256;
        } else {
            p.trig_acc = 0;
            p.trig_fast = false;
        }
        if !inp.down {
            p.soft_ok = false;
        }
        p.prev_down = inp.down;
        let mut drop = false;
        // soft drop: Down only (no Left/Right), accelerating 5,4,3,2,1 frames per row
        if inp.down && !inp.left && !inp.right && p.soft_ok {
            p.soft_t += 1;
            if p.soft_t >= p.soft_delay {
                drop = true;
                if p.soft_delay >= 2 {
                    p.soft_delay -= 1;
                }
                p.soft_t = 0;
                self.reload(pi, a.y);
            }
        } else {
            p.soft_delay = SOFT_START;
            p.soft_t = 0;
        }
        // gravity
        {
            let p = &mut self.players[pi];
            p.grav = p.grav.saturating_sub(1);
            if p.grav == 0 {
                drop = true;
                self.reload(pi, a.y);
            }
        }
        // --- apply: left, right, B, A, then the fall (cart order)
        if go_left {
            if self.try_move(pi, &mut a, -1) {
                evs.push((pi, Ev::Move));
            } else {
                self.players[pi].das_l = DAS_BLOCKED;
            }
        }
        if go_right {
            if self.try_move(pi, &mut a, 1) {
                evs.push((pi, Ev::Move));
            } else {
                self.players[pi].das_r = DAS_BLOCKED;
            }
        }
        if rot_b && self.try_rotate(pi, &mut a, 3) {
            evs.push((pi, Ev::Rotate));
        }
        if rot_a && self.try_rotate(pi, &mut a, 1) {
            evs.push((pi, Ev::Rotate));
        }
        if self.players[pi].auto_fall {
            // auto-drop: 1.25 rows per frame until it lands (gravity and soft drop are ignored meanwhile)
            let p = &mut self.players[pi];
            p.auto_acc += AUTO_DROP_NUM;
            let mut n = p.auto_acc / AUTO_DROP_DEN;
            p.auto_acc %= AUTO_DROP_DEN;
            while n > 0 {
                n -= 1;
                match self.fall(pi, &mut a, evs) {
                    Fall::Moved => {}
                    Fall::Wait => break,
                    Fall::Locked => return,
                }
            }
        } else if drop || trig_rows > 0 {
            // gravity / soft drop and the trigger: whichever moves more (never slower than normal)
            let mut n = trig_rows.max(drop as u16);
            while n > 0 {
                n -= 1;
                match self.fall(pi, &mut a, evs) {
                    Fall::Moved => {}
                    Fall::Wait => break,
                    Fall::Locked => return,
                }
            }
        }
        self.players[pi].piece = Some(a);
    }

    /// One row down: moved, waiting on a co-op partner's piece, or locked.
    fn fall(&mut self, pi: usize, a: &mut Active, evs: &mut Vec<(usize, Ev)>) -> Fall {
        let wi = self.players[pi].well;
        let t = Active { y: a.y + 1, ..*a };
        let tc = t.cells();
        if self.partner_hit(wi, pi, &tc) {
            // co-op: partner's piece below: try again next frame (cart $840B)
            let p = &mut self.players[pi];
            p.grav = 1;
            p.soft_delay = SOFT_START;
            Fall::Wait
        } else if self.stack_free(wi, &tc) {
            *a = t;
            Fall::Moved
        } else {
            let p = &mut self.players[pi];
            if p.auto_fall || p.trig_fast {
                p.soft_delay = 1; // scores like a full-speed soft drop
            }
            p.piece = Some(*a);
            self.lock(pi, evs);
            Fall::Locked
        }
    }

    fn lock(&mut self, pi: usize, evs: &mut Vec<(usize, Ev)>) {
        self.players[pi].trig_armed = false; // a held trigger must be let go before it drops the next piece
        let wi = self.players[pi].well;
        let a = self.players[pi].piece.take().unwrap();
        let paint = self.players[pi].paint;
        let c = a.cells();
        let w = self.wells[wi].w;
        // h: height of the lowest point where the piece rests on the stack or floor (cart $8658)
        let h = c
            .iter()
            .filter(|&&(x, y)| self.wells[wi].get(x, y + 1) != 0)
            .map(|&(_, y)| (ROWS - 1 - y) as u64)
            .min()
            .unwrap_or(0);
        for &(x, y) in &c {
            if y >= 0 {
                self.wells[wi].cells[(y * w + x) as usize] = paint.at(a.kind, x - a.x, y - a.y) + 1;
            }
        }
        // score: min(d*r*(r+h), 999), d = 2 only if the soft drop was at full speed. Timed games: no points for
        // placing pieces at all, only for lines (paid at once, below).
        let r = self.wells[wi].level() as u64 + 1;
        let d = if self.players[pi].soft_delay < 2 { 2 } else { 1 };
        if self.time_limit.is_none() {
            self.players[pi].score += (d * r * (r + h)).min(999);
        }
        self.players[pi].soft_delay = SOFT_START;
        evs.push((pi, Ev::Lock));
        if a.y < HIDDEN {
            // locked with its top still above the well: game over (cart $83CE)
            self.top_out(wi, pi, evs);
            return;
        }
        let mut full = vec![];
        for y in 0..ROWS {
            if (0..w).all(|x| self.wells[wi].get(x, y) != 0) && self.wells[wi].get(0, y) != BEDROCK {
                full.push(y);
            }
        }
        let n = full.len().min(4);
        if n == 0 && self.wells[wi].pending > 0 {
            self.rise_garbage(wi, pi, evs);
            if self.wells[wi].over {
                return;
            }
        }
        // rows thrown at the other wells (garbage and bedrock flood together): one event, so one sound
        let mut thrown = 0u32;
        if n > 0 && self.garbage > 0 && self.wells.len() > 1 {
            let mut send = GARBAGE_SEND[(self.garbage as usize - 1).min(2)][n - 1];
            let cancel = send.min(self.wells[wi].pending);
            self.wells[wi].pending -= cancel;
            send -= cancel;
            if send > 0 {
                for (oi, o) in self.wells.iter_mut().enumerate() {
                    if oi != wi && !o.over {
                        o.pending += send;
                    }
                }
                thrown += send;
            }
        }
        if self.flood && self.wells.len() > 1 && n > 0 && BEDROCK_SEND[n - 1] > 0 {
            let k = BEDROCK_SEND[n - 1];
            for (oi, o) in self.wells.iter_mut().enumerate() {
                if oi != wi && !o.over {
                    o.bedrock += k;
                }
            }
            thrown += k;
        }
        if thrown > 0 {
            evs.push((pi, Ev::Garbage(thrown as u8)));
        }
        if n > 0 {
            let well = &mut self.wells[wi];
            well.clearing = full;
            well.clear_t = well.clear_len;
            well.tally[n - 1] += 1;
            let timed = self.time_limit.is_some();
            let p = &mut self.players[pi];
            p.lines += n as u32;
            p.clears[n - 1] += 1;
            if timed {
                // timed: the line bonus goes straight to whoever cleared (100 / 400 / 900 / 2500), no level payout
                p.score += LINE_BONUS[n - 1];
            }
            evs.push((pi, Ev::Clear(n as u8)));
            while !self.fixed_level && self.players[pi].lines >= mark_lines(self.players[pi].marks) {
                self.players[pi].marks += 1;
            }
            if self.players[pi].marks > self.wells[wi].marks && timed {
                self.wells[wi].marks = self.players[pi].marks; // level (speed) still goes up
                self.wells[wi].tally = [0; 4];
            } else if self.players[pi].marks > self.wells[wi].marks {
                // level complete (or 50 more lines at level 17): pay the line bonus to everyone in this well
                let well = &mut self.wells[wi];
                well.marks = self.players[pi].marks;
                let bonus: u64 = (0..4).map(|i| well.tally[i] as u64 * LINE_BONUS[i]).sum();
                well.tally = [0; 4];
                well.banner = (bonus, 120);
                let ps = well.players.clone();
                for o in ps {
                    self.players[o].score += bonus;
                }
                evs.push((pi, Ev::Bonus));
            }
        }
    }

    /// Push the stack up by the pending garbage rows (grey, one gap per batch). Blocks pushed off the top = top out.
    fn rise_garbage(&mut self, wi: usize, pi: usize, evs: &mut Vec<(usize, Ev)>) {
        let k = self.wells[wi].pending.min(ROWS as u32) as usize;
        self.wells[wi].pending = 0;
        self.grng ^= self.grng << 13;
        self.grng ^= self.grng >> 7;
        self.grng ^= self.grng << 17;
        let w = self.wells[wi].w as usize;
        let hole = (self.grng % w as u64) as usize;
        // garbage goes on top of any bedrock (bedrock stays the floor)
        let rows: Vec<u8> = (0..k).flat_map(|_| (0..w).map(move |x| if x == hole { 0 } else { GARBAGE })).collect();
        self.push_rows(wi, pi, rows, true, evs);
    }

    /// Bedrock flood: the floor rises by the waiting bedrock rows (solid, never clear).
    fn rise_bedrock(&mut self, wi: usize, pi: usize, evs: &mut Vec<(usize, Ev)>) {
        let k = self.wells[wi].bedrock.min(ROWS as u32) as usize;
        self.wells[wi].bedrock = 0;
        let w = self.wells[wi].w as usize;
        self.push_rows(wi, pi, vec![BEDROCK; k * w], false, evs);
    }

    /// Push the stack up and put `rows` (whole rows) in: under everything (bedrock), or just above the bedrock
    /// (`above_bedrock`, garbage). Blocks pushed off the top = top out; falling pieces in the way move up.
    fn push_rows(&mut self, wi: usize, pi: usize, rows: Vec<u8>, above_bedrock: bool, evs: &mut Vec<(usize, Ev)>) {
        let w = self.wells[wi].w as usize;
        let k = rows.len() / w;
        if k == 0 {
            return;
        }
        let well = &mut self.wells[wi];
        let rock = if above_bedrock { (0..ROWS as usize).rev().take_while(|&y| well.cells[y * w] == BEDROCK).count() } else { 0 };
        let lost = well.cells[..k * w].iter().any(|&c| c != 0);
        well.cells.drain(..k * w);
        let at = well.cells.len() - rock * w;
        well.cells.splice(at..at, rows);
        evs.push((pi, Ev::GarbageIn(k as u8)));
        if lost {
            self.top_out(wi, pi, evs);
            return;
        }
        // falling pieces the stack rose into move up with it
        self.lift_pieces(wi);
    }

    fn top_out(&mut self, wi: usize, pi: usize, evs: &mut Vec<(usize, Ev)>) {
        if self.time_limit.is_some() {
            // timed game: wipe the well, everyone in it loses a quarter of their score, play on after a pause
            let well = &mut self.wells[wi];
            well.cells.iter_mut().for_each(|c| *c = 0);
            well.pending = 0;
            well.bedrock = 0;
            well.clear_t = 0;
            well.clearing.clear();
            well.wipe_t = WIPE_FRAMES;
            let ps = well.players.clone();
            for o in ps {
                let p = &mut self.players[o];
                p.score -= p.score / 4;
                p.piece = None;
                p.auto_fall = false;
            }
            evs.push((pi, Ev::TopOut));
            return;
        }
        let frame = self.frame;
        let well = &mut self.wells[wi];
        well.over = true;
        well.over_at = frame;
        let ps = well.players.clone();
        for o in ps {
            self.players[o].out = true;
            self.players[o].piece = None;
        }
        evs.push((pi, Ev::TopOut));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idle() -> Input {
        Input::default()
    }

    /// Run until player 0 has a piece in play.
    fn spawn(m: &mut Match) {
        let mut evs = vec![];
        while m.players[0].piece.is_none() {
            m.step(&[idle(), idle()], &mut evs);
        }
    }

    #[test]
    fn landing_sits_on_the_floor_or_stack() {
        let mut m = Match::new(&[vec![0], vec![1]], false, 7);
        spawn(&mut m);
        let a = m.players[0].piece.unwrap();
        let l = m.landing(0).unwrap();
        assert_eq!((l.kind, l.rot, l.x), (a.kind, a.rot, a.x));
        assert_eq!(l.cells().iter().map(|c| c.1).max().unwrap(), ROWS - 1, "empty well: lands on the floor");
        // a column of stack under the piece: it lands right on top of it
        let wi = m.players[0].well;
        let col = a.cells()[0].0;
        for y in ROWS - 5..ROWS {
            let w = m.wells[wi].w;
            m.wells[wi].cells[(y * w + col) as usize] = 1;
        }
        let l = m.landing(0).unwrap();
        assert!(l.cells().iter().all(|&(x, y)| m.wells[wi].get(x, y) == 0));
        assert!(l.cells().iter().any(|&(x, y)| m.wells[wi].get(x, y + 1) != 0), "rests on the stack");
        assert_eq!(l.cells().iter().filter(|c| c.0 == col).map(|c| c.1).max().unwrap(), ROWS - 6);
    }

    #[test]
    fn shapes_have_four_cells_aligned_top_left() {
        for k in 0..7u8 {
            for r in 0..4u8 {
                let c = cells(k, r);
                let mx = c.iter().map(|p| p.0).min().unwrap();
                let my = c.iter().map(|p| p.1).min().unwrap();
                assert_eq!(my, 0);
                assert_eq!(mx, if k == 0 && r % 2 == 1 { 1 } else { 0 }, "kind {} rot {}", k, r);
            }
        }
    }

    #[test]
    fn shapes_match_the_cartridge() {
        // $86C3, cart order I T O J L S Z, rotation index 0..3 (index+1 = counter-clockwise = our rot-1)
        let cart: [[&str; 4]; 7] = [
            ["####", ".#/.#/.#/.#", "####", ".#/.#/.#/.#"],
            ["###/.#.", "#./##/#.", ".#./###", ".#/##/.#"],
            ["##/##", "##/##", "##/##", "##/##"],
            ["###/..#", "##/#./#.", "#../###", ".#/.#/##"],
            ["###/#..", "#./#./##", "..#/###", "##/.#/.#"],
            [".##/##.", "#./##/.#", ".##/##.", "#./##/.#"],
            ["##./.##", ".#/##/#.", "##./.##", ".#/##/#."],
        ];
        let ours = [0u8, 2, 1, 4, 3, 5, 6]; // cart kind -> our kind (I O T L J S Z)
        for (ck, rots) in cart.iter().enumerate() {
            for (i, pat) in rots.iter().enumerate() {
                let mut want: Vec<(i32, i32)> = vec![];
                for (y, row) in pat.split('/').enumerate() {
                    for (x, ch) in row.chars().enumerate() {
                        if ch == '#' {
                            want.push((x as i32, y as i32));
                        }
                    }
                }
                want.sort();
                let mut got = cells(ours[ck], ((4 - i) % 4) as u8).to_vec();
                got.sort();
                assert_eq!(got, want, "cart kind {} index {}", ck, i);
            }
        }
    }

    #[test]
    fn kid_mode_is_40_percent_speed() {
        let mut m = Match::new(&[vec![0], vec![0]], false, 42);
        m.players[1].kid = true;
        m.reload(0, 5);
        m.reload(1, 5);
        assert_eq!(m.players[1].grav as u16, m.players[0].grav as u16 * 5 / 2);
    }

    #[test]
    fn gravity_table_matches_wiki_averages() {
        // 4 consecutive rows: sum = frames-per-row x 4
        let want = [132u32, 112, 96, 80, 68, 56, 44, 36, 28, 24, 22, 20, 18, 16, 15, 14, 13, 12];
        for l in 0..18u8 {
            let s: u32 = (0..4).map(|y| speed(l, y, false) as u32).sum();
            assert_eq!(s, want[l as usize], "level {}", l);
        }
        assert_eq!(speed(17, 0, true), 5);
        assert_eq!(speed(10, 0, true), 12);
    }

    #[test]
    fn level_marks() {
        let v: Vec<u32> = (0..8).map(mark_lines).collect();
        assert_eq!(v, vec![30, 60, 90, 120, 150, 200, 250, 300]);
    }

    #[test]
    fn first_piece_waits_48_then_falls_every_33() {
        let mut m = Match::new(&[vec![0]], false, 42);
        spawn(&mut m);
        let mut evs = vec![];
        for _ in 0..47 {
            m.step(&[idle()], &mut evs);
        }
        assert_eq!(m.players[0].piece.unwrap().y, 0);
        m.step(&[idle()], &mut evs);
        assert_eq!(m.players[0].piece.unwrap().y, 1);
        for _ in 0..33 {
            m.step(&[idle()], &mut evs);
        }
        assert_eq!(m.players[0].piece.unwrap().y, 2);
    }

    #[test]
    fn piece_score_formula() {
        // level 0, piece landing on the floor with gravity: 1*1*(1+0) = 1
        let mut m = Match::new(&[vec![0]], false, 42);
        let mut evs = vec![];
        while m.players[0].pieces < 2 {
            m.step(&[idle()], &mut evs);
        }
        assert!(evs.contains(&(0, Ev::Lock)));
        assert_eq!(m.players[0].score, 1);
    }

    #[test]
    fn das_10_then_every_6() {
        let mut m = Match::new(&[vec![0]], false, 42);
        spawn(&mut m);
        let x0 = m.players[0].piece.unwrap().x;
        let mut xs = vec![];
        let mut evs = vec![];
        for f in 0..23 {
            let inp = Input { left: true, left_pressed: f == 0, ..idle() };
            m.step(&[inp], &mut evs);
            xs.push(x0 - m.players[0].piece.unwrap().x);
        }
        // moves on frames 0, 10, 16, 22
        assert_eq!(xs[0], 1);
        assert_eq!(xs[9], 1);
        assert_eq!(xs[10], 2);
        assert_eq!(xs[15], 2);
        assert_eq!(xs[16], 3);
        assert_eq!(xs[22], 4);
    }

    #[test]
    fn soft_drop_accelerates_doubles_and_needs_fresh_press() {
        let mut m = Match::new(&[vec![0]], false, 42);
        spawn(&mut m);
        let mut evs = vec![];
        m.step(&[idle()], &mut evs); // Down released for a frame: delay back to 5 (straight after a spawn it is 20)
        let y0 = m.players[0].piece.unwrap().y;
        let mut ys = vec![];
        for f in 0..15 {
            m.step(&[Input { down: true, down_pressed: f == 0, ..idle() }], &mut evs);
            ys.push(m.players[0].piece.unwrap().y - y0);
        }
        // steps after 5, 4, 3, 2, then 1 frame: frames 4, 8, 11, 13, 14
        assert_eq!(ys[3], 0);
        assert_eq!(ys[4], 1);
        assert_eq!(ys[8], 2);
        assert_eq!(ys[11], 3);
        assert_eq!(ys[13], 4);
        assert_eq!(ys[14], 5);
        while m.players[0].pieces < 2 {
            m.step(&[Input { down: true, ..idle() }], &mut evs);
        }
        assert_eq!(m.players[0].score, 2); // full-speed soft drop: d = 2
        // the held Down does not carry into piece 2
        let y1 = m.players[0].piece.unwrap().y;
        for _ in 0..15 {
            m.step(&[Input { down: true, ..idle() }], &mut evs);
        }
        assert_eq!(m.players[0].piece.unwrap().y, y1);
    }

    #[test]
    fn timed_scores_lines_only_and_at_once() {
        // a timed game: placing pieces is worth nothing, a clear pays its line bonus straight away (no level payout)
        let mut m = Match::new(&[vec![3]], false, 7);
        m.time_limit = Some(1_000_000);
        let w = m.wells[0].w;
        for x in 0..w {
            if !(4..8).contains(&x) {
                m.wells[0].cells[((ROWS - 1) * w + x) as usize] = 1;
            }
        }
        m.players[0].next = 0;
        m.players[0].lines = 29; // this clear also reaches level 1
        let mut evs = vec![];
        while m.players[0].pieces < 3 {
            m.step(&[idle()], &mut evs);
        }
        assert!(evs.contains(&(0, Ev::Clear(1))));
        assert!(!evs.iter().any(|e| e.1 == Ev::Bonus));
        assert_eq!(m.wells[0].level(), 1);
        assert_eq!(m.players[0].score, 100); // the clear only, nothing for the pieces
    }

    #[test]
    fn line_clear_freezes_29_and_pays_bonus_at_level_mark() {
        let mut m = Match::new(&[vec![3]], false, 7);
        let w = m.wells[0].w;
        for x in 0..w {
            if !(4..8).contains(&x) {
                m.wells[0].cells[((ROWS - 1) * w + x) as usize] = 1;
            }
        }
        m.players[0].next = 0; // I, flat, lands in the gap
        m.players[0].lines = 29;
        let mut evs = vec![];
        for _ in 0..2000 {
            m.step(&[idle()], &mut evs);
            if evs.iter().any(|e| e.1 == Ev::Bonus) {
                break;
            }
        }
        assert!(evs.contains(&(0, Ev::Clear(1))));
        assert_eq!(m.wells[0].level(), 1);
        assert_eq!(m.wells[0].banner.0, 100);
        assert_eq!(m.wells[0].clear_t, CLEAR_FRAMES);
        for _ in 0..CLEAR_FRAMES {
            assert!(m.players[0].piece.is_none());
            m.step(&[idle()], &mut evs);
        }
        m.step(&[idle()], &mut evs);
        assert!(m.players[0].piece.is_some());
    }

    #[test]
    fn auto_drop_falls_1_25_rows_per_frame_and_scores_double() {
        let mut m = Match::new(&[vec![0]], false, 42);
        m.players[0].auto_drop = true;
        spawn(&mut m);
        let mut evs = vec![];
        let y0 = m.players[0].piece.unwrap().y;
        m.step(&[Input { up_pressed: true, ..idle() }], &mut evs); // Up tap: 1 row (acc 5/4)
        assert_eq!(m.players[0].piece.unwrap().y, y0 + 1);
        for _ in 0..3 {
            m.step(&[idle()], &mut evs); // keeps going on its own
        }
        assert_eq!(m.players[0].piece.unwrap().y, y0 + 5); // 4 frames = 5 rows
        while m.players[0].pieces < 2 {
            m.step(&[idle()], &mut evs);
        }
        assert_eq!(m.players[0].score, 2);
        // the next piece falls normally until Up is tapped again
        let y1 = m.players[0].piece.unwrap().y;
        for _ in 0..10 {
            m.step(&[idle()], &mut evs);
        }
        assert_eq!(m.players[0].piece.unwrap().y, y1);
        // Down is still the cart's soft drop (5 frames for the first row), not an auto-drop
        let y2 = y1;
        for f in 0..4 {
            m.step(&[Input { down: true, down_pressed: f == 0, ..idle() }], &mut evs);
        }
        assert_eq!(m.players[0].piece.unwrap().y, y2);
        // Up does nothing without the option
        let mut m = Match::new(&[vec![0]], false, 42);
        spawn(&mut m);
        let y = m.players[0].piece.unwrap().y;
        for _ in 0..10 {
            m.step(&[Input { up_pressed: true, trigger: 255, ..idle() }], &mut evs);
        }
        assert_eq!(m.players[0].piece.unwrap().y, y);
    }

    #[test]
    fn trigger_drop_speed_follows_pressure() {
        assert_eq!(trigger_rate(0), 0);
        assert_eq!(trigger_rate(TRIGGER_DEAD - 1), 0);
        assert_eq!(trigger_rate(TRIGGER_DEAD), TRIGGER_MIN);
        assert_eq!(trigger_rate(255), 320); // 1.25 rows/frame
        assert!(trigger_rate(128) < 128); // half squeeze: under half a row per frame (pressure squared)
        let mut m = Match::new(&[vec![0]], false, 42);
        m.players[0].auto_drop = true;
        spawn(&mut m);
        let mut evs = vec![];
        let y0 = m.players[0].piece.unwrap().y;
        for _ in 0..8 {
            m.step(&[Input { trigger: 255, ..idle() }], &mut evs);
        }
        assert_eq!(m.players[0].piece.unwrap().y, y0 + 10); // 8 frames x 1.25
        // let go: it stops (gravity only, 20-frame spawn delay not over yet)
        let y1 = m.players[0].piece.unwrap().y;
        for _ in 0..5 {
            m.step(&[idle()], &mut evs);
        }
        assert_eq!(m.players[0].piece.unwrap().y, y1);
        // light squeeze: slow
        for _ in 0..10 {
            m.step(&[Input { trigger: TRIGGER_DEAD, ..idle() }], &mut evs);
        }
        assert_eq!(m.players[0].piece.unwrap().y, y1 + 1); // 10 x 26/256 = 1 row
        // hold it all the way through a landing: the next piece ignores it until the trigger is let go
        while m.players[0].pieces < 2 {
            m.step(&[Input { trigger: 255, ..idle() }], &mut evs);
        }
        while m.players[0].piece.is_none() {
            m.step(&[Input { trigger: 255, ..idle() }], &mut evs);
        }
        let y2 = m.players[0].piece.unwrap().y;
        for _ in 0..5 {
            m.step(&[Input { trigger: 255, ..idle() }], &mut evs);
        }
        assert_eq!(m.players[0].piece.unwrap().y, y2); // still held: nothing (20-frame spawn delay, no gravity yet)
        m.step(&[Input { trigger: 0, ..idle() }], &mut evs); // back to neutral
        for _ in 0..4 {
            m.step(&[Input { trigger: 255, ..idle() }], &mut evs);
        }
        assert_eq!(m.players[0].piece.unwrap().y, y2 + 5); // squeezed again: 4 frames x 1.25
    }

    #[test]
    fn garbage_is_sent_cancelled_and_rises() {
        let mut m = Match::new(&[vec![0], vec![1]], false, 11);
        m.garbage = 1;
        let w = m.wells[0].w;
        // well 0: bottom 4 rows full except column 0, a vertical I resting in the gap, about to lock
        for y in ROWS - 4..ROWS {
            for x in 1..w {
                m.wells[0].cells[(y * w + x) as usize] = 1;
            }
        }
        m.wells[0].pending = 1; // one row already incoming: a four sends 4 - 1 = 3
        m.players[0].piece = Some(Active { kind: 0, rot: 1, x: -1, y: ROWS - 4 });
        m.players[0].grav = 1;
        let mut evs = vec![];
        m.step(&[idle(), idle()], &mut evs);
        assert!(evs.contains(&(0, Ev::Clear(4))), "{:?}", evs);
        assert!(evs.contains(&(0, Ev::Garbage(3))));
        assert_eq!(m.wells[0].pending, 0);
        assert_eq!(m.wells[1].pending, 3);
        // well 1 locks a piece without clearing: 3 grey rows rise, one gap each, same column
        let mut evs2 = vec![];
        for _ in 0..3000 {
            m.step(&[idle(), idle()], &mut evs2);
            if evs2.iter().any(|e| e.0 == 1 && matches!(e.1, Ev::GarbageIn(_))) {
                break;
            }
        }
        assert_eq!(m.wells[1].pending, 0);
        let row = |y: i32| (0..w).filter(|&x| m.wells[1].get(x, y) == GARBAGE).count();
        for y in ROWS - 3..ROWS {
            assert_eq!(row(y), (w - 1) as usize, "row {}", y);
        }
        let gap = |y: i32| (0..w).find(|&x| m.wells[1].get(x, y) == 0).unwrap();
        assert_eq!(gap(ROWS - 1), gap(ROWS - 3));
    }

    #[test]
    fn garbage_levels_send_more() {
        // a single clear sends nothing on CRAP, 1 row on SHIT, 2 on DIARRHEA
        for (level, want) in [(1u8, 0u32), (2, 1), (3, 2)] {
            let mut m = Match::new(&[vec![0], vec![1]], false, 11);
            m.garbage = level;
            let w = m.wells[0].w;
            for x in 1..w {
                m.wells[0].cells[((ROWS - 1) * w + x) as usize] = 1;
            }
            m.players[0].piece = Some(Active { kind: 0, rot: 1, x: -1, y: ROWS - 4 });
            // a vertical I in the gap at column 0: only the bottom row is full once it locks
            m.players[0].grav = 1;
            let mut evs = vec![];
            m.step(&[idle(), idle()], &mut evs);
            assert!(evs.contains(&(0, Ev::Clear(1))), "{:?}", evs);
            assert_eq!(m.wells[1].pending, want, "level {}", level);
        }
    }

    #[test]
    fn bedrock_flood_raises_the_others() {
        let mut m = Match::new(&[vec![0], vec![1], vec![2]], false, 1);
        m.flood = true;
        let w = m.wells[0].w;
        let mut evs = vec![];
        // a three in well 0: fill rows 17..19 but column 0, drop an I upright into column 0... simpler: fill all but
        // one cell per row and lock a vertical piece; here we fill the rows directly and lock a one-cell gap filler
        for y in ROWS - 3..ROWS {
            for x in 1..w {
                m.wells[0].cells[(y * w + x) as usize] = 1;
            }
        }
        m.wells[1].cells[((ROWS - 1) * w + 4) as usize] = 1; // a block on well 1's floor
        m.players[0].piece = Some(Active { kind: 0, rot: 1, x: -cells(0, 1).iter().map(|c| c.0).min().unwrap(), y: ROWS - 4 - cells(0, 1).iter().map(|c| c.1).max().unwrap() + 3 });
        assert!(m.stack_free(0, &m.players[0].piece.unwrap().cells()), "test piece fits");
        m.lock(0, &mut evs);
        let n = m.wells[0].clearing.len();
        assert!(n >= 3, "cleared {}", n);
        let want = BEDROCK_SEND[n.min(4) - 1];
        assert_eq!((m.wells[1].bedrock, m.wells[2].bedrock, m.wells[0].bedrock), (want, want, 0));
        m.rise_bedrock(1, 1, &mut evs);
        let rock = |m: &Match, y: i32| (0..w).all(|x| m.wells[1].get(x, y) == BEDROCK);
        assert!(rock(&m, ROWS - 1));
        assert_eq!(m.wells[1].get(4, ROWS - 1 - want as i32), 1, "the stack rose on top of the bedrock");
        // bedrock rows never count as full lines; garbage goes on top of them
        m.wells[1].pending = 1;
        m.rise_garbage(1, 1, &mut evs);
        assert!(rock(&m, ROWS - 1));
        assert!((0..w).any(|x| m.wells[1].get(x, ROWS - 1 - want as i32) == GARBAGE));
    }

    #[test]
    fn no_flood_when_off() {
        let mut m = Match::new(&[vec![0], vec![1]], false, 1);
        let w = m.wells[0].w;
        for y in ROWS - 4..ROWS {
            for x in 1..w {
                m.wells[0].cells[(y * w + x) as usize] = 1;
            }
        }
        m.players[0].piece = Some(Active { kind: 0, rot: 1, x: -cells(0, 1).iter().map(|c| c.0).min().unwrap(), y: ROWS - 4 - cells(0, 1).iter().map(|c| c.1).max().unwrap() + 3 });
        let mut evs = vec![];
        m.lock(0, &mut evs);
        assert_eq!(m.wells[1].bedrock, 0);
    }

    #[test]
    fn garbage_off_sends_nothing() {
        let mut m = Match::new(&[vec![0], vec![1]], false, 11);
        let w = m.wells[0].w;
        for y in ROWS - 4..ROWS {
            for x in 1..w {
                m.wells[0].cells[(y * w + x) as usize] = 1;
            }
        }
        m.players[0].piece = Some(Active { kind: 0, rot: 1, x: -1, y: ROWS - 4 });
        m.players[0].grav = 1;
        let mut evs = vec![];
        m.step(&[idle(), idle()], &mut evs);
        assert!(evs.contains(&(0, Ev::Clear(4))));
        assert_eq!(m.wells[1].pending, 0);
    }

    #[test]
    fn win_rules_settle_as_soon_as_decided() {
        let mut m = Match::new(&[vec![0], vec![1], vec![2]], false, 5);
        assert_eq!(m.outcome(WinBy::Standing), None);
        m.players[0].score = 500;
        m.players[1].score = 100;
        m.players[2].score = 300;
        m.players[1].lines = 9;
        // well 1 goes out first, then well 0
        m.wells[1].over = true;
        m.wells[1].over_at = 100;
        m.wells[0].over = true;
        m.wells[0].over_at = 200;
        // standing: well 2 is the last one left
        assert_eq!(m.outcome(WinBy::Standing), Some(Some(2)));
        // points: well 2 (300) trails well 0 (500): keep playing
        assert_eq!(m.outcome(WinBy::Points), None);
        m.players[2].score = 501;
        assert_eq!(m.outcome(WinBy::Points), Some(Some(2)));
        // lines: well 1 has 9, well 2 has 0: keep playing; well 2 tops out -> well 1 wins
        assert_eq!(m.outcome(WinBy::Lines), None);
        m.wells[2].over = true;
        m.wells[2].over_at = 300;
        assert_eq!(m.outcome(WinBy::Lines), Some(Some(1)));
        // everyone out, points: 501 > 500
        assert_eq!(m.outcome(WinBy::Points), Some(Some(2)));
        // equal points: the one that lasted longer
        m.players[0].score = 501;
        assert_eq!(m.outcome(WinBy::Points), Some(Some(2)));
        m.wells[0].over_at = 300;
        assert_eq!(m.outcome(WinBy::Points), Some(None)); // dead heat
        // one well (solo / shared co-op): no winner, over when it tops out
        let mut solo = Match::new(&[vec![0, 1]], true, 5);
        assert_eq!(solo.outcome(WinBy::Points), None);
        solo.wells[0].over = true;
        assert_eq!(solo.outcome(WinBy::Points), Some(None));
    }

    #[test]
    fn paints_colour_locked_cells() {
        // a two-colour paint locks as a checkerboard: every other block in the second colour
        let mut m = Match::new(&[vec![0]], false, 9);
        m.players[0].paint = Paint::Stripes([3, 9, 0, 0, 0, 0], 2);
        m.players[0].piece = Some(Active { kind: 0, rot: 0, x: 3, y: ROWS - 1 });
        let mut evs = vec![];
        m.lock(0, &mut evs);
        let w = m.wells[0].w;
        let row: Vec<u8> = (3..7).map(|x| m.wells[0].cells[((ROWS - 1) * w + x) as usize]).collect();
        assert_eq!(row, vec![4, 10, 4, 10]);
        assert_eq!(Paint::ByKind([1, 2, 3, 4, 5, 6, 7]).at(5, 0, 0), 6);
        assert_eq!(Paint::Stripes([1, 2, 3, 0, 0, 0], 3).at(0, 1, 1), 3);
    }

    #[test]
    fn timed_games_wipe_on_top_out_and_end_on_the_clock() {
        let mut m = Match::new(&[vec![0], vec![1]], false, 3);
        m.time_limit = Some(100);
        let w = m.wells[0].w;
        for y in 0..ROWS {
            m.wells[0].cells[(y * w + 5) as usize] = 1; // spawn blocked: tops out at once
        }
        m.players[0].score = 400;
        let mut evs = vec![];
        m.step(&[idle(), idle()], &mut evs);
        assert!(evs.contains(&(0, Ev::TopOut)));
        assert!(!m.wells[0].over);
        assert!(m.wells[0].cells.iter().all(|&c| c == 0));
        assert_eq!(m.players[0].score, 300);
        assert_eq!(m.wells[0].wipe_t, WIPE_FRAMES);
        assert_eq!(m.outcome(WinBy::Points), None);
        m.players[1].score = 200;
        while m.frame < 100 {
            m.step(&[idle(), idle()], &mut evs);
        }
        assert!(m.players[0].piece.is_some()); // playing again after the pause
        assert_eq!(m.outcome(WinBy::Points), Some(Some(0))); // 300 > 200
        m.players[1].lines = 2;
        assert_eq!(m.outcome(WinBy::Lines), Some(Some(1)));
    }

    #[test]
    fn shared_wells_space_the_spawns() {
        let m = Match::with_width(&[vec![0, 1, 2, 3]], true, 24, 1);
        let xs: Vec<i32> = m.players.iter().map(|p| p.spawn_x).collect();
        assert_eq!(xs, vec![1, 7, 13, 19]);
        let m = Match::with_width(&[vec![0, 1]], true, 10, 1);
        let xs: Vec<i32> = m.players.iter().map(|p| p.spawn_x).collect();
        assert_eq!(xs, vec![1, 5]); // symmetric: columns 1-4 and 5-8
        let m = Match::with_width(&[vec![0, 1, 2]], true, 10, 1);
        let xs: Vec<i32> = m.players.iter().map(|p| p.spawn_x).collect();
        assert_eq!(xs, vec![0, 3, 6]);
        let m = Match::with_width(&[vec![0, 1]], true, 12, 1);
        let xs: Vec<i32> = m.players.iter().map(|p| p.spawn_x).collect();
        assert_eq!(xs, vec![1, 7]); // the cart's co-op columns
        let m = Match::new(&[vec![0]], false, 1);
        assert_eq!(m.players[0].spawn_x, 4);
    }

    #[test]
    fn same_sequence_for_everyone() {
        let mut m = Match::new(&[vec![0], vec![1]], false, 99);
        spawn(&mut m);
        assert_eq!(m.players[0].piece.unwrap().kind, m.players[1].piece.unwrap().kind);
        assert_eq!(m.players[0].next, m.players[1].next);
    }

    #[test]
    fn coop_pieces_block_each_other() {
        let mut m = Match::new(&[vec![0, 1]], true, 5);
        let mut evs = vec![];
        assert_eq!(m.wells[0].w, 12);
        for i in 0..600 {
            let inp = Input { right: true, right_pressed: i % 30 == 0, down: i % 50 < 25, down_pressed: i % 50 == 0, ..idle() };
            m.step(&[inp, idle()], &mut evs);
            let a = m.players[0].piece.map(|p| p.cells()).unwrap_or([(-9, -9); 4]);
            let b = m.players[1].piece.map(|p| p.cells()).unwrap_or([(-8, -8); 4]);
            assert!(!a.iter().any(|c| b.contains(c)), "pieces overlap at frame {}", i);
        }
    }

    #[test]
    fn spawn_blocked_tops_out() {
        let mut m = Match::new(&[vec![0]], false, 3);
        let w = m.wells[0].w;
        for y in 0..ROWS {
            m.wells[0].cells[(y * w) as usize + 5] = 1;
        }
        let mut evs = vec![];
        m.step(&[idle()], &mut evs);
        assert!(m.wells[0].over);
        assert!(m.done());
    }

    #[test]
    fn locking_in_hidden_rows_tops_out() {
        let mut m = Match::new(&[vec![0]], false, 3);
        let w = m.wells[0].w;
        // stack up to row 2 (first visible row) under the spawn columns
        for y in 2..ROWS {
            for x in 3..9 {
                m.wells[0].cells[(y * w + x) as usize] = 1;
            }
        }
        let mut evs = vec![];
        for _ in 0..200 {
            m.step(&[idle()], &mut evs);
            if m.done() {
                break;
            }
        }
        assert!(m.done());
        assert!(evs.contains(&(0, Ev::TopOut)));
    }

    #[test]
    fn garbage_and_flood_together_make_one_event() {
        let mut m = Match::new(&[vec![0], vec![1]], false, 1);
        m.garbage = 1;
        m.flood = true;
        let w = m.wells[0].w;
        for y in ROWS - 4..ROWS {
            for x in 1..w {
                m.wells[0].cells[(y * w + x) as usize] = 1;
            }
        }
        m.players[0].piece = Some(Active { kind: 0, rot: 1, x: -1, y: ROWS - 4 });
        let mut evs = vec![];
        m.lock(0, &mut evs);
        let thrown: Vec<&Ev> = evs.iter().filter(|e| matches!(e.1, Ev::Garbage(_))).map(|e| &e.1).collect();
        // a four: CRAP sends 4 garbage rows + the flood 2 bedrock rows, as one event
        assert_eq!(thrown, vec![&Ev::Garbage(6)]);
        assert_eq!((m.wells[1].pending, m.wells[1].bedrock), (4, 2));
    }

    #[test]
    fn timed_wipe_freezes_the_partner_too() {
        // a shared timed well: when player 0 tops out, player 1 must not spawn during the wipe pause
        let mut m = Match::with_width(&[vec![0, 1]], true, 12, 5);
        m.time_limit = Some(10_000);
        let w = m.wells[0].w;
        let x0 = m.players[0].spawn_x + 1;
        for y in 0..ROWS {
            m.wells[0].cells[(y * w + x0) as usize] = 1; // player 0's spawn is blocked
        }
        let mut evs = vec![];
        m.step(&[idle(), idle()], &mut evs);
        assert!(evs.contains(&(0, Ev::TopOut)));
        assert_eq!(m.wells[0].wipe_t, WIPE_FRAMES);
        assert!(m.players[1].piece.is_none(), "partner spawned into the wipe pause");
        for _ in 0..WIPE_FRAMES + 1 {
            m.step(&[idle(), idle()], &mut evs);
        }
        assert!(m.players[0].piece.is_some() && m.players[1].piece.is_some(), "both play on after the pause");
    }

    #[test]
    fn rising_rows_never_stack_pieces_on_each_other() {
        // two partners' pieces one above the other in a shared well; rising rows push both up, still apart
        let mut m = Match::with_width(&[vec![0, 1]], true, 12, 5);
        let w = m.wells[0].w;
        m.players[0].piece = Some(Active { kind: 1, rot: 0, x: 4, y: ROWS - 2 }); // O on the floor
        m.players[1].piece = Some(Active { kind: 1, rot: 0, x: 4, y: ROWS - 4 }); // O right above it
        let mut evs = vec![];
        m.push_rows(0, 0, vec![GARBAGE; 3 * w as usize], true, &mut evs);
        let a = m.players[0].piece.unwrap().cells();
        let b = m.players[1].piece.unwrap().cells();
        assert!(m.stack_free(0, &a) && m.stack_free(0, &b));
        assert!(!a.iter().any(|c| b.contains(c)), "pieces overlap: {:?} {:?}", a, b);
        assert_eq!(m.players[0].piece.unwrap().y, ROWS - 5);
        assert_eq!(m.players[1].piece.unwrap().y, ROWS - 7);
    }
}
