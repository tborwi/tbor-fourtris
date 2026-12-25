# Fourtris portable Linux build: Debian 12 (glibc 2.36) + Rust + SDL3 built from source with every backend SDL loads at
# run time (X11, Wayland + libdecor, PipeWire, PulseAudio, ALSA, udev, D-Bus, IBus). The binary and the bundled
# libSDL3.so.0 then run on any x86_64 distro with glibc >= 2.34 (it uses no newer symbols; Ubuntu 22.04, Debian 12, Fedora, SteamOS, Arch, ...).
# Built and used by scripts/build-linux.sh (image fourtris-linux-build).
FROM rust:1-slim-bookworm
RUN apt-get update \
 && apt-get install -y --no-install-recommends curl ca-certificates cmake ninja-build pkg-config make gcc g++ \
      libasound2-dev libpulse-dev libpipewire-0.3-dev libx11-dev libxext-dev libxrandr-dev libxcursor-dev libxfixes-dev \
      libxi-dev libxss-dev libxtst-dev libxkbcommon-dev libdrm-dev libgbm-dev libgl1-mesa-dev libgles2-mesa-dev \
      libegl1-mesa-dev libdbus-1-dev libibus-1.0-dev libudev-dev libwayland-dev wayland-protocols libdecor-0-dev \
 && rm -rf /var/lib/apt/lists/*
ARG SDL=3.4.22
RUN curl -fsSL "https://github.com/libsdl-org/SDL/releases/download/release-${SDL}/SDL3-${SDL}.tar.gz" | tar xz -C /tmp \
 && cmake -S "/tmp/SDL3-${SDL}" -B /tmp/sdl-build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/opt/sdl3 \
      -DSDL_SHARED=ON -DSDL_STATIC=OFF -DSDL_TESTS=OFF -DSDL_EXAMPLES=OFF \
 && cmake --build /tmp/sdl-build \
 && cmake --install /tmp/sdl-build \
 && rm -rf /tmp/SDL3-* /tmp/sdl-build
# link against our SDL3; the binary looks for libSDL3.so.0 next to itself first ($ORIGIN), then the system's
ENV RUSTFLAGS="-L /opt/sdl3/lib -C link-arg=-Wl,-rpath,\$ORIGIN" \
    LD_LIBRARY_PATH=/opt/sdl3/lib
