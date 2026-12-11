//! Decoding is exact, and anything wrong with a file is caught.

mod common;

use std::io::{Cursor, Read};

use audio_probe::decode::{Checksum, DecodeError, Decoder, Format, Summary};
use audio_probe::source;
use common::*;
use md5::{Digest, Md5};

/// What decoding a whole file gives: the format, the samples at the file's own bit depth, how many blocks they
/// came in, and the summary.
struct Decoded {
    format: Format,
    samples: Vec<i32>,
    blocks: usize,
    found: Summary,
}

fn decode_all(bytes: Vec<u8>, extension: &str) -> Result<Decoded, DecodeError> {
    let mut decoder = Decoder::open(Box::new(Cursor::new(bytes)), Some(extension))?;
    let format = decoder.format().clone();
    let shift = 32 - format.bits.expect("the test files all say their bit depth");
    let (mut samples, mut blocks, mut block) = (Vec::new(), 0, Vec::new());
    while decoder.next_block(&mut block)? {
        blocks += 1;
        for sample in &block {
            assert_eq!(sample & ((1i32 << shift) - 1), 0, "a {}-bit sample has bits set below its depth", 32 - shift);
            samples.push(sample >> shift);
        }
    }
    Ok(Decoded { format, samples, blocks, found: decoder.finish() })
}

/// True when a decode shows nothing wrong at all.
fn clean(result: &Result<Decoded, DecodeError>, expected_frames: usize) -> bool {
    match result {
        Err(_) => false,
        Ok(decoded) => {
            decoded.found
                == Summary {
                    frames: expected_frames as u64,
                    damaged_blocks: 0,
                    cut_short: false,
                    checksum: Checksum::Match,
                }
        }
    }
}

#[test]
fn flac_decodes_to_exactly_the_samples_it_was_made_from() {
    for (name, bits, rate, channels, frames) in TONES {
        let decoded = decode_all(fixture_bytes(name), "flac").unwrap();
        assert_eq!(
            decoded.format,
            Format {
                kind: "FLAC".into(),
                sample_rate: rate,
                bits: Some(bits),
                channels,
                frames: Some(frames as u64),
                has_checksum: true,
            },
            "{name}"
        );
        assert!(decoded.samples == signal(bits, channels, frames), "{name}: the samples differ from the source");
        assert_eq!(
            decoded.found,
            Summary { frames: frames as u64, damaged_blocks: 0, cut_short: false, checksum: Checksum::Match },
            "{name}"
        );
        assert!(decoded.blocks > 1, "{name} should span more than one block, to test carrying on between them");
    }
}

#[test]
fn the_test_signal_reaches_both_ends_of_the_scale() {
    for (name, bits, _rate, channels, frames) in TONES {
        let samples = signal(bits, channels, frames);
        let full = 1i32 << (bits - 1);
        assert_eq!(samples[0], -full, "{name}");
        assert_eq!(samples[channels], full - 1, "{name}");
    }
}

#[test]
fn wav_decodes_exactly_but_carries_no_checksum() {
    for (bits, rate, channels) in [(16, 44_100, 2), (24, 96_000, 2), (16, 48_000, 1)] {
        let samples = signal(bits, channels, 2_000);
        let decoded = decode_all(wav(&samples, bits, rate, channels), "wav").unwrap();
        assert_eq!(decoded.format.kind, "WAV");
        assert_eq!(decoded.format.readout(), format!("WAV {bits}/{}", audio_probe::decode::khz(rate)));
        assert_eq!(decoded.format.channels, channels);
        assert!(!decoded.format.has_checksum);
        assert!(decoded.samples == samples, "{bits}-bit WAV: the samples differ from the source");
        assert_eq!(
            decoded.found,
            Summary { frames: 2_000, damaged_blocks: 0, cut_short: false, checksum: Checksum::Absent }
        );
    }
}

#[test]
fn a_wrong_checksum_is_caught() {
    for (name, _bits, _rate, _channels, frames) in TONES {
        let mut bytes = fixture_bytes(name);
        bytes[FLAC_MD5_AT] ^= 0x01;
        let decoded = decode_all(bytes, "flac").unwrap();
        assert_eq!(decoded.found.checksum, Checksum::Mismatch, "{name}");
        assert_eq!(decoded.found.frames, frames as u64, "{name}");
    }
}

