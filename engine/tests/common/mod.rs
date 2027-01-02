//! Shared by the tests: the signal the test files were made from, a WAV writer, and a pretend Navidrome.
#![allow(dead_code)]

use std::io::{BufRead, BufReader, Write, Read};

use md5::Digest;
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

/// The test files, with what each one holds: (name, bits, sample rate, channels, frames).
/// Each is a tenth of a second, long enough to span more than one FLAC block.
pub const TONES: [(&str, u32, u32, usize, usize); 3] = [
    ("tone-16-44.flac", 16, 44_100, 2, 4_410),
    ("tone-24-96.flac", 24, 96_000, 2, 9_600),
    ("tone-24-48-mono.flac", 24, 48_000, 1, 4_800),
];

/// One more test file, of 32-bit samples. It is there to be refused: Symphonia 0.6.1 decodes 32-bit stereo FLAC
/// to wrong samples. It is kept out of `TONES` so the tests that decode every tone don't trip on it.
pub const TONE_32: (&str, u32, u32, usize, usize) = ("tone-32-48.flac", 32, 48_000, 2, 4_800);

pub fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

pub fn fixture_bytes(name: &str) -> Vec<u8> {
    std::fs::read(fixture(name)).unwrap_or_else(|err| panic!("can't read the test file {name}: {err}"))
}

/// The test signal: a triangle wave with a little noise on top, interleaved.
///
/// It is made with whole numbers only, so it comes out the same everywhere. The .flac files in tests/fixtures
/// were encoded from exactly this, so a decoder is exact when it gives these numbers back.
/// The first two frames are the lowest and the highest value the bit depth can hold.
pub fn signal(bits: u32, channels: usize, frames: usize) -> Vec<i32> {
    let full = 1i64 << (bits - 1);
    let peak = full / 2;
    let (period, half) = (100i64, 50i64);
    let mut noise: u32 = 12_345;
    let mut out = Vec::with_capacity(frames * channels);
    for n in 0..frames as i64 {
        for c in 0..channels as i64 {
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let value = match n {
                0 => -full,
                1 => full - 1,
                _ => {
                    let phase = n % period;
                    let triangle =
                        if phase < half { -peak + 2 * peak * phase / half } else { peak - 2 * peak * (phase - half) / half };
                    let hiss = i64::from(noise >> 24) - 128;
                    (triangle + c * 1_000 + hiss).clamp(-full, full - 1)
                }
            };
            out.push(value as i32);
        }
    }
    out
}

/// Samples as raw little-endian bytes, `bits / 8` bytes each: what the FLAC encoder was fed.
pub fn raw_pcm(samples: &[i32], bits: u32) -> Vec<u8> {
    let width = (bits / 8) as usize;
    samples.iter().flat_map(|sample| sample.to_le_bytes().into_iter().take(width)).collect()
}

/// A complete WAV file holding `samples`.
pub fn wav(samples: &[i32], bits: u32, rate: u32, channels: usize) -> Vec<u8> {
    let data = raw_pcm(samples, bits);
    let block = (channels as u32) * bits / 8;
    let mut out = Vec::with_capacity(44 + data.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(channels as u16).to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * block).to_le_bytes());
    out.extend_from_slice(&(block as u16).to_le_bytes());
    out.extend_from_slice(&(bits as u16).to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    out
}

/// Where a FLAC file's audio starts: just past its last metadata block.
pub fn flac_audio_start(flac: &[u8]) -> usize {
    assert_eq!(&flac[..4], b"fLaC", "not a FLAC file");
    let mut at = 4;
    loop {
        let last = flac[at] & 0x80 != 0;
        let length = u32::from_be_bytes([0, flac[at + 1], flac[at + 2], flac[at + 3]]) as usize;
        at += 4 + length;
        if last {
            return at;
        }
    }
}

/// Where a FLAC file keeps the checksum of its samples: 16 bytes, in the first metadata block.
pub const FLAC_MD5_AT: usize = 26;

