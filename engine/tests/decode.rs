//! Decoding is exact, and anything wrong with a file is caught.

mod common;

use std::io::{Cursor, Read};

use audio_probe::decode::{Checksum, DecodeError, Decoder, Format, Summary};
use audio_probe::source;
use common::*;
use md5::{Digest, Md5};

/// What decoding a whole file gives: the format, the samples at the file's own bit depth, how many blocks they
/// came in, the summary, and what the byte tally saw.
struct Decoded {
    format: Format,
    samples: Vec<i32>,
    blocks: usize,
    found: Summary,
    bytes: source::Bytes,
    /// Bytes inside the audio that the decoder was never given as a block. None when it can't be told.
    outside_blocks: Option<u64>,
}

/// Decodes the way the tool does: through a counted source.
fn decode_all(bytes: Vec<u8>, extension: &str) -> Result<Decoded, DecodeError> {
    let (source, tally) = source::counted(Box::new(Cursor::new(bytes)));
    let mut decoder = Decoder::open(source, Some(extension))?;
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
    let found = decoder.finish();
    let bytes = tally.bytes();
    let outside_blocks = bytes.outside_blocks(found.block_bytes);
    Ok(Decoded { format, samples, blocks, found, bytes, outside_blocks })
}

impl Decoded {
    /// The heart of what a decode found: frames out, holes in the music, and what the checksum said.
    fn outcome(&self) -> (u64, u64, Checksum) {
        (self.found.frames, self.found.damaged_blocks, self.found.checksum)
    }
}

