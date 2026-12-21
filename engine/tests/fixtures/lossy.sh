#!/bin/sh
# Regenerate with FFmpeg. Separate tones on each channel expose swaps and unwanted mono.
set -eu
cd "$(dirname "$0")"
tone() {
    ffmpeg -hide_banner -loglevel error -y -f lavfi -i "aevalsrc=0.3*sin(2*PI*440*t)|0.25*sin(2*PI*880*t):s=$1:d=1.25" -bitexact -b:a 96k -c:a "$2" "$3"
}
tone 44100 libmp3lame tone.mp3
tone 44100 aac tone.m4a
tone 48000 libopus tone.opus
