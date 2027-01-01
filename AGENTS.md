# fourtris — "Fourtris" (4-player couch falling-blocks game, tbor-linux TV)

**Repo:** tborwi/tbor-fourtris (**public** since 2026-12-25; keep family names/photos/house details out of it). Native Rust + SDL3 (hand-written SDL3 bindings in `src/sdl.rs`; crates only minimp3 + image since 2026-12-23),
built and run on **tbor-linux** (Living Room TV box), launched from its own top-level ES-DE system **Fourtris** (next to
Favorites and NES, with its own carousel art; since 2026-12-29, was the tile Apps & TV > Fourtris).
An original game: Tengen-style rules, its own 8-bit look, no art/music/name from any existing game.

## What it is
- Up to **4 players side by side** on one screen, each on their own controller (8BitDo pads; keyboard works too).
- **Modes** (Select in the lobby cycles; `Mode` in main.rs):
  - **VERSUS**: everyone gets their own 10x20 well, same piece sequence; the winner gets a crown (WIN BY below).
  - **CO-OP PAIRS**: pairs share one 12x20 well (screens 1+2 = well A, screens 3+4 = well B), like the NES Tengen co-op mode.
  - **DEMOLITION DERBY** (was CO-OP BIG until 2026-12-22): everyone in one large well, 6 columns per player (12 wide for 1-2 players, 18 for 3, 24 for 4).
  - **CO-OP** (normal size): everyone in one normal 10x20 well. Cramped with 3-4 (a spawn waits while a partner's
    piece is in the way, cart rule).
  - **TIMED**: everyone gets a well; the round lasts a **voted length**: each player votes with **LB/RB** in the lobby
    (keyboard K1 `,`/`.`, K2 `1`/`2`): **BULLET 1:00, BLITZ 3:00, RAPID 5:00, MARATHON 30:00** (`LENGTHS`); most votes
    wins, ties go to the shorter game, no votes = BLITZ; the lobby title shows the current result
    ("TIMED: BLITZ 3:00"), each card shows its vote. Nobody is knocked out: **a top out wipes that well, its players
    lose a quarter of their score**, and they play on after a 1 s pause ("TOPPED OUT -25%"; `Match::time_limit`,
    `top_out`). Clock in each player's panel between score and NEXT (red + tick each second for the last 10 s); at 0:00
    "TIME!", the **TIMED WIN** option (title OPTIONS, `Settings::timed_by`, settings `timed=score|lines`) decides: most
    points or most lines (ties on points; exact tie = no crown). **No points for placing pieces in timed games**: only
    clears score, paid at once to the clearer (100/400/900/2500 = `LINE_BONUS`), no level payout (levels still speed up). Garbage works. Scores are saved as mode
    "TIMED <LENGTH>".
  - Shared wells: each player gets an equal zone and spawns in the middle of it, rounded toward the well's centre so
    the spawns are symmetric (12 wide: columns 1 and 7 = the cart's; 10 wide with 2: 1 and 5). Score panels hug the well.
- **GARBAGE** (Options, off by default, not a Tengen rule; only where there are 2+ wells: VERSUS, CO-OP PAIRS, TIMED):
  three levels, each throwing more (the owner's names, 2026-12-22): **CRAP** = clearing 1/2/3/4 lines sends 0/1/2/4 rows,
  **SHIT** = 1/2/3/6, **DIARRHEA** = 2/3/5/8 (`game::GARBAGE_SEND`, `GARBAGE_LEVELS` in main.rs; settings
  `garbage=off|crap|shit|diarrhea`, the old `on` = CRAP), to every other well still playing. Garbage blocks are
  coloured by level (grey-brown, brown, mustard); the lobby blurb shows "GARBAGE: <LEVEL>". Your own incoming rows are cancelled first. Rows
  wait (red meter at the well's left edge) and rise when that well's next piece locks without a clear, one shared random
  gap per batch; blocks pushed off the top = top out (`rise_garbage` in game.rs).
- **WIN BY** (Options; any mode with 2+ wells = VERSUS, CO-OP PAIRS; `Match::outcome` in game.rs). The round ends as soon
  as the winner is certain, freezes 1.5 s with WINNER!/OUT on the wells, then the results:
  - **LAST STANDING** (default): ends when one well is left; if the last ones top out on the same frame, the one that
    lasted longer wins (exact tie = no crown).
  - **POINTS** / **LINES**: highest total wins (pairs add both players). Ends when everyone is out, or earlier when only
    one well is left and it is already strictly ahead, so a trailing survivor plays on until they pass the leader or
    top out. Ties go to whoever lasted longer. Countdown shows "MOST POINTS WINS" etc.; LINES sorts the results by lines.
  - Before 2026-12-22 the only rule was "last to top out", and the survivor played on alone until they topped out.
- **Rumble**: every line clear rumbles the clearing player's pad, harder and longer for more lines (1: 90 ms soft ..
  4: 420 ms full). The 8BitDo Ultimate 2C pads report FF_RUMBLE.
- **A four** flashes that well's frame white (only that well; it used to flash bars across the whole screen, which showed
  on everyone's well).
- **Lobby** (party-game flow inspired by TowerFall: press to join, pick your spot, quick rounds, crowns): press A to
  join, Left/Right = which screen (left to right) is yours, Up/Down = block colour (unique per player), A = ready, B =
  unready/leave, **Start = that player's options panel** (Up/Down row, Left/Right/A change, B/Start/DONE close; the round
  won't start while a panel is open). Options live in `PlayerOpts` + `PLAYER_OPTS` (main.rs); kept per seat for the session.
  - **AUTO-DROP** (off by default, not a Tengen rule; **X toggles it** in the lobby and in game, with an
    "AUTO-DROP ON/OFF" note over the well), keys chosen by **DROP KEY** = **UP**, **TRIGGER** or **BOTH** (default):
    - **Up**: a tap sends the piece to the floor at 1.25 rows/frame (`AUTO_DROP_NUM/DEN`); you can still
      slide/rotate on the way down.
    - **Trigger (LT or RT, whichever is squeezed harder)**: drops it at a speed set by how far you squeeze
      (`trigger_rate`: dead zone 20/255, then ~0.1 up to 1.25 rows/frame at full, pressure squared; let go = normal
      gravity; never slower than gravity). **After a piece lands the trigger must go back to neutral (under the dead
      zone) before it drops the next one** (`trig_armed`).
    - Locking from Up, or from a trigger at >= 1 row/frame, scores like a full-speed soft drop (d = 2). Holding Home turns
      the trigger off (Home + trigger = TV volume via pad-remote). **Down is always the cart's soft drop.**
  - **KID MODE** (off by default, not saved; 2026-12-29): that player's pieces fall at 40% speed since 2027-01-01, was half speed (gravity frames per
    row x2.5 in `Match::reload`, `Player::kid`); soft drop, auto-drop and trigger speeds unchanged. Lobby card tag "KID".
  - **GRID** (off by default): dotted vertical lines between the columns of your well (a shared well shows them if any
    of its players has GRID on).
  - **SHADOW** (off by default, 2026-12-23): an outline in your piece's colours (faint fill) where the falling piece
    will land if dropped now. Stack and floor only (partners' moving pieces are ignored); `Match::landing()`. Saved per
    profile like the others (players.tsv column 7, scores.tsv column 15; older lines = off). When everyone is ready it starts after 1 s (late joiners can still press A).
- **Block colours** (lobby Up/Down, unique per player; 30 choices): the scheme's own 8, then `art::SKINS`:
  patterns **CLASSIC** (the well-known colour per piece kind: I cyan, O yellow, T purple, L orange, J blue, S green,
  Z red), **PACKERS** (green, every other block gold), **BREWERS** (navy, every other block gold), **RASTA**
  (red/gold/green), **RAINBOW**, **PASTEL MIX**, **EURIMER** (purple #B366FF / pink #FF66FF stripes, a player's MY COLORS mix made built-in 2026-12-29); pastel pink/peach/yellow/mint/blue/purple; magenta, lime, teal,
  navy, brown, maroon, gold, silver, white. `game::Paint` = Solid / Stripes (colour by (x + y) inside the piece's box,
  so 2 colours = a checkerboard) / ByKind; locked cells store the palette index + 1 (0..7 scheme, 8.. `art::EXTRA`).
  Team colours are lifted a little from the official hex (#203731, #12284B) so they show on the black/purple wells.
- **Player icons + profiles** (lobby: Start -> options panel, rows ICON / GOOGLE / AUTO-DROP / GRID / DROP KEY / SHADOW): a player can
  pick one of 45 **16-bit icons** (`art::ICONS`, our own 16x16 sprites: body in the player's colours with automatic
  highlight/shade and a dark outline (18x18 drawn), fixed details from `icon_fixed` (eyes, tongue, flame...): top hat, race car, dog, boot, ship, thimble, iron,
  cat, duck, dino, robot (board-game-token kinds of objects), smile, heart, star, skull, ghost, alien, fire, rocket,
  pizza, cheese, sun, moon, bolt, poop (emoji-style), and the innuendo emoji set drawn as plain objects (eggplant,
  peach, droplets, taco, cherries, banana, tongue, smirk, devil, hot face, hot dog, donut, cucumber, melons, chili,
  kiss, oyster, peanut, rooster, wink; asked 2026-12-22)), drawn in their block colours (patterns in 4-pixel blocks)
  instead of "P1" on the lobby card, score panel/header and results. Icons are unique per player. **The icon is the
  local profile**: picking it brings back that profile's last colour (if free) and AUTO-DROP/GRID.
- **Score history** (`src/stats.rs`): every finished round adds one line per tracked player (icon or Google) to
  `~/.config/fourtris/scores.tsv` (unix time, key `icon:<NAME>` or `g:<google sub>`, name, icon, score, lines, level,
  frames alive, mode, won, colour, auto-drop, grid). Players without an icon or sign-in ("P1") are not tracked;
  rounds quit from the pause menu are not recorded. Results show NEW BEST! when a tracked player beats their best.
- **SCOREBOARD** (title menu): every profile, best score first, icon + name in their **last colour**: BEST, GAMES,
  CROWNS (lifetime), SESSION (crowns since Fourtris was started), MINUTES (lifetime, time alive in rounds), last 4
  scores. Up/Down scroll (12 rows), B back.
- **Google sign-in** (options panel row GOOGLE, A): OAuth device flow for TVs through `scripts/fourtris-google`
  (stdlib Python, installed next to the binary). The card shows "GOOGLE.COM/DEVICE" + a code; the player enters it on
  their phone; B cancels. Only the account id (`sub`) and first name are kept (profile `g:<sub>`, name on the card and
  scoreboard); tokens are thrown away. Signing in brings back that profile's icon, colour and options. **Needs a
  Google OAuth client** (free). Google renamed the menus in 2025: the consent screen is now **Google Auth
  Platform** (console.cloud.google.com/auth/overview, or search "Google Auth Platform"). Pick/create a project ->
  Get started (app name Fourtris, support email, Audience **External**, contact email) -> Data Access: add scopes
  openid + .../auth/userinfo.profile only -> Audience: add the family as test users or Publish app (basic scopes need
  no Google review; skip the logo, a logo triggers brand verification) -> Clients -> Create client, type
  **"TVs and Limited Input devices"** -> download the JSON to tbor-linux `~/.config/fourtris/google-oauth.json`
  (chmod 600, never in git). Until then the row says NOT SET UP. Set up and tested 2026-12-23 (client in its own Cloud project "Fourtris", so the consent screen says Fourtris; a client inside another project shows that project's app name).
- **No setup options** on purpose (no start level, no starting garbage): every round starts at level 0.
- **Attract mode (2026-12-28)**: the title left alone for 20 s (no button held) shows arcade-style high score pages,
  8 s each, then back to the title; any button returns to the title (`Screen::Attract`, `draw_attract`,
  `attract_pages`). Pages, top 10, current icon + name in each profile's last colour, gold/silver/bronze ranks:
  **HIGH SCORES - 1 PLAYER** and **MOST LINES - 1 PLAYER** (best single-player round, not TIMED, with its local date),
  **MOST CROWNS**, **MOST PLAY TIME** (lifetime totals). Single player = scores.tsv column 16 `players` (players in the
  round, tracked or not; added 2026-12-28); older lines count the lines of that round (same time + mode), so an old round
  with an untracked partner can count as solo. Empty pages are skipped; no profiles = no attract mode. `--attract --shot N`.
- **Title screen**: an 8-bit medieval tower built from the seven piece shapes that drops in piece by piece
  (`src/art.rs` TOWER, generated and checked by `tools/tower.py`, which tiles the mask with real tetrominoes).
- **Options**: COLORS = **OUTRUN** (synthwave sun + grid, neon blocks), **CLASSIC** (black sky, stars, grey brick,
  NES palette) or **BLACK** (solid black, plain grey frames, bright blocks); SOUND FX on/off; GARBAGE OFF/CRAP/SHIT/DIARRHEA;
  WIN BY (`win=standing|points|lines`). Saved in `~/.config/fourtris/settings.txt`.
- **Buttons go by the letter printed on them** (`pad_bit`, SDL_GetGamepadButtonLabel; the 8BitDo Ultimate 2C pads are
  Xbox-style: A bottom, B right, X left, Y top, checked on tbor-linux 2026-12-22): **A = accept** (join, ready, menus,
  play again, resume) and rotate clockwise; **B = cancel** (back, unready, leave) and rotate counter-clockwise;
  **Y = change colour** to the next free one, in the lobby (even when ready) and **in game** (the falling piece and
  everything after it; the stack keeps the colours it was built with); **X = auto-drop on/off**. Unknown layouts fall back to
  position (bottom A, right B, top Y). Before 2026-12-22 it was NES-style by position (right = A, bottom = B), so the
  button printed A cancelled.
- **Controls in game**: D-pad/left stick move + soft drop (Down), A rotate clockwise, B counter-clockwise, Y colour,
  X auto-drop on/off, Up and/or LT/RT auto-drop (when on, per DROP KEY), Start =
  pause (A/Start resume, Select = back to lobby), **Select+Start = quit** to ES-DE (also handled by `pad-exit`).
  **Keyboard (standard keys, K1, since 2026-12-22 #940)**: arrows move, Down soft drop, **Up / X / Enter rotate
  clockwise** (Enter also accepts/joins), **Z / Ctrl / Backspace** the other way (and cancel), **Space drops** (tap = to the
  floor, hold = full speed; needs AUTO-DROP, which is on by default for a keyboard player), C / Shift colour, V auto-drop,
  P / F1 pause (lobby: options), Tab mode, `,` `.` / PgUp PgDn vote, **Esc = back in menus, pause/resume in game, quit on
  the title**; **F11 / Alt+Enter** full screen <-> window. K2 (second keyboard player): W A S D (W = drop like a pad's
  Up), E (A), Q (B), R (Y), F (X), G (Start), T (Select), 1/2 vote.
- **Controllers (2026-12-22 #940)**: every SDL-mapped pad (Xbox, PS3/4/5, Switch Pro/Joy-Con, GameCube, Steam, 8BitDo...);
  `Kind` per controller from `SDL_GetGamepadType`, shown on the lobby card ("SCREEN 2  PS5") and used for the card's
  prompts (`Kind::button`: PS ×○□△ glyphs + OPTIONS/SHARE/CREATE, L1/R1, L2/R2; Switch + - L R ZL/ZR; keyboard key
  names); the pause box uses the pauser's names. **Unmapped joysticks** are used raw (`Src::Joy`: hat/axes 0-1 move,
  buttons 0-7 = A B X Y LB RB Select Start, `joy_bit`); extra mappings from `gamecontrollerdb.txt` next to the program or
  in the config folder (`SDL_GAMECONTROLLERCONFIG_FILE`). Rumble on joysticks too (`Ctrl::rumble`). Preview flags
  `--pads xbox,ps5,switch,key,...` and `--unready` show the prompts headless.

## Rules (src/game.rs) = NES Tengen Tetris, from TetrisWiki + our own disassembly of the cart
Full notes with ROM addresses: `docs/tengen-notes.md`. Summary:
- Per piece `min(d*r*(r+h), 999)`: r = level+1, h = height of the lowest point where the piece rests (0 = floor),
  **d = 2 only if the soft drop had reached full speed** (1 frame/row) when it landed.
- Line bonuses 100/400/900/2500, paid at each level mark (co-op: both players). Levels every 30 lines x5, then 50, max 17.
- Gravity frames/row 33 28 24 20 17 14 11 9 7 6 | 5/6 alternating by row (5.5), 5, 4.5, 4, 3.75, 3.5, 3.25, 3.
  **Co-op has its own slower table**: 33 28 24 20 18 17 16 15 14 13 12 11 10 9 8 7 6 5.
- Sideways: move on press, auto-repeat 10 frames later then every 6; against a wall retries every 2. No auto-repeat
  and no fresh taps while Down is held.
- Rotation A = clockwise, B = counter-clockwise; blocked -> one column left, else nothing. **Holding A/B repeats every
  15 frames.** Shapes/orientations checked against the cart's table (test `shapes_match_the_cartridge`).
- Soft drop: Down only (not with Left/Right), accelerates 5,4,3,2,1 frames per row; 20-frame wait right after a spawn
  unless Down was released.
- Spawn the frame after a lock; first fall after 20 frames (48 for the first piece). Pieces uniform random. No lock delay.
- Line clear freezes the well 29 frames (co-op 33, both players). Top out = a piece locks with its top in the 2
  hidden rows (or the spawn is blocked).
- **Deliberate changes ("no slow downs or glitchy drops"):** no lag frames; held Down never carries into the next
  piece; no "+2 frames of gravity after a sideways move" (cart $862E, which in versus can hit the *other* player).
- 1 next piece, no hold, no hard drop, pieces spawn in 2 hidden rows (column 5; co-op columns 2 and 8).

## Latency
- With vsync on a 59-61 Hz display: exactly **one game tick per displayed frame** (no accumulator jitter); input is
  polled right before the tick; button presses are latched so a tap shorter than a frame still counts.
- `--no-vsync`: renders immediately (may tear), fixed 60 Hz ticks. `--windowed` for testing on a desktop.
- 640x360 logical screen, integer-scaled (3x on 1080p, 6x on 4K): sharp pixels, no filtering cost.
- Sound effects are synthesized (square/triangle/noise) with ~25 ms queued audio.

## Music, colours, emoji, pictures (2026-12-23, shift #978)
- **Music = your own MP3s** (`src/music.rs`). The Wall-E Game Soundtrack hook (`fourtris-music`, Jellyfin shim),
  Wall-E Songs streaming (`netmusic.rs`, `songs.txt`, ureq) and the Song Queue QR were **removed** on request.
  Tracks: `~/.config/fourtris/music/*.mp3` (Windows `%APPDATA%\fourtris\music`) plus `music/` next to the exe (the
  Windows zip). Options > MUSIC (A = dropdown): OFF, RANDOM (new random track each time one ends, never the same twice),
  or one track on repeat (settings `music=off|random|<file>`; old `soundtrack=off` reads as OFF). Plays only during
  rounds, pauses on every menu (keeps its place). Pause screen Y toggle removed. `--no-music` = silent.
- **Built-in tracks:** three ORIGINAL chiptunes, `tools/chiptune.py` (numpy tracker: square lead + chord stabs, triangle
  bass, noise drums; lame MP3) -> `assets/music/Fourtris - {Steppe Run,Birch Waltz,Four Wells}.mp3` (66/112/70 s,
  folk-minor "falling blocks" style). Deliberately **not** Korobeiniki (public domain, but it IS the Tetris theme;
  this game uses nothing from an existing game). install.sh seeds them into tbor-linux's music folder once (marker
  `.builtin-2026-12-23`, so deleting one sticks); build-windows.sh puts them in the zip's `music/`. Not yet heard on the TV.
- **Upload page, this computer only** (`src/upload.rs`; local-only since 2027-01-01, v0.6.1, the owner's call: song and
  picture upload stay local to the machine): the game serves `http://localhost:8151` on 127.0.0.1 (std TcpListener, not
  started under `--shot`). Other devices can't connect, and a request must name this computer in Host (and Origin, when
  sent), else 403, so a web page open in a local browser can't post to it either. The PICTURES screen, the MUSIC dropdown
  and the Options hints show the address. The phone QR codes (title screen bottom right, PICTURES screen) were removed:
  the TV box's firewall blocked the port anyway, so phones never reached it. Picture: the page centre-crops to 256x256 in
  the browser (so HEIC/huge photos never reach the game) and POSTs raw RGBA to `/picture?w=&h=&name=`; song: the MP3
  itself to `/song?name=` (60 MB max, ID3/frame-sync check, file name sanitised). Screens reload on `upload::CHANGES`.
  Checked with curl on tbor-linux 2027-01-01: loopback 200, foreign Host/Origin 403, LAN address refused.
  Options weighed for adding pictures (2026-12-23, when it was a phone page): phone page (chosen: a TV has no file picker), drop folder (also done:
  `pictures/inbox/` PNG/JPEG, converted at start/menu open, originals moved to `pictures/originals/`), Google Photos
  album (rejected: needs OAuth scopes + internet), USB stick (rejected: mounting from a game).
- **Auto 16-bit engine** (`src/pixelize.rs`, no ML): keeps existing alpha, else flood-fills a near-uniform border colour
  away; crops to the subject (4 % margin) or the middle square; alpha-weighted area average to 32x32 and 16x16;
  saturation x1.25, contrast x1.08; median cut to 15 colours; 15-bit colour. Saved as `pictures/<n>.icon` (name line +
  1024 + 256 hex pixels). Busy photo backgrounds stay (the photo faces used rembg offline; not in the game).
- **Emoji:** every fully-qualified emoji in Unicode `emoji-test.txt` (v18.0, 3963) drawn from Noto Color Emoji (OFL) by
  `tools/emoji_build.py` -> `assets/emoji.bin` (8 MB, include_bytes!; 32x32 RGB555+opaque bit, 15 colours; 16x16 made at
  load). Icons are numbered drawn, photo faces, emoji, pictures (`art::FIXED_ICONS`, `custom.rs`). Options > EMOJI: grid
  per Unicode group (LB/RB), A = on/off, Y = whole group, X = rename (on-screen keyboard). Off list `emoji-off.txt`,
  renames `emoji-names.tsv` (by emoji characters). Off emoji are not offered in the lobby ICON dropdown (LB/RB there jumps
  a letter). The name is the profile key, so renaming one starts a new profile.
- **MY COLORS** (Options): up to 32 colours of one or two colours (12x6 grid picker, Y on COLOR 2 = none), named with the
  keyboard; `colors.tsv` (name, RRGGBB, RRGGBB or -). They follow the built-in ones in the lobby Y cycle
  (`art::choices()`, palette indexes 64+, `custom::pal`); two colours alternate block by block like PACKERS.
- **Lobby GOOGLE:** not signed in shows SIGN IN; the dropdown is SIGN IN (new sign-in), remembered players A-Z, SIGN OUT.
- **Still backgrounds:** OUTRUN's grid no longer scrolls and CLASSIC's stars no longer twinkle.
- Screenshot flags: `--options N` (row), `--mycolors`, `--color-edit`, `--emoji`, `--pictures`, `--kb`, `--lobby --pick`.
- **Remembered Google players (2026-12-23):** every sign-in is kept in `~/.config/fourtris/google.tsv` (account id, name, last used, last player number; no tokens: the sign-in only names the profile). Joining as player N signs in the account last used as player N (if no one else has it). Options > GOOGLE: A opens a dropdown (NONE, remembered players not in use A-Z, NEW SIGN-IN = QR card). Picking one makes it the default for that player number. Not yet tried with real pads (headless shots cannot join).
- **Player options saved per profile (2026-12-23):** `~/.config/fourtris/players.tsv` (key `g:<sub>` or `icon:<NAME>`, icon, colour, auto-drop, grid, drop key), written the moment they change in the lobby (`sync_prefs` after `update_lobby`), restored by `apply_profile` (players.tsv first, scores.tsv fallback). A Google player also gets their saved icon back. Checked headless (lobby preview writes the file).
- **Google sign-in QR (2026-12-23):** the sign-in card shows a QR of `https://www.google.com/device?user_code=<code>` (Google keeps the code through its redirect to accounts.google.com/device, so the phone opens with it filled in; not yet tried on a phone), with "OR GOOGLE.COM/DEVICE:" + the code below as the fallback (`signin_qr`, `draw_qr`, qrencode; no qrencode = the old text card). Card is 166 px tall while a code shows.
- **Photo faces (2026-12-23):** **Private since 2026-12-25:** the table lives in git-ignored `private/faces.rs` (build.rs copies it in, or `src/faces_public.rs` when absent), so the public repo has only TREVOR (the owner, a permanent icon, his choice) and no other family photos or names. extra icons after the 45 drawn ones (15 since the album refresh): whole heads from a private family photo album, background removed (rembg isnet + head ellipse, neck cut at the chin), SNES-style (15 colours + transparent, 15-bit colour), 32x32 on big tags (36 px) and 16x16 on small ones, drawn full colour (not in player colours) with the dark outline. Data `private/faces.rs` (generated, included by `src/faces.rs`, `art::icon_face/icon_name/icon_count`), generator `tools/faces_build.py` (photos not in git; needs a venv with rembg). Album refreshed 2026-12-23 (shift #951): 15 photos (10 kept, 5 new, 10 removed), photos in hi2/. Names (album order) are in `private/faces.rs`. The name is the score-history key, so renaming one starts a new profile. `FOURTRIS_PREVIEW_ICONS=45,52,..` sets preview icons for `--shot`.

- **2026-12-29:** crown rows show `^N` (one crown + count) once crowns reach 10, or exceed a row's room (tag 8, HUD 3): `crown_str` in main.rs.

## Build / install
- `scripts/install.sh` (run on tbor-ai): rsync to tbor-linux `~/src/fourtris`, `cargo test` + `cargo build --release`
  there, installs `~/.local/bin/fourtris` (and removes the old fourtris-music), writes `~/Games/Fourtris/Fourtris.tile` (ES-DE system
  `fourtris`; its system entry and art come from tbor-linux's `src/esde-systems`), adds fourtris to
  `~/bin/close-games` and `~/bin/pad-exit` (with .bak copies). Restart ES-DE to see the tile.
- **Windows**: `bash scripts/build-windows.sh` on tbor-ai -> `dist/fourtris-windows.zip` (unzip, run fourtris.exe; Docker
  cross-build + tests under Wine, see the 2026-12-22 #939 log line). Bump `ARG SDL` in `tools/windows/Dockerfile` with
  the Linux SDL3 version.
- **Linux (portable, 2026-12-24)**: `bash scripts/build-linux.sh` on tbor-ai -> `dist/fourtris-linux.tar.gz` (fourtris +
  libSDL3.so.0 + music/ + README.txt from `tools/linux/`). Docker image `fourtris-linux-build` (`tools/linux/Dockerfile`:
  rust:1-slim-bookworm + SDL3 built from source with X11/Wayland+libdecor/PipeWire/Pulse/ALSA/udev/D-Bus/IBus); the binary
  has RUNPATH `$ORIGIN`, so it uses the bundled SDL3. Needs glibc >= 2.34 (Ubuntu 22.04+, Debian 12, SteamOS, Fedora,
  Arch). The tbor-linux build itself needs glibc 2.39 and CachyOS's SDL3 2.43, so it is not for sharing. Build output in
  `target-linux/` (git-ignored). Bump `ARG SDL` with the Windows one.
- Rust on tbor-linux = Arch package `rust` (1.100.1, installed 2026-12-22 by pacman); SDL3 3.4.22.
- ES-DE cover: `~/ES-DE/downloaded_media/fourtris/covers/Fourtris.png` (a title-screen screenshot; was under steam/ before 2026-12-29).
- The TV output runs at **1080p 144 Hz**, so the game uses the fixed 60 Hz tick and redraws at 144 Hz (the one-tick-per-frame
  path only kicks in on a 59-61 Hz display).
- Smoke test over SSH without touching the soundtrack: `source ~/bin/tv-env.sh; timeout 20 ~/.local/bin/fourtris --no-music &`
  then `python3 ~/.local/bin/esde-key.py sleep2 enter enter` (Play, join with keyboard K1, ready) and `spectacle -b -n -f -o x.png`.
- **Headless screenshots** (no TV, any box with SDL3, e.g. tbor-ai with the binary copied over):
  `SDL_VIDEO_DRIVER=offscreen SDL_AUDIO_DRIVER=dummy XDG_CONFIG_HOME=<dir> fourtris --windowed --no-music
  --preview-big 4 --shot x.bmp 1500` runs 1500 ticks and saves one 1280x720 frame (`--preview|-pairs|-big|-coop|-timed N`,
  `--colors a,b,c,d` = colour choice per preview player, `--lobby` = lobby with P1's options panel open (`--pick` = its ICON dropdown open) (`--google-demo` = P2's sign-in card), `--scores` = scoreboard, `--options` = options screen on WIN BY; scheme/garbage from
  `<dir>/fourtris/settings.txt`). With garbage on, the shot feeds every well 2 rows mid-run and 3 at the end (meter).
- Tests: `cargo test` (rules vs the cart: shapes, gravity table, DAS 10/6, soft-drop acceleration + double score,
  48/33 first fall, 29-frame line clear, level bonus, shared sequence, co-op collisions, both top-out rules).

## Log
- 2026-12-22 (shift #916): v0.1.0 written (rules, title tower, Outrun/Classic, lobby, versus/co-op, results with
  crowns, SFX, music hook). `fourtris-music status` tested on tbor-linux (finds the shim session). **Not compiled
  yet**: no Rust toolchain on tbor-linux/tbor-ai, and installing one needed an OK.
- 2026-12-22: rules re-done from a disassembly of an owned Tengen cart dump (`tools/dis6502.py`, notes in
  `docs/tengen-notes.md`; the ROM is not in the repo). Replaced the guessed DAS/soft drop/delays with the cart's.
- 2026-12-22 (shift #918): Rust installed (pacman, approved), built with no warnings, 13/13 tests pass, installed
  (binary, helper, tile + cover, close-games/pad-exit, pad-exit restarted). Ran on the TV: title + a solo round render at 3x.
  Not yet tested: real 8BitDo pads, co-op, 4 players, results screen. Smoke test note: launching without --no-music pauses
  the Game Soundtrack (by design); it paused a song once during testing and was resumed at once.
  Visual fixes: sun moved off the title menu, grid perspective lines drawn per pixel row (were stair steps).
- 2026-12-22: wells use the full height: blocks 16 px (15 px in 4-player versus), wells sit on the bottom edge, hidden
  spawn rows above. Score panel beside the well when there are >= 64 px at the side (1-2 players versus, co-op), else
  a 2-line header in the top corners. `--preview N` / `--preview-coop N` jumps into a round with N idle players for
  layout screenshots. 4-player versus checked on the TV; 1-3 player and co-op layouts not yet screenshotted.
- 2026-12-22: per-player options panel in the lobby (Start), first option AUTO-DROP. 14/14 tests. Installed; lobby panel
  not screenshotted yet (Fourtris was in use on the TV).
- 2026-12-22 (shift #923): BLACK colour scheme; modes VERSUS / CO-OP PAIRS / CO-OP BIG / CO-OP; GARBAGE option; rumble on
  line clears; four-flash only on the clearing well (fixes the "line clear redraws on the other screens" glitch: the old
  flash drew white bars across the whole screen); GRID player option; symmetric shared-well spawns; left score panels
  hug the well (a lone left panel sat at the screen edge); AUTO-DROP label moved under NEXT (overlapped LINES).
  `--shot`/`--lobby`/`--options` for headless screenshots. 17/17 tests, no warnings. All modes x 3 schemes checked
  headless on tbor-ai; installed while a round was running on the TV (that round keeps the old build until relaunch).
- 2026-12-22 (shift #924): versus WIN BY option (LAST STANDING / POINTS / LINES), rounds end as soon as the winner is
  certain. 18/18 tests (new `win_rules_settle_as_soon_as_decided`), no warnings; options/countdown/results checked headless.
- 2026-12-22 (shift #925): 21 more block colours: CLASSIC per-piece, PACKERS, BREWERS, RASTA, RAINBOW, PASTEL MIX,
  6 pastels, 9 more solids (`game::Paint`, `art::SKINS/EXTRA`). 19/19 tests; lobby, 4-player versus and CO-OP BIG
  checked headless.
- 2026-12-22 (shift #926): face buttons by printed label: A accept / rotate cw, B cancel / rotate ccw, Y next colour
  (lobby + live in game), A also resumes from pause. 19/19 tests; labels confirmed on the three 8BitDo pads.
- 2026-12-22 (shift #927): auto-drop moved from Down to Up; LT/RT = pressure-controlled drop (auto-drop players);
  X toggles auto-drop in lobby and game; Down is always the Tengen soft drop. 20/20 tests (new
  `trigger_drop_speed_follows_pressure`). Not yet tried with real pads.
- 2026-12-22: CO-OP BIG renamed DEMOLITION DERBY (display name only; code still `Mode::Big`, `--preview-big`).
- 2026-12-22 (shift #929): 25 8-bit player icons, score history + profiles (`stats.rs`, scores.tsv), SCOREBOARD
  (best, games, lifetime + session crowns, minutes, last scores, last colours), NEW BEST!, Google sign-in via device
  flow (`fourtris-google`; waits for an OAuth client file). 22/22 tests; lobby, game, results, scoreboard and the
  sign-in card checked headless (preview seats get icons).
- 2026-12-22 (shift #930): icons redrawn as 16-bit 16x16 sprites (shaded body in the player's colours, outline, fixed
  detail colours); lobby icon 36 px, panels/headers/results/scoreboard 18 px (4-player header shifts its text right);
  lobby options panel + Google card moved down so the icon's name and best score stay visible. 22/22 tests.
- 2026-12-22 (shift #931): TIMED mode (BULLET/BLITZ/RAPID/MARATHON by lobby vote on LB/RB; top out = well wiped,
  -25% score; clock; TIME!; most points/lines wins). '%' glyph added. 24/24 tests (timed engine + vote count);
  lobby, countdown, clock (2- and 4-player), TIME! and results checked headless.
- 2026-12-22 (shift #932): DROP KEY player option (UP or RT; saved in profiles, 14th scores.tsv column); the right
  trigger re-arms only after going back to neutral once a piece has landed; LT no longer drops. 24/24 tests.
- 2026-12-22 (shift #933): DROP KEY is now UP / TRIGGER / BOTH (default BOTH); either trigger works. Player options
  can have more than two values (`PLAYER_OPTS` value lists, `PlayerOpts::cycle`). scores.tsv column 14 = drop key
  0/1/2 (missing = BOTH). 24/24 tests.
- 2026-12-22 (shift #934): 20 more icons (innuendo emoji set as plain objects, list above), 45 total; new fixed
  icon colours g/n/t (green/brown/tan). Scoreboard checked headless. 24/24 tests.
- 2026-12-22 (shift #935): the lobby follows the colour scheme: player cards and the options / Google panels are framed
  and filled like that scheme's wells (`Gfx::framed`: OUTRUN neon frame + row lines, CLASSIC bricks, BLACK grey); panel
  titles in the scheme's accent instead of the player's colour. 24/24 tests.
- 2026-12-22 (shift #936): TIMED clock moved into every player's panel, between their score and their next piece (side
  panel: TIME above NEXT; 4-well top strip: between the score and the next piece); the top-centre clock is gone.
  Lobby: a player's card and their OPTIONS / GOOGLE panels are framed in that player's colour(s) (`framed_paint`: 8 px
  segments cycle through the paint, so PACKERS alternates green/gold); the colour name, option tags, READY! and the
  selected menu row use their brightest colour. Empty cards keep the scheme's well frame. 24/24 tests.
- 2026-12-22 (shift #937): TIMED WIN option (SCORE / LINES) on the title OPTIONS screen; timed games give no points
  for placing pieces, a clear pays its line bonus at once (no level payout). Test
  `timed_scores_lines_only_and_at_once`. 25/25 tests.
- 2026-12-22 (shift #938): GARBAGE is now OFF / CRAP / SHIT / DIARRHEA (sends 0/1/2/4, 1/2/3/6, 2/3/5/8 rows for
  1/2/3/4 lines), garbage blocks coloured by level. Test `garbage_levels_send_more`. 26/26 tests.
- 2026-12-22 (shift #939): **Windows build.** `bash scripts/build-windows.sh` (on tbor-ai) cross-compiles in Docker
  (image `fourtris-win-build` from `tools/windows/Dockerfile`: rust:1-slim-trixie + MinGW-w64 + official SDL3 3.4.22
  MinGW kit + Wine 10), runs the 26 tests under Wine, and packs `dist/fourtris-windows.zip` (fourtris.exe, SDL3.dll,
  README.txt from `tools/windows/`). Build output in `target-win/`, both git-ignored. Windows: no console window
  (`windows_subsystem`), settings + scores in `%APPDATA%\fourtris` (`stats::config_dir`; XDG_CONFIG_HOME still wins),
  no music or Google helpers (game runs without them). Checked: the .exe renders gameplay + lobby headless under Wine
  (`SDL_VIDEO_DRIVER=offscreen`). Bookworm's Wine 8 cannot run Rust >= 1.78 programs (no bcryptprimitives.dll).
- 2026-12-22 (shift #940): controller support built out (type per controller shown on the lobby card, PlayStation /
  Switch / keyboard button names in the card prompts and pause box, raw joystick fallback, gamecontrollerdb.txt,
  joystick rumble) and standard keyboard keys (Up rotates, Space drops, Esc back/pause, Enter accepts, F11/Alt+Enter);
  install.sh no longer copies target-win/ and dist/ to tbor-linux. Windows README updated. 28/28 tests.
- 2026-12-23 (shift #946): Google sign-in setup steps rewritten for the renamed console menus (Google Auth Platform: Branding / Audience / Data Access / Clients).
- 2026-12-23 (shift #948): Google OAuth client installed on tbor-linux (~/.config/fourtris/google-oauth.json, 600). Device sign-in tested end to end: Google returned the account and the player's first name.
- 2026-12-23 (shift #949): OAuth client moved to its own Cloud project "Fourtris" (the first one sat in Pickleball Pools, so Google showed that name). Re-tested: ok. The old client in the Pickleball project can be deleted.
- 2026-12-23 (shift #973): Wall-E Songs streaming (netmusic.rs, songs.txt), Windows README music note; 29/29 tests Linux + Wine; streamed + skip tested headless on tbor-linux and under Wine, title QR decodes to the songs.tbor.ing link. (Claude)
- 2026-12-23 (shift #975): living room Fourtris switched to Wall-E Songs: tbor-linux ~/.config/fourtris/songs.txt (key "Living Room"); title QR = songs.tbor.ing link with Google sign-in, music streamed in-game. Remove the file to go back to fourtris-music + LAN Song Queue. (Claude)
- 2026-12-23 (shift #976): **SHADOW** player option (landing outline, per player, saved with the profile). 30 tests.
- 2026-12-23: lobby player options ICON and GOOGLE are now **A-Z dropdowns** (A or Left/Right opens on the current value, Up/Down move, Left/Right page, A picks, B back; `Pick`, `icon_choices`/`account_choices` in main.rs). Fixes the bug report: Left/Right cycled icons in art order and Google players in last-used order, which reshuffled on every pick. 30 tests; headless shot checked.
- 2026-12-23 (shift #978): MY COLORS, all Unicode emoji (on/off + rename), pictures via phone page + auto 16-bit engine, own-MP3 music (soundtrack/Wall-E Songs removed) with 3 original chiptunes, Google SIGN IN wording, still OUTRUN/stars. 37 tests Linux + Wine; Windows zip rebuilt.
- 2026-12-23 (shift #979): **Select = every mode step** (`App::cycle_mode`): VERSUS: LAST STANDING / POINTS / LINES, CO-OP PAIRS: same three, DEMOLITION DERBY, TIMED: BULLET / BLITZ / RAPID / MARATHON, round again (settings `win=`, `length=`). Timed length votes (LB/RB) removed; WIN BY removed from Options (TIMED WIN stays); CO-OP normal-size (`Mode::Shared`, 10-wide shared well) removed. Older notes above about votes, WIN BY in Options and CO-OP normal size are superseded. 37 tests.
- 2026-12-23 (shift #980): **Bedrock flood** in LAST STANDING (VERSUS / CO-OP PAIRS, 2+ wells; `Match::flood`, set from `win_rule()`): a 3-line clear raises every other live well's floor 1 row of bedrock, a 4-line clear 2 (`game::BEDROCK_SEND`). Bedrock (`game::BEDROCK`, dark stone colour) is solid, never clears, rises at the target's next tick that is not mid-clear (`Well::bedrock`, `rise_bedrock` -> shared `push_rows`), pushes the stack up (blocks off the top = top out). Works with GARBAGE: garbage goes in above the bedrock. Lobby blurb says "3-4 LINES RAISE THEIR FLOOR". Not in POINTS/LINES/TIMED/DERBY. 39 tests.
- 2026-12-24 (shift #989): **bug sweep** from a full code review, 8 fixes, 44 tests: (1) keyboard keys release the
  button their own key-down pressed (`Ctrl::key`): Esc leaving Options/Lobby used to leave K1's B stuck, which spun the
  piece every 15 frames and swallowed the next Z/Ctrl/Backspace; (2) shared keys (Ctrl+Z+Backspace = B) stay held until
  all are up; (3) timed: a partner no longer spawns into the 1 s wipe pause; (4) garbage + bedrock flood from one clear
  = one `Ev::Garbage` (one sound); (5) rising rows/line clears lift falling pieces clear of each other too
  (`Match::lift_pieces`, lowest first; DERBY pieces could overlap); (6) best scores per mode: NEW BEST! and the lobby
  card compare within the same mode (`Profile::best_in`), SCOREBOARD BEST = piece-scoring modes + new TIMED column;
  (7) upload page: max 4 connections (503 past that), a same-name song becomes "NAME 2.mp3" instead of overwriting,
  picture names unique against pictures saved since the last reload, saves serialised (`upload::SAVE`);
  (8) a seated pad switching off mid-round pauses the game ("P2 CONTROLLER OFF"), the lobby card says CONTROLLER OFF
  and the round won't start until it's back (turning it on gives it the seat back, `add_ctrl`).
- 2026-12-24 (shift #990): **portable Linux package** (`scripts/build-linux.sh`, above) next to the Windows zip; both rebuilt
  from c22adc5 (44 tests each: Docker/Debian 12 and Wine), headless shots from the unpacked tarball checked on tbor-ai and
  tbor-linux, both Taildropped to the owner's phone as fourtris-{windows,linux}-20261224.
- 2026-12-25 (shift #997): **repo made public.** Family photo faces moved to git-ignored `private/faces.rs` (+ `build.rs`
  stub, 44/44 tests with and without it), names scrubbed from the docs, history squashed to one commit (old history:
  `~/backups/tbor-fourtris-before-public-20261225.bundle` on tbor-ai, mode 600). Back up `private/` separately: it is not in git.
- 2026-12-25 (shift #1001): public **README.md** (features, modes, controls, rules, build, credits) + `docs/building.md`
  + `docs/screenshots/*.png` (9 shots from a clean clone of the public repo, so only the TREVOR face; title shot taken with
  `unshare -rn` so the upload QR, which encodes the LAN IP, is not drawn). Repo has no LICENSE yet (all rights reserved).
- 2026-12-25 (shift #1002): **GitHub release v0.1.0** (fourtris-{linux,windows}-x86_64 + SHA256SUMS), built from a clean
  clone (no `private/`, binaries scanned: no family names). README Download section links `releases/latest/download/...`,
  so keep those asset names on future releases. Never upload `dist/` from ~/fourtris: that build includes the private faces.
- 2026-12-28 (shift #1076): **A pad waking from sleep no longer quits the game.** An 8BitDo pad that wakes (its dongle stops being "8BitDo IDLE") quit Fourtris to ES-DE within a second (seen 12-28 12:06, P1 waking mid-session; no crash, a clean quit before pad-exit had even opened the pad), most likely junk Select+Start in its first reports. Button presses from a pad in its first 600 ms after connecting are now ignored (`SETTLE`, `Ctrl::born`; keyboards exempt). Every quit now logs its reason (Select+Start + which pad and how long it was connected / Esc on title / SDL quit = SIGTERM from pad-exit or close-games) to `~/.local/state/fourtris-quit.log` on tbor-linux: check it if the game ever closes by itself again. 45 tests.
- 2026-12-28: **Attract mode** high score pages on an idle title (see above); scores.tsv column 16 = players in the round. Checked live on the TV. 46 tests.
- 2026-12-29: KID MODE player option (half-speed gravity). v0.2.0 released (Linux + Windows), 47 tests.
- 2026-12-29: **Fourtris is its own ES-DE system** on the TV box (top level, own carousel art drawn from the title tower and
  wordmark); install.sh writes the tile to `~/Games/Fourtris/` and removes the old Apps & TV one.
- 2026-12-29 (shift #1102): **EURIMER** built-in colour (purple/pink stripes, EXTRA 37/38) from the player's MY COLORS entry; the duplicate custom entry removed from tbor-linux colors.tsv (backup colors.tsv.bak-20261229-2252). Screenshot docs/screenshots/eurimer.png. **v0.3.0 released** (clean clone, binaries scanned), 47 tests.
- 2026-12-29: crowns shown as `^N` at 10+. **v0.4.0 released** (clean clone, binaries scanned), 47 tests.
- 2026-12-30: **Hub support** (optional; `src/hub.rs`). With a `hub.txt` (`url=`, `key=`) in the config folder or next to
  the game, Fourtris sends its scores.tsv to a score hub at start and after every round (the hub keeps each line once),
  fetches the other installs' rounds into `hub-scores.tsv` (read by `stats::load`, so SCOREBOARD and attract pages are
  pooled), and does Google sign-in through the hub (`/v1/google/*`, same key=value output as `fourtris-google`), so a
  hub install needs neither an OAuth client nor Python, and Windows can sign in too. Uses the system `curl`
  (Linux, Windows 10+); no new crate. No hub.txt = as before. The hub server and its setup live in a separate private
  repo (see the house KB). `scripts/family-build.sh "<name>"` makes a private build (faces + hub.txt) for one install
  in `dist/family/`; never publish those. 47 tests.

- 2027-01-01: **TIMED WIN option removed** (Options rows now THEME, SOUND FX, MUSIC, GARBAGE, MY COLORS, EMOJI, PICTURES,
  BACK; timed games = most points; `timed=` in settings.txt ignored). **"Score" -> "points"** on every screen (panel and
  results POINTS, title menu + board LEADERBOARD, MOST POINTS - 1 PLAYER attract page). **Stats by the lobby's win rule**
  (`Show` in main.rs, 2+ wells only; solo and DERBY show everything as before): POINTS / TIMED hide lines, LINES hides
  points, **LAST STANDING hides both and levels never advance** (`Match::fixed_level`, speed stays level 0); the panel,
  header and results show **DROPPED** (pieces placed, `Player::pieces`). **KID MODE = 40% speed** (gravity x2.5). 47 tests
  Linux + Wine. Installed on the TV box; Windows zip sent to the owner; other installs: see the house KB.
- 2027-01-01 (v0.5.0): **LEADERBOARD = Google-signed-in players only** (icon-only profiles are still recorded, just not
  listed; same filter for the attract pages), ranked by best points (max of BEST and TIMED; `App::board`). **Location for
  same-name players**: the hub's `GET /v1/rounds?house=1` sends `#house\t<own house>` + a 17th column (the house of each
  line); `Profile::location` = house of their latest round, shown under the name when two board entries share a name.
  **Title screen shows `V<version>  BUILT <date>`** at the bottom (build.rs sets FOURTRIS_BUILD_DATE, UTC). 47 tests.
- 2027-01-01: **LEADERBOARD = the attract pages** (same look, `draw_attract` for both): turns a page every 8 s, Left/Right
  flips, B back, "PAGE N OF M". Pages (`attract_pages`, empty ones skipped): MOST POINTS - 1 PLAYER, **BEST POINTS - <mode>**
  for each mode anyone played (Select order, then others), MOST LINES - 1 PLAYER, MOST CROWNS, MOST PLAY TIME, **FUN FACTS**
  (one leader each: most lines / points ever, highest level, longest round, average points and win rate (5+ games), most
  games, night owl 10PM-5AM rounds, crowns today; new `Profile` totals in stats.rs). The old table scoreboard is gone.
  `--scores N` = page N for shots.
- 2027-01-01 (v0.6.0): **WHAT'S NEW screen** on the first run after an update (`src/notes.rs`, `Screen::News`): notes of
  every version newer than `<config>/seen-version`, newest first; A/B/Start -> title and records the version. Fresh
  install (no seen-version, no scores.tsv) skips it; an install with history but no seen-version (older builds) sees all
  notes. **Every version bump needs a NOTES entry** (8-bit font: no `=` or brackets). `--news` shows it in shots.
- 2027-01-01 (v0.6.1, shift #1227): **upload page local-only** (the owner: song and picture upload stay local to the
  machine): binds 127.0.0.1:8151, Host/Origin must name this computer (`upload::allowed`, 403 otherwise), phone QR
  codes removed from the title and PICTURES screens, hints point to localhost:8151 and the folders; WHAT'S NEW note.
  48 tests. Installed on tbor-linux; the nephew boxes and the Windows zip get it with their next build (their copies
  never had 8151 open to the network either).