/// True when a decode shows nothing wrong at all.
fn clean(result: &Result<Decoded, DecodeError>, expected_frames: usize) -> bool {
    match result {
        Err(_) => false,
        Ok(decoded) => decoded.outcome() == (expected_frames as u64, 0, Checksum::Match),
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
        assert_eq!(decoded.outcome(), (frames as u64, 0, Checksum::Match), "{name}");
        assert!(decoded.blocks > 1, "{name} should span more than one block, to test carrying on between them");
        // Every byte of the audio is in a block, and every block's own length could be worked out.
        assert_eq!((decoded.outside_blocks, decoded.found.after_audio, decoded.found.unmeasured_blocks), (Some(0), 0, 0), "{name}");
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
        assert_eq!(decoded.outcome(), (2_000, 0, Checksum::Absent));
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
            let result = decode_all(bytes, "flac");
            assert!(!clean(&result, frames), "{name}: a wrong byte at {at} passed as a clean decode");
            // And caught the right way: the decode runs to the end and the checksum says no.
            let found = result.unwrap_or_else(|err| panic!("{name}: a wrong byte at {at} stopped the decode: {err}")).found;
            assert_eq!(found.checksum, Checksum::Mismatch, "{name}: a wrong byte at {at}");
            assert!(found.frames < frames as u64, "{name}: a wrong byte at {at} lost no block");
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
            match result {
                // With next to no audio left, the file can't even be opened.
                Err(_) => assert!(keep <= start + 1, "{name} cut to {keep} bytes could not be opened"),
                Ok(decoded) => {
                    assert!(decoded.found.frames < frames as u64, "{name} cut to {keep} bytes");
                    assert_eq!(decoded.found.checksum, Checksum::Mismatch, "{name} cut to {keep} bytes");
                }
            }
        }
        // One byte short of whole: every block but the last comes out.
        let found = decode_all(original[..original.len() - 1].to_vec(), "flac").unwrap().found;
        assert_eq!(found.frames, (frames / 4_096 * 4_096) as u64, "{name}: {found:?}");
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

/// A file is opened in one of two ways: read as the decoder asks, for checking, or read ahead, for playing.
#[test]
fn a_counted_file_gives_the_same_numbers_as_the_file_itself() {
    let (name, ..) = TONES[1];
    let mut both = Vec::new();
    for (open, ahead) in [(source::open_file as fn(&std::path::Path) -> _, false), (source::open_file_ahead, true)] {
        let (source, tally, extension) = open(&fixture(name)).unwrap();
        assert_eq!(extension.as_deref(), Some("flac"));
        let mut decoder = Decoder::open(source, extension.as_deref()).unwrap();
        let (mut block, mut samples) = (Vec::new(), Vec::new());
        while decoder.next_block(&mut block).unwrap() {
            samples.extend_from_slice(&block);
        }
        decoder.finish();
        let (seen, bytes) = (tally.bytes(), fixture_bytes(name));
        assert_eq!((seen.count, seen.complete), (bytes.len() as u64, true));
        assert_eq!(seen.md5, source::hex(&Md5::digest(&bytes)));
        // Only a file that is read ahead keeps the time its own reads took.
        assert_eq!(tally.slowest_at_source().is_some(), ahead);
        both.push(samples);
    }
    assert!(!both[0].is_empty() && both[0] == both[1], "the same samples come out, read either way");
}

/// The source reads further than what it has handed on, so the count can run in front of that. What matters
/// is that nothing is called complete before the end was really seen.
#[test]
fn a_tally_is_not_complete_until_the_end_is_reached() {
    // Longer than the source reads ahead, so the end is not in sight after the first read.
    let bytes: Vec<u8> = (0..900_000u32).map(|i| (i % 241) as u8).collect();
    let (mut source, tally) = source::counted(Box::new(Cursor::new(bytes.clone())));
    let mut first = [0u8; 100];
    source.read_exact(&mut first).unwrap();
    assert_eq!(first[..], bytes[..100]);
    let part = tally.bytes();
    assert!(part.count < bytes.len() as u64 && !part.complete, "{} bytes read so far", part.count);

    let mut rest = Vec::new();
    source.read_to_end(&mut rest).unwrap();
    assert_eq!(rest[..], bytes[100..]);
    let whole = tally.bytes();
    assert_eq!((whole.count, whole.complete), (bytes.len() as u64, true));
    assert_eq!(whole.md5, source::hex(&Md5::digest(&bytes)));
}

#[test]
fn a_folder_is_not_a_file() {
    assert!(source::open_file(&fixture("")).is_err());
    assert!(source::open_file(&fixture("no-such-file.flac")).is_err());
    assert!(source::open_file_ahead(&fixture("")).is_err());
    assert!(source::open_file_ahead(&fixture("no-such-file.flac")).is_err());
}

/// Some programs stick a 128-byte tag on the end of a file. Symphonia takes it for audio and loses the last block,
/// so the source keeps it away from the decoder. The count and the hash still cover the whole file.
#[test]
fn a_tag_stuck_on_the_end_costs_no_audio() {
    for ((name, bits, _rate, channels, frames), stray) in TONES.into_iter().zip([0usize, 1, 2]) {
        let mut file = fixture_bytes(name);
        file.extend(id3v1_tag());
        file.resize(file.len() + stray, 0xff);
        let decoded = decode_all(file.clone(), "flac").unwrap();
        assert_eq!(decoded.bytes.skipped_at_end, 128 + stray as u64, "{name}");
        assert!(decoded.samples == signal(bits, channels, frames), "{name}: the samples differ from the source");
        assert_eq!(decoded.outcome(), (frames as u64, 0, Checksum::Match), "{name}");
        assert!(decoded.bytes.complete, "{name}");
        assert_eq!(decoded.bytes.count, file.len() as u64, "{name}");
        assert_eq!(decoded.bytes.md5, source::hex(&Md5::digest(&file)), "{name}");
    }
}

/// A piece cut out of a longer FLAC file keeps its blocks' old numbers, so they start past zero. The reference
/// decoder takes such a file, and nothing is missing from it.
#[test]
fn blocks_numbered_from_past_zero_are_not_a_hole() {
    for (name, bits, _rate, channels, frames) in [TONES[0], TONES[2]] {
        let piece = renumbered(&fixture_bytes(name), 5);
        let decoded = decode_all(piece.clone(), "flac").unwrap();
        assert!(decoded.samples == signal(bits, channels, frames), "{name}: the samples differ from the source");
        assert_eq!(decoded.outcome(), (frames as u64, 0, Checksum::Match), "{name}");

        // With no checksum, the count of frames still shows that nothing is missing.
        let mut unproven = piece.clone();
        unproven[FLAC_MD5_AT..FLAC_MD5_AT + 16].fill(0);
        let found = decode_all(unproven, "flac").unwrap().found;
        assert_eq!((found.damaged_blocks, found.checksum), (0, Checksum::Absent), "{name}");

        // With no count of frames, the checksum alone shows it.
        let mut uncounted = piece.clone();
        uncounted[21] &= 0xf0;
        uncounted[22..FLAC_FRAME_COUNT_END].fill(0);
        let found = decode_all(uncounted, "flac").unwrap().found;
        assert_eq!((found.damaged_blocks, found.checksum), (0, Checksum::Match), "{name}");

        // With neither, nothing shows it, and a late start has to be taken for a lost start.
        let found = decode_all(without_count_or_checksum(&piece), "flac").unwrap().found;
        assert_eq!(found.damaged_blocks, 1, "{name}");
    }
}

/// Symphonia 0.6.1 decodes 32-bit stereo FLAC to wrong samples. Until it doesn't, such a file is refused.
#[test]
fn a_flac_of_more_than_24_bits_is_refused() {
    match decode_all(fixture_bytes(TONE_32.0), "flac") {
        Err(DecodeError::Unsupported(why)) => assert!(why.contains("32-bit FLAC"), "{why}"),
        Err(other) => panic!("refused, but as {other:?}"),
        Ok(_) => panic!("a 32-bit FLAC was decoded"),
    }
}

/// Floating-point samples would be clipped and rounded on the way through. They are refused, not changed.
#[test]
fn a_wav_of_floating_point_samples_is_refused() {
    let file = float_wav(&[0.0, 0.5, -0.5, 1.5, -2.0, 1e-3, 0.25, -0.25], 48_000, 2);
    match decode_all(file, "wav") {
        Err(DecodeError::Unsupported(why)) => assert!(why.contains("floating-point"), "{why}"),
        Err(other) => panic!("refused, but as {other:?}"),
        Ok(_) => panic!("a floating-point WAV was decoded"),
    }
}

/// Programs that write a WAV to a pipe can't go back and fill in its length, so they leave it as all ones.
/// Such a file ends when it ends. That is not "cut short".
#[test]
fn a_wav_that_does_not_say_its_length_is_whole_when_it_ends() {
    let samples = signal(16, 2, 3_000);
    let mut file = wav(&samples, 16, 44_100, 2);
    file[4..8].fill(0xff);
    file[40..44].fill(0xff);
    let decoded = decode_all(file, "wav").unwrap();
    assert_eq!(decoded.format.frames, None);
    assert!(decoded.samples == samples);
    assert_eq!(decoded.outcome(), (3_000, 0, Checksum::Absent));

    // One that does say its length, and stops early, shows it in the count of frames: also when it stops part
    // way through a frame.
    let whole = wav(&samples, 16, 44_100, 2);
    for (lost, came_out) in [(4_000, 2_000), (4_001, 1_999), (1, 2_999)] {
        let decoded = decode_all(whole[..whole.len() - lost].to_vec(), "wav").unwrap();
        assert_eq!((decoded.format.frames, decoded.found.frames), (Some(3_000), came_out), "{lost} bytes lost");
    }
}

/// A tag in front of a FLAC file is stepped over: a small one, one too big to search through, and either way
/// one that has the letters `fLaC` in it. Everything else works behind it as it does without it.
#[test]
fn a_tag_in_front_of_a_flac_file_costs_nothing() {
    for (name, bits, _rate, channels, frames) in TONES {
        for tag_len in [2_048, 1_200_000] {
            let what = format!("{name} behind a {tag_len}-byte tag");
            let mut file = id3v2_tag(tag_len);
            file.extend(fixture_bytes(name));
            let decoded = decode_all(file.clone(), "flac").unwrap_or_else(|err| panic!("{what}: {err}"));
            assert!(decoded.samples == signal(bits, channels, frames), "{what}");
            assert_eq!(decoded.outcome(), (frames as u64, 0, Checksum::Match), "{what}");
            assert_eq!((decoded.outside_blocks, decoded.bytes.skipped_at_end), (Some(0), 0), "{what}: the tag is not stray bytes");

            // Leftover bytes after the audio are still cut off, and the last block still comes out.
            file.extend(noise(777, 3));
            let decoded = decode_all(file, "flac").unwrap();
            assert_eq!(decoded.outcome(), (frames as u64, 0, Checksum::Match), "{what}, with leftover bytes");
            assert_eq!((decoded.outside_blocks, decoded.bytes.skipped_at_end), (Some(0), 777), "{what}, with leftover bytes");
        }
        // And bytes skipped in the middle are still counted.
        let clean = fixture_bytes(name);
        let last = last_flac_block_start(&clean);
        let mut damaged_copy = clean[last..].to_vec();
        damaged_copy[100] ^= 0x10;
        let file = [&id3v2_tag(2_048)[..], &clean[..last], &damaged_copy[..], &clean[last..]].concat();
        let decoded = decode_all(file, "flac").unwrap();
        assert_eq!(decoded.outcome(), (frames as u64, 0, Checksum::Match), "{name}");
        assert_eq!(decoded.outside_blocks, Some(damaged_copy.len() as u64), "{name}");
    }
}

/// Something in front of a FLAC file that is not a tag. Symphonia searches past it and decodes the file. The
/// bytes can't be accounted for then, and that must show: "can't tell" is not the same as "nothing stray".
#[test]
fn something_else_in_front_is_decoded_but_its_bytes_are_not_vouched_for() {
    for (name, bits, _rate, channels, frames) in TONES {
        let file = [&b" ".repeat(64)[..], &fixture_bytes(name)[..]].concat();
        let decoded = decode_all(file, "flac").unwrap();
        assert!(decoded.samples == signal(bits, channels, frames), "{name}");
        assert_eq!((decoded.bytes.audio_start, decoded.outside_blocks), (None, None), "{name}");
    }
}

/// A damaged block whose own check was put right again, found by a reviewer's search. Symphonia's sums wrap
/// around on it. Built the usual debug way that is a crash; Cargo.toml builds Symphonia so that it is not.
#[test]
fn damage_that_makes_the_decoders_sums_wrap_is_reported_not_a_crash() {
    const CHANGES: [(usize, u8); 24] = [
        (2282, 0x6d), (2858, 0xca), (2859, 0x05), (2860, 0x63), (2861, 0xb0), (2862, 0x18), (2863, 0xeb), (2864, 0x46),
        (2865, 0xf8), (2866, 0xce), (2867, 0xb1), (2868, 0xdb), (2869, 0xca), (2870, 0x2d), (2871, 0x25), (2872, 0x1a),
        (2873, 0x3e), (2874, 0xe7), (2875, 0x7b), (2876, 0xfc), (2877, 0x0f), (6601, 0x07), (9596, 0xdf), (9597, 0x9a),
    ];
    let mut file = fixture_bytes("tone-16-44.flac");
    for (at, byte) in CHANGES {
        file[at] = byte;
    }
    let found = decode_all(file, "flac").unwrap().found;
    assert_eq!(found.checksum, Checksum::Mismatch, "{found:?}");
}

/// The decoder skips what it can't read as a block and says nothing. One file in Joey's library has a damaged
/// copy of a block in its middle, and the good block after it. All the audio comes out, so only the count of
/// bytes shows that something was skipped.
#[test]
fn bytes_the_decoder_skips_in_the_middle_are_counted() {
    for (name, bits, _rate, channels, frames) in TONES {
        let clean = fixture_bytes(name);
        let decoded = decode_all(clean.clone(), "flac").unwrap();
        assert_eq!(decoded.outside_blocks, Some(0), "{name}: a clean file has no bytes outside its blocks");

        let last = last_flac_block_start(&clean);
        let mut damaged_copy = clean[last..].to_vec();
        let middle = damaged_copy.len() / 2;
        damaged_copy[middle] ^= 0x10;
        let mut file = clean[..last].to_vec();
        file.extend(&damaged_copy);
        file.extend(&clean[last..]);

        let decoded = decode_all(file, "flac").unwrap();
        assert!(decoded.samples == signal(bits, channels, frames), "{name}: the samples differ from the source");
        assert_eq!(decoded.outcome(), (frames as u64, 0, Checksum::Match), "{name}");
        assert_eq!(decoded.outside_blocks, Some(damaged_copy.len() as u64), "{name}");
    }
}

/// A block lost from the middle shows in the count of bytes too, as well as in the hole it leaves.
#[test]
fn a_damaged_block_shows_in_the_count_of_bytes() {
    for (name, ..) in TONES {
        let mut file = fixture_bytes(name);
        let at = flac_audio_start(&file) + 600;
        let first_block = (flac_block_starts(&file)[1] - flac_audio_start(&file)) as u64;
        file[at] ^= 0x01;
        let decoded = decode_all(file, "flac").unwrap();
        assert_eq!(decoded.found.damaged_blocks, 1, "{name}");
        assert_eq!(decoded.outside_blocks, Some(first_block), "{name}: the lost block's bytes, no more and no less");
    }
}

/// Bytes after the audio are told apart from bytes inside it, whether the source cut them off or the decoder
/// was handed them and ignored them.
#[test]
fn bytes_after_the_audio_are_not_counted_as_inside_it() {
    for (name, ..) in TONES {
        let clean = fixture_bytes(name);
        let mut tagged = clean.clone();
        tagged.extend(id3v1_tag());
        tagged.push(0xff);
        let decoded = decode_all(tagged, "flac").unwrap();
        assert_eq!((decoded.bytes.skipped_at_end, decoded.outside_blocks), (129, Some(0)), "{name}");

        let mut padded = clean.clone();
        padded.resize(clean.len() + 5_000, 0);
        let decoded = decode_all(padded, "flac").unwrap();
        assert_eq!((decoded.bytes.skipped_at_end, decoded.bytes.zeros_at_end, decoded.outside_blocks), (5_000, 5_000, Some(0)), "{name}");
        assert_eq!((decoded.found.checksum, decoded.found.after_audio), (Checksum::Match, 0), "{name}");

        // More zero bytes than the source holds back: the decoder gets them, on the end of the last block. They
        // are counted there, as bytes after the audio.
        let mut padded = clean.clone();
        padded.resize(clean.len() + 400_000, 0);
        let decoded = decode_all(padded, "flac").unwrap();
        assert_eq!((decoded.bytes.skipped_at_end, decoded.bytes.zeros_at_end), (0, 400_000), "{name}");
        assert_eq!((decoded.found.after_audio, decoded.outside_blocks), (400_000, Some(400_000)), "{name}");
        assert_eq!(decoded.found.checksum, Checksum::Match, "{name}");
    }
    let samples = signal(16, 2, 1_000);
    let decoded = decode_all(wav(&samples, 16, 44_100, 2), "wav").unwrap();
    assert_eq!(decoded.outside_blocks, None, "only told for FLAC");
}

/// A block that was cut short but still passes its own check reaches the decoder, which then runs out of bits.
/// That is damaged audio. It is not a failed read, and the blocks before it still count.
#[test]
fn a_block_too_short_to_decode_counts_as_damage() {
    for (name, bits, _rate, channels, frames) in TONES {
        let clean = fixture_bytes(name);
        let start = last_flac_block_start(&clean);
        let mut file = clean[..clean.len() - 40].to_vec();
        let end = file.len() - 2;
        let check = flac_block_check(&file[start..end]);
        file[end..].copy_from_slice(&check.to_be_bytes());

        let decoded = decode_all(file, "flac").unwrap_or_else(|err| panic!("{name}: {err}"));
        let whole_blocks = frames / 4_096 * 4_096;
        assert_eq!(decoded.found.frames, whole_blocks as u64, "{name}");
        assert_eq!((decoded.found.damaged_blocks, decoded.found.checksum), (1, Checksum::Mismatch), "{name}");
        assert!(decoded.samples == signal(bits, channels, frames)[..whole_blocks * channels], "{name}");
    }
}

/// The commonest fault in Joey's library: a few thousand leftover bytes after the last block. The audio is whole,
/// and it must come out whole, whatever the leftover bytes are and however many there are. They are cut off at
/// exactly the byte where the audio ends.
#[test]
fn leftover_bytes_after_the_last_block_cost_no_audio() {
    for (name, bits, _rate, channels, frames) in TONES {
        let clean = fixture_bytes(name);
        let last = last_flac_block_start(&clean);
        let leftovers = [
            noise(1, 1),
            noise(12, 2),
            noise(300, 3),
            noise(3_071, 4),
            noise(6_085, 5),
            noise(150_000, 6),
            vec![0xff; 900],
            // The end of the file itself, the way a program leaves it when it moves the audio up and forgets to
            // shorten the file.
            clean[clean.len() - 6_000..].to_vec(),
            // A second copy of the last block, whole, and one cut off two bytes short.
            clean[last..].to_vec(),
            clean[last..clean.len() - 2].to_vec(),
        ];
        for leftover in leftovers {
            let mut file = clean.clone();
            file.extend(&leftover);
            let decoded = decode_all(file.clone(), "flac").unwrap();
            let what = format!("{name} with {} leftover bytes", leftover.len());
            assert!(decoded.samples == signal(bits, channels, frames), "{what}: the samples differ from the source");
            assert_eq!(decoded.outcome(), (frames as u64, 0, Checksum::Match), "{what}");
            assert_eq!((decoded.bytes.skipped_at_end, decoded.outside_blocks), (leftover.len() as u64, Some(0)), "{what}");
            assert_eq!((decoded.bytes.count, decoded.bytes.complete), (file.len() as u64, true), "{what}");
            assert_eq!(decoded.bytes.md5, source::hex(&Md5::digest(&file)), "{what}");
        }
    }
}

/// A reviewer's find. The first version looked for any place after the last block's header where the block's
/// check came out right. One place in 65,536 does by chance, so a damaged last block with a few thousand bytes
/// after it was often cut to fit, passed its check, and came out as wrong samples that nothing flagged.
#[test]
fn a_damaged_last_block_with_bytes_after_it_is_never_handed_on_as_good() {
    for (name, _bits, _rate, _channels, frames) in TONES {
        let clean = fixture_bytes(name);
        let last = last_flac_block_start(&clean);
        let whole_blocks = (frames / 4_096 * 4_096) as u64;
        for seed in 0..150u32 {
            let mut file = clean.clone();
            let bit = (seed as usize * 7_919) % ((clean.len() - last - 8) * 8) + 64;
            file[last + bit / 8] ^= 0x80 >> (bit % 8);
            file.extend(noise(3_071, seed));
            // With a checksum the damage would show anyway. Without one, only the lost block shows it.
            for bare in [false, true] {
                let file = if bare { without_count_or_checksum(&file) } else { file.clone() };
                let decoded = decode_all(file, "flac").unwrap();
                assert_eq!(decoded.found.frames, whole_blocks, "{name}, bit {bit}, noise {seed}: the damaged block came out");
                assert_eq!(decoded.bytes.skipped_at_end, 0, "{name}, bit {bit}, noise {seed}: something was cut");
                assert!(decoded.outside_blocks.is_some_and(|count| count > 3_071), "{name}: {:?}", decoded.outside_blocks);
            }
        }
        // The reviewer's own example: the last block a few bytes short, then a tag.
        for lost in 3..=9 {
            let mut file = clean[..clean.len() - lost].to_vec();
            file.extend(id3v1_tag());
            let decoded = decode_all(file, "flac").unwrap();
            assert_eq!((decoded.found.frames, decoded.found.checksum), (whole_blocks, Checksum::Mismatch), "{name}, {lost} bytes short");
        }
    }
}

/// Symphonia drops a block whose own check fails and reports nothing. The decoder must still notice the hole.
#[test]
fn a_lost_block_is_counted() {
    for (name, _bits, _rate, _channels, frames) in TONES {
        let original = fixture_bytes(name);
        let starts = flac_block_starts(&original);
        // The first block, any block in the middle, but not the last: a lost last block is not a hole, it is a
        // file that ends early, and the count of frames shows that.
        for (number, start) in starts[..starts.len() - 1].iter().enumerate() {
            let mut bytes = original.clone();
            bytes[start + 300] ^= 0x10;
            let decoded = decode_all(bytes, "flac").unwrap();
            assert_eq!(decoded.outcome(), (frames as u64 - 4_096, 1, Checksum::Mismatch), "{name}, block {number}");
        }
    }
    // Only this file has a block in the middle. A hole there is found by a rule of its own.
    assert_eq!(flac_block_starts(&fixture_bytes("tone-24-96.flac")).len(), 3);
}

/// The plain test file: six blocks of 500 frames and a last one of 200.
fn seven_blocks() -> (Vec<i32>, Vec<u8>, Vec<usize>) {
    let samples = signal(16, 2, 3_200);
    let (file, starts) = plain_flac(&samples, 2, 500);
    assert_eq!(starts.len(), 7);
    (samples, file, starts)
}

/// The files the tests write themselves are real FLAC: they decode to what went in, and the checksum agrees.
#[test]
fn a_file_written_by_the_tests_decodes_like_any_other() {
    let (samples, file, starts) = seven_blocks();
    assert_eq!(flac_block_starts(&file), starts);
    let decoded = decode_all(file, "flac").unwrap();
    assert!(decoded.samples == samples);
    assert_eq!((decoded.outcome(), decoded.blocks, decoded.outside_blocks), ((3_200, 0, Checksum::Match), 7, Some(0)));
    assert_eq!(decoded.found.unmeasured_blocks, 0);
}

/// A block that is in the file twice starts where the one before it started, not where it ended. That is the
/// only thing that shows it in a file with no count and no checksum.
#[test]
fn a_block_that_comes_twice_is_counted() {
    let (_, file, starts) = seven_blocks();
    let twice = [&file[..starts[3]], &file[starts[2]..starts[3]], &file[starts[3]..]].concat();
    for bare in [false, true] {
        let file = if bare { without_count_or_checksum(&twice) } else { twice.clone() };
        let found = decode_all(file, "flac").unwrap().found;
        assert_eq!((found.frames, found.damaged_blocks), (3_700, 1), "no count or checksum: {bare}");
    }
}

/// A block the decoder can't make sense of is one hole. The block after it is not a second one.
#[test]
fn a_block_that_will_not_decode_is_one_hole_not_two() {
    let (samples, file, starts) = seven_blocks();
    // The first channel's samples start after the block's 8-byte header, with a byte that says how they are
    // stored. Kind 2 does not exist. Kind 32 with what follows it here asks for something Symphonia has no code
    // for, and it says "unsupported" where it would say "damaged".
    for (what, bytes) in [("no such kind", vec![0x04]), ("unsupported", vec![0x40, 0, 0, 0x08, 0x00])] {
        let mut file = file.clone();
        file[starts[2] + 8..starts[2] + 8 + bytes.len()].copy_from_slice(&bytes);
        recheck_flac_block(&mut file[starts[2]..starts[3]]);
        let decoded = decode_all(file, "flac").unwrap_or_else(|err| panic!("{what}: one bad block stopped the whole decode: {err}"));
        assert_eq!(decoded.outcome(), (2_700, 1, Checksum::Mismatch), "{what}");
        assert!(decoded.samples[..2_000] == samples[..2_000] && decoded.samples[2_000..] == samples[3_000..], "{what}");
        // The block is all there, so no byte is outside a block. But its length could not be worked out, and
        // that is said: had something ridden along on it, it would not have been seen.
        assert_eq!((decoded.outside_blocks, decoded.found.unmeasured_blocks), (Some(0), 1), "{what}");
    }
}

/// What the reader hands over as one block can have more on the end of it: zero bytes, or a whole copy of an
/// earlier block. Both leave the block's check as it was, so the block passes and the extra bytes are ignored.
/// The audio is right. The bytes must still be counted: a reviewer found they were not.
#[test]
fn a_damaged_block_the_reader_lets_through_is_not_handed_on() {
    // Symphonia's reader checks only the last two bytes of what lies between one block's start and the next, or
    // the end of the file. So a damaged last block with other bytes after it gets through when those two bytes
    // happen to fit, one time in 65,536, and the decoder then decodes it without a word. Here they are made to
    // fit. The block does not end where its own bytes say it ends, and that is how it is caught.
    let (samples, clean, starts) = seven_blocks();
    for bare in [false, true] {
        let mut file = clean.clone();
        file[starts[6] + 20] ^= 0x10;
        file.extend(noise(700, 3));
        let fits = flac_block_check(&file[starts[6]..]);
        file.extend(fits.to_be_bytes());
        // With a checksum the wrong samples would show anyway. Without one, only this shows them.
        let file = if bare { without_count_or_checksum(&file) } else { file };
        let decoded = decode_all(file, "flac").unwrap();
        let checksum = if bare { Checksum::Absent } else { Checksum::Mismatch };
        assert_eq!(decoded.outcome(), (3_000, 1, checksum), "no checksum: {bare}");
        assert!(decoded.samples == samples[..6_000], "no checksum: {bare}");
        assert_eq!((decoded.bytes.skipped_at_end, decoded.outside_blocks, decoded.found.unmeasured_blocks), (0, Some(0), 1));
    }
    // Three zero bytes ride along on the block before it. They are inside the file, not after the audio: the
    // damaged block comes after them.
    let mut file = [&clean[..starts[6]], &[0u8; 3][..], &clean[starts[6]..]].concat();
    file[starts[6] + 3 + 20] ^= 0x10;
    file.extend(noise(700, 3));
    let fits = flac_block_check(&file[starts[6] + 3..]);
    file.extend(fits.to_be_bytes());
    let decoded = decode_all(file, "flac").unwrap();
    assert_eq!(decoded.outcome(), (3_000, 1, Checksum::Mismatch));
    assert_eq!((decoded.outside_blocks, decoded.found.after_audio, decoded.found.unmeasured_blocks), (Some(3), 0, 1));
}

#[test]
fn a_copy_of_the_last_block_in_front_of_the_audio_is_not_taken_for_the_end() {
    // The facts in front of the audio can hold anything: a picture, or padding. The end of the audio is looked
    // for in the audio only.
    let (samples, file, starts) = seven_blocks();
    assert_eq!(flac_audio_start(&file), 42);
    let last = &file[starts[6]..];
    let mut longer = file[..42].to_vec();
    longer[4] &= 0x7f; // more facts follow the first lot
    longer.push(0x81); // padding, and the last of them
    longer.extend(&(last.len() as u32).to_be_bytes()[1..]);
    longer.extend(last);
    longer.extend(&file[42..]);
    for leftover in [0usize, 100] {
        let mut longer = longer.clone();
        longer.extend(noise(leftover, 5));
        let decoded = decode_all(longer, "flac").unwrap();
        assert_eq!(decoded.outcome(), (3_200, 0, Checksum::Match), "{leftover} bytes after");
        assert!(decoded.samples == samples);
        assert_eq!((decoded.bytes.skipped_at_end, decoded.outside_blocks), (leftover as u64, Some(0)), "{leftover} bytes after");
    }
}

#[test]
fn bytes_that_ride_along_on_a_block_are_counted() {
    let (samples, file, starts) = seven_blocks();
    let copy_of_block_1 = file[starts[1]..starts[2]].to_vec();
    let riders = [vec![0u8; 1], vec![0; 2], vec![0; 3], vec![0; 4_096], copy_of_block_1.clone(), [&copy_of_block_1[..], &[0; 9][..]].concat()];
    for rider in riders {
        let what = format!("{} bytes after block 3, starting {:02x?}", rider.len(), &rider[..2.min(rider.len())]);
        let with_rider = [&file[..starts[4]], &rider[..], &file[starts[4]..]].concat();
        let decoded = decode_all(with_rider, "flac").unwrap();
        assert!(decoded.samples == samples, "{what}");
        assert_eq!(decoded.outcome(), (3_200, 0, Checksum::Match), "{what}");
        assert_eq!((decoded.outside_blocks, decoded.found.after_audio), (Some(rider.len() as u64), 0), "{what}");

        // After the last block of a file that says how long it is, they are cut off before the decoder sees them.
        let at_the_end = [&file[..], &rider[..]].concat();
        let decoded = decode_all(at_the_end.clone(), "flac").unwrap();
        assert_eq!(decoded.outcome(), (3_200, 0, Checksum::Match), "{what}, at the end");
        assert_eq!((decoded.bytes.skipped_at_end, decoded.outside_blocks), (rider.len() as u64, Some(0)), "{what}, at the end");

        // In a file that doesn't say, the decoder gets them, and they are counted as bytes after the audio.
        let decoded = decode_all(without_count_or_checksum(&at_the_end), "flac").unwrap();
        assert_eq!(decoded.outcome(), (3_200, 0, Checksum::Absent), "{what}, at the end, no count");
        assert_eq!((decoded.bytes.skipped_at_end, decoded.found.after_audio), (0, rider.len() as u64), "{what}, at the end, no count");
        assert_eq!(decoded.outside_blocks, Some(rider.len() as u64), "{what}, at the end, no count");
    }
}

/// A song that fades to silence ends with a block of a few bytes: shorter than a block's header can be. It
/// must be found all the same, or one stray byte after it costs the block.
#[test]
fn a_last_block_of_silence_survives_what_follows_it() {
    let mut samples = signal(16, 1, 1_500);
    samples.extend(vec![0; 300]);
    let (file, starts) = plain_flac(&samples, 1, 500);
    assert!(file.len() - starts[3] < 16, "the last block should be tiny: {} bytes", file.len() - starts[3]);
    for extra in [0usize, 1, 2, 3, 129] {
        let mut longer = file.clone();
        longer.extend(noise(extra, 9));
        let decoded = decode_all(longer, "flac").unwrap();
        assert!(decoded.samples == samples, "{extra} bytes after it");
        assert_eq!(decoded.outcome(), (1_800, 0, Checksum::Match), "{extra} bytes after it");
        assert_eq!(decoded.bytes.skipped_at_end, extra as u64);
    }
    // A file whose last block really ends in zero bytes has no zeros "after the audio".
    let decoded = decode_all(file.clone(), "flac").unwrap();
    assert_eq!((decoded.found.after_audio, decoded.bytes.skipped_at_end, decoded.outside_blocks), (0, 0, Some(0)));
}

/// Some encoders leave the frame count and the checksum out of the header. Then nothing in the file says what
/// should be there, and a lost block has to be caught by the hole it leaves.
#[test]
fn a_lost_block_is_caught_even_when_the_header_promises_nothing() {
    for (name, bits, _rate, channels, frames) in TONES {
        let bare = without_count_or_checksum(&fixture_bytes(name));
        let healthy = decode_all(bare.clone(), "flac").unwrap();
        assert_eq!(healthy.format.frames, None, "{name}");
        assert_eq!(healthy.outcome(), (frames as u64, 0, Checksum::Absent), "{name}");
        assert!(healthy.samples == signal(bits, channels, frames), "{name}");

        let starts = flac_block_starts(&bare);
        for (number, start) in starts[..starts.len() - 1].iter().enumerate() {
            let mut damaged = bare.clone();
            damaged[start + 300] ^= 0x10;
            let decoded = decode_all(damaged, "flac").unwrap();
            assert_eq!(decoded.found.damaged_blocks, 1, "{name}: block {number} is missing: {:?}", decoded.found);
        }
    }
}

#[test]
fn a_wav_that_gives_no_sample_rate_is_refused() {
    let mut file = wav(&signal(16, 2, 1_000), 16, 44_100, 2);
    file[24..28].fill(0);
    assert!(matches!(decode_all(file, "wav"), Err(DecodeError::Unsupported(_))));
}

#[test]
fn what_cannot_be_decoded_is_said_in_plain_words() {
    // Nothing in it reads like the start of a kind of file this build knows.
    let not_a_kind = "can't decode this: it is not FLAC or WAV, the only kinds this build reads. Or the file is empty";
    for (what, file) in [("text", b"Not music at all. ".repeat(2_000)), ("nothing", Vec::new()), ("a tag and no more", id3v2_tag(2_048))] {
        assert_eq!(decode_all(file, "flac").err().unwrap().to_string(), not_a_kind, "{what}");
    }
    // It starts like FLAC or WAV, and ends before its audio does.
    let cut_off = "can't decode this: the file ends before its audio starts. It is cut off near its start, or its blocks are \
                   numbered in a way this build can't read";
    let flac = fixture_bytes("tone-16-44.flac");
    let wav = wav(&signal(16, 2, 100), 16, 44_100, 2);
    for (what, file, extension) in [("FLAC", &flac[..30], "flac"), ("FLAC", &flac[..flac_audio_start(&flac)], "flac"), ("WAV", &wav[..36], "wav")] {
        assert_eq!(decode_all(file.to_vec(), extension).err().unwrap().to_string(), cut_off, "{what} cut to {} bytes", file.len());
    }
}
