#!/usr/bin/env bash
# Build a portable Fourtris for Linux (x86_64) on tbor-ai: compiles in Docker on Debian 12 (glibc 2.36) against an SDL3
# built there, runs the unit tests, and packs dist/fourtris-linux.tar.gz (fourtris + libSDL3.so.0 + music + README).
# Runs on any distro with glibc >= 2.34 (checked: no newer symbols). (The TV build is scripts/install.sh, compiled natively on tbor-linux.)
# Usage: bash scripts/build-linux.sh [--no-test]
set -euo pipefail
cd "$(dirname "$0")/.."
IMG=fourtris-linux-build
docker build -q -t "$IMG" tools/linux >/dev/null
run() {
    docker run --rm -u "$(id -u):$(id -g)" -e HOME=/src/target-linux/home -e CARGO_HOME=/src/target-linux/cargo \
        -e CARGO_TARGET_DIR=/src/target-linux -v "$PWD:/src" -w /src "$IMG" "$@"
}
mkdir -p target-linux/home
run cargo build --release
if [[ "${1:-}" != "--no-test" ]]; then
    run cargo test --release 2>&1 | grep -E "test result|FAILED|panicked|error"
fi
out=dist/fourtris-linux
rm -rf "$out" && mkdir -p "$out/music"
cp target-linux/release/fourtris "$out/"
docker run --rm "$IMG" sh -c 'cat /opt/sdl3/lib/libSDL3.so.0' > "$out/libSDL3.so.0"
cp tools/linux/README.txt "$out/"
cp assets/music/*.mp3 "$out/music/"  # built-in chiptunes
chmod 755 "$out/fourtris"
(cd dist && rm -f fourtris-linux.tar.gz && tar czf fourtris-linux.tar.gz fourtris-linux)
ls -l dist/fourtris-linux.tar.gz