/// Where a FLAC file keeps how many frames it holds: the last 36 bits of the 8 bytes that end here.
/// Adding one to the byte before this adds one to the count (as long as that byte isn't 255).
pub const FLAC_FRAME_COUNT_END: usize = 26;

/// Takes a FLAC file's frame count and checksum out of its header, the way some encoders leave them.
pub fn without_count_or_checksum(flac: &[u8]) -> Vec<u8> {
    let mut out = flac.to_vec();
    out[21] &= 0xf0;
    out[22..FLAC_FRAME_COUNT_END].fill(0);
    out[FLAC_MD5_AT..FLAC_MD5_AT + 16].fill(0);
    out
}

/// An ID3v2 tag of `len` bytes, the kind some programs put in front of a music file. To make it awkward, it has
/// the letters `fLaC` in it.
pub fn id3v2_tag(len: usize) -> Vec<u8> {
    let body = len - 10;
    let mut tag = b"ID3\x04\x00\x00".to_vec();
    tag.extend([(body >> 21) as u8 & 0x7f, (body >> 14) as u8 & 0x7f, (body >> 7) as u8 & 0x7f, body as u8 & 0x7f]);
    tag.resize(len, 0);
    tag[110..114].copy_from_slice(b"fLaC");
    tag
}

/// Bytes that look like nothing in particular, the same every run for the same `seed`.
pub fn noise(len: usize, seed: u32) -> Vec<u8> {
    let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(12_345);
    (0..len)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
        .collect()
}

/// A FLAC file written here, block by block, with nothing packed: each channel's samples are stored as they
/// are, or as one sample when the whole block is that one value. Any FLAC decoder reads it. It is for tests
/// that need a file of a particular make: many small blocks, a last block of a few bytes, blocks to copy, move
/// and break.
///
/// 16 bits, 44,100 Hz, `samples` interleaved, `block` frames to a block. Returns the file and where each of
/// its blocks starts.
pub fn plain_flac(samples: &[i32], channels: usize, block: usize) -> (Vec<u8>, Vec<usize>) {
    let frames = samples.len() / channels;
    let mut file = b"fLaC".to_vec();
    file.extend([0x80, 0, 0, 34]);
    file.extend((block as u16).to_be_bytes());
    file.extend((block as u16).to_be_bytes());
    file.extend([0; 6]);
    // 44,100 Hz, the channels, 16 bits, then the count of frames as 36 bits.
    file.extend(((44_100u64 << 44) | ((channels as u64 - 1) << 41) | (15 << 36) | frames as u64).to_be_bytes());
    file.extend(md5::Md5::digest(raw_pcm(samples, 16)));
    let mut starts = Vec::new();
    for (number, chunk) in samples.chunks(block * channels).enumerate() {
        let start = file.len();
        starts.push(start);
        assert!(number < 0x800, "too many blocks for this little writer");
        // Size "written out in 16 bits", 44,100 Hz, the channels each by itself, 16 bits.
        file.extend([0xff, 0xf8, 0x79, ((channels as u8 - 1) << 4) | (4 << 1)]);
        if number < 0x80 {
            file.push(number as u8);
        } else {
            file.extend([0xc0 | (number >> 6) as u8, 0x80 | (number & 0x3f) as u8]);
        }
        file.extend(((chunk.len() / channels - 1) as u16).to_be_bytes());
        file.push(flac_header_check(&file[start..]));
        for channel in 0..channels {
            let mine: Vec<i32> = chunk.iter().skip(channel).step_by(channels).copied().collect();
            if mine.iter().all(|sample| *sample == mine[0]) {
                file.push(0x00); // "one sample, the same all through the block"
                file.extend((mine[0] as i16).to_be_bytes());
            } else {
                file.push(0x02); // "every sample as it is"
                file.extend(mine.iter().flat_map(|sample| (*sample as i16).to_be_bytes()));
            }
        }
        file.extend(flac_block_check(&file[start..]).to_be_bytes());
    }
    (file, starts)
}

/// Puts a FLAC block's check right again after a test has changed the block. `block` is the whole block.
pub fn recheck_flac_block(block: &mut [u8]) {
    let end = block.len() - 2;
    let check = flac_block_check(&block[..end]);
    block[end..].copy_from_slice(&check.to_be_bytes());
}

