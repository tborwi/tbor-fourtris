#!/usr/bin/env bash
# install.sh (run on tbor-ai): build Fourtris on tbor-linux and install it for the TV.
#   1. rsync this repo to tbor-linux:~/src/fourtris (no target/, no .git)
#   2. cargo test + cargo build --release there (needs Rust on tbor-linux: pacman rust, or rustup in ~/.cargo)
#   3. install ~/.local/bin/fourtris + ~/.local/bin/fourtris-music
#   4. ES-DE tile ~/Games/Fourtris/Fourtris.tile (Fourtris is its own ES-DE system since 2026-12-29; was Apps & TV),
#      and add fourtris to close-games / pad-exit
# Re-run after every change. Nothing here needs root.
set -euo pipefail
HOST=${HOST:-tbor-linux}
here=$(cd "$(dirname "$0")/.." && pwd)
ssh "$HOST" mkdir -p src/fourtris
rsync -a --delete --exclude target --exclude target-win --exclude dist --exclude .git "$here/" "$HOST:src/fourtris/"
ssh "$HOST" bash -s <<'REMOTE'
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
cd ~/src/fourtris
cargo test --release --quiet
cargo build --release --quiet
install -Dm755 target/release/fourtris ~/.local/bin/fourtris
# built-in Fourtris chiptunes (tools/chiptune.py): seeded into the music folder once, so deleting one there sticks
mkdir -p ~/.config/fourtris/music
if [ ! -e ~/.config/fourtris/music/.builtin-2026-12-23 ]; then
  cp -n assets/music/*.mp3 ~/.config/fourtris/music/ && touch ~/.config/fourtris/music/.builtin-2026-12-23
fi
rm -f ~/.local/bin/fourtris-music  # the Wall-E Game Soundtrack hook, removed 2026-12-23 (own MP3s now)
install -Dm755 scripts/fourtris-google ~/.local/bin/fourtris-google
mkdir -p ~/Games/Fourtris
printf '%s\n' "$HOME/.local/bin/fourtris" > ~/Games/Fourtris/Fourtris.tile
rm -f ~/ES-DE/tiles/Fourtris.tile   # old place (Apps & TV) before 2026-12-29
# one game at a time: close-games and the Select+Start watcher know about fourtris
if ! grep -q fourtris ~/bin/close-games; then
  cp ~/bin/close-games ~/bin/close-games.bak-$(date +%Y%m%d-%H%M)-fourtris
  sed -i "s/^names='\(.*\)'$/names='\1|fourtris'/" ~/bin/close-games
fi
if ! grep -q fourtris ~/bin/pad-exit; then
  cp ~/bin/pad-exit ~/bin/pad-exit.bak-$(date +%Y%m%d-%H%M)-fourtris
  sed -i 's|^\(    subprocess.run(\["pkill", "-TERM", "-x", "ge007.x86_64"\]).*\)$|\1\n    subprocess.run(["pkill", "-TERM", "-x", "fourtris"])   # Fourtris (native, 2026-12-22)|' ~/bin/pad-exit
fi
grep -c fourtris ~/bin/close-games ~/bin/pad-exit
ls -la ~/.local/bin/fourtris
REMOTE
echo "installed. ES-DE picks up the new tile after a restart (rom-inbox or close/reopen ES-DE)."
