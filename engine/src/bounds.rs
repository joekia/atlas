//! Where a file's audio starts and ends, and how long each block of it really is.
//!
//! Symphonia's FLAC reader never works out where a block of audio ends. It takes everything up to the next block
//! header it accepts, or up to the end of the file, for one block, and judges that by the check in its last two
//! bytes. Four things follow. It names none of them: the most it gives is an "unexpected end of file" at the
//! end of a file that says how long it is.
//!
//! - Whatever sits after the last block (leftover bytes, a tag) is taken for part of it. The block then fails
//!   its check and is dropped, and the song ends up to a tenth of a second early. On Dec 11, 158 of the 4,521
//!   FLAC files under Joey's library folder were like that (153 in the library, 5 in Doctor's trash): 94 with up
//!   to 6 KB of leftover bytes, and 64 with an ID3v1 tag plus one stray byte. Their audio is whole.
//! - Anything in the middle of a file that it can't read as a block is skipped. One library file has 61 KB of
//!   that.
//! - Bytes that leave the check as it was (zero bytes, a whole copy of an earlier block) ride along on the block
//!   before them, and are ignored.
//! - A damaged block with other bytes after it passes when the last two of those happen to fit as the check of
//!   all before them: one time in 65,536. The decoder then decodes the damaged block and says nothing.
//!
//! So a block is read here the way a decoder reads it, far enough to know where it ends, and it counts as whole
//! only when its check is right at exactly that byte. With that:
//!
//! - `end_of_audio` finds the end of the last block, and `source` hands the decoder nothing past it.
//! - `whole_block` gives a block's true length. `decode` adds those up, and `source::Bytes::outside_blocks` then
//!   tells how many bytes of the file are in no block. What the reader hands over that is no whole block at all,
//!   `decode` counts as damage and does not decode.
//! - `StartOfAudio` finds where the first block starts, so there is a place to count from.
//!
//! Nothing is ever cut on a guess. A block that can't be read to its end, or whose check is wrong there, is
//! never taken for whole. Then nothing is cut and nothing is counted apart: the reader gets every byte, as it
//! would without this module.
//!
//! All of it leans on one thing: that a sound block is always read here to its true end. That was checked on
//! every block of the 4,521 files above and of 978 more made with the reference encoder (Dec 11). The check
//! itself is 16 bits, so a damaged block still passes for whole one time in 65,536, as it does in any FLAC
//! decoder. Only the file's own checksum of its samples catches that.

/// How much of a FLAC file, from its marker on, says what the audio is: the marker and the first block's fixed part.
pub const HEAD_LEN: usize = 42;
/// How long an ID3v1 tag is. It starts with the letters TAG.
const TAG_LEN: usize = 128;
/// How many stray bytes may follow an ID3v1 tag.
const STRAY: usize = 2;
/// The longest a FLAC block's header can be.
const HEADER_MAX: usize = 16;
/// How long the header of an ID3v2 tag is. The tag itself can be any length.
const ID3V2_HEADER: usize = 10;

/// Finds where a FLAC file's audio starts, from the file's bytes as they go by.
///
/// A FLAC file opens with the letters `fLaC`, then a chain of blocks about the music: its shape, its tags, a
/// picture. Each block says how long it is, and the last one says it is the last. The audio starts after it.
/// Some programs put an ID3v2 tag in front of all that. It says how long it is too, and is stepped over.
#[derive(Debug, Default)]
pub struct StartOfAudio {
    /// How many bytes have gone by in all.
    seen: u64,
    /// Where the next bytes that matter start: the marker, a tag in front of it, or the opening of a block.
    want: u64,
    /// Those of them that have gone by.
    have: Vec<u8>,
    /// Where the letters `fLaC` are, once they have gone by.
    marker: Option<u64>,
    /// The file from its marker on, up to `HEAD_LEN` bytes.
    head: Vec<u8>,
    /// The answer, once known.
    found: Option<u64>,
    /// True when there is no answer to find: the file is not FLAC, or its chain of blocks is broken.
    gave_up: bool,
}

impl StartOfAudio {
    /// Takes the next bytes of the file. Call it with every byte, in order.
    pub fn feed(&mut self, bytes: &[u8]) {
        let from = self.seen;
        self.seen += bytes.len() as u64;
        let (mut rest, mut at) = (bytes, from);
        while self.found.is_none() && !self.gave_up && !rest.is_empty() {
            let next = self.want + self.have.len() as u64;
            let skip = usize::try_from(next - at).unwrap_or(usize::MAX).min(rest.len());
            rest = &rest[skip..];
            at += skip as u64;
            // Four bytes say what is here. A tag in front of the file needs ten to say how long it is.
            let need = if self.marker.is_none() && self.have.starts_with(b"ID3") { ID3V2_HEADER } else { 4 };
            let take = (need - self.have.len()).min(rest.len());
            self.have.extend_from_slice(&rest[..take]);
            rest = &rest[take..];
            at += take as u64;
            if self.have.len() < need || (need == 4 && self.marker.is_none() && self.have.starts_with(b"ID3")) {
                continue;
            }
            if self.marker.is_some() {
                let (last, kind) = (self.have[0] & 0x80 != 0, self.have[0] & 0x7f);
                let len = u64::from(u32::from_be_bytes([0, self.have[1], self.have[2], self.have[3]]));
                let after = self.want + 4 + len;
                // Kind 127 is not allowed, so that a block's opening can't be taken for the start of audio.
                self.gave_up = kind == 127;
                if last && !self.gave_up {
                    self.found = Some(after);
                }
                self.want = after;
            } else if self.have == b"fLaC" {
                self.marker = Some(self.want);
                self.head = self.have.clone();
                self.want += 4;
            } else if need == ID3V2_HEADER && self.have[6..].iter().all(|byte| byte & 0x80 == 0) {
                // The tag's length is written seven bits to a byte. A tag may also end with a copy of its header.
                let len = self.have[6..].iter().fold(0u64, |len, byte| (len << 7) | u64::from(*byte));
                let footer = if self.have[5] & 0x10 != 0 { ID3V2_HEADER as u64 } else { 0 };
                self.want += ID3V2_HEADER as u64 + len + footer;
            } else {
                self.gave_up = true;
            }
            self.have.clear();
        }
        // Keep the file's first bytes from the marker on: they say what the audio is.
        if let Some(marker) = self.marker {
            let next = marker + self.head.len() as u64;
            if self.head.len() < HEAD_LEN && next >= from && next < self.seen {
                let start = (next - from) as usize;
                let take = (HEAD_LEN - self.head.len()).min(bytes.len() - start);
                self.head.extend_from_slice(&bytes[start..start + take]);
            }
        }
    }