/// Where each block of a FLAC file starts. For clean files only: a block is taken to end where the check of
/// its bytes comes out right and the next block opens, or the file ends.
pub fn flac_block_starts(flac: &[u8]) -> Vec<usize> {
    let mut starts = vec![flac_audio_start(flac)];
    loop {
        let from = *starts.last().unwrap();
        let next = (from + 4..=flac.len()).find(|&at| {
            let opens = at == flac.len() || (flac[at] == 0xff && flac.get(at + 1).is_some_and(|byte| byte & 0xfe == 0xf8));
            opens && flac_block_check(&flac[from..at - 2]) == u16::from_be_bytes([flac[at - 2], flac[at - 1]])
        });
        match next {
            Some(at) if at < flac.len() => starts.push(at),
            Some(_) => return starts,
            None => panic!("the block at {from} never ends"),
        }
    }
}

/// A WAV file whose samples are 32-bit floating-point numbers.
pub fn float_wav(samples: &[f32], rate: u32, channels: u16) -> Vec<u8> {
    let data: Vec<u8> = samples.iter().flat_map(|sample| sample.to_le_bytes()).collect();
    let block = channels * 4;
    let mut out = b"RIFF".to_vec();
    out.extend((36 + data.len() as u32).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(3u16.to_le_bytes());
    out.extend(channels.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * u32::from(block)).to_le_bytes());
    out.extend(block.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend(b"data");
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    out
}

/// The check a FLAC block carries in its last two bytes (CRC-16, polynomial 0x8005), of `bytes`.
pub fn flac_block_check(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0u16, |mut check, byte| {
        check ^= u16::from(*byte) << 8;
        for _ in 0..8 {
            check = if check & 0x8000 != 0 { (check << 1) ^ 0x8005 } else { check << 1 };
        }
        check
    })
}

/// The check a FLAC block's header carries in its last byte (CRC-8, polynomial 0x07), of `bytes`.
pub fn flac_header_check(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |mut check, byte| {
        check ^= *byte;
        for _ in 0..8 {
            check = if check & 0x80 != 0 { (check << 1) ^ 0x07 } else { check << 1 };
        }
        check
    })
}

/// The same FLAC file with its blocks numbered from `first` and not from 0, the way a piece cut out of a longer
/// file is. Only for a file of two blocks.
pub fn renumbered(flac: &[u8], first: u8) -> Vec<u8> {
    let mut out = flac.to_vec();
    let starts = [flac_audio_start(flac), last_flac_block_start(flac)];
    let ends = [starts[1], flac.len()];
    for (i, (start, end)) in starts.into_iter().zip(ends).enumerate() {
        assert_eq!(out[start + 4] as usize, i, "block {i} is not numbered {i}: this file has more than two blocks");
        out[start + 4] = first + i as u8;
        // A header is four fixed bytes, the number, the block's size if it is an odd one, and then its check.
        let size_bytes = match out[start + 2] >> 4 {
            6 => 1,
            7 => 2,
            _ => 0,
        };
        let check_at = start + 5 + size_bytes;
        out[check_at] = flac_header_check(&out[start..check_at]);
        let check = flac_block_check(&out[start..end - 2]);
        out[end - 2..end].copy_from_slice(&check.to_be_bytes());
    }
    out
}

/// Where the last block of a FLAC file starts: the last place that opens like a block and whose check, taken
/// from there to the end of the file, comes out right.
pub fn last_flac_block_start(flac: &[u8]) -> usize {
    let end = flac.len() - 2;
    let wanted = u16::from_be_bytes([flac[end], flac[end + 1]]);
    (flac_audio_start(flac)..end)
        .rev()
        .find(|&at| flac[at] == 0xff && flac[at + 1] & 0xfe == 0xf8 && flac_block_check(&flac[at..end]) == wanted)
        .expect("no last block found")
}

