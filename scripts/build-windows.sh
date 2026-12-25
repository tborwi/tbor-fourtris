#!/usr/bin/env bash
# Build Fourtris for Windows (x86_64) on tbor-ai: cross-compiles in Docker (Rust + MinGW-w64 + SDL3 MinGW kit),
# runs the unit tests under Wine, and packs dist/fourtris-windows.zip (fourtris.exe + SDL3.dll + README.txt).
# Usage: bash scripts/build-windows.sh [--no-test]
set -euo pipefail
cd "$(dirname "$0")/.."
IMG=fourtris-win-build
docker build -q -t "$IMG" tools/windows >/dev/null
run() {
    docker run --rm -u "$(id -u):$(id -g)" -e HOME=/src/target-win/home -e CARGO_HOME=/src/target-win/cargo -e WINEPREFIX=/src/target-win/wine \
        -e WINEDEBUG=-all -e CARGO_TARGET_DIR=/src/target-win -v "$PWD:/src" -w /src "$IMG" "$@"
}
mkdir -p target-win/home
run cargo build --release --target x86_64-pc-windows-gnu
if [[ "${1:-}" != "--no-test" ]]; then
    # tests: cargo runs the test .exe under Wine (CARGO_TARGET_..._RUNNER); WINEPATH finds SDL3.dll
    run env 'WINEPATH=Z:\\opt\\sdl3\\x86_64-w64-mingw32\\bin' cargo test --release --target x86_64-pc-windows-gnu 2>&1 \
        | grep -E "test result|FAILED|panicked|error"
fi
rm -rf dist/fourtris-windows && mkdir -p dist/fourtris-windows
cp target-win/x86_64-pc-windows-gnu/release/fourtris.exe dist/fourtris-windows/
docker run --rm "$IMG" cat /opt/sdl3/x86_64-w64-mingw32/bin/SDL3.dll > dist/fourtris-windows/SDL3.dll
cp tools/windows/README.txt dist/fourtris-windows/
mkdir -p dist/fourtris-windows/music && cp assets/music/*.mp3 dist/fourtris-windows/music/  # built-in chiptunes
(cd dist && rm -f fourtris-windows.zip && zip -qr fourtris-windows.zip fourtris-windows)
ls -l dist/fourtris-windows.zip
