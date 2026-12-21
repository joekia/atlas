//! Exercise the same seekable source as the app, without a filename hint.
use audio_probe::{decode::Decoder, source};
use std::io::Cursor;
use std::path::Path;

fn check_jump(d: &mut Decoder, frame: u64) {
    d.seek(frame).unwrap();
    let mut block = Vec::new();
    assert!(d.next_block(&mut block).unwrap());
    assert_eq!(d.block_start(), frame);
}

fn tones(bytes: &[u8], kind: &str, rate: usize, length: usize) {
    let open = || Decoder::open(source::jumpable(Box::new(Cursor::new(bytes.to_vec()))).ok().unwrap(), None).unwrap();
    let mut d = open();
    assert_eq!(d.format().kind, kind);
    assert_eq!(d.format().bits, None);
    assert_eq!(d.format().channels, 2);
    assert_eq!(d.format().sample_rate as usize, rate);
    let mut block = Vec::new();
    let mut pcm = Vec::new();
    while d.next_block(&mut block).unwrap() {
        assert_eq!(d.block_start(), (pcm.len() / 2) as u64);
        pcm.extend_from_slice(&block);
    }
    let result = d.finish();
    assert_eq!(result.damaged_blocks, 0);
    assert_eq!(pcm.len(), length * 2);
    // Count rising zero crossings over half a second in the steady part.
    for (channel, expected) in [(0, 220usize), (1, 440)] {
        let crossings = (rate / 4..3 * rate / 4).map(|i| i * 2 + channel)
            .filter(|&i| pcm[i] <= 0 && pcm[i + 2] > 0).count();
        assert!(crossings.abs_diff(expected) <= 2, "{kind} channel {channel}: {crossings}");
    }
    let mut d = open();
    check_jump(&mut d, rate as u64 / 2);
    check_jump(&mut d, 0);
}

#[test]
fn mp3_gapless() {
    tones(include_bytes!("fixtures/tone.mp3"), "MP3", 44100, 55125);
}

#[test]
fn aac_in_mp4() {
    tones(include_bytes!("fixtures/tone.m4a"), "AAC", 44100, 56149);
}

#[test]
fn opus_pre_skip_and_end_trim() {
    tones(include_bytes!("fixtures/tone.opus"), "Opus", 48000, 60000);
}

// Opt in on the NAS with ATLAS_MUSIC_DIR. Print counts only, never file names.
#[test]
#[ignore = "requires a read-only library at /music"]
fn library() {
    let mut folders = vec![Path::new("/music").to_owned()];
    let mut counts = std::collections::BTreeMap::new();
    while let Some(dir) = folders.pop() {
        for entry in dir.read_dir().unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let ft = entry.file_type().unwrap();
            if ft.is_dir() {
                folders.push(path);
                continue;
            }
            let ext = path.extension().unwrap_or_default().to_ascii_lowercase();
            if !ft.is_file() || !matches!(ext.to_str(), Some("mp3" | "m4a" | "opus")) {
                continue;
            }
            let open = || Decoder::open(source::jumpable(Box::new(std::fs::File::open(&path).unwrap())).ok().unwrap(), None).unwrap();
            let mut d = open();
            let mut block = Vec::new();
            let mut heard = false;
            let info = d.format().clone();
            while d.next_block(&mut block).unwrap() {
                heard |= block.iter().any(|&v| v != 0);
            }
            let result = d.finish();
            assert!(heard);
            assert_eq!(result.damaged_blocks, 0, "{info:?}");
            if let Some(frames) = info.frames {
                assert_eq!(result.frames, frames, "{info:?}");
            }
            check_jump(&mut open(), result.frames / 2);
            *counts.entry(info.kind).or_insert(0) += 1;
        }
    }
    assert!(!counts.is_empty());
    println!("{counts:?}");
}