/// An ID3v1 tag: the 128 bytes some old programs stick on the end of a music file.
pub fn id3v1_tag() -> Vec<u8> {
    let mut tag = b"TAGTest Tone".to_vec();
    tag.resize(127, 0);
    tag.push(12);
    tag
}

/// One answer from the pretend Navidrome.
pub struct Reply {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
    /// Where to send the caller instead, for a redirect.
    pub location: Option<String>,
    /// The length to announce when it is not the body's own. Announcing more than is sent, then closing, is what
    /// a dropped connection looks like to the caller.
    pub announced_length: Option<usize>,
    /// Which part of a file this is, such as "bytes 100-299/5000", when it is a part.
    pub content_range: Option<String>,
    /// More header lines, such as ("ETag", "\"1\"").
    pub more: Vec<(&'static str, String)>,
}

impl Reply {
    pub fn page(status: u16, content_type: &'static str, body: &[u8]) -> Reply {
        Reply { status, content_type, body: body.to_vec(), location: None, announced_length: None, content_range: None, more: Vec::new() }
    }

    pub fn json(body: &str) -> Reply {
        Reply::page(200, "application/json", body.as_bytes())
    }

    pub fn ok(inside: &str) -> Reply {
        let comma = if inside.is_empty() { "" } else { "," };
        Reply::json(&format!(
            r#"{{"subsonic-response":{{"status":"ok","version":"1.16.1","type":"navidrome","serverVersion":"0.65.0","openSubsonic":true{comma}{inside}}}}}"#
        ))
    }

    pub fn refused(code: i64, message: &str) -> Reply {
        Reply::json(&format!(
            r#"{{"subsonic-response":{{"status":"failed","version":"1.16.1","error":{{"code":{code},"message":"{message}"}}}}}}"#
        ))
    }

    pub fn audio(content_type: &'static str, body: Vec<u8>) -> Reply {
        Reply { status: 200, content_type, body, location: None, announced_length: None, content_range: None, more: Vec::new() }
    }

    /// Audio that stops after `sent` bytes although the whole length was announced: a dropped connection.
    pub fn audio_cut_off(content_type: &'static str, body: &[u8], sent: usize) -> Reply {
        Reply { status: 200, content_type, body: body[..sent].to_vec(), location: None, announced_length: Some(body.len()), content_range: None, more: Vec::new() }
    }

    /// A file, the way a real server sends one: the part the call asks for when it asks for a part ("Range:
    /// bytes=100-299", or "bytes=100-"), and the whole of it when it does not. A part that starts past the
    /// file's end is refused with 416.
    pub fn file(call: &Call, content_type: &'static str, body: &[u8]) -> Reply {
        let Some((from, to)) = call.range() else { return Reply::audio(content_type, body.to_vec()) };
        if from >= body.len() as u64 {
            let mut reply = Reply::page(416, "text/plain", b"");
            reply.content_range = Some(format!("bytes */{}", body.len()));
            return reply;
        }
        let to = to.unwrap_or(u64::MAX).min(body.len() as u64 - 1);
        let mut reply = Reply::page(206, content_type, &body[from as usize..=to as usize]);
        reply.content_range = Some(format!("bytes {from}-{to}/{}", body.len()));
        reply
    }

    /// None at all: the line closes, and whoever asked can't know whether it was done.
    pub fn lost() -> Reply {
        Reply::page(0, "", b"")
    }

    pub fn redirect(status: u16, location: String) -> Reply {
        Reply { status, content_type: "text/plain", body: Vec::new(), location: Some(location), announced_length: None, content_range: None, more: Vec::new() }
    }
}

/// One call the pretend Navidrome received.
#[derive(Debug, Clone)]
pub struct Call {
    /// The path, such as "/rest/ping".
    pub path: String,
    /// The query, decoded, in the order sent.
    pub query: Vec<(String, String)>,
    /// The query exactly as it was sent.
    pub raw_query: String,
    /// The first line of the request, such as "GET /rest/ping?u=... HTTP/1.1".
    pub request_line: String,
    /// The header lines that came with it, such as "host: 127.0.0.1:40123".
    pub headers: Vec<String>,
    /// What was sent with it.
    pub body: Vec<u8>,
}

impl Call {
    pub fn param(&self, key: &str) -> Option<&str> {
        self.query.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// The value of a header, such as "range".
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.trim().eq_ignore_ascii_case(name).then(|| value.trim())
        })
    }

    /// The part of a file the call asks for: its first byte, and its last when one is named.
    pub fn range(&self) -> Option<(u64, Option<u64>)> {
        let (from, to) = self.header("range")?.strip_prefix("bytes=")?.split_once('-')?;
        Some((from.parse().ok()?, if to.is_empty() { None } else { Some(to.parse().ok()?) }))
    }
}

