//! Decoding: what a file is, and its samples.
//!
//! Samples come out as whole numbers, left-justified in 32 bits: a 16-bit sample sits in the top 16 bits, a
//! 24-bit sample in the top 24. That is how Symphonia's FLAC decoder hands them over, and it gives every bit
//! depth one shape.

mod packets;

use std::fmt;
use std::io::{self, Seek, SeekFrom};

use symphonia::core::codecs::audio::{AudioCodecId, VerificationCheck, well_known};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::Timestamp;

use crate::bounds;

/// What a file is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Format {
    /// Codec name, e.g. "FLAC", "AAC" or "Opus".
    pub kind: String,
    pub sample_rate: u32,
    /// Bits per sample as stored, when the format says.
    pub bits: Option<u32>,
    pub channels: usize,
    /// How many frames (one sample per channel) the file says it holds, when it says.
    pub frames: Option<u64>,
    /// True when the file carries a checksum of its own samples. FLAC does.
    pub has_checksum: bool,
}

impl Format {
    pub fn lossy(&self) -> bool {
        matches!(self.kind.as_str(), "MP3" | "AAC" | "Opus")
    }

    /// The short readout, such as "FLAC 24/96" or "FLAC 16/44.1".
    pub fn readout(&self) -> String {
        match self.bits {
            Some(bits) => format!("{} {}/{}", self.kind, bits, khz(self.sample_rate)),
            None => format!("{} {} kHz", self.kind, khz(self.sample_rate)),
        }
    }
}

/// A sample rate in kHz the way people write it: 44100 is "44.1", 96000 is "96".
pub fn khz(rate: u32) -> String {
    let whole = rate / 1000;
    let rest = rate % 1000;
    if rest == 0 {
        return whole.to_string();
    }
    let digits = format!("{rest:03}");
    format!("{whole}.{}", digits.trim_end_matches('0'))
}

/// Why a file could not be decoded.
#[derive(Debug)]
pub enum DecodeError {
    /// Not something this build can decode.
    Unsupported(String),
    /// The file or stream could not be read.
    Read(String),
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::Unsupported(why) => write!(f, "can't decode this: {why}"),
            DecodeError::Read(why) => write!(f, "couldn't read it: {why}"),
        }
    }
}

impl std::error::Error for DecodeError {}

/// How the decoded samples compare with the checksum the file carries of itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checksum {
    /// Every sample is what the encoder saw.
    Match,
    /// The samples are not what the encoder saw: a damaged file, or a wrong decoder.
    Mismatch,
    /// The file carries no checksum, so nothing can be proven.
    Absent,
}

/// What a finished decode found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Summary {
    /// Frames decoded.
    pub frames: u64,
    /// How many times a block of audio was missing or would not decode. Each one is a hole in the music.
    pub damaged_blocks: u64,
    pub checksum: Checksum,
    /// How many bytes of the source were blocks of audio, good or damaged. See `source::Bytes::outside_blocks`.
    pub block_bytes: u64,
    /// How many bytes came after the last block of audio and were not part of it. The decoder was given them
    /// and made nothing of them: zero bytes, most often. Only told for FLAC.
    pub after_audio: u64,
    /// How many FLAC blocks did not end where their own bytes say they end. Each is one of the damaged blocks
    /// too. Its length is not known, so all of what the reader handed over was counted as the block, and
    /// anything riding along on it went uncounted. Zero for any file whose blocks are sound.
    pub unmeasured_blocks: u64,
    /// True when the song was not decoded from its start to its end in order, because of a jump. Then
    /// `frames` is not the song's length, and `checksum` is `Absent` whatever the file carries.
    pub jumped: bool,
}