    /// Where the audio starts, counted in bytes from the start of the file. None until it is known.
    pub fn found(&self) -> Option<u64> {
        self.found
    }

    /// What the file says about its audio. None until those bytes have gone by, and for a file that isn't FLAC.
    pub fn shape(&self) -> Option<FlacShape> {
        FlacShape::read(&self.head)
    }
}

/// What a FLAC file's first block says about its audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlacShape {
    /// Samples per block, for files whose blocks are all one size (nearly all are).
    block: u64,
    /// Samples in the whole file, per channel. Zero when the file doesn't say.
    total: u64,
    /// Bits per sample.
    bits: u32,
}

impl FlacShape {
    /// Reads it from a FLAC file's first `HEAD_LEN` bytes, marker included. None when that is not what they are.
    fn read(head: &[u8]) -> Option<FlacShape> {
        if head.len() < HEAD_LEN || &head[..4] != b"fLaC" || head[4] & 0x7f != 0 {
            return None;
        }
        let block = u64::from(u16::from_be_bytes([head[10], head[11]]));
        let bits = u32::from((head[20] & 1) << 4 | head[21] >> 4) + 1;
        let total = (u64::from(head[21] & 0x0f) << 32) | u64::from(u32::from_be_bytes([head[22], head[23], head[24], head[25]]));
        (block > 0).then_some(FlacShape { block, total, bits })
    }
}

/// Where the audio ends inside `tail`, the last part of a FLAC file of this shape. `tail` must start at or after
/// the start of the audio.
///
/// None when it can't be told. For a file with nothing after its audio the answer is the length of `tail`.
pub fn end_of_audio(shape: &FlacShape, tail: &[u8]) -> Option<usize> {
    if shape.total == 0 {
        return end_before_a_tag(shape, tail);
    }
    // The last block is the one that ends on the song's last sample. The first whole one found is it: a block
    // that is whole and ends the song has nothing after it that belongs to the song.
    let ends_the_song = |at: usize| {
        let header = block_header(&tail[at..])?;
        (first_sample(&header, shape)? + header.samples == shape.total).then(|| whole_block(&tail[at..], shape.bits))?
    };
    let mut end = (0..tail.len()).filter(|at| tail[*at] == 0xff).find_map(|at| Some(at + ends_the_song(at)?))?;
    // Unless the file holds more than it says: then whole blocks carry straight on, and they are kept.
    let mut song = shape.total;
    while let Some(header) = block_header(&tail[end..]).filter(|header| first_sample(header, shape) == Some(song)) {
        let Some(len) = whole_block(&tail[end..], shape.bits) else { break };
        song += header.samples;
        end += len;
    }
    Some(end)
}

/// The place in the song of a block's first sample.
fn first_sample(header: &BlockHeader, shape: &FlacShape) -> Option<u64> {
    if header.by_sample { Some(header.number) } else { header.number.checked_mul(shape.block) }
}

/// For a file that doesn't say how long it is: where an ID3v1 tag starts, when `tail` ends with one (and at
/// most two stray bytes), and a whole block ends exactly where the tag starts.
///
/// Without a count there is no telling which block is the last, so nothing else is looked for. The letters TAG
/// alone are not enough: three bytes of audio can spell them.
fn end_before_a_tag(shape: &FlacShape, tail: &[u8]) -> Option<usize> {
    let tag = (0..=STRAY).filter_map(|stray| tail.len().checked_sub(TAG_LEN + stray)).find(|&at| tail[at..].starts_with(b"TAG"))?;
    (0..tag).any(|at| tail[at] == 0xff && whole_block(&tail[at..tag], shape.bits) == Some(tag - at)).then_some(tag)
}

/// What the header of a FLAC block ("frame", in FLAC's own words) says.
#[derive(Debug, PartialEq, Eq)]
struct BlockHeader {
    /// True when `number` is the place of the block's first sample in the song. Otherwise it is the block's
    /// place in the row of blocks.
    by_sample: bool,
    number: u64,
    /// Samples in the block, per channel.
    samples: u64,
    /// How the channels are stored: 0 to 7 is that many channels plus one, each by itself. 8, 9 and 10 are two
    /// channels with one of them stored as the difference between the two.
    channels: u8,
    /// Bits per sample, when the header says. When it doesn't, the file's first block does.
    bits: Option<u32>,
    /// How many bytes long the header is, its own check included.
    len: usize,
}

/// Reads the header at the start of `at`. None when no whole header is there.
fn block_header(at: &[u8]) -> Option<BlockHeader> {
    // A last block of silence can be shorter than the longest header, so read what is there.
    let mut bytes = [0u8; HEADER_MAX];
    let have = at.len().min(HEADER_MAX);
    bytes[..have].copy_from_slice(&at[..have]);
    // It opens with thirteen 1 bits and two 0 bits.
    if bytes[0] != 0xff || bytes[1] & 0xfe != 0xf8 {
        return None;
    }
    let by_sample = bytes[1] & 1 == 1;
    let (size_code, rate_code) = (bytes[2] >> 4, bytes[2] & 0x0f);
    let channels = bytes[3] >> 4;
    if size_code == 0 || rate_code == 15 || channels > 10 || bytes[3] & 1 != 0 {
        return None;
    }
    let bits = match (bytes[3] >> 1) & 7 {
        0 => None,
        1 => Some(8),
        2 => Some(12),
        4 => Some(16),
        5 => Some(20),
        6 => Some(24),
        7 => Some(32),
        _ => return None,
    };
    // The block's number, written the way UTF-8 writes a character: the first byte says how many bytes follow.
    let first = bytes[4];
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
        if bytes[next] & 0xc0 != 0x80 {
            return None;
        }
        number = (number << 6) | u64::from(bytes[next] & 0x3f);
        next += 1;
    }
    let samples = match size_code {
        1 => 192,
        2..=5 => 576 << (size_code - 2),
        6 => {
            next += 1;
            u64::from(bytes[next - 1]) + 1
        }
        7 => {
            next += 2;
            u64::from(u16::from_be_bytes([bytes[next - 2], bytes[next - 1]])) + 1
        }
        _ => 256 << (size_code - 8),
    };
    next += match rate_code {
        12 => 1,
        13 | 14 => 2,
        _ => 0,
    };
    // The header ends with a check of its own bytes (CRC-8). All of it must really be there. A block can't hold
    // more than 65,535 samples: the file's first block has no way to say so.
    if next >= have || samples > 65_535 || crc8(&bytes[..next]) != bytes[next] {
        return None;
    }
    Some(BlockHeader { by_sample, number, samples, channels, bits, len: next + 1 })
}

