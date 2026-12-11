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
    let block_bytes = decoder.block_bytes();
    let found = decoder.finish();
    let bytes = tally.bytes();
    let outside_blocks = bytes.outside_blocks(block_bytes);
    Ok(Decoded { format, samples, blocks, found, bytes, outside_blocks })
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
        // One byte short of whole: every block but the last comes out, and the decoder knows it ran out early.
        let found = decode_all(original[..original.len() - 1].to_vec(), "flac").unwrap().found;
        assert!(found.cut_short, "{name}: {found:?}");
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

/// The source reads ahead, so the count can run in front of what was handed on. What matters is that nothing
/// is called complete before the end was really seen.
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
        assert_eq!(
            decoded.found,
            Summary { frames: frames as u64, damaged_blocks: 0, cut_short: false, checksum: Checksum::Match },
            "{name}"
        );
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
        assert_eq!(
            decoded.found,
            Summary { frames: frames as u64, damaged_blocks: 0, cut_short: false, checksum: Checksum::Match },
            "{name}"
        );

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
    assert_eq!(decoded.found, Summary { frames: 3_000, damaged_blocks: 0, cut_short: false, checksum: Checksum::Absent });

    // One that does say its length, and stops early, is still cut short.
    let whole = wav(&samples, 16, 44_100, 2);
    let decoded = decode_all(whole[..whole.len() - 4_000].to_vec(), "wav").unwrap();
    assert_eq!((decoded.format.frames, decoded.found.frames, decoded.found.cut_short), (Some(3_000), 2_000, true));
}

/// A tag in front of a FLAC file is stepped over: a small one, one too big to search through, and either way
/// one that has the letters `fLaC` in it.
#[test]
fn a_tag_in_front_of_a_flac_file_costs_nothing() {
    for (name, bits, _rate, channels, frames) in TONES {
        for tag_len in [2_048, 1_200_000] {
            let mut file = id3v2_tag(tag_len);
            file.extend(fixture_bytes(name));
            let decoded = decode_all(file, "flac").unwrap_or_else(|err| panic!("{name} behind a {tag_len}-byte tag: {err}"));
            assert!(decoded.samples == signal(bits, channels, frames), "{name} behind a {tag_len}-byte tag");
            assert_eq!(
                decoded.found,
                Summary { frames: frames as u64, damaged_blocks: 0, cut_short: false, checksum: Checksum::Match },
                "{name} behind a {tag_len}-byte tag"
            );
        }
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
        assert_eq!(
            decoded.found,
            Summary { frames: frames as u64, damaged_blocks: 0, cut_short: false, checksum: Checksum::Match },
            "{name}"
        );
        assert_eq!(decoded.outside_blocks, Some(damaged_copy.len() as u64), "{name}");
    }
}

/// A block lost from the middle shows in the count of bytes too, as well as in the hole it leaves.
#[test]
fn a_damaged_block_shows_in_the_count_of_bytes() {
    for (name, ..) in TONES {
        let mut file = fixture_bytes(name);
        let at = flac_audio_start(&file) + 600;
        file[at] ^= 0x01;
        let decoded = decode_all(file, "flac").unwrap();
        assert_eq!(decoded.found.damaged_blocks, 1, "{name}");
        assert!(decoded.outside_blocks.is_some_and(|count| count > 600), "{name}: {:?}", decoded.outside_blocks);
    }
}

/// Bytes after the audio are not "inside" it, whether they were skipped or are padding the decoder ignores.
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
        assert_eq!((decoded.bytes.zeros_at_end, decoded.outside_blocks), (5_000, Some(0)), "{name}");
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
/// and it must come out whole, whatever the leftover bytes are and however many there are.
#[test]
fn leftover_bytes_after_the_last_block_cost_no_audio() {
    let mut state = 12_345u32;
    let mut noise = |len: usize| -> Vec<u8> {
        (0..len)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state >> 24) as u8
            })
            .collect()
    };
    for (name, bits, _rate, channels, frames) in TONES {
        let clean = fixture_bytes(name);
        // The last one is the end of the file itself, the way a program leaves it when it moves the audio up
        // and forgets to shorten the file.
        let own_tail = clean[clean.len() - 6_000..].to_vec();
        for leftover in [noise(1), noise(12), noise(300), noise(3_071), noise(6_085), noise(150_000), own_tail] {
            let mut file = clean.clone();
            file.extend(&leftover);
            let decoded = decode_all(file.clone(), "flac").unwrap();
            let what = format!("{name} with {} leftover bytes", leftover.len());
            assert!(decoded.samples == signal(bits, channels, frames), "{what}: the samples differ from the source");
            assert_eq!(
                decoded.found,
                Summary { frames: frames as u64, damaged_blocks: 0, cut_short: false, checksum: Checksum::Match },
                "{what}"
            );
            // The leftover bytes are found one way or the other: cut off the end, or skipped by the decoder
            // (which is what happens when they end with a whole copy of the last block).
            let found = decoded.bytes.skipped_at_end + decoded.outside_blocks.unwrap();
            assert!(found > 0 && found <= leftover.len() as u64, "{what}: {found} bytes found");
            assert_eq!((decoded.bytes.count, decoded.bytes.complete), (file.len() as u64, true), "{what}");
            assert_eq!(decoded.bytes.md5, source::hex(&Md5::digest(&file)), "{what}");
        }
    }
}

/// Symphonia drops a block whose own check fails and says nothing. The decoder must still notice the hole.
#[test]
fn a_block_lost_in_the_middle_is_counted() {
    for (name, _bits, _rate, _channels, frames) in TONES {
        let original = fixture_bytes(name);
        let at = flac_audio_start(&original) + 300;
        let mut bytes = original.clone();
        bytes[at] ^= 0x10;
        let decoded = decode_all(bytes, "flac").unwrap();
        assert!(decoded.found.damaged_blocks >= 1, "{name}: a lost block was not counted: {:?}", decoded.found);
        assert!(decoded.found.frames < frames as u64, "{name}");
    }
}

/// Some encoders leave the frame count and the checksum out of the header. Then nothing in the file says what
/// should be there, and a lost block has to be caught by the hole it leaves.
#[test]
fn a_lost_block_is_caught_even_when_the_header_promises_nothing() {
    for (name, bits, _rate, channels, frames) in TONES {
        let bare = without_count_or_checksum(&fixture_bytes(name));
        let healthy = decode_all(bare.clone(), "flac").unwrap();
        assert_eq!(healthy.format.frames, None, "{name}");
        assert_eq!(
            healthy.found,
            Summary { frames: frames as u64, damaged_blocks: 0, cut_short: false, checksum: Checksum::Absent },
            "{name}"
        );
        assert!(healthy.samples == signal(bits, channels, frames), "{name}");

        let mut damaged = bare;
        let at = flac_audio_start(&damaged) + 300;
        damaged[at] ^= 0x10;
        let decoded = decode_all(damaged, "flac").unwrap();
        assert!(decoded.found.damaged_blocks >= 1, "{name}: passed as clean with a block missing: {:?}", decoded.found);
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
    let err = decode_all(b"Not music at all. ".repeat(2_000), "flac").err().unwrap().to_string();
    assert_eq!(err, "can't decode this: it is not FLAC or WAV, the only kinds this build reads. Or the file is empty");
    assert_eq!(decode_all(Vec::new(), "flac").err().unwrap().to_string(), err);
}