/// Decodes one file or stream from start to end.
pub struct Decoder {
    /// The reader of the file. None only after a jump that failed part way: the song is lost then.
    reader: Option<Box<dyn FormatReader>>,
    decoder: packets::Packets,
    track_id: u32,
    format: Format,
    frames: u64,
    damaged_blocks: u64,
    block_bytes: u64,
    /// How many bytes the reader handed over with the last block, past that block's own end.
    spare: u64,
    unmeasured_blocks: u64,
    /// Bits per sample of a FLAC file. None for other kinds: only a FLAC block's length is worked out.
    flac_bits: Option<u32>,
    /// Where the song starts, counted in frames: 0 for any file that is not a piece of a longer one.
    song_start: i64,
    /// Where in the song the next block should start, counted in frames. None before the first block.
    next_start: Option<i64>,
    /// True when the first block did not start at the start of the song. See `finish`.
    starts_late: bool,
    /// True once `seek` has been called: the song is no longer decoded from its start to its end.
    jumped: bool,
    /// After a `seek`, until the first block from there is handed on: the place asked for, in frames as
    /// the file counts them.
    jump_to: Option<i64>,
    /// Where in the song the block last handed on starts, in frames from the song's start.
    block_start: u64,
}

impl Decoder {
    /// Opens a source. `extension` ("flac", "wav") is only a hint for telling formats apart.
    pub fn open(source: Box<dyn MediaSource>, extension: Option<&str>) -> Result<Decoder, DecodeError> {
        Decoder::open_stream(MediaSourceStream::new(source, Default::default()), extension)
    }

    fn open_stream(stream: MediaSourceStream<'static>, extension: Option<&str>) -> Result<Decoder, DecodeError> {
        let mut hint = Hint::new();
        if let Some(extension) = extension {
            hint.with_extension(extension);
        }
        let mut reader = symphonia::default::get_probe()
            .probe(&hint, stream, FormatOptions::default(), MetadataOptions::default())
            .map_err(open_error)?;

        let track = reader
            .default_track(TrackType::Audio)
            .ok_or_else(|| DecodeError::Unsupported("there is no audio in it".into()))?;
        let params = track
            .codec_params
            .as_ref()
            .and_then(|params| params.audio())
            .ok_or_else(|| DecodeError::Unsupported("it doesn't say how its audio is stored".into()))?;

        if is_float(params.codec) {
            return Err(DecodeError::Unsupported(
                "its samples are floating-point numbers. This build reads whole-number samples only".into(),
            ));
        }

        let sample_rate = params
            .sample_rate
            .filter(|rate| *rate > 0)
            .ok_or_else(|| DecodeError::Unsupported("it doesn't give a sample rate".into()))?;
        let channels = params.channels.as_ref().map(|channels| channels.count()).unwrap_or(0);
        if channels == 0 {
            return Err(DecodeError::Unsupported("it doesn't say how many channels it has".into()));
        }
        let decoder = packets::Packets::open(params, channels)?;
        let codec = params.codec;
        let mut format = Format {
            kind: match codec {
                well_known::CODEC_ID_MP3 => "MP3".into(),
                well_known::CODEC_ID_AAC => "AAC".into(),
                well_known::CODEC_ID_OPUS => "Opus".into(),
                _ => kind_name(reader.format_info().short_name),
            },
            sample_rate,
            bits: params.bits_per_sample.or(params.bits_per_coded_sample),
            channels,
            frames: track.num_frames,
            has_checksum: matches!(params.verification_check, Some(VerificationCheck::Md5(_))),
        };
        // Symphonia 0.6.1 gets 32-bit FLAC wrong when the two channels are stored as a sum and a difference:
        // the difference needs 33 bits and it reads 32. Refusing is better than handing on wrong samples.
        if let Some(bits) = format.bits.filter(|bits| *bits > 24 && format.kind == "FLAC") {
            return Err(DecodeError::Unsupported(format!("it is {bits}-bit FLAC. This build reads FLAC of up to 24 bits")));
        }
        let (track_id, mut song_start) = (track.id, track.start_ts.get());
        if format.lossy() {
            // A coded sample size in an MP4 header isn't a source PCM depth.
            format.bits = None;
            if codec == well_known::CODEC_ID_OPUS {
                song_start = song_start.saturating_add(i64::from(track.delay.unwrap_or(0)));
                format.frames = track.num_frames.and_then(|end| end.checked_sub(song_start.max(0) as u64));
            } else if codec == well_known::CODEC_ID_AAC
                && let Some(frames) = format.frames
                && let Some((delay, length)) = packets::apple_trim(reader.as_mut(), frames)
            {
                song_start = i64::try_from(delay).unwrap_or(i64::MAX);
                format.frames = Some(length);
            }
        }
        let flac_bits = format.bits.filter(|_| format.kind == "FLAC");

        Ok(Decoder {
            reader: Some(reader),
            decoder,
            track_id,
            format,
            frames: 0,
            damaged_blocks: 0,
            block_bytes: 0,
            spare: 0,
            unmeasured_blocks: 0,
            flac_bits,
            song_start,
            next_start: None,
            starts_late: false,
            jumped: false,
            jump_to: None,
            block_start: 0,
        })
    }

