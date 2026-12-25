# Fourtris Windows cross-build: Rust + MinGW-w64 + the official SDL3 MinGW dev kit, plus Wine to run the tests and a
# headless screenshot of the .exe. Built and used by scripts/build-windows.sh (image fourtris-win-build).
FROM rust:1-slim-trixie
RUN apt-get update \
 && apt-get install -y --no-install-recommends gcc-mingw-w64-x86-64 curl ca-certificates zip wine64 wine \
 && rm -rf /var/lib/apt/lists/*
RUN rustup target add x86_64-pc-windows-gnu
ARG SDL=3.4.22
RUN curl -fsSL "https://github.com/libsdl-org/SDL/releases/download/release-${SDL}/SDL3-devel-${SDL}-mingw.tar.gz" \
      | tar xz -C /opt \
 && mv "/opt/SDL3-${SDL}" /opt/sdl3
ENV CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
    CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-L /opt/sdl3/x86_64-w64-mingw32/lib" \
    CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine
