//! Both decoders feed the same interleaved, left-justified device and seek path.
use opus_decoder::OpusDecoder;
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions, well_known};
use symphonia::core::errors::Error;
use symphonia::core::meta::RawValue;
use symphonia::core::packet::Packet;

use super::{DecodeError, Format, FormatReader, open_error};

pub(super) enum Packets {
    Symphonia(Box<dyn AudioDecoder>),
    Opus { decoder: Box<OpusDecoder>, pcm: Vec<i16>, gain: f64 },
}

impl Packets {
    pub fn open(params: &AudioCodecParameters, channels: usize) -> Result<Self, DecodeError> {
        if params.codec != well_known::CODEC_ID_OPUS {
            let opts = AudioDecoderOptions::default().verify(true);
            return symphonia::default::get_codecs().make_audio_decoder(params, &opts)
                .map(Self::Symphonia).map_err(open_error);
        }
        // Ogg Opus always decodes at 48 kHz. Family zero is a single mono or stereo stream.
        let head = params.extra_data.as_deref().unwrap_or_default();
        if head.len() < 19 || !head.starts_with(b"OpusHead") || head[18] != 0
            || !(1..=2).contains(&channels) || usize::from(head[9]) != channels
        {
            return Err(DecodeError::Unsupported("unsupported Opus channel mapping".into()));
        }
        let gain_db = f64::from(i16::from_le_bytes([head[16], head[17]])) / 256.0;
        let decoder = OpusDecoder::new(48_000, channels).map_err(|e| DecodeError::Unsupported(e.to_string()))?;
        let pcm = vec![0; decoder.max_frame_size_per_channel() * channels];
        Ok(Self::Opus { decoder: Box::new(decoder), pcm, gain: 10_f64.powf(gain_db / 20.0) })
    }

    pub fn decode(&mut self, packet: &Packet, format: &Format, out: &mut Vec<i32>) -> Result<usize, Error> {
        match self {
            Self::Symphonia(decoder) => {
                let block = decoder.decode(packet)?;
                if block.spec().channels().count() != format.channels || block.spec().rate() != format.sample_rate {
                    return Err(Error::DecodeError("the decoded signal changed format"));
                }
                block.copy_to_vec_interleaved(out);
                Ok(block.frames())
            }
            Self::Opus { decoder, pcm, gain } => {
                if packet.data.is_empty() {
                    return Err(Error::DecodeError("empty Opus packet"));
                }
                let frames = decoder.decode(&packet.data, pcm, false)
                    .map_err(|_| Error::DecodeError("invalid Opus packet"))?;
                // The Ogg demuxer accounts for the final granule. The header's
                // pre-skip is applied separately in the track time line.
                let frames = frames.saturating_sub(packet.trim_end.get() as usize);
                out.clear();
                out.extend(pcm[..frames * format.channels].iter().map(|&s| (f64::from(s) * 65536.0 * *gain) as i32));
                Ok(frames)
            }
        }
    }

    pub fn verified(&mut self) -> Option<bool> {
        match self {
            Self::Symphonia(decoder) => decoder.finalize().verify_ok,
            Self::Opus { .. } => None,
        }
    }
}

/// Apple's AAC encoders record priming, padding and audible frames in hex.
/// Ignore stale metadata if it disagrees with the container sample table.
pub(super) fn apple_trim(reader: &mut dyn FormatReader, frames: u64) -> Option<(u64, u64)> {
    let metadata = reader.metadata();
    let tags = &metadata.current()?.media.tags;
    let tag = tags.iter().find(|t| t.raw.key.eq_ignore_ascii_case("com.apple.iTunes:iTunSMPB"))?;
    let RawValue::String(text) = &tag.raw.value else { return None };
    let mut fields = text.split_ascii_whitespace().skip(1).map(|v| u64::from_str_radix(v, 16).ok());
    let (delay, padding, length) = (fields.next()??, fields.next()??, fields.next()??);
    (length > 0 && delay.checked_add(length)?.checked_add(padding)? == frames).then_some((delay, length))
}