    pub fn format(&self) -> &Format {
        &self.format
    }

    /// Jumps to a place in the song: the next block handed on starts at exactly this frame, counted from
    /// the song's start, when the file can be read there. `block_start` says where it did start. Needs a
    /// source that can be moved about in (`source::jumpable`).
    ///
    /// Every guard of `next_block` holds after a jump as before it: a block is handed on only when it is
    /// whole, and blocks are asked where they start, from the first one after the jump on. What a jump
    /// gives up is the file's checksum, which covers a song decoded from its start to its end and nothing
    /// less: `finish` says so.
    ///
    /// The file is opened anew for each jump, and the new reader is moved to the place. Symphonia's FLAC
    /// reader keeps the pieces of blocks it has read, and clears them after a move only when its search
    /// for the block had to step forward. A move that lands on the very byte the search began at (the
    /// song's first block, for one) leaves the old pieces in, and a block is then lost or handed over out
    /// of place. A reader that has read nothing has no pieces. Seen Dec 12, in this crate's own tests.
    pub fn seek(&mut self, frame: u64) -> Result<(), DecodeError> {
        let Some(reader) = self.reader.take() else { return Err(lost()) };
        let mut stream = reader.into_inner();
        stream.seek(SeekFrom::Start(0)).map_err(|err| DecodeError::Read(err.to_string()))?;
        let mut fresh = Decoder::open_stream(stream, None)?;
        let place = fresh.song_start.saturating_add(i64::try_from(frame).unwrap_or(i64::MAX));
        // Warm up the filter bank, bit reservoir and Opus prediction state.
        // Discard that pre-roll before giving the first samples to the device.
        let preroll = if fresh.format.lossy() { i64::from(fresh.format.sample_rate / 10) } else { 0 };
        let seek = place.saturating_sub(preroll);
        if preroll == 0 || seek > fresh.song_start {
            let to = SeekTo::Timestamp { ts: Timestamp::new(seek), track_id: fresh.track_id };
            fresh.reader.as_mut().ok_or_else(lost)?.seek(SeekMode::Accurate, to).map_err(read_error)?;
        }
        (fresh.jumped, fresh.jump_to) = (true, Some(place));
        // Damage found before the jump is still damage.
        (fresh.damaged_blocks, fresh.unmeasured_blocks) = (self.damaged_blocks, self.unmeasured_blocks);
        *self = fresh;
        Ok(())
    }

    /// Says the rest of the song is not wanted, as after a jump past its end. `finish` then holds nothing
    /// against the song for the blocks that were never decoded: it counts as a jump.
    pub fn leave_the_rest(&mut self) {
        self.jumped = true;
    }

    /// Where in the song the block that `next_block` last handed on starts, in frames from the song's start.
    pub fn block_start(&self) -> u64 {
        self.block_start
    }

