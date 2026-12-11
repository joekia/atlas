//! Where a file's audio starts and ends.
//!
//! The end first. Symphonia's FLAC reader takes whatever follows the last block of audio for part of that block. The block then
//! fails its check and is dropped, without a word, and the song ends up to a tenth of a second early.
//!
//! Joey's library (Dec 11) has 158 such files out of 4,521: 94 with up to 6 KB of leftover bytes after the last
//! block, and 64 with an ID3v1 tag plus one stray byte. Their audio is whole. With the extra bytes kept away
//! from the decoder, every one of them decodes to samples that match the checksum in its header.
//!
//! So the end of the audio is found here, from the file's own numbers, and `source` hands the decoder nothing
//! past it.
//!
//! The start is found so the bytes can be accounted for. Symphonia also skips, without a word, anything in the
//! middle of a file that it can't read as a block of audio. One file in the library has 61 KB like that. Knowing
//! where the audio starts and ends, and how many bytes the decoder was given as blocks, shows whether any were
//! skipped.

/// How much of a file's start `end_of_audio` needs: FLAC's marker and the fixed part of its first block.
pub const HEAD_LEN: usize = 42;
/// How long an ID3v1 tag is. It starts with the letters TAG.
const TAG_LEN: usize = 128;
/// How many stray bytes may follow an ID3v1 tag.
const STRAY: usize = 2;
/// The longest a FLAC block's header can be.
const HEADER_MAX: usize = 16;
/// How many places that look like the last block are tried before giving up.
const TRIES: usize = 4;

/// Finds where a FLAC file's audio starts, from the file's bytes as they go by.
///
/// A FLAC file opens with the letters `fLaC`, then a chain of blocks about the music: its shape, its tags, a
/// picture. Each block says how long it is, and the last one says it is the last. The audio starts after it.
#[derive(Debug, Default)]
pub struct StartOfAudio {
    /// Where the next four bytes that matter start: the letters, or the opening of a block.
    want: u64,
    /// Those of the four that have gone by.
    have: Vec<u8>,
    /// How many bytes have gone by in all.
    seen: u64,
    /// The answer, once known.
    found: Option<u64>,
    /// True when there is no answer to find: the file is not FLAC, or its chain of blocks is broken.
    gave_up: bool,
}

impl StartOfAudio {
    /// Takes the next bytes of the file. Call it with every byte, in order.
    pub fn feed(&mut self, mut bytes: &[u8]) {
        while self.found.is_none() && !self.gave_up && !bytes.is_empty() {
            let next = self.want + self.have.len() as u64;
            let skip = usize::try_from(next - self.seen).unwrap_or(usize::MAX).min(bytes.len());
            bytes = &bytes[skip..];
            let take = (4 - self.have.len()).min(bytes.len());
            self.have.extend_from_slice(&bytes[..take]);
            bytes = &bytes[take..];
            self.seen += (skip + take) as u64;
            if self.have.len() < 4 {
                continue;
            }
            if self.want == 0 {
                self.gave_up = self.have != b"fLaC";
                self.want = 4;
            } else {
                let (last, kind) = (self.have[0] & 0x80 != 0, self.have[0] & 0x7f);
                let len = u64::from(u32::from_be_bytes([0, self.have[1], self.have[2], self.have[3]]));
                let after = self.want + 4 + len;
                // Kind 127 is not allowed, so that a block's opening can't be taken for the start of audio.
                self.gave_up = kind == 127;
                if last && !self.gave_up {
                    self.found = Some(after);
                }
                self.want = after;
            }
            self.have.clear();
        }
    }

    /// Where the audio starts, counted in bytes from the start of the file. None until it is known.
    pub fn found(&self) -> Option<u64> {
        self.found
    }
}

/// Where the audio ends inside `tail`, the last part of a file that starts with `head`.
///
/// None when it can't be told. For a file with nothing after its audio the answer is the length of `tail`.
pub fn end_of_audio(head: &[u8], tail: &[u8]) -> Option<usize> {
    FlacShape::read(head).and_then(|shape| end_of_flac_audio(tail, &shape)).or_else(|| start_of_id3v1(tail))
}