/// A tiny HTTP server on this machine that answers the way a test tells it to and remembers what it was asked.
pub struct FakeNavidrome {
    /// Its address, such as "http://127.0.0.1:40123".
    pub base: String,
    calls: Arc<Mutex<Vec<Call>>>,
    lines: Arc<AtomicUsize>,
    gone: Arc<AtomicBool>,
}

impl FakeNavidrome {
    pub fn start(answer: impl Fn(&Call) -> Reply + Send + 'static) -> FakeNavidrome {
        let listener = TcpListener::bind("127.0.0.1:0").expect("no free local port");
        let base = format!("http://{}", listener.local_addr().unwrap());
        let calls = Arc::new(Mutex::new(Vec::new()));
        let gone = Arc::new(AtomicBool::new(false));
        let (seen, ends) = (calls.clone(), gone.clone());
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                if ends.load(Ordering::SeqCst) {
                    return;
                }
                let _ = serve(stream, &answer, &seen, false);
            }
        });
        FakeNavidrome { base, calls, lines: Arc::default(), gone }
    }

    /// One that answers many callers at the same time, and leaves each line open for the next call, as a real one does.
    pub fn start_with_open_lines(answer: impl Fn(&Call) -> Reply + Send + Sync + 'static) -> FakeNavidrome {
        let listener = TcpListener::bind("127.0.0.1:0").expect("no free local port");
        let base = format!("http://{}", listener.local_addr().unwrap());
        let (calls, lines, answer) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicUsize::new(0)), Arc::new(answer));
        let (seen, opened) = (calls.clone(), lines.clone());
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                opened.fetch_add(1, Ordering::SeqCst);
                let (answer, seen) = (answer.clone(), seen.clone());
                thread::spawn(move || while stream.try_clone().and_then(|stream| serve(stream, &*answer, &seen, true)).is_ok() {});
            }
        });
        FakeNavidrome { base, calls, lines, gone: Arc::default() }
    }

    /// Nobody answers at its address from now on. Letting go of it is not enough: it answers on. Not for one with open lines.
    pub fn goes_away(&self) {
        self.gone.store(true, Ordering::SeqCst);
        let address = self.base.trim_start_matches("http://");
        let _ = TcpStream::connect(address);
        while TcpStream::connect(address).is_ok() {
            thread::yield_now();
        }
    }

    /// How many lines were opened to one with open lines.
    pub fn lines(&self) -> usize {
        self.lines.load(Ordering::SeqCst)
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }
}