    /// Decodes the next block into `out`, replacing what was there: interleaved samples, left-justified in 32
    /// bits. Returns false at the end of the audio.
    ///
    /// Damage is counted, not hidden. Symphonia's FLAC reader drops a block whose own check fails and reports
    /// no error for it, so every block is asked where in the song it starts: one that does not start where the
    /// last one ended means audio is missing in between, or is there twice. A block the decoder itself refuses
    /// is skipped and counted too. So is a FLAC block that does not end where its own bytes say it ends: the
    /// reader lets one through now and then, and the decoder would decode it without a word.
    ///
    /// The bytes are counted as well. What the reader hands over as one block can be longer than the block:
    /// zero bytes, or a whole copy of an earlier block, ride along on the end of it unseen. So each block's own
    /// length is worked out, and only that much is counted as audio.
    pub fn next_block(&mut self, out: &mut Vec<i32>) -> Result<bool, DecodeError> {
        loop {
            let packet = match self.reader.as_mut().ok_or_else(lost)?.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => {
                    out.clear();
                    return Ok(false);
                }
                // The reader says this at the end of a file that holds fewer frames than it says, and a WAV
                // that never said how long it is ends this way too. Either way it is the end. Whether frames
                // are missing shows in the count of them.
                Err(SymphoniaError::IoError(err)) if err.kind() == io::ErrorKind::UnexpectedEof => {
                    out.clear();
                    return Ok(false);
                }
                Err(err) => return Err(read_error(err)),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            let handed_over = packet.data.len() as u64;
            // The MP3 decoder already drops the encoder delay. Its first
            // packet timestamp still includes that negative lead-in.
            let start = packet.pts.get().saturating_add(packet.trim_start.get() as i64);
            // A final MP3 packet can consist entirely of encoder padding.
            // Its timestamp is beyond the end of the audible samples.
            if self.format.kind == "MP3" && self.format.frames.is_some_and(|n| start >= 0 && start as u64 >= n) {
                continue;
            }
            match self.next_start {
                Some(expected) if expected != start => self.damaged_blocks += 1,
                Some(_) => {}
                // The first block after a jump starts where the jump went, and that is not a late start.
                None if self.jumped => {}
                None => self.starts_late = start > self.song_start || (!self.format.lossy() && start != self.song_start),
            }
            let after_it = start.saturating_add(i64::try_from(packet.dur.get()).unwrap_or(i64::MAX));
            let block = match self.flac_bits.map(|bits| bounds::whole_block(&packet.data, bits)) {
                Some(Some(len)) => len as u64,
                // Not a whole block. The reader checks only the last two bytes of what it hands over, so a
                // damaged block with other bytes after it gets through when those two happen to fit: one time
                // in 65,536. The decoder would decode it and say nothing. It is damage, so it is counted and
                // its samples are not handed on. Its length is not known, so all of it is counted as the block.
                Some(None) => {
                    self.unmeasured_blocks += 1;
                    self.block_bytes += handed_over;
                    self.spare = 0;
                    self.skip_damaged(after_it);
                    continue;
                }
                None => handed_over,
            };
            self.block_bytes += block;
            self.spare = handed_over - block;
            match self.decoder.decode(&packet, &self.format, out) {
                Ok(frames) => {
                    let after = start.saturating_add(frames as i64);
                    self.next_start = Some(after);
                    let mut from = start;
                    if self.format.lossy() {
                        from = from.max(self.song_start);
                        if self.format.kind == "AAC" && let Some(length) = self.format.frames {
                            let end = self.song_start.saturating_add(length.min(i64::MAX as u64) as i64);
                            let keep = end.saturating_sub(start).clamp(0, frames as i64) as usize;
                            out.truncate(keep * self.format.channels);
                        }
                    }
                    if let Some(place) = self.jump_to {
                        from = place.max(from);
                    }
                    // What the block holds before the place asked for is not handed on.
                    let before = usize::try_from(from.saturating_sub(start)).unwrap_or(usize::MAX).saturating_mul(self.format.channels);
                    out.drain(..before.min(out.len()));
                    if out.is_empty() {
                        continue;
                    }
                    self.jump_to = None;
                    self.frames += (out.len() / self.format.channels) as u64;
                    self.block_start = u64::try_from(from.saturating_sub(self.song_start)).unwrap_or(0);
                    return Ok(true);
                }
                // The block is in memory by now, so a failure here is the block's own, not a failed read. Every
                // block the decoder is known to refuse is not whole, and was caught above, so no test file gets
                // here. This stays as a second guard: one bad block must not stop the decode. "Unsupported" is
                // counted the same way. A kind of file this build can't read was refused when it was opened, so
                // here it could only mean one block.
                Err(SymphoniaError::DecodeError(_) | SymphoniaError::IoError(_) | SymphoniaError::Unsupported(_)) => {
                    self.skip_damaged(after_it);
                }
                Err(err) => return Err(read_error(err)),
            }
        }
    }

