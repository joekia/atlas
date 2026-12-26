#!/bin/bash
# Makes the songs and covers of the pretend server (../../shared/examples/pretend.rs), once, into swift/build/songs.
# They are made up here and hold nobody's music. They are all but silent: about 60 dB under full scale, so that a real
# device can play them too while somebody is at the computer. The waveform is drawn against the loudest part, so it looks
# as any other. Needs ffmpeg.
set -euo pipefail
OUT="$(cd "$(dirname "$0")/.." && pwd)/build/songs"
mkdir -p "$OUT"
cd "$OUT"

# A beat at $1 beats a minute with a chord on $2 Hz that swells and falls, $3 seconds long, at $4 samples a second.
song() {
  local beat="60/$1" root="$2"
  echo "aevalsrc=exprs='0.0011*(0.6*exp(-14*mod(t,$beat))*sin(2*PI*55*t)+0.35*(0.45+0.4*sin(2*PI*t/47))*(sin(2*PI*$root*t)+sin(2*PI*$root*1.26*t)+sin(2*PI*$root*1.5*t))*(0.5+0.5*exp(-3*mod(t,2*$beat)))+0.12*gt(mod(t,64*$beat),32*$beat)*exp(-40*mod(t+$beat/2,$beat))*(random(0)*2-1))|0.0011*(0.6*exp(-14*mod(t,$beat))*sin(2*PI*55*t)+0.35*(0.45+0.4*sin(2*PI*t/53))*(sin(2*PI*$root*t)+sin(2*PI*$root*1.26*t)+sin(2*PI*$root*1.5*t))*(0.5+0.5*exp(-3*mod(t,2*$beat))))':s=$4:d=$3"
}
make() { # name, encoder words, song words
  local name="$1" how="$2"; shift 2
  [ -s "$name" ] || { ffmpeg -v error -y -f lavfi -i "$(song "$@")" $how "part-$name" && mv "part-$name" "$name"; }
}
make s-1.flac "-c:a flac -sample_fmt s16" 124 220 214 44100 &
make s-2.flac "-c:a flac -sample_fmt s16" 124 247 187 44100 &
make s-3.flac "-c:a flac -sample_fmt s32 -bits_per_raw_sample 24" 96 196 241 96000 &
make s-4.flac "-c:a flac -sample_fmt s32 -bits_per_raw_sample 24" 140 165 172 48000 &
make s-5.mp3 "-c:a libmp3lame -b:a 192k" 110 262 199 44100 &
make s-6.flac "-c:a flac -sample_fmt s16" 120 220 12 44100 &
make s-7.flac "-c:a flac -sample_fmt s16" 120 330 12 44100 &
make s-8.flac "-c:a flac -sample_fmt s32 -bits_per_raw_sample 24" 90 147 12 96000 &
cover() { # name, colours, seed
  [ -s "$1.jpg" ] || ffmpeg -v error -y -f lavfi -i "gradients=s=1200x1200:n=4:c0=$2:c1=$3:c2=$4:c3=$5:type=$6:seed=$7:duration=1" -frames:v 1 -q:v 3 "$1.jpg"
}
cover c-1 0x1c2f6b 0xe0673a 0xf2c14e 0x2a9d8f radial 4 &
cover c-2 0x3a0d2e 0xb3204d 0xf49ac1 0x140a1e linear 9 &
cover c-3 0x0b3d2e 0x8ac926 0xf9f7e8 0x1982c4 circular 2 &
wait
ls -l
