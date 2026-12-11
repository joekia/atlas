//! Decoding: what a file is, and its samples.
//!
//! Samples come out as whole numbers, left-justified in 32 bits: a 16-bit sample sits in the top 16 bits, a
//! 24-bit sample in the top 24. That is how Symphonia's FLAC decoder hands them over, and it gives every bit
//! depth one shape.

use std::fmt;
use std::io;

use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions, VerificationCheck};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;

/// What a file is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Format {
    /// "FLAC" or "WAV".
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
    /// The sample rate or channel count changed part-way through.
    FormatChanged,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::Unsupported(why) => write!(f, "can't decode this: {why}"),
            DecodeError::Read(why) => write!(f, "couldn't read it: {why}"),
            DecodeError::FormatChanged => write!(f, "the sample rate or channel count changes part-way through"),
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
    /// Blocks that would not decode and were skipped.
    pub damaged_blocks: u64,
    /// True when the source stopped in the middle of the audio.
    pub cut_short: bool,
    pub checksum: Checksum,
}

/// Decodes one file or stream from start to end.
pub struct Decoder {
    reader: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    format: Format,
    frames: u64,
    damaged_blocks: u64,
    cut_short: bool,
}

impl Decoder {
    /// Opens a source. `extension` ("flac", "wav") is only a hint for telling formats apart.
    pub fn open(source: Box<dyn MediaSource>, extension: Option<&str>) -> Result<Decoder, DecodeError> {
        let stream = MediaSourceStream::new(source, Default::default());
        let mut hint = Hint::new();
        if let Some(extension) = extension {
            hint.with_extension(extension);
        }
        let reader = symphonia::default::get_probe()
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

        // `verify` makes the decoder keep a running checksum of everything it decodes.
        let options = AudioDecoderOptions::default().verify(true);
        let decoder = symphonia::default::get_codecs().make_audio_decoder(params, &options).map_err(open_error)?;

        let sample_rate =
            params.sample_rate.ok_or_else(|| DecodeError::Unsupported("it doesn't give a sample rate".into()))?;
        let channels = params.channels.as_ref().map(|channels| channels.count()).unwrap_or(0);
        if channels == 0 {
            return Err(DecodeError::Unsupported("it doesn't say how many channels it has".into()));
        }
        let format = Format {
            kind: kind_name(reader.format_info().short_name),
            sample_rate,
            bits: params.bits_per_sample.or(params.bits_per_coded_sample),
            channels,
            frames: track.num_frames,
            has_checksum: matches!(params.verification_check, Some(VerificationCheck::Md5(_))),
        };
        let track_id = track.id;

        Ok(Decoder { reader, decoder, track_id, format, frames: 0, damaged_blocks: 0, cut_short: false })
    }

    pub fn format(&self) -> &Format {
        &self.format
    }

    /// Decodes the next block into `out`, replacing what was there: interleaved samples, left-justified in 32
    /// bits. Returns false at the end of the audio. A block that won't decode is skipped and counted.
    pub fn next_block(&mut self, out: &mut Vec<i32>) -> Result<bool, DecodeError> {
        loop {
            let packet = match self.reader.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => {
                    out.clear();
                    return Ok(false);
                }
                Err(SymphoniaError::IoError(err)) if err.kind() == io::ErrorKind::UnexpectedEof => {
                    self.cut_short = true;
                    out.clear();
                    return Ok(false);
                }
                Err(err) => return Err(read_error(err)),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(block) => {
                    let spec = block.spec();
                    if spec.rate() != self.format.sample_rate || spec.channels().count() != self.format.channels {
                        return Err(DecodeError::FormatChanged);
                    }
                    self.frames += block.frames() as u64;
                    block.copy_to_vec_interleaved(out);
                    return Ok(true);
                }
                Err(SymphoniaError::DecodeError(_)) => self.damaged_blocks += 1,
                Err(err) => return Err(read_error(err)),
            }
        }
    }

    /// Ends the decode and says what it found. The checksum covers the blocks decoded so far, so it only means
    /// something once `next_block` has returned false.
    ///
    /// Also reads whatever is left of the source, so that anything counting its bytes sees the whole of it.
    pub fn finish(mut self) -> Summary {
        let checksum = match self.decoder.finalize().verify_ok {
            Some(true) => Checksum::Match,
            Some(false) => Checksum::Mismatch,
            None => Checksum::Absent,
        };
        let mut rest = self.reader.into_inner();
        let _ = io::copy(&mut rest, &mut io::sink());
        Summary { frames: self.frames, damaged_blocks: self.damaged_blocks, cut_short: self.cut_short, checksum }
    }
}

/// One sample as the 32-bit float an output device is fed, from -1.0 up to just under 1.0.
///
/// `sample` is left-justified in 32 bits, as `Decoder::next_block` gives it. The result is exact for sources of
/// up to 24 bits, because a 32-bit float holds 24 bits exactly. A 32-bit source would lose its lowest bits.
pub fn to_f32(sample: i32) -> f32 {
    (sample as f64 / 2_147_483_648.0) as f32
}

/// True when samples of this bit depth pass through `to_f32` without losing anything.
pub fn exact_in_f32(bits: u32) -> bool {
    bits <= 24
}

fn kind_name(short_name: &str) -> String {
    match short_name {
        "wave" => "WAV".to_string(),
        other => other.to_uppercase(),
    }
}

fn open_error(err: SymphoniaError) -> DecodeError {
    match err {
        SymphoniaError::Unsupported(what) => DecodeError::Unsupported(what.to_string()),
        SymphoniaError::IoError(err) if err.kind() == io::ErrorKind::UnexpectedEof => {
            DecodeError::Unsupported("it isn't a kind of audio file this build knows, or it is cut off".into())
        }
        other => read_error(other),
    }
}

fn read_error(err: SymphoniaError) -> DecodeError {
    match err {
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
        }
    }

    #[test]
    fn every_16_bit_sample_survives_the_float() {
        for value in -32_768i32..32_768 {
            let float = to_f32(value << 16);
            let back = (float as f64 * 32_768.0).round() as i32;
            assert_eq!(back, value, "16-bit sample {value} came back as {back}");
        }
    }

    #[test]
    fn floats_stay_inside_minus_one_to_one() {
        assert_eq!(to_f32(i32::MIN), -1.0);
        assert!(to_f32(i32::MAX & !0xff) < 1.0);
        assert_eq!(to_f32(0), 0.0);
    }

    #[test]
    fn only_up_to_24_bits_is_exact() {
        assert!(exact_in_f32(16));
        assert!(exact_in_f32(24));
        assert!(!exact_in_f32(32));
    }
}