    /// Counts a block that can't be used, and moves on to where the block after it should start.
    fn skip_damaged(&mut self, after_it: i64) {
        self.damaged_blocks += 1;
        self.next_start = Some(after_it);
    }

    /// Ends the decode and says what it found. The checksum covers the blocks decoded so far, so it only means
    /// something once `next_block` has returned false.
    ///
    /// Also reads whatever is left of the source, so that anything counting its bytes sees the whole of it.
    pub fn finish(mut self) -> Summary {
        let checksum = match self.decoder.verified() {
            // The checksum is of the whole song in order. After a jump nothing can be held against it.
            _ if self.jumped => Checksum::Absent,
            Some(true) => Checksum::Match,
            Some(false) => Checksum::Mismatch,
            None => Checksum::Absent,
        };
        // A first block that starts past the start of the song means the blocks before it are lost, unless the
        // file is shown to be whole another way. A piece cut out of a longer file keeps its old numbering, starts
        // past zero, and is whole: its checksum matches, or its count of frames does.
        if self.starts_late && checksum != Checksum::Match && self.format.frames != Some(self.frames) {
            self.damaged_blocks += 1;
        }
        if let Some(reader) = self.reader {
            let mut rest = reader.into_inner();
            let _ = io::copy(&mut rest, &mut io::sink());
        }
        Summary {
            frames: self.frames,
            damaged_blocks: self.damaged_blocks,
            checksum,
            block_bytes: self.block_bytes,
            after_audio: self.spare,
            unmeasured_blocks: self.unmeasured_blocks,
            jumped: self.jumped,
        }
    }
}

/// True for samples stored as floating-point numbers.
fn is_float(codec: AudioCodecId) -> bool {
    use well_known::*;
    [
        CODEC_ID_PCM_F32LE,
        CODEC_ID_PCM_F32LE_PLANAR,
        CODEC_ID_PCM_F32BE,
        CODEC_ID_PCM_F32BE_PLANAR,
        CODEC_ID_PCM_F64LE,
        CODEC_ID_PCM_F64LE_PLANAR,
        CODEC_ID_PCM_F64BE,
        CODEC_ID_PCM_F64BE_PLANAR,
    ]
    .contains(&codec)
}

/// One sample as the 32-bit float an output device is fed.
///
/// `sample` is left-justified in 32 bits, as `Decoder::next_block` gives it. The result is exact for sources of
/// up to 24 bits, because a 32-bit float holds 24 bits exactly, and runs from -1.0 up to just under 1.0.
/// A 32-bit source would lose its lowest bits, and its 64 highest values would come out as 1.0 itself.
pub fn to_f32(sample: i32) -> f32 {
    (sample as f64 / 2_147_483_648.0) as f32
}

/// True when samples of this bit depth pass through `to_f32` without losing anything.
pub fn exact_in_f32(bits: u32) -> bool {
    bits <= 24
}

const NOT_A_KIND_WE_READ: &str = "the file is empty or its audio format is unsupported";
/// For a file that starts like FLAC or WAV and then ends before any audio was found. The second reason is one of
/// Symphonia's habits: it takes no block from a FLAC file whose blocks are numbered by sample and are all one
/// size, and so reads to the end of it.
const ENDS_BEFORE_ITS_AUDIO: &str =
    "the file ends before its audio starts. It is cut off near its start, or its blocks are numbered in a way this build can't read";

fn kind_name(short_name: &str) -> String {
    match short_name {
        "wave" => "WAV".to_string(),
        other => other.to_uppercase(),
    }
}

fn open_error(err: SymphoniaError) -> DecodeError {
    match err {
        // Symphonia's own words here are "core (probe): no suitable format reader found". Nothing in the file
        // read like the start of a kind it knows.
        SymphoniaError::Unsupported(_) => DecodeError::Unsupported(NOT_A_KIND_WE_READ.into()),
        // Something did, and then the file ran out.
        SymphoniaError::IoError(err) if err.kind() == io::ErrorKind::UnexpectedEof => {
            DecodeError::Unsupported(ENDS_BEFORE_ITS_AUDIO.into())
        }
        other => read_error(other),
    }
}

