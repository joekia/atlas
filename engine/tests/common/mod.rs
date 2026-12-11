//! Shared by the tests: the signal the test files were made from, a WAV writer, and a pretend Navidrome.
#![allow(dead_code)]

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

/// The test files, with what each one holds: (name, bits, sample rate, channels, frames).
/// Each is a tenth of a second, long enough to span more than one FLAC block.
pub const TONES: [(&str, u32, u32, usize, usize); 3] = [
    ("tone-16-44.flac", 16, 44_100, 2, 4_410),
    ("tone-24-96.flac", 24, 96_000, 2, 9_600),
    ("tone-24-48-mono.flac", 24, 48_000, 1, 4_800),
];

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

/// One answer from the pretend Navidrome.
pub struct Reply {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn json(body: &str) -> Reply {
        Reply { status: 200, content_type: "application/json", body: body.as_bytes().to_vec() }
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
        Reply { status: 200, content_type, body }
    }
}

/// One call the pretend Navidrome received.
#[derive(Debug, Clone)]
pub struct Call {
    /// The path, such as "/rest/ping".
    pub path: String,
    /// The query, decoded, in the order sent.
    pub query: Vec<(String, String)>,
}

impl Call {
    pub fn param(&self, key: &str) -> Option<&str> {
        self.query.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

/// A tiny HTTP server on this machine that answers the way a test tells it to and remembers what it was asked.
pub struct FakeNavidrome {
    /// Its address, such as "http://127.0.0.1:40123".
    pub base: String,
    calls: Arc<Mutex<Vec<Call>>>,
}

impl FakeNavidrome {
    pub fn start(answer: impl Fn(&Call) -> Reply + Send + 'static) -> FakeNavidrome {
        let listener = TcpListener::bind("127.0.0.1:0").expect("no free local port");
        let base = format!("http://{}", listener.local_addr().unwrap());
        let calls = Arc::new(Mutex::new(Vec::new()));
        let seen = calls.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = serve(stream, &answer, &seen);
            }
        });
        FakeNavidrome { base, calls }
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }
}

fn serve(stream: TcpStream, answer: &impl Fn(&Call) -> Reply, seen: &Mutex<Vec<Call>>) -> std::io::Result<()> {
    let mut lines = BufReader::new(stream.try_clone()?);
    let mut first = String::new();
    lines.read_line(&mut first)?;
    loop {
        let mut line = String::new();
        if lines.read_line(&mut line)? == 0 || line == "\r\n" || line == "\n" {
            break;
        }
    }
    let target = first.split_whitespace().nth(1).unwrap_or("/");
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let call = Call {
        path: path.to_string(),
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
    let mut stream = stream;
    write!(
        stream,
        "HTTP/1.1 {} X\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        reply.status,
        reply.content_type,
        reply.body.len()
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