/// How many bytes long the block at the start of `bytes` is, when it is whole. None when it is not: it is cut
/// off, or damaged, or not a block at all. `stream_bits` is the file's bits per sample.
///
/// A block is a header, then each channel's samples packed in one of four ways, then a check of everything
/// before it (CRC-16). This reads the packing far enough to know where the samples end, and wants the check to
/// be right at exactly that place. Bytes after the block make no difference.
pub fn whole_block(bytes: &[u8], stream_bits: u32) -> Option<usize> {
    let header = block_header(bytes)?;
    let frame_bits = header.bits.unwrap_or(stream_bits);
    // When one of two channels is stored as their difference, that one needs a bit more.
    let (count, difference) = match header.channels {
        8 | 10 => (2, Some(1)),
        9 => (2, Some(0)),
        each => (each + 1, None),
    };
    let mut bits = Bits { bytes: &bytes[header.len..], at: 0 };
    for channel in 0..count {
        channel_samples(&mut bits, frame_bits + u32::from(difference == Some(channel)), header.samples)?;
    }
    // The samples end part way through a byte as often as not. The rest of that byte is zeros, and the check
    // starts at the next whole one.
    if bits.take((8 - (bits.at % 8) as u32) % 8)? != 0 {
        return None;
    }
    let check_at = header.len + usize::try_from(bits.at / 8).ok()?;
    let stored = bytes.get(check_at..check_at + 2)?;
    (crc16(&bytes[..check_at]) == u16::from_be_bytes([stored[0], stored[1]])).then_some(check_at + 2)
}

/// Steps over one channel's samples in a block ("subframe", in FLAC's words). None when they can't be read.
fn channel_samples(bits: &mut Bits, frame_bits: u32, samples: u64) -> Option<()> {
    if bits.take(1)? != 0 {
        return None;
    }
    let kind = bits.take(6)?;
    // Low bits that are zero in every sample of the block are left out, and the block says how many.
    let left_out = if bits.take(1)? == 1 { bits.zeros()? + 1 } else { 0 };
    let width = u64::from(frame_bits.checked_sub(left_out)?);
    let (order, with_weights) = match kind {
        // One sample, the same all through the block.
        0 => return bits.skip(width),
        // Every sample as it is.
        1 => return bits.skip(width * samples),
        // The first few samples as they are, then for each of the rest only how far off a guess was. The guess
        // is made from the samples before it, by a fixed rule (8 to 12) or with weights the block carries.
        8..=12 => (u64::from(kind - 8), false),
        32..=63 => (u64::from(kind - 31), true),
        _ => return None,
    };
    if order > samples {
        return None;
    }
    bits.skip(order * width)?;
    if with_weights {
        let precision = bits.take(4)? + 1;
        let shift = bits.take(5)?;
        // A precision of 16 is not allowed, and neither is a shift below zero (16 and up, as it is written).
        if precision > 15 || shift > 15 {
            return None;
        }
        bits.skip(order * u64::from(precision))?;
    }
    how_far_off(bits, samples, order)
}

/// Steps over the "how far off" numbers of one channel ("residual"). They come in equal parts, each part with
/// its own way of writing small numbers short (Rice coding).
fn how_far_off(bits: &mut Bits, samples: u64, order: u64) -> Option<()> {
    let parameter_bits = match bits.take(2)? {
        0 => 4,
        1 => 5,
        _ => return None,
    };
    let parts = bits.take(4)?;
    let each = samples >> parts;
    if order > each || each << parts != samples {
        return None;
    }
    for part in 0..1u64 << parts {
        // The first part is short by the samples that were written as they are.
        let count = if part == 0 { each - order } else { each };
        let parameter = bits.take(parameter_bits)?;
        if parameter == (1 << parameter_bits) - 1 {
            // All ones: this part's numbers are written plainly, each in this many bits.
            let plain = bits.take(5)?;
            bits.skip(u64::from(plain) * count)?;
        } else {
            for _ in 0..count {
                bits.zeros()?;
                bits.skip(u64::from(parameter))?;
            }
        }
    }
    Some(())
}

/// Reads bits from first to last. Every read says None when the bytes run out.
struct Bits<'a> {
    bytes: &'a [u8],
    /// How many bits have been read.
    at: u64,
}

impl Bits<'_> {
    /// The next `count` bits as a number. `count` is at most 32.
    fn take(&mut self, count: u32) -> Option<u32> {
        let (mut value, mut left) = (0u64, count);
        while left > 0 {
            let byte = *self.bytes.get(usize::try_from(self.at / 8).ok()?)?;
            let used = (self.at % 8) as u32;
            let now = (8 - used).min(left);
            value = (value << now) | u64::from((byte << used) >> (8 - now));
            self.at += u64::from(now);
            left -= now;
        }
        Some(value as u32)
    }

    /// Steps over `count` bits.
    fn skip(&mut self, count: u64) -> Option<()> {
        let to = self.at.checked_add(count)?;
        (to <= self.bytes.len() as u64 * 8).then(|| self.at = to)
    }

    /// Steps over a run of 0 bits and the 1 bit that ends it, and says how many zeros there were.
    fn zeros(&mut self) -> Option<u32> {
        let mut count = 0;
        loop {
            let byte = *self.bytes.get(usize::try_from(self.at / 8).ok()?)?;
            let used = (self.at % 8) as u32;
            let rest = byte << used;
            if rest == 0 {
                count += 8 - used;
                self.at += u64::from(8 - used);
            } else {
                self.at += u64::from(rest.leading_zeros()) + 1;
                return Some(count + rest.leading_zeros());
            }
        }
    }
}