/// What is said of a song whose reader was lost in a jump that failed part way.
fn lost() -> DecodeError {
    DecodeError::Read("the song was let go of in a jump that failed".into())
}

fn read_error(err: SymphoniaError) -> DecodeError {
    match err {
        SymphoniaError::IoError(err) if err.kind() == io::ErrorKind::TimedOut => {
            DecodeError::Read("nothing more arrived for 30 seconds".into())
        }
        SymphoniaError::IoError(err) => DecodeError::Read(err.to_string()),
        SymphoniaError::DecodeError(what) => DecodeError::Read(format!("the data is damaged ({what})")),
        SymphoniaError::Unsupported(what) => DecodeError::Unsupported(what.to_string()),
        SymphoniaError::LimitError(what) => DecodeError::Unsupported(format!("it goes past a decoder limit ({what})")),
        SymphoniaError::ResetRequired => DecodeError::Unsupported("it holds more than one stream".into()),
        other => DecodeError::Read(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_read_the_way_people_write_them() {
        assert_eq!(khz(44_100), "44.1");
        assert_eq!(khz(48_000), "48");
        assert_eq!(khz(88_200), "88.2");
        assert_eq!(khz(96_000), "96");
        assert_eq!(khz(192_000), "192");
        assert_eq!(khz(22_050), "22.05");
    }

    #[test]
    fn the_readout_is_bits_over_rate() {
        let mut format =
            Format { kind: "FLAC".into(), sample_rate: 96_000, bits: Some(24), channels: 2, frames: None, has_checksum: true };
        assert_eq!(format.readout(), "FLAC 24/96");
        format.sample_rate = 44_100;
        format.bits = Some(16);
        assert_eq!(format.readout(), "FLAC 16/44.1");
        format.bits = None;
        assert_eq!(format.readout(), "FLAC 44.1 kHz");
    }

    /// The claim "bit-perfect" rests on: every 24-bit sample comes back out of a 32-bit float unchanged.
    /// The way back is what an output device does: scale to its own bit depth and round.
    #[test]
    fn every_24_bit_sample_survives_the_float() {
        for value in -8_388_608i32..8_388_608 {
            let float = to_f32(value << 8);
            let back = (float as f64 * 8_388_608.0).round() as i32;
            assert_eq!(back, value, "24-bit sample {value} came back as {back}");
            // And with no rounding at all: a device that cuts off instead of rounding gets the same number.
            assert_eq!(float as f64 * 8_388_608.0, value as f64, "24-bit sample {value} is not exact as a float");
        }
    }

    #[test]
    fn every_16_bit_sample_survives_the_float() {
        for value in -32_768i32..32_768 {
            let float = to_f32(value << 16);
            let back = (float as f64 * 32_768.0).round() as i32;
            assert_eq!(back, value, "16-bit sample {value} came back as {back}");
            assert_eq!(float as f64 * 32_768.0, value as f64, "16-bit sample {value} is not exact as a float");
        }
    }

    #[test]
    fn floats_stay_inside_minus_one_to_one() {
        assert_eq!(to_f32(i32::MIN), -1.0);
        assert!(to_f32(i32::MAX & !0xff) < 1.0, "the top of a 24-bit source stays under 1.0");
        assert_eq!(to_f32(0), 0.0);
        // Full scale is 2 to the power 31, not one less: this sample sits exactly half way between two floats,
        // and only the right divisor lands it on 0.5.
        assert_eq!(to_f32(0x4000_0040), 0.5);
        // The top of a 32-bit source does reach 1.0. Nothing of 32 bits is called exact (see `exact_in_f32`).
        assert_eq!(to_f32(i32::MAX), 1.0);
    }

    #[test]
    fn only_up_to_24_bits_is_exact() {
        assert!(exact_in_f32(16));
        assert!(exact_in_f32(24));
        assert!(!exact_in_f32(32));
    }
}
