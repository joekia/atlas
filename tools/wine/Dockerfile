# What tools/nas-try-windows.sh builds and runs ATLAS for Windows in: MinGW to compile, Wine to run, and a pretend screen.
# Wine is WineHQ's newest. The browser that Windows' web view is runs out of stack in Debian's own (10.0).
FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates curl gcc g++ libc6-dev make cmake python3 \
      gcc-mingw-w64-x86-64-posix g++-mingw-w64-x86-64-posix binutils-mingw-w64-x86-64 mingw-w64-tools \
      xvfb xauth x11-utils xdotool imagemagick procps p7zip-full fonts-liberation2 libasound2-plugins \
    && dpkg --add-architecture i386 && mkdir -p /etc/apt/keyrings \
    && curl -fsSL -o /etc/apt/keyrings/winehq-archive.key https://dl.winehq.org/wine-builds/winehq.key \
    && curl -fsSL -o /etc/apt/sources.list.d/winehq-trixie.sources https://dl.winehq.org/wine-builds/debian/dists/trixie/winehq-trixie.sources \
    && apt-get update && apt-get install -y --install-recommends winehq-devel && rm -rf /var/lib/apt/lists/*