#[test]
fn a_flac_with_no_checksum_says_so() {
    let (name, _bits, _rate, _channels, frames) = TONES[0];
    let mut bytes = fixture_bytes(name);
    bytes[FLAC_MD5_AT..FLAC_MD5_AT + 16].fill(0);
    let decoded = decode_all(bytes, "flac").unwrap();
    assert!(!decoded.format.has_checksum);
    assert_eq!(decoded.found.checksum, Checksum::Absent);
    assert_eq!(decoded.found.frames, frames as u64);
}

/// One wrong byte anywhere in the audio must never pass as a clean decode.
#[test]
fn damaged_audio_is_caught_wherever_the_damage_is() {
    for (name, _bits, _rate, _channels, frames) in TONES {
        let original = fixture_bytes(name);
        let start = flac_audio_start(&original);
        let step = ((original.len() - start) / 150).max(1);
        let mut tried = 0;
        for at in (start..original.len()).step_by(step) {
            let mut bytes = original.clone();
            bytes[at] ^= 0x10;
            assert!(!clean(&decode_all(bytes, "flac"), frames), "{name}: a wrong byte at {at} passed as a clean decode");
            tried += 1;
        }
        assert!(tried >= 100, "{name}: only {tried} places were tried");
    }
}

#[test]
fn a_file_cut_short_is_caught() {
    for (name, _bits, _rate, _channels, frames) in TONES {
        let original = fixture_bytes(name);
        let start = flac_audio_start(&original);
        for keep in [start, start + 1, (start + original.len()) / 2, original.len() - 1] {
            let result = decode_all(original[..keep].to_vec(), "flac");
            assert!(!clean(&result, frames), "{name} cut to {keep} bytes passed as a clean decode");
        }
    }
}

#[test]
fn something_that_is_not_audio_is_refused() {
    let text = b"This is a text file, not music. ".repeat(4_000);
    assert!(matches!(decode_all(text, "flac"), Err(DecodeError::Unsupported(_))));
    assert!(decode_all(Vec::new(), "flac").is_err());
}

#[test]
fn a_counted_source_sees_every_byte_of_the_file() {
    for (name, _bits, _rate, _channels, frames) in TONES {
        let bytes = fixture_bytes(name);
        let (source, tally) = source::counted(Box::new(Cursor::new(bytes.clone())));
        let mut decoder = Decoder::open(source, Some("flac")).unwrap();
        let mut block = Vec::new();
        while decoder.next_block(&mut block).unwrap() {}
        let found = decoder.finish();
        assert_eq!(found.checksum, Checksum::Match, "{name}: reading through a counted source must still decode exactly");
        assert_eq!(found.frames, frames as u64);

        let seen = tally.bytes();
        assert!(seen.complete, "{name}");
        assert_eq!(seen.count, bytes.len() as u64, "{name}");
        assert_eq!(seen.md5, source::hex(&Md5::digest(&bytes)), "{name}");
    }
}

#[test]
fn a_counted_file_gives_the_same_numbers_as_the_file_itself() {
    let (name, ..) = TONES[1];
    let (source, tally, extension) = source::open_file(&fixture(name)).unwrap();
    assert_eq!(extension.as_deref(), Some("flac"));
    let mut decoder = Decoder::open(source, extension.as_deref()).unwrap();
    let mut block = Vec::new();
    while decoder.next_block(&mut block).unwrap() {}
    decoder.finish();
    let (seen, bytes) = (tally.bytes(), fixture_bytes(name));
    assert_eq!((seen.count, seen.complete), (bytes.len() as u64, true));
    assert_eq!(seen.md5, source::hex(&Md5::digest(&bytes)));
}

#[test]
fn a_tally_is_not_complete_until_the_end_is_reached() {
    let bytes = fixture_bytes(TONES[0].0);
    let (mut source, tally) = source::counted(Box::new(Cursor::new(bytes.clone())));
    let mut first = [0u8; 100];
    source.read_exact(&mut first).unwrap();
    let part = tally.bytes();
    assert_eq!((part.count, part.complete), (100, false));
    assert_eq!(part.md5, source::hex(&Md5::digest(&bytes[..100])));

    let mut rest = Vec::new();
    source.read_to_end(&mut rest).unwrap();
    let whole = tally.bytes();
    assert_eq!((whole.count, whole.complete), (bytes.len() as u64, true));
}

#[test]
fn a_folder_is_not_a_file() {
    assert!(source::open_file(&fixture("")).is_err());
    assert!(source::open_file(&fixture("no-such-file.flac")).is_err());
}