/// What a FLAC file's first block says about its audio.
struct FlacShape {
    /// Samples per block, for files whose blocks are all one size (nearly all are).
    block: u64,
    /// Samples in the whole file, per channel.
    total: u64,
}

impl FlacShape {
    /// Reads it from the start of a file. None when the file isn't FLAC, or doesn't say how long it is.
    fn read(head: &[u8]) -> Option<FlacShape> {
        if head.len() < HEAD_LEN || &head[..4] != b"fLaC" || head[4] & 0x7f != 0 {
            return None;
        }
        let block = u64::from(u16::from_be_bytes([head[10], head[11]]));
        let total = (u64::from(head[21] & 0x0f) << 32) | u64::from(u32::from_be_bytes([head[22], head[23], head[24], head[25]]));
        (block > 0 && total > 0).then_some(FlacShape { block, total })
    }
}

/// Where a FLAC file's audio ends inside `tail`. None when the last block isn't in `tail`, or is cut off.
///
/// The last block is the one that ends on the song's last sample. If more than one place reads like that, the
/// last of them is the one: an earlier one can only be a copy that something left in the file, damaged or not.
/// (An earlier one is tried only when the last turns out to be cut off.)
fn end_of_flac_audio(tail: &[u8], shape: &FlacShape) -> Option<usize> {
    let ends_the_song = |at: &usize| {
        tail[*at] == 0xff && flac_block(&tail[*at..], shape).is_some_and(|(start, samples)| start + samples == shape.total)
    };
    (0..tail.len()).rev().filter(ends_the_song).take(TRIES).find_map(|at| end_of_block(&tail[at..]).map(|len| at + len))
}

/// How long the block at the start of `bytes` is, with whatever follows it. None when the block is cut off.
///
/// A FLAC block's last two bytes are a check of all its other bytes (CRC-16), so the block ends at a place where
/// that check comes out right.
///
/// The check can come out right by chance too, about once in 65,536 places, so there may be more than one such
/// place. The last one is taken. If that is past the true end, the decoder gets the whole block plus some spare
/// bytes, which pass its check and which it does not read. Taking an earlier place could cut into the block.
/// For a file with nothing after its audio, the last such place is the end of the file, so nothing changes.
fn end_of_block(bytes: &[u8]) -> Option<usize> {
    let (mut check, mut end) = (0u16, None);
    for at in 0..bytes.len().saturating_sub(2) {
        check = crc16(check, bytes[at]);
        if check == u16::from_be_bytes([bytes[at + 1], bytes[at + 2]]) {
            end = Some(at + 3);
        }
    }
    end
}

/// Reads the header of a FLAC block ("frame", in FLAC's own words) at the start of `at`.
/// Gives the place of its first sample in the song, and how many samples it holds. None when no header is there.
fn flac_block(at: &[u8], shape: &FlacShape) -> Option<(u64, u64)> {
    // It opens with fourteen 1 bits and a 0.
    if at.len() < HEADER_MAX || at[0] != 0xff || at[1] & 0xfe != 0xf8 {
        return None;
    }
    let numbered_by_sample = at[1] & 1 == 1;
    let (size_code, rate_code) = (at[2] >> 4, at[2] & 0x0f);
    if size_code == 0 || rate_code == 15 || at[3] >> 4 > 10 || at[3] & 1 != 0 {
        return None;
    }
    // The block's number, written the way UTF-8 writes a character: the first byte says how many bytes follow.
    let first = at[4];
    let more = match first {
        0x00..=0x7f => 0,
        0xc0..=0xdf => 1,
        0xe0..=0xef => 2,
        0xf0..=0xf7 => 3,
        0xf8..=0xfb => 4,
        0xfc..=0xfd => 5,
        0xfe => 6,
        _ => return None,
    };
    let mut number = if more == 0 { u64::from(first) } else { u64::from(first & (0x7f >> (more + 1))) };
    let mut next = 5;
    for _ in 0..more {
        if at[next] & 0xc0 != 0x80 {
            return None;
        }
        number = (number << 6) | u64::from(at[next] & 0x3f);
        next += 1;
    }
    let samples = match size_code {
        1 => 192,
        2..=5 => 576 << (size_code - 2),
        6 => {
            next += 1;
            u64::from(at[next - 1]) + 1
        }
        7 => {
            next += 2;
            u64::from(u16::from_be_bytes([at[next - 2], at[next - 1]])) + 1
        }
        _ => 256 << (size_code - 8),
    };
    next += match rate_code {
        12 => 1,
        13 | 14 => 2,
        _ => 0,
    };
    // The header ends with a check of its own bytes (CRC-8).
    if at[..next].iter().fold(0u8, |check, byte| crc8(check, *byte)) != at[next] {
        return None;
    }
    let start = if numbered_by_sample { number } else { number.checked_mul(shape.block)? };
    Some((start, samples))
}

