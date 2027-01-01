# Fourtris

**Four wells. One couch.** A falling-blocks party game for up to 4 players side by side on one TV. Each player
uses their own controller, or two players can share a keyboard. It's written in Rust on SDL3, with an 8-bit synthwave
look, original chiptune music and rules taken from the classic NES Tengen cartridge.

![Title screen](docs/screenshots/title.png)

## Download

**[Latest release](https://github.com/tborwi/tbor-fourtris/releases/latest)** (x86_64):

- **Windows**: [fourtris-windows-x86_64.zip](https://github.com/tborwi/tbor-fourtris/releases/latest/download/fourtris-windows-x86_64.zip). Unzip it and run `fourtris.exe`.
- **Linux**: [fourtris-linux-x86_64.tar.gz](https://github.com/tborwi/tbor-fourtris/releases/latest/download/fourtris-linux-x86_64.tar.gz). Run `tar xzf fourtris-linux-x86_64.tar.gz && ./fourtris-linux/fourtris`. SDL3 is bundled; needs glibc 2.34 or newer (Ubuntu 22.04+, Debian 12, Fedora, Arch, SteamOS).

Plug in controllers before or after starting; press A (or Enter) to join.

| 4-player versus | Co-op pairs |
|---|---|
| ![Versus](docs/screenshots/versus.png) | ![Co-op pairs](docs/screenshots/coop-pairs.png) |
| **Demolition Derby** (everyone in one huge well) | **Timed** (clock in each panel) |
| ![Demolition Derby](docs/screenshots/derby.png) | ![Timed](docs/screenshots/timed.png) |
| **Lobby**: join, pick a screen, colour, icon and options | **Classic** colour scheme with garbage on |
| ![Lobby](docs/screenshots/lobby.png) | ![Classic + garbage](docs/screenshots/classic-garbage.png) |
| **Options** | **Every Unicode emoji** as a player icon |
| ![Options](docs/screenshots/options.png) | ![Emoji](docs/screenshots/emoji.png) |

## Features

- **1 to 4 players**, each with their own well (or sharing one), all running the same piece sequence.
- **Modes** (press Select in the lobby to cycle them):
  - **Versus**: last one standing (clearing 3 or 4 lines raises everyone else's floor with bedrock; no levels, the panel counts pieces dropped), most points (lines hidden), or most lines (points hidden).
  - **Co-op pairs**: two players share a 12-wide well, as in the Tengen cart.
  - **Demolition Derby**: everyone in one big well, 6 columns per player.
  - **Timed**: Bullet 1:00, Blitz 3:00, Rapid 5:00 or Marathon 30:00. Topping out wipes your well and costs you 25% of your points, then you play on. Most points wins.
- **Garbage** (optional): line clears send rows to the other wells, at three strength levels.
- **Player profiles**: 45 hand-drawn 16-bit icons, every Unicode emoji, or your own pictures. Add pictures on the
  computer running the game (http://localhost:8151 in a browser, or the pictures inbox folder), and the built-in
  "auto 16-bit" engine turns any photo into a sprite.
  Each profile keeps its colour, options and points history. Optional Google sign-in uses the TV device flow, and only
  the account id and first name are kept.
- **Leaderboard**: best points, games played, crowns, minutes played and recent points for every profile.
- **30+ block colours**, including per-piece classic colours, team stripes, pastels and your own two-colour mixes.
  Three themes: Outrun, Classic and Black.
- **Per-player options**: auto-drop (Up or pressure-sensitive trigger), a landing shadow, a column grid and KID MODE (that player's pieces fall at 40% speed).
- **Your own music**: drop MP3s in the music folder or add them at http://localhost:8151 on the same computer. Three original chiptunes come with the game.
- **Controllers**: any SDL-mapped pad (Xbox, PlayStation, Switch, 8BitDo, GameCube, Steam...). On-screen prompts
  match each pad's own button names, and there is rumble on line clears and a raw-joystick fallback.
- **Low latency**: one game tick per displayed frame at 60 Hz, inputs latched every frame, and integer-scaled
  640x360 pixel art (sharp at 1080p and 4K).

## Controls

| | Controller | Keyboard (player 1) | Keyboard (player 2) |
|---|---|---|---|
| Move / soft drop | D-pad or left stick, Down | Arrows | A / D, S |
| Rotate clockwise | A | Up, X, Enter | E |
| Rotate counter-clockwise | B | Z, Ctrl, Backspace | Q |
| Drop (with auto-drop on) | Up, or squeeze LT/RT | Space | W |
| Next colour | Y | C, Shift | R |
| Auto-drop on/off | X | V | F |
| Pause / player options in lobby | Start | P, F1, Esc | G |
| Mode (lobby) | Select | Tab | T |
| Quit | Select + Start | Esc on the title | |

Buttons follow the letter printed on them, so A always accepts and B always goes back, whatever the pad's layout.
F11 or Alt+Enter switches between full screen and a window.

## Rules

Fourtris uses the NES Tengen rules (gravity table, delayed auto shift 10/6, soft-drop acceleration and double score,
29-frame line clears, level bonuses), worked out from the cartridge's code. See [docs/tengen-notes.md](docs/tengen-notes.md).
It deliberately leaves out the cart's slowdowns: no lag frames, and a held Down never carries into the next piece.
No code, graphics, sound or name is taken from any existing game.

## Building

You need Rust (stable) and SDL3 (3.2 or newer) installed on the system.

```sh
cargo test             # 44 rule and engine tests
cargo run --release    # add --windowed to play in a window
```

Portable builds use Docker, see [docs/building.md](docs/building.md):

- `bash scripts/build-linux.sh` makes `dist/fourtris-linux.tar.gz` (bundles SDL3, runs on glibc 2.34+).
- `bash scripts/build-windows.sh` makes `dist/fourtris-windows.zip` (cross-compiled with MinGW, tests run under Wine).

Settings, scores and profiles are saved in `~/.config/fourtris/` (Windows: `%APPDATA%\fourtris`).

## Credits

- Emoji artwork: [Noto Color Emoji](https://github.com/googlefonts/noto-emoji) (SIL Open Font License), turned into
  sprites by `tools/emoji_build.py`.
- Music: original chiptunes made by `tools/chiptune.py`.
- The title tower is built from real tetromino shapes, solved by `tools/tower.py`.
