#!/bin/bash
# Makes the songs and covers of the pretend server (../../shared/examples/pretend.rs), once, into swift/build/songs.
# They are made up here and hold nobody's music. They are all but silent: about 60 dB under full scale, so that a real
# device can play them too while somebody is at the computer. The waveform is drawn against the loudest part, so it looks
# as any other. Needs ffmpeg, and cwebp for the pictures of artists.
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
# The same songs made small, as Navidrome makes them for a phone.
wait
for whole in s-?.flac s-?.mp3; do
  small="${whole%.*}.opus"
  [ -s "$small" ] || { ffmpeg -v error -y -i "$whole" -c:a libopus -b:a 320k "part-$small" && mv "part-$small" "$small"; } &
done
cover() { # name, colours, seed
  [ -s "$1.jpg" ] || ffmpeg -v error -y -f lavfi -i "gradients=s=1200x1200:n=4:c0=$2:c1=$3:c2=$4:c3=$5:type=$6:seed=$7:duration=1" -frames:v 1 -q:v 3 "$1.jpg"
}
cover c-1 0x1c2f6b 0xe0673a 0xf2c14e 0x2a9d8f radial 4 &
cover c-2 0x3a0d2e 0xb3204d 0xf49ac1 0x140a1e linear 9 &
cover c-3 0x0b3d2e 0x8ac926 0xf9f7e8 0x1982c4 circular 2 &
wait
# What stands behind an artist: a film that goes round, its first picture, a square photo of nobody, and a dark logo.
if [ ! -s 00112233445566778804.webp ]; then
  ffmpeg -v error -y -f lavfi -i "gradients=s=1600x900:n=5:c0=0x0b1c2f:c1=0x2b6777:c2=0xf2c14e:c3=0xc8553d:c4=0x1a0f1f:type=radial:seed=12:duration=8:speed=0.02:r=30" -vf "drawgrid=w=160:h=160:t=2:c=white@0.12" -c:v libx264 -pix_fmt yuv420p -crf 26 -movflags +faststart 00112233445566778801.mp4
  ffmpeg -v error -y -i 00112233445566778801.mp4 -frames:v 1 part-wide.png
  glow() { echo "$1+$2*exp(-((X-560)*(X-560)+(Y-330)*(Y-330))/26000)+$3*exp(-((X-560)*(X-560)/90000+(Y-1000)*(Y-1000)/120000))"; }
  ffmpeg -v error -y -f lavfi -i "color=black:s=1100x1100,format=rgb24,geq=r='$(glow 40 170 90)':g='$(glow 24 120 50)':b='$(glow 30 90 70)'" -frames:v 1 part-photo.png
  ffmpeg -v error -y -f lavfi -i "color=black:s=900x240,format=rgba,geq=r=16:g=16:b=20:a='255*lt(abs(hypot(mod(X,180)-90,Y-120)-70),14)'" -frames:v 1 part-logo.png
  cwebp -quiet -q 84 part-wide.png -o 00112233445566778802.webp
  cwebp -quiet -q 84 part-photo.png -o 00112233445566778803.webp
  cwebp -quiet -q 84 part-logo.png -o 00112233445566778804.webp
  rm part-*.png
fi
# A cover that moves, large and small: a square that goes round once in six seconds, so that a picture tells the time.
if [ ! -s moves-small.mp4 ]; then
  ffmpeg -v error -y -f lavfi -i "gradients=s=1200x1200:n=4:c0=0x1c2f6b:c1=0xe0673a:c2=0xf2c14e:c3=0x2a9d8f:type=radial:seed=4:duration=6:speed=0.01:r=30" -f lavfi -i "color=white:s=160x160:r=30:d=6" \
    -filter_complex "[0][1]overlay=x='520+380*cos(2*PI*t/6)':y='520+380*sin(2*PI*t/6)'" -c:v libx264 -pix_fmt yuv420p -crf 24 -movflags +faststart moves-large.mp4
  ffmpeg -v error -y -i moves-large.mp4 -vf scale=600:600 -c:v libx264 -pix_fmt yuv420p -crf 26 -movflags +faststart part-small.mp4 && mv part-small.mp4 moves-small.mp4
fi
# Music videos: a bar that goes from side to side once, so that a picture tells the time, with a tone about 60 dB down. A wide
# one, one that is 4:3, their first pictures, and one of a minute that is as large as a real one's part.
video() { # name, size, seconds, how much of it
  ffmpeg -v error -y -f lavfi -i "gradients=s=$2:n=4:c0=0x3a0d2e:c1=0xb3204d:c2=0xf2c14e:c3=0x1982c4:type=linear:seed=7:duration=$3:speed=0.02:r=30" -f lavfi -i "color=white:s=24x720:r=30:d=$3" \
    -f lavfi -i "sine=frequency=220:duration=$3:sample_rate=48000" -filter_complex "[0][1]overlay=x='(W-24)*t/$3':y=0[v];[2]volume=0.004[a]" -map "[v]" -map "[a]" -c:v libx264 -pix_fmt yuv420p $4 -g 30 -c:a aac -b:a 96k -movflags +faststart "part-$1.mp4" && mv "part-$1.mp4" "$1.mp4"
}
if [ ! -s video-long.mp4 ]; then
  video video-wide 1280x720 12 "-crf 26"
  video video-narrow 960x720 12 "-crf 26"
  ffmpeg -v error -y -ss 3 -i video-wide.mp4 -frames:v 1 -q:v 3 video-wide.jpg
  ffmpeg -v error -y -ss 3 -i video-narrow.mp4 -frames:v 1 -q:v 3 video-narrow.jpg
  video video-long 1280x720 60 "-b:v 20M -minrate 20M -maxrate 20M -bufsize 20M -nal-hrd cbr"
fi
ls -l
