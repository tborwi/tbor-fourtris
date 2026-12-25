# Building Fourtris

## Native (Linux)

Install Rust and SDL3, then:

```sh
cargo test
cargo build --release
./target/release/fourtris            # full screen
./target/release/fourtris --windowed # in a window
```

Useful flags: `--no-music`, `--no-vsync` (renders immediately and may tear; fixed 60 Hz ticks), `--windowed`.

The only crates are `minimp3` and `image`. The SDL3 bindings are hand-written in `src/sdl.rs`.

## Portable Linux package

```sh
bash scripts/build-linux.sh
```

This compiles inside Docker on Debian 12 against an SDL3 built from source (X11, Wayland + libdecor, PipeWire,
PulseAudio, ALSA, udev). The result is `dist/fourtris-linux.tar.gz`, which holds `fourtris`, `libSDL3.so.0`, `music/`
and a README. The binary looks for SDL3 next to itself (RUNPATH `$ORIGIN`), so the package runs on any distro with
glibc 2.34 or newer: Ubuntu 22.04+, Debian 12, Fedora, Arch and SteamOS.

## Windows

```sh
bash scripts/build-windows.sh
```

This cross-compiles in Docker (Rust + MinGW-w64 + the official SDL3 MinGW kit) and runs the tests under Wine. The
result is `dist/fourtris-windows.zip`, which holds `fourtris.exe`, `SDL3.dll`, `music/` and a README. To change the
SDL3 version, edit `ARG SDL` in `tools/windows/Dockerfile` and `tools/linux/Dockerfile`.

## Headless screenshots

The images in `docs/screenshots/` were made like this, with no display:

```sh
SDL_VIDEO_DRIVER=offscreen SDL_AUDIO_DRIVER=dummy XDG_CONFIG_HOME=/tmp/ft \
  ./target/release/fourtris --windowed --no-music --preview 4 --shot versus.bmp 1500
```

This runs 1500 ticks and saves one 1280x720 frame. Other views: `--preview-pairs N`, `--preview-big N`,
`--preview-timed N`, `--preview N --lobby [--pick]`, `--options ROW`, `--emoji`, `--scores`, `--colors a,b,c,d`.
`FOURTRIS_PREVIEW_ICONS=45,7,14,16` picks the preview players' icons. The theme and garbage level come from
`$XDG_CONFIG_HOME/fourtris/settings.txt` (for example `scheme=classic` and `garbage=shit`).

## Photo faces

`src/faces.rs` includes a table that `build.rs` generates. If `private/faces.rs` exists (git-ignored, made by
`tools/faces_build.py` from your own photos with rembg), the build uses it. Otherwise it uses the public
`src/faces_public.rs`.

## Google sign-in (optional)

The lobby's GOOGLE option uses the OAuth device flow through `scripts/fourtris-google`. To turn it on, create a Google
Cloud OAuth client of type **"TVs and Limited Input devices"** with the scopes `openid` and `userinfo.profile`. Save its
JSON as `~/.config/fourtris/google-oauth.json` (chmod 600). Until then, the option shows NOT SET UP.