fn serve(stream: TcpStream, answer: &impl Fn(&Call) -> Reply, seen: &Mutex<Vec<Call>>, stays: bool) -> std::io::Result<()> {
    let mut lines = BufReader::new(stream.try_clone()?);
    let mut first = String::new();
    if lines.read_line(&mut first)? == 0 && stays {
        return Err(std::io::ErrorKind::UnexpectedEof.into());
    }
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        if lines.read_line(&mut line)? == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        headers.push(line.trim_end().to_string());
    }
    let length = headers.iter().filter_map(|line| line.split_once(':')).find(|(key, _)| key.eq_ignore_ascii_case("content-length")).and_then(|(_, value)| value.trim().parse().ok()).unwrap_or(0);
    let mut body = vec![0; length];
    lines.read_exact(&mut body)?;
    let target = first.split_whitespace().nth(1).unwrap_or("/");
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let call = Call {
        path: path.to_string(),
        raw_query: query.to_string(),
        request_line: first.trim_end().to_string(),
        headers,
        body,
        query: query
            .split('&')
            .filter(|pair| !pair.is_empty())
            .map(|pair| {
                let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
                (percent_decode(key), percent_decode(value))
            })
            .collect(),
    };
    seen.lock().unwrap().push(call.clone());
    let reply = answer(&call);
    if reply.status == 0 {
        return stream.shutdown(std::net::Shutdown::Both);
    }
    let mut stream = stream;
    let location = reply.location.map(|to| format!("Location: {to}\r\n")).unwrap_or_default();
    let location = match reply.content_range {
        Some(range) => format!("{location}Content-Range: {range}\r\n"),
        None => location,
    };
    let location = reply.more.iter().fold(location, |lines, (name, value)| format!("{lines}{name}: {value}\r\n"));
    write!(
        stream,
        "HTTP/1.1 {} X\r\nContent-Type: {}\r\nContent-Length: {}\r\n{location}Connection: {}\r\n\r\n",
        reply.status,
        reply.content_type,
        reply.announced_length.unwrap_or(reply.body.len()),
        if stays { "keep-alive" } else { "close" }
    )?;
    stream.write_all(&reply.body)?;
    stream.flush()
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let pair = bytes.get(i + 1..i + 3).and_then(|pair| std::str::from_utf8(pair).ok());
        match (bytes[i], pair.and_then(|pair| u8::from_str_radix(pair, 16).ok())) {
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 3;
            }
            (b'+', _) => {
                out.push(b' ');
                i += 1;
            }
            (byte, _) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A made-up song with a beat, 24 bits, two channels: a drum on every beat, a snare on the second and the fourth, a bass
/// and a chord that change with every bar. The first beat is at `first` seconds. It stops after `beats` beats, and
/// `rings` seconds in which the last chord dies away. Gives its samples, and when each beat is.
pub fn beating(rate: u32, bpm: f64, first: f64, beats: usize, rings: f64, root: f64) -> (Vec<i32>, Vec<f64>) {
    let apart = 60.0 / bpm;
    let at: Vec<f64> = (0..beats).map(|nth| first + nth as f64 * apart).collect();
    let body = first + beats as f64 * apart;
    let frames = ((body + rings) * f64::from(rate)) as usize;
    let chords = [[1.0, 1.25, 1.5], [0.8333, 1.0, 1.25], [0.6667, 0.8333, 1.0], [0.75, 0.9375, 1.125]];
    let mut noise: u32 = 99;
    let mut out = Vec::with_capacity(frames * 2);
    for frame in 0..frames {
        let seconds = frame as f64 / f64::from(rate);
        let beat = (seconds - first) / apart;
        noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let hiss = f64::from(noise as i32) / 2_147_483_648.0;
        let turn = |pitch: f64| (std::f64::consts::TAU * pitch * seconds).sin();
        let mut both = 0.0;
        if beat >= 0.0 {
            let (nth, since) = (beat.floor(), beat.fract() * apart);
            if seconds < body {
                let bar = nth as usize % 4;
                // The drum starts at its loudest: when it comes is known to the sample.
                both += if bar == 0 { 0.4 } else { 0.25 } * (std::f64::consts::TAU * 58.0 * since).cos() * (-since * 30.0).exp();
                if bar % 2 == 1 {
                    both += 0.18 * hiss * (-since * 45.0).exp();
                }
            }
            let chord = chords[(nth as usize / 4).min((beats - 1) / 4) % 4];
            let dies = if seconds < body { 1.0 } else { (-(seconds - body) * 6.9 / rings.max(0.01)).exp() };
            both += dies * chord.iter().map(|note| 0.05 * turn(root * note)).sum::<f64>();
            both += dies * 0.08 * turn(root * chord[0] / 4.0);
        }
        let sample = (both.clamp(-0.99, 0.99) * 8_388_607.0) as i32;
        out.extend([sample, (f64::from(sample) * 0.9) as i32]);
    }
    (out, at)
}