/// FLAC's 8-bit check of a block's header: polynomial x^8 + x^2 + x + 1.
fn crc8(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |mut check, byte| {
        check ^= byte;
        for _ in 0..8 {
            check = if check & 0x80 != 0 { (check << 1) ^ 0x07 } else { check << 1 };
        }
        check
    })
}

/// FLAC's 16-bit check of a whole block: polynomial x^16 + x^15 + x^2 + 1.
fn crc16(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0, |check, byte| (check << 8) ^ CRC16_STEPS[usize::from((check >> 8) as u8 ^ byte)])
}

/// What each possible byte does to the 16-bit check, worked out once. Every byte of audio goes through it.
const CRC16_STEPS: [u16; 256] = {
    let mut steps = [0u16; 256];
    let mut byte = 0;
    while byte < 256 {
        let mut check = (byte as u16) << 8;
        let mut bit = 0;
        while bit < 8 {
            check = if check & 0x8000 != 0 { (check << 1) ^ 0x8005 } else { check << 1 };
            bit += 1;
        }
        steps[byte] = check;
        byte += 1;
    }
    steps
};

#[cfg(test)]
mod tests {
    use super::*;

    /// The test files: (the file, samples per channel, bits per sample).
    const TONES: [(&[u8], u64, u32); 4] = [
        (include_bytes!("../tests/fixtures/tone-16-44.flac"), 4_410, 16),
        (include_bytes!("../tests/fixtures/tone-24-96.flac"), 9_600, 24),
        (include_bytes!("../tests/fixtures/tone-24-48-mono.flac"), 4_800, 24),
        (include_bytes!("../tests/fixtures/tone-32-48.flac"), 4_800, 32),
    ];