/// One step of FLAC's 8-bit check: polynomial x^8 + x^2 + x + 1.
fn crc8(mut check: u8, byte: u8) -> u8 {
    check ^= byte;
    for _ in 0..8 {
        check = if check & 0x80 != 0 { (check << 1) ^ 0x07 } else { check << 1 };
    }
    check
}

/// One step of FLAC's 16-bit check: polynomial x^16 + x^15 + x^2 + 1.
fn crc16(mut check: u16, byte: u8) -> u16 {
    check ^= u16::from(byte) << 8;
    for _ in 0..8 {
        check = if check & 0x8000 != 0 { (check << 1) ^ 0x8005 } else { check << 1 };
    }
    check
}

/// Where an ID3v1 tag starts, when `tail` ends with one (and at most two stray bytes after it).
/// Used when the FLAC way can't tell: the file isn't FLAC, or doesn't say how long it is.
fn start_of_id3v1(tail: &[u8]) -> Option<usize> {
    (0..=STRAY).filter_map(|stray| tail.len().checked_sub(TAG_LEN + stray)).find(|&at| tail[at..].starts_with(b"TAG"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TONES: [(&[u8], u64); 3] = [
        (include_bytes!("../tests/fixtures/tone-16-44.flac"), 4_410),
        (include_bytes!("../tests/fixtures/tone-24-96.flac"), 9_600),
        (include_bytes!("../tests/fixtures/tone-24-48-mono.flac"), 4_800),
    ];

    fn crc8_of(bytes: &[u8]) -> u8 {
        bytes.iter().fold(0, |check, byte| crc8(check, *byte))
    }

    fn crc16_of(bytes: &[u8]) -> u16 {
        bytes.iter().fold(0, |check, byte| crc16(check, *byte))
    }

    /// Bytes that look like nothing in particular, the same every run. None of them is 0xff, so none can be
    /// taken for the start of a block.
    fn noise(len: usize, seed: u32) -> Vec<u8> {
        let mut state = seed;
        (0..len)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((state >> 24) as u8).min(0xfe)
            })
            .collect()
    }

    /// The start of a FLAC file that says: blocks of `block` samples, `total` samples in all.
    fn head(block: u16, total: u64) -> Vec<u8> {
        let mut head = b"fLaC".to_vec();
        head.extend([0x80, 0, 0, 34]);
        head.extend(block.to_be_bytes());
        head.extend(block.to_be_bytes());
        head.extend([0; 6]);
        // 44,100 Hz, 2 channels, 16 bits, then the total as 36 bits.
        let packed: u64 = (44_100 << 44) | (1 << 41) | (15 << 36) | total;
        head.extend(packed.to_be_bytes());
        head.extend([0; 16]);
        assert_eq!(head.len(), HEAD_LEN);
        head
    }

    /// A block header. `number` is the block's number, or its first sample when `by_sample`.
    fn header(by_sample: bool, number: u64, samples: u64) -> Vec<u8> {
        let mut header = vec![0xff, 0xf8 | u8::from(by_sample)];
        let size_code = match samples {
            192 => 1,
            4_096 => 12,
            1..=256 => 6,
            _ => 7,
        };
        header.push(size_code << 4 | 9); // 9: 44,100 Hz
        header.push(1 << 4 | 4 << 1); // 2 channels, 16 bits
        match number {
            0..=0x7f => header.push(number as u8),
            0x80..=0x7ff => header.extend([0xc0 | (number >> 6) as u8, 0x80 | (number & 0x3f) as u8]),
            0x800..=0xffff => {
                header.extend([0xe0 | (number >> 12) as u8, 0x80 | (number >> 6 & 0x3f) as u8, 0x80 | (number & 0x3f) as u8]);
            }
            _ => {
                // Seven bytes: enough for any 36-bit sample number.
                header.push(0xfe);
                header.extend((0..6).rev().map(|i| 0x80 | (number >> (6 * i) & 0x3f) as u8));
            }
        }
        match size_code {
            6 => header.push((samples - 1) as u8),
            7 => header.extend(((samples - 1) as u16).to_be_bytes()),
            _ => {}
        }
        header.push(crc8_of(&header));
        header
    }

    /// A whole block: a header, `body`, and the check of both.
    fn block(by_sample: bool, number: u64, samples: u64, body: &[u8]) -> Vec<u8> {
        let mut block = header(by_sample, number, samples);
        block.extend(body);
        block.extend(crc16_of(&block).to_be_bytes());
        block
    }

    #[test]
    fn the_checks_match_their_published_values() {
        // The standard test word for check sums. These are CRC-8 and CRC-16/UMTS in the catalogues.
        assert_eq!(crc8_of(b"123456789"), 0xf4);
        assert_eq!(crc16_of(b"123456789"), 0xfee8);
    }

    #[test]
    fn a_clean_file_ends_at_its_end() {
        for (flac, total) in TONES {
            let shape = FlacShape::read(flac).unwrap();
            assert_eq!((shape.block, shape.total), (4_096, total));
            assert_eq!(end_of_audio(flac, flac), Some(flac.len()));
            // The same when only the last part of the file is in view.
            let from = flac.len() - 6_000;
            assert_eq!(end_of_audio(flac, &flac[from..]), Some(6_000));
        }
    }

    #[test]
    fn the_first_block_of_a_real_file_reads_as_block_zero() {
        for (flac, _) in TONES {
            let shape = FlacShape::read(flac).unwrap();
            let first = (HEAD_LEN..flac.len()).find(|&at| flac_block(&flac[at..], &shape).is_some()).unwrap();
            assert_eq!(flac_block(&flac[first..], &shape), Some((0, 4_096)));
        }
    }

    /// Feeds a file to a `StartOfAudio` in pieces of `piece` bytes.
    fn start_of(file: &[u8], piece: usize) -> Option<u64> {
        let mut start = StartOfAudio::default();
        for bytes in file.chunks(piece) {
            start.feed(bytes);
        }
        start.found()
    }

    #[test]
    fn the_start_of_a_real_file_is_its_first_block_however_the_bytes_arrive() {
        for (flac, _) in TONES {
            let shape = FlacShape::read(flac).unwrap();
            let first = (HEAD_LEN..flac.len()).find(|&at| flac_block(&flac[at..], &shape).is_some()).unwrap();
            for piece in [1, 2, 3, 4, 5, 7, 64, 4_096, flac.len()] {
                assert_eq!(start_of(flac, piece), Some(first as u64), "in pieces of {piece}");
            }
        }
    }

    #[test]
    fn the_start_is_found_through_a_chain_of_blocks_and_not_before() {
        // The shape, then tags of 300 bytes, then padding of 70,000, the last.
        let mut file = head(4_096, 1_000);
        file[4] = 0x00;
        file.extend([0x04, 0, 1, 44]);
        file.extend(noise(300, 1));
        file.extend([0x81, 0x01, 0x11, 0x70]);
        file.extend(vec![0; 70_000]);
        let start = file.len() as u64;
        file.extend(noise(500, 2));
        for piece in [1, 3, 1_000, file.len()] {
            assert_eq!(start_of(&file, piece), Some(start), "in pieces of {piece}");
        }
        // Not known until the last block's opening has gone by.
        assert_eq!(start_of(&file[..HEAD_LEN + 4 + 300 + 3], 7), None);
        assert_eq!(start_of(&file[..HEAD_LEN + 4 + 300 + 4], 7), Some(start));
    }

    #[test]
    fn no_start_is_claimed_for_what_is_not_flac_or_is_broken() {
        assert_eq!(start_of(b"RIFF\x24\x00\x00\x00WAVEfmt ", 3), None);
        assert_eq!(start_of(b"ID3\x04\x00\x00\x00\x00\x00\x00fLaC", 3), None);
        assert_eq!(start_of(b"", 1), None);
        assert_eq!(start_of(b"fLa", 1), None);
        // Not FLAC, though what follows the first four bytes reads like the last block of a chain.
        assert_eq!(start_of(b"RIFF\x80\x00\x00\x02abcdefgh", 3), None);
        let mut broken = head(4_096, 1_000);
        broken[4] = 0x00;
        broken.extend([0xff, 0, 0, 0]);
        broken.extend(noise(50, 1));
        assert_eq!(start_of(&broken, 5), None);
    }

    #[test]
    fn headers_of_every_shape_are_read() {
        let shape = FlacShape { block: 4_096, total: 1 };
        let cases = [
            (false, 0, 4_096, (0, 4_096)),
            (false, 0x7f, 4_096, (0x7f * 4_096, 4_096)),
            (false, 0x80, 192, (0x80 * 4_096, 192)),
            (false, 0x7ff, 256, (0x7ff * 4_096, 256)),
            (false, 0x800, 1, (0x800 * 4_096, 1)),
            (false, 0xffff, 314, (0xffff * 4_096, 314)),
            (false, 3_000_000, 65_536, (3_000_000 * 4_096, 65_536)),
            (true, 0, 4_096, (0, 4_096)),
            (true, 14_913_536, 3_440, (14_913_536, 3_440)),
            (true, (1 << 36) - 1, 1, ((1 << 36) - 1, 1)),
        ];
        for (by_sample, number, samples, want) in cases {
            let mut bytes = header(by_sample, number, samples);
            bytes.resize(HEADER_MAX, 0);
            assert_eq!(flac_block(&bytes, &shape), Some(want), "number {number}, {samples} samples");
        }
    }

    #[test]
    fn bytes_that_are_not_a_header_are_not_read_as_one() {
        let shape = FlacShape { block: 4_096, total: 1 };
        let mut good = header(false, 5, 314);
        good.resize(HEADER_MAX, 0);
        assert!(flac_block(&good, &shape).is_some());
        // Any one bit of the header flipped: its own check must catch it.
        let len = header(false, 5, 314).len();
        for bit in 0..len * 8 {
            let mut bad = good.clone();
            bad[bit / 8] ^= 1 << (bit % 8);
            assert_eq!(flac_block(&bad, &shape), None, "bit {bit} flipped");
        }
        assert_eq!(flac_block(&good[..HEADER_MAX - 1], &shape), None, "too short to be sure");
        assert_eq!(flac_block(&[0xff; HEADER_MAX], &shape), None);
        assert_eq!(flac_block(&[0; HEADER_MAX], &shape), None);
    }

    #[test]
    fn what_follows_the_last_block_is_found() {
        for by_sample in [false, true] {
            let mut file = head(4_096, 4_096 + 314);
            file.extend(block(by_sample, 0, 4_096, &noise(900, 1)));
            let last_number = if by_sample { 4_096 } else { 1 };
            file.extend(block(by_sample, last_number, 314, &noise(200, 2)));
            let end = file.len();
            assert_eq!(end_of_audio(&file, &file), Some(end), "nothing after it");
            for extra in [1usize, 2, 3, 129, 3_071] {
                let mut longer = file.clone();
                longer.extend(noise(extra, 3));
                assert_eq!(end_of_audio(&longer, &longer), Some(end), "{extra} bytes after it");
            }
        }
    }

    /// The check coming out right by chance inside the last block must not cut the block short.
    #[test]
    fn a_chance_match_inside_the_last_block_does_not_cut_it() {
        let mut file = head(4_096, 4_096 + 314);
        file.extend(block(false, 0, 4_096, &noise(900, 1)));
        // A last block whose first part, taken alone, passes the check too.
        let mut last = block(false, 1, 314, &noise(60, 4));
        let early = file.len() + last.len();
        last.extend(noise(140, 5));
        last.extend(crc16_of(&last).to_be_bytes());
        file.extend(&last);
        let end = file.len();
        assert!(early < end);
        assert_eq!(end_of_audio(&file, &file), Some(end));
        let mut longer = file.clone();
        longer.extend(noise(500, 6));
        assert_eq!(end_of_audio(&longer, &longer), Some(end));
    }

    /// One file in the library has a damaged copy of a block, then the good block. A damaged copy of the last
    /// block must not be taken for the last block, even when the check comes out right somewhere inside it.
    #[test]
    fn a_damaged_copy_before_the_last_block_is_not_taken_for_it() {
        let mut file = head(4_096, 4_096 + 314);
        file.extend(block(false, 0, 4_096, &noise(900, 1)));
        // The copy: its first part passes the check, the whole of it does not.
        let mut copy = block(false, 1, 314, &noise(60, 4));
        copy.extend(noise(140, 5));
        copy.extend([0x12, 0x34]);
        file.extend(&copy);
        file.extend(block(false, 1, 314, &noise(200, 2)));
        let end = file.len();
        assert_eq!(end_of_audio(&file, &file), Some(end), "nothing is cut: the decoder skips the copy by itself");
        let mut longer = file.clone();
        longer.extend(noise(500, 6));
        assert_eq!(end_of_audio(&longer, &longer), Some(end));
    }

    /// When the last place that reads like the last block is cut off, an earlier whole one is the end.
    #[test]
    fn a_whole_last_block_before_a_cut_off_copy_is_the_end() {
        let mut file = head(4_096, 4_096 + 314);
        file.extend(block(false, 0, 4_096, &noise(900, 1)));
        let last = block(false, 1, 314, &noise(200, 2));
        file.extend(&last);
        let end = file.len();
        file.extend(noise(77, 7));
        file.extend(&last[..last.len() - 40]);
        assert_eq!(end_of_audio(&file, &file), Some(end));
    }

    #[test]
    fn a_last_block_that_is_cut_off_or_missing_gives_no_answer() {
        let mut file = head(4_096, 4_096 + 314);
        file.extend(block(false, 0, 4_096, &noise(900, 1)));
        assert_eq!(end_of_audio(&file, &file), None, "the last block is missing");
        let last = block(false, 1, 314, &noise(200, 2));
        file.extend(&last[..last.len() - 40]);
        assert_eq!(end_of_audio(&file, &file), None, "the last block is cut off");
        // And a block that only looks like the last one, in a file that says it is longer.
        let mut other = head(4_096, 99_999);
        other.extend(block(false, 0, 4_096, &noise(900, 1)));
        other.extend(&last);
        assert_eq!(end_of_audio(&other, &other), None);
    }

    #[test]
    fn a_file_that_does_not_say_its_length_falls_back_to_the_tag() {
        let mut file = head(4_096, 0);
        file.extend(block(false, 0, 4_096, &noise(900, 1)));
        assert_eq!(end_of_audio(&file, &file), None);
        let end = file.len();
        file.extend(b"TAG");
        file.resize(end + TAG_LEN + 1, 0);
        assert_eq!(end_of_audio(&file, &file), Some(end));
    }

    #[test]
    fn a_tag_is_found_only_at_the_very_end() {
        for audio in [0usize, 1, 5_000] {
            for stray in 0..=4 {
                let mut file = vec![7u8; audio];
                file.extend(b"TAG");
                file.resize(audio + TAG_LEN + stray, 0);
                let want = (stray <= STRAY).then_some(audio);
                assert_eq!(end_of_audio(&[], &file), want, "{audio} bytes, a tag, {stray} stray bytes");
            }
        }
        assert_eq!(end_of_audio(&[], b"TAG"), None);
        assert_eq!(end_of_audio(&[], &[]), None);
    }
}