    /// Bytes that look like nothing in particular, the same every run.
    fn noise(len: usize, seed: u32) -> Vec<u8> {
        let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(12_345);
        (0..len)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state >> 24) as u8
            })
            .collect()
    }

    /// The start of a FLAC file that says: 16-bit stereo, blocks of `block` samples, `total` samples in all.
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

    /// A block header for 16-bit stereo. `number` is the block's number, or its first sample when `by_sample`.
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
        header.push(crc8(&header));
        header
    }

    /// A whole block of 16-bit stereo that any FLAC decoder would take: a header, each channel's samples
    /// written as they are, and the check. The samples are noise.
    fn block(by_sample: bool, number: u64, samples: u64, seed: u32) -> Vec<u8> {
        let mut block = header(by_sample, number, samples);
        for channel in 0..2 {
            block.push(0x02); // "every sample as it is"
            block.extend(noise(samples as usize * 2, seed * 2 + channel));
        }
        block.extend(crc16(&block).to_be_bytes());
        block
    }

    /// A whole block of 16-bit stereo silence. It is 14 bytes or so: shorter than the longest header.
    fn silent_block(number: u64, samples: u64) -> Vec<u8> {
        let mut block = header(false, number, samples);
        block.extend([0x00, 0, 0, 0x00, 0, 0]); // "one sample, the same all through", twice
        block.extend(crc16(&block).to_be_bytes());
        block
    }

    /// Feeds a file to a `StartOfAudio` in pieces of `piece` bytes.
    fn fed(file: &[u8], piece: usize) -> StartOfAudio {
        let mut start = StartOfAudio::default();
        for bytes in file.chunks(piece) {
            start.feed(bytes);
        }
        start
    }

    fn start_of(file: &[u8], piece: usize) -> Option<u64> {
        fed(file, piece).found()
    }

    /// Where the audio ends in a whole file, looking at all of its audio.
    fn end_in(file: &[u8]) -> Option<usize> {
        let start = fed(file, 4_096);
        let (shape, audio) = (start.shape().expect("a FLAC file"), start.found().expect("its audio") as usize);
        end_of_audio(&shape, &file[audio..]).map(|end| audio + end)
    }

    /// Where the last block of a real file starts.
    fn last_block_of(flac: &[u8], bits: u32) -> usize {
        let mut at = start_of(flac, 4_096).unwrap() as usize;
        loop {
            let len = whole_block(&flac[at..], bits).unwrap();
            if at + len == flac.len() {
                return at;
            }
            at += len;
        }
    }

    #[test]
    fn the_checks_match_their_published_values() {
        // The standard test word for check sums. These are CRC-8 and CRC-16/UMTS in the catalogues.
        assert_eq!(crc8(b"123456789"), 0xf4);
        assert_eq!(crc16(b"123456789"), 0xfee8);
    }

    #[test]
    fn bits_are_read_from_the_first_to_the_last() {
        let mut bits = Bits { bytes: &[0b1010_0000, 0b0001_0110, 0xff, 0x00, 0x80], at: 0 };
        assert_eq!(bits.take(1), Some(1));
        assert_eq!(bits.take(3), Some(0b010));
        assert_eq!(bits.zeros(), Some(7), "a run that goes on into the next byte");
        assert_eq!(bits.take(4), Some(0b0110));
        assert_eq!(bits.take(12), Some(0xff0));
        assert_eq!(bits.zeros(), Some(4));
        assert_eq!(bits.at, 33);
        assert_eq!(bits.skip(7), Some(()));
        assert_eq!((bits.take(1), bits.zeros(), bits.skip(1)), (None, None, None), "nothing is left");
        assert_eq!(bits.skip(0), Some(()));
        let mut bits = Bits { bytes: &[0x12, 0x34, 0x56, 0x78, 0x9a], at: 4 };
        assert_eq!(bits.take(32), Some(0x2345_6789));
        assert_eq!(Bits { bytes: &[0, 0, 0], at: 3 }.zeros(), None, "a run of zeros that never ends");
    }

    /// The real thing: every block of every test file, as the reference encoder wrote it. Going from block to
    /// block by the lengths found must use every sample and land on the last byte of the file.
    #[test]
    fn every_block_of_a_real_file_is_read_to_its_exact_end() {
        for (flac, total, bits) in TONES {
            let start = fed(flac, 4_096);
            let shape = start.shape().unwrap();
            assert_eq!((shape.block, shape.total, shape.bits), (4_096, total, bits));
            let (mut at, mut samples, mut blocks) = (start.found().unwrap() as usize, 0, 0);
            while at < flac.len() {
                let header = block_header(&flac[at..]).expect("a block header");
                assert_eq!(first_sample(&header, &shape), Some(samples));
                let len = whole_block(&flac[at..], bits).expect("a whole block");
                assert_eq!(whole_block(&flac[at..at + len], bits), Some(len), "the same with nothing after it");
                assert_eq!(whole_block(&flac[at..at + len - 1], bits), None, "one byte short is not whole");
                samples += header.samples;
                at += len;
                blocks += 1;
            }
            assert_eq!((at, samples), (flac.len(), total));
            assert!(blocks >= 2);
        }
    }

    #[test]
    fn a_block_with_any_one_bit_wrong_is_not_whole() {
        let (flac, _, bits) = TONES[0];
        let last = &flac[last_block_of(flac, bits)..];
        assert_eq!(whole_block(last, bits), Some(last.len()));
        for bit in 0..last.len() * 8 {
            let mut bad = last.to_vec();
            bad[bit / 8] ^= 0x80 >> (bit % 8);
            // With bytes after it, so that a block read as longer than it is has somewhere to go.
            bad.extend(noise(400, bit as u32));
            assert_eq!(whole_block(&bad, bits), None, "bit {bit} flipped");
        }
    }

    #[test]
    fn a_clean_file_ends_at_its_end() {
        for (flac, _, bits) in TONES {
            assert_eq!(end_in(flac), Some(flac.len()));
            // The same when only the last part of the file is in view.
            let shape = fed(flac, 4_096).shape().unwrap();
            let from = flac.len() - 6_000;
            assert_eq!(end_of_audio(&shape, &flac[from..]), Some(6_000));
            // And nothing is found when the last block is not in view at all.
            let last = last_block_of(flac, bits);
            assert_eq!(end_of_audio(&shape, &flac[last + 1..]), None);
        }
    }

    #[test]
    fn what_follows_the_last_block_is_cut_at_the_exact_byte() {
        let mut tag = b"TAGTest Tone".to_vec();
        tag.resize(TAG_LEN + 1, 0);
        for (flac, ..) in TONES {
            let own_tail = flac[flac.len() - 5_000..].to_vec();
            let extras =
                [noise(1, 1), noise(2, 2), noise(3, 3), noise(129, 4), noise(3_071, 5), noise(70_000, 6), vec![0], vec![0; 2], vec![0; 5_000], vec![0xff; 700], tag.clone(), own_tail];
            for extra in extras {
                let mut longer = flac.to_vec();
                longer.extend(&extra);
                assert_eq!(end_in(&longer), Some(flac.len()), "{} bytes after it, starting {:02x?}", extra.len(), &extra[..extra.len().min(4)]);
            }
        }
    }

    /// The fault a reviewer found in the first version, which looked for any place where the check came out
    /// right: a damaged last block with other bytes after it was cut to fit, and passed for whole. One place in
    /// 65,536 fits by chance, so a few thousand bytes after the block were enough to make it likely.
    ///
    /// Now only one place is tried, the block's own end. What is left is the 16-bit check's own limit: a damaged
    /// block passes it once in 65,536 times, here as in any FLAC decoder. (The first tag text tried in this test
    /// was such a case: on a block that lost 11 bytes, the letters that landed where its check belongs happened
    /// to be the right check.)
    #[test]
    fn a_damaged_last_block_is_never_cut_to_fit() {
        for (flac, _, bits) in TONES {
            let last = last_block_of(flac, bits);
            for seed in 0..400u32 {
                let mut file = flac.to_vec();
                let bit = (seed as usize * 7_919) % ((flac.len() - last - 8) * 8) + 8 * 8;
                file[last + bit / 8] ^= 0x80 >> (bit % 8);
                file.extend(noise(3_071, seed));
                assert_eq!(end_in(&file), None, "bit {bit} of the last block flipped, noise {seed}");
            }
            // And a last block that lost its last few bytes, with a tag after it.
            for lost in 1..=40 {
                let mut file = flac[..flac.len() - lost].to_vec();
                file.extend(b"TAGTest Tone");
                file.resize(flac.len() - lost + TAG_LEN, lost as u8);
                assert_eq!(end_in(&file), None, "{lost} bytes lost from the last block");
            }
        }
    }

    /// The other fault from that review: the start of a second copy of the last block, after the real one.
    #[test]
    fn a_cut_off_copy_of_the_last_block_goes_with_the_rest() {
        for (flac, _, bits) in TONES {
            let last = &flac[last_block_of(flac, bits)..];
            for (kept, after) in [(last.len() - 2, 0), (last.len() - 2, 300), (last.len() / 2, 0), (20, 3_000), (last.len(), 0), (last.len(), 77)] {
                let mut file = flac.to_vec();
                file.extend(&last[..kept]);
                file.extend(noise(after, kept as u32));
                assert_eq!(end_in(&file), Some(flac.len()), "{kept} bytes of a second copy, then {after} more");
            }
        }
    }

    /// One file in the library has a damaged copy of a block, then the good block. A damaged copy of the last
    /// block must not be taken for the last block, and must not stop the real one from being found.
    #[test]
    fn a_damaged_copy_before_the_last_block_is_not_taken_for_it() {
        for (flac, _, bits) in TONES {
            let last = last_block_of(flac, bits);
            let mut copy = flac[last..].to_vec();
            let middle = copy.len() / 2;
            copy[middle] ^= 0x10;
            let mut file = flac[..last].to_vec();
            file.extend(&copy);
            file.extend(&flac[last..]);
            let end = file.len();
            assert_eq!(end_in(&file), Some(end), "nothing is cut: the decoder skips the copy by itself");
            file.extend(noise(500, 6));
            assert_eq!(end_in(&file), Some(end));
        }
    }

    /// A file can hold more audio than its first block says. Whole blocks that carry straight on are kept.
    #[test]
    fn whole_blocks_that_carry_on_past_the_count_are_kept() {
        for by_sample in [false, true] {
            let number = |block: u64| if by_sample { block * 4_096 } else { block };
            let mut file = head(4_096, 2 * 4_096);
            let audio = file.len();
            for i in 0..4 {
                file.extend(block(by_sample, number(i), 4_096, i as u32));
            }
            file.extend(block(by_sample, number(4), 314, 4));
            let end = file.len();
            let shape = FlacShape::read(&file).unwrap();
            assert_eq!(end_of_audio(&shape, &file[audio..]), Some(end - audio), "by sample: {by_sample}");
            // A block that does not carry on is not kept: this one repeats a number.
            file.extend(block(by_sample, number(3), 4_096, 9));
            file.extend(noise(40, 1));
            assert_eq!(end_of_audio(&shape, &file[audio..]), Some(end - audio), "by sample: {by_sample}");
        }
    }

    #[test]
    fn a_last_block_that_is_cut_off_or_missing_gives_no_answer() {
        let mut file = head(4_096, 4_096 + 314);
        let audio = file.len();
        let shape = FlacShape::read(&file).unwrap();
        file.extend(block(false, 0, 4_096, 1));
        assert_eq!(end_of_audio(&shape, &file[audio..]), None, "the last block is missing");
        let last = block(false, 1, 314, 2);
        file.extend(&last[..last.len() - 40]);
        assert_eq!(end_of_audio(&shape, &file[audio..]), None, "the last block is cut off");
        file.extend(&last[last.len() - 40..]);
        assert_eq!(end_of_audio(&shape, &file[audio..]), Some(file.len() - audio), "and whole again");
        // The same blocks in a file that says it is longer: its last block is not there.
        let longer = FlacShape::read(&head(4_096, 99_999)).unwrap();
        assert_eq!(end_of_audio(&longer, &file[audio..]), None);
    }

    /// A last block of silence is shorter than the longest header. It must still be found, with one stray byte
    /// after it or many.
    #[test]
    fn a_last_block_of_a_few_bytes_is_found() {
        let mut file = head(4_096, 4_096 + 192);
        let audio = file.len();
        let shape = FlacShape::read(&file).unwrap();
        file.extend(block(false, 0, 4_096, 1));
        let last = silent_block(1, 192);
        assert!(last.len() < HEADER_MAX, "{} bytes", last.len());
        assert_eq!(whole_block(&last, 16), Some(last.len()));
        file.extend(&last);
        let end = file.len() - audio;
        for extra in [0usize, 1, 2, 3, 500] {
            let mut longer = file.clone();
            longer.extend(vec![0xa5; extra]);
            assert_eq!(end_of_audio(&shape, &longer[audio..]), Some(end), "{extra} bytes after it");
        }
        assert_eq!(end_of_audio(&shape, &file[audio..file.len() - 1]), None, "one byte short");
    }

    /// With no count of samples, only a tag that sits right after a whole block is cut off.
    #[test]
    fn a_file_that_does_not_say_its_length_loses_only_a_tag_after_a_whole_block() {
        let mut file = head(4_096, 0);
        let audio = file.len();
        let shape = FlacShape::read(&file).unwrap();
        assert_eq!(shape.total, 0);
        file.extend(block(false, 0, 4_096, 1));
        file.extend(block(false, 1, 314, 2));
        let end = file.len() - audio;
        assert_eq!(end_of_audio(&shape, &file[audio..]), None, "no tag, nothing to cut");
        // A tag is 128 bytes. Up to 2 more may follow it: some programs add a line end.
        for stray in 0..=4 {
            let mut tagged = file.clone();
            tagged.extend(b"TAG");
            tagged.resize(file.len() + 128 + stray, 0);
            assert_eq!(end_of_audio(&shape, &tagged[audio..]), (stray <= 2).then_some(end), "a tag and {stray} stray bytes");
        }
        // One byte short of a tag is not a tag.
        let mut short = file.clone();
        short.extend(b"TAG");
        short.resize(file.len() + 127, 0);
        assert_eq!(end_of_audio(&shape, &short[audio..]), None);
        // The letters TAG inside the audio, just where a tag would start: no block ends there, so nothing is cut.
        let at = file.len() - TAG_LEN;
        file[at..at + 3].copy_from_slice(b"TAG");
        assert_eq!(end_of_audio(&shape, &file[audio..]), None);
        // And leftover bytes that are not a tag are left alone: there is no telling which block is the last.
        file.extend(noise(300, 3));
        assert_eq!(end_of_audio(&shape, &file[audio..]), None);
    }

    #[test]
    fn the_start_of_a_real_file_is_its_first_block_however_the_bytes_arrive() {
        for (flac, _, bits) in TONES {
            let first = (HEAD_LEN..flac.len()).find(|&at| whole_block(&flac[at..], bits).is_some()).unwrap();
            assert_eq!(block_header(&flac[first..]).map(|header| (header.number, header.samples)), Some((0, 4_096)));
            for piece in [1, 2, 3, 4, 5, 7, 64, 4_096, flac.len()] {
                assert_eq!(start_of(flac, piece), Some(first as u64), "in pieces of {piece}");
                assert_eq!(fed(flac, piece).shape(), FlacShape::read(flac), "in pieces of {piece}");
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

    /// An ID3v2 tag in front of a FLAC file, as some programs write it: one, two in a row, and one that ends
    /// with a copy of its own header. Each has the letters `fLaC` inside it, which must not be taken for the
    /// file's own.
    #[test]
    fn tags_in_front_of_the_file_are_stepped_over() {
        let tag = |body: usize, footer: bool| {
            let mut tag = b"ID3\x04\x00".to_vec();
            tag.push(if footer { 0x10 } else { 0 });
            tag.extend([(body >> 21) as u8 & 0x7f, (body >> 14) as u8 & 0x7f, (body >> 7) as u8 & 0x7f, body as u8 & 0x7f]);
            tag.extend(b"fLaC\x80\x00\x00\x00");
            tag.resize(ID3V2_HEADER + body + if footer { ID3V2_HEADER } else { 0 }, 0x55);
            tag
        };
        let (flac, ..) = TONES[0];
        let plain = start_of(flac, 4_096).unwrap();
        for front in [tag(300, false), tag(70_000, false), tag(300, true), [tag(300, false), tag(1_000, true)].concat()] {
            let file = [&front[..], flac].concat();
            for piece in [1, 3, 9, 10, 11, 4_096, file.len()] {
                let start = fed(&file, piece);
                assert_eq!(start.found(), Some(front.len() as u64 + plain), "a {}-byte front, in pieces of {piece}", front.len());
                assert_eq!(start.shape(), FlacShape::read(flac), "a {}-byte front, in pieces of {piece}", front.len());
            }
        }
    }

    #[test]
    fn no_start_is_claimed_for_what_is_not_flac_or_is_broken() {
        assert_eq!(start_of(b"RIFF\x24\x00\x00\x00WAVEfmt ", 3), None);
        assert_eq!(start_of(b"", 1), None);
        assert_eq!(start_of(b"fLa", 1), None);
        assert_eq!(fed(b"RIFF\x24\x00\x00\x00WAVEfmt and so on, for more than forty bytes in all", 5).shape(), None);
        // Not FLAC, though what follows the first four bytes reads like the last block of a chain.
        assert_eq!(start_of(b"RIFF\x80\x00\x00\x02abcdefgh", 3), None);
        let (flac, ..) = TONES[0];
        // Something in front that is not a tag, and a tag whose length is not written the way a tag's is.
        assert_eq!(start_of(&[&b"    "[..], flac].concat(), 7), None);
        assert_eq!(start_of(&[&b"ID3\x04\x00\x00\x00\x00\x00\x80"[..], flac].concat(), 7), None);
        // A tag that says it is longer than it is: the marker is not where it should be.
        assert_eq!(start_of(&[&b"ID3\x04\x00\x00\x00\x00\x00\x05abc"[..], flac].concat(), 7), None);
        let mut broken = head(4_096, 1_000);
        broken[4] = 0x00;
        broken.extend([0xff, 0, 0, 0]);
        broken.extend(noise(50, 1));
        assert_eq!(start_of(&broken, 5), None);
    }

    #[test]
    fn a_shape_is_read_only_from_a_first_block_that_gives_one() {
        let shape = FlacShape::read(&head(4_608, 60_123_456_789)).unwrap();
        assert_eq!((shape.block, shape.total, shape.bits), (4_608, 60_123_456_789, 16));
        assert_eq!(FlacShape::read(&head(4_096, 0)).map(|shape| shape.total), Some(0), "no count is still a shape");
        assert_eq!(FlacShape::read(&head(0, 1_000)), None, "blocks of no samples");
        assert_eq!(FlacShape::read(&head(4_096, 1_000)[..HEAD_LEN - 1]), None);
        let mut other_first = head(4_096, 1_000);
        other_first[4] = 0x84;
        assert_eq!(FlacShape::read(&other_first), None, "the first block is not the one about the audio");
    }

    #[test]
    fn headers_of_every_shape_are_read() {
        let shape = FlacShape { block: 4_096, total: 1, bits: 16 };
        let cases = [
            (false, 0, 4_096, 0),
            (false, 0x7f, 4_096, 0x7f * 4_096),
            (false, 0x80, 192, 0x80 * 4_096),
            (false, 0x7ff, 256, 0x7ff * 4_096),
            (false, 0x800, 1, 0x800 * 4_096),
            (false, 0xffff, 314, 0xffff * 4_096),
            (false, 3_000_000, 65_535, 3_000_000 * 4_096),
            (true, 0, 4_096, 0),
            (true, 14_913_536, 3_440, 14_913_536),
            (true, (1 << 36) - 1, 1, (1 << 36) - 1),
        ];
        for (by_sample, number, samples, first) in cases {
            let bytes = header(by_sample, number, samples);
            let read = block_header(&bytes).unwrap_or_else(|| panic!("number {number}, {samples} samples"));
            assert_eq!((read.by_sample, read.number, read.samples, read.len), (by_sample, number, samples, bytes.len()));
            assert_eq!((read.channels, read.bits), (1, Some(16)));
            assert_eq!(first_sample(&read, &shape), Some(first));
            // The same with bytes after it, and never with its last byte missing.
            assert_eq!(block_header(&[&bytes[..], &[0xff; 20]].concat()), Some(read));
            assert_eq!(block_header(&bytes[..bytes.len() - 1]), None);
        }
    }

    #[test]
    fn bytes_that_are_not_a_header_are_not_read_as_one() {
        let good = header(false, 5, 314);
        assert!(block_header(&good).is_some());
        // Any one bit of the header flipped: its own check must catch it.
        for bit in 0..good.len() * 8 {
            let mut bad = good.clone();
            bad[bit / 8] ^= 1 << (bit % 8);
            bad.extend([0; HEADER_MAX]);
            assert_eq!(block_header(&bad), None, "bit {bit} flipped");
        }
        assert_eq!(block_header(&[0xff; HEADER_MAX]), None);
        assert_eq!(block_header(&[0; HEADER_MAX]), None);
        assert_eq!(block_header(&[]), None);
        // Headers whose own check is right, and that say something no header may say.
        let with_check = |mut bytes: Vec<u8>| {
            bytes.push(crc8(&bytes));
            bytes
        };
        assert!(block_header(&with_check(vec![0xff, 0xf8, 0xc9, 0x18, 0x00])).is_some(), "this one is fine");
        for (what, bytes) in [
            ("a block of 65,536 samples", vec![0xff, 0xf8, 0x79, 0x18, 0x00, 0xff, 0xff]),
            ("a block size that means nothing", vec![0xff, 0xf8, 0x09, 0x18, 0x00]),
            ("a sample rate that means nothing", vec![0xff, 0xf8, 0xcf, 0x18, 0x00]),
            ("a way of storing channels that does not exist", vec![0xff, 0xf8, 0xc9, 0xb8, 0x00]),
            ("a bit depth that does not exist", vec![0xff, 0xf8, 0xc9, 0x16, 0x00]),
            ("a bit that must be 0", vec![0xff, 0xf8, 0xc9, 0x19, 0x00]),
            ("a number that is not written right", vec![0xff, 0xf8, 0xc9, 0x18, 0xc2, 0x41]),
            ("a number that starts with no first byte", vec![0xff, 0xf8, 0xc9, 0x18, 0xff]),
        ] {
            assert_eq!(block_header(&with_check(bytes)), None, "{what}");
        }
    }

    /// Bits written out as text, packed into bytes. The last byte is filled up with zeros.
    #[test]
    fn a_header_that_stops_before_its_own_check_is_not_read() {
        // Missing bytes are read as zeros. So take a header whose check is zero, and take that byte away.
        let header = (0..100_000).map(|number| header(false, number, 4_096)).find(|header| header.last() == Some(&0)).unwrap();
        assert!(block_header(&header).is_some());
        assert!(block_header(&header[..header.len() - 1]).is_none());
    }

    #[test]
    fn a_block_is_read_at_the_bit_depth_its_own_header_gives() {
        // This one says 16 bits itself, so what the start of the file says does not come into it.
        let says_16 = block(false, 0, 100, 1);
        assert_eq!(whole_block(&says_16, 16), Some(says_16.len()));
        assert_eq!(whole_block(&says_16, 24), Some(says_16.len()));
        // This one leaves it to the start of the file.
        let mut leaves_it = says_16.clone();
        leaves_it[3] &= 0xf0;
        let own_check = block_header(&says_16).unwrap().len - 1;
        leaves_it[own_check] = crc8(&leaves_it[..own_check]);
        let end = leaves_it.len() - 2;
        let check = crc16(&leaves_it[..end]).to_be_bytes();
        leaves_it[end..].copy_from_slice(&check);
        assert_eq!(whole_block(&leaves_it, 16), Some(leaves_it.len()));
        assert_eq!(whole_block(&leaves_it, 24), None);
    }

    fn packed(bits: &str) -> Vec<u8> {
        let bits: Vec<u8> = bits.bytes().filter(|bit| *bit == b'0' || *bit == b'1').map(|bit| bit - b'0').collect();
        bits.chunks(8).map(|byte| byte.iter().fold(0, |value, bit| value << 1 | bit) << (8 - byte.len())).collect()
    }

    /// A block from a header and its samples as bits, with the check put on.
    fn block_of(mut block: Vec<u8>, samples: &str) -> Vec<u8> {
        block.extend(packed(samples));
        block.extend(crc16(&block).to_be_bytes());
        block
    }

    /// The samples of a block seldom end on a whole byte. The bits left over in the last byte must be zeros:
    /// a 1 there is no part of any sample, and a block with one is not a block an encoder wrote.
    #[test]
    fn the_spare_bits_after_the_samples_must_be_zeros() {
        // 16-bit stereo, the second channel stored as the difference of the two: that one takes 17 bits.
        let header = || {
            let mut header = vec![0xff, 0xf8, 0xc9, 0x88, 0x00];
            header.push(crc8(&header));
            header
        };
        // Each channel is "one sample, the same all through": eight bits to say so, then the sample.
        let left = "00000000 0001001000110100";
        let whole = block_of(header(), &format!("{left} 00000000 10000000000000001"));
        assert_eq!(whole.len(), 6 + 7 + 2);
        assert_eq!(whole_block(&whole, 16), Some(whole.len()));
        for spare_bit in 0..7 {
            let spare = format!("{}1", "0".repeat(spare_bit));
            let bad = block_of(header(), &format!("{left} 00000000 10000000000000001 {spare}"));
            assert_eq!(bad.len(), whole.len());
            assert_eq!(whole_block(&bad, 16), None, "a 1 in spare bit {spare_bit}");
        }
        // Stored each by itself, the same bytes are one bit short of two channels and a different block.
        let mut plain = vec![0xff, 0xf8, 0xc9, 0x18, 0x00];
        plain.push(crc8(&plain));
        assert_eq!(whole_block(&block_of(plain, &format!("{left} 00000000 10000000000000001")), 16), None);
    }

    /// The ways of writing "how far off" that the test files don't use, because the reference encoder never
    /// writes them: a part whose numbers are written plainly, and parts in a file of 16 bits that use the
    /// longer way of saying how they are written.
    #[test]
    fn blocks_packed_in_the_rarer_ways_are_read_to_their_end() {
        // Mono, 16 bits, 4 samples to the block.
        let header = || {
            let mut header = vec![0xff, 0xf8, 0x69, 0x08, 0x00, 0x03];
            header.push(crc8(&header));
            header
        };
        // "Guess from the samples before, by fixed rule 1": the first sample as it is, then three numbers in
        // one part, written plainly in 5 bits each.
        let plain_part = "0 001001 0  0000000000000011  00 0000 1111 00101  00001 11111 00010";
        // The same with the numbers in two parts of two (the first part short by the one sample written out),
        // each part with a 5-bit note of how it is written: one plainly in 3 bits, one the usual short way.
        let two_parts = "0 001001 0  0000000000000011  01 0001 11111 00011 101  00010 1 01 001 11";
        for (what, samples) in [("plain", plain_part), ("two parts", two_parts)] {
            let block = block_of(header(), samples);
            assert_eq!(whole_block(&block, 16), Some(block.len()), "{what}");
            let with_more_after = [&block[..], &[0x5a; 9][..]].concat();
            assert_eq!(whole_block(&with_more_after, 16), Some(block.len()), "{what}");
            assert_eq!(whole_block(&block[..block.len() - 1], 16), None, "{what}");
        }
        // A way of writing them that does not exist (here it would read, taken for the second way), and more
        // parts than the block has samples for.
        let no_such_way = two_parts.replacen("01 0001", "10 0001", 1);
        assert_ne!(no_such_way, two_parts);
        for (what, samples) in [("no such way", no_such_way.as_str()), ("too many parts", "0 001001 0  0000000000000011  00 0011 0000 1 1 1")] {
            assert_eq!(whole_block(&block_of(header(), samples), 16), None, "{what}");
        }
        // Parts must share the block's samples out evenly. Five samples in two parts can't be.
        let mut five = vec![0xff, 0xf8, 0x69, 0x08, 0x00, 0x04];
        five.push(crc8(&five));
        let uneven = "0 001001 0  0000000000000011  00 0001  0000 1  0000 1 1";
        assert_eq!(whole_block(&block_of(five.clone(), uneven), 16), None);
        // In one part they can.
        let even = "0 001001 0  0000000000000011  00 0000  0000 1 1 1 1";
        let block = block_of(five, even);
        assert_eq!(whole_block(&block, 16), Some(block.len()));
    }

    #[test]
    fn low_bits_left_out_of_every_sample_are_not_looked_for() {
        // Mono, 16 bits, 4 samples, each as it is. The block says the 3 lowest bits of every sample are zero
        // and leaves them out: 13 bits a sample.
        let mut header = vec![0xff, 0xf8, 0x69, 0x08, 0x00, 0x03];
        header.push(crc8(&header));
        let block = block_of(header.clone(), "0 000001 1 001  0000000000001 1111111111111 0101010101010 0011001100110");
        assert_eq!(block.len(), 7 + 8 + 2);
        assert_eq!(whole_block(&block, 16), Some(block.len()));
        // More bits left out than a sample has: not a block.
        let none_left = block_of(header, &format!("0 000001 1 {}1 0000", "0".repeat(16)));
        assert_eq!(whole_block(&none_left, 16), None);
    }
}
