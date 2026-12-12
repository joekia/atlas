//! What the app's pages ask for by address: a cover, and a song's sound.
//!
//! A page needs an address to put in a picture or a player. Navidrome's own addresses carry the sign-in, so
//! a page is never given one. It is given an address only the app understands instead, such as
//! `media://localhost/song/<id>`, and the app's Rust side answers it from here by asking Navidrome itself.
//!
//! - `/cover/<id>` and `/cover/<id>/<size>`: a cover, whole. `size` is the most its longer side may measure.
//! - `/song/<id>`: a song's file as it is on the server, never transcoded.
//!
//! An id is whatever Navidrome gave, with any mark that means something in an address written as `%` and two
//! hex digits (what JavaScript's `encodeURIComponent` does). It is handed to Navidrome as a value in a call,
//! never as part of the call's address, so no mark in it can change the call that is made.
//!
//! A player asks for a song in parts ("bytes 0 to 1", then "from byte 0 on", and from somewhere else when the
//! listener jumps). Each answer here holds 1 MB at most, however much was asked for, and says which bytes it
//! holds. The player then asks for what follows. So a song starts before all of it has arrived, and no answer
//! is ever big.
//!
//! Nothing here knows about Tauri: it is tested on the NAS against a pretend Navidrome.

use std::io::Read;

use crate::subsonic::{Server, SubsonicError};

/// The most of a song that one answer holds: 1 MB.
pub const PART: u64 = 1024 * 1024;
/// The biggest song that is sent whole, to a caller that did not ask for a part: 256 MB.
const WHOLE: u64 = 256 * 1024 * 1024;
/// The longest id that is passed on. Real ones are about 22 characters.
const MAX_ID: usize = 200;

/// An answer for a page: an HTTP status, headers, and the bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

impl Answer {
    /// The value of a header, such as "Content-Range".
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
    }
}

/// Answers what a page asked for. `path` is the address's path, such as "/song/abc". `range` is the request's
/// Range header, when it has one. A failure is an answer too: a status that says what kind, and a sentence.
pub fn answer(server: &Server, path: &str, range: Option<&str>) -> Answer {
    let mut parts = path.strip_prefix('/').unwrap_or(path).split('/');
    let (kind, id, more, rest) = (parts.next(), parts.next(), parts.next(), parts.next());
    if !matches!(kind, Some("cover" | "song")) {
        return refuse(404, "there is nothing at that address");
    }
    let Some(id) = id.and_then(plain).filter(|id| is_an_id(id)) else {
        return refuse(400, "that address does not name a cover or a song the way it should");
    };
    let id = id.as_str();
    match (kind, more, rest) {
        (Some("cover"), None, None) => cover(server, id, None),
        (Some("cover"), Some(size), None) => match size.parse::<u32>() {
            Ok(size) if (1..=4096).contains(&size) => cover(server, id, Some(size)),
            _ => refuse(400, "that is not a size a cover can have"),
        },
        (Some("song"), None, None) => song(server, id, range),
        _ => refuse(404, "there is nothing at that address"),
    }
}

/// Lets only so many through at a time, and has the rest wait their turn.
///
/// A page full of albums asks for all its covers at once. Navidrome works on a few covers at a time, lines
/// up to a hundred more, and answers the ones after that "too many". With a gate the app never has more than
/// a handful of covers asked for at once, however many a page wants.
pub struct Gate {
    free: std::sync::Mutex<usize>,
    turn: std::sync::Condvar,
}

/// A turn at a gate. The next one in line goes when this is dropped.
pub struct Pass<'a>(&'a Gate);

impl Gate {
    /// A gate that lets `at_once` through at a time, and never fewer than one.
    pub fn new(at_once: usize) -> Gate {
        Gate { free: std::sync::Mutex::new(at_once.max(1)), turn: std::sync::Condvar::new() }
    }

    /// Waits for a turn.
    pub fn enter(&self) -> Pass<'_> {
        let mut free = self.free.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        while *free == 0 {
            free = self.turn.wait(free).unwrap_or_else(|poisoned| poisoned.into_inner());
        }
        *free -= 1;
        Pass(self)
    }
}

impl Drop for Pass<'_> {
    fn drop(&mut self) {
        *self.0.free.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) += 1;
        self.0.turn.notify_one();
    }
}

/// Something that can be an id: not empty, not long, and nothing in it that is not a character to print.
fn is_an_id(text: &str) -> bool {
    !text.is_empty() && text.len() <= MAX_ID && !text.chars().any(char::is_control)
}

/// Turns each `%` and two hex digits in a part of an address back into the byte it stands for. None when a
/// `%` is not followed by two hex digits, or when what comes out is not text.
fn plain(part: &str) -> Option<String> {
    let bytes = part.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let pair = part.get(at + 1..at + 3)?;
            if !pair.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return None;
            }
            out.push(u8::from_str_radix(pair, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Says in a line what an answer is, for a record on screen: "200, image/jpeg, 34,112 bytes, a JPEG picture",
/// or "400: That is not a size a cover can have." A page can't see why a picture did not load. This can.
pub fn describe(answer: &Answer) -> String {
    if !(200..300).contains(&answer.status) {
        return format!("{}: {}", answer.status, String::from_utf8_lossy(&answer.body));
    }
    let body = &answer.body;
    let looks_like = if body.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "a JPEG picture"
    } else if body.starts_with(b"\x89PNG\r\n\x1a\n") {
        "a PNG picture"
    } else if body.len() >= 12 && &body[..4] == b"RIFF" && &body[8..12] == b"WEBP" {
        "a WebP picture"
    } else if body.starts_with(b"GIF8") {
        "a GIF picture"
    } else if body.starts_with(b"fLaC") {
        "the start of a FLAC file"
    } else if body.is_empty() {
        "nothing in it"
    } else {
        "not a kind of file this knows by its first bytes"
    };
    let kind = answer.header("Content-Type").unwrap_or("no kind given");
    let count = body.len().to_string();
    let mut grouped = String::new();
    for (place, digit) in count.chars().enumerate() {
        if place > 0 && (count.len() - place) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    format!("{}, {kind}, {grouped} {}, {looks_like}", answer.status, if body.len() == 1 { "byte" } else { "bytes" })
}

fn cover(server: &Server, id: &str, size: Option<u32>) -> Answer {
    match server.cover(id, size) {
        Ok(picture) => Answer {
            status: 200,
            headers: vec![
                ("Content-Type", picture.content_type.unwrap_or_else(|| "application/octet-stream".to_string())),
                ("Content-Length", picture.bytes.len().to_string()),
                // A cover's id changes when the cover does, so one that was fetched can be kept for a while.
                ("Cache-Control", "private, max-age=3600".to_string()),
            ],
            body: picture.bytes,
        },
        Err(why) => failed(&why),
    }
}

/// The part of a file a Range header asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wanted {
    /// From this byte, to that one when it is named. Both counted from 0, both included.
    Span(u64, Option<u64>),
    /// The last so many bytes.
    Last(u64),
}

/// Reads "bytes=0-1", "bytes=500-" and "bytes=-200". None for anything else, more than one part included.
fn wanted(range: &str) -> Option<Wanted> {
    let (unit, span) = range.trim().split_once('=')?;
    if !unit.trim().eq_ignore_ascii_case("bytes") || span.contains(',') {
        return None;
    }
    let (from, to) = span.trim().split_once('-')?;
    let (from, to) = (from.trim(), to.trim());
    let number = |text: &str| if text.bytes().all(|byte| byte.is_ascii_digit()) { text.parse::<u64>().ok() } else { None };
    match (from.is_empty(), to.is_empty()) {
        (true, true) => None,
        (true, false) => number(to).filter(|count| *count > 0).map(Wanted::Last),
        (false, true) => number(from).map(|from| Wanted::Span(from, None)),
        (false, false) => {
            let (from, to) = (number(from)?, number(to)?);
            (from <= to).then_some(Wanted::Span(from, Some(to)))
        }
    }
}

fn song(server: &Server, id: &str, range: Option<&str>) -> Answer {
    let Some(range) = range else { return whole_song(server, id) };
    let (from, to) = match wanted(range) {
        Some(Wanted::Span(from, to)) => (from, to),
        Some(Wanted::Last(count)) => {
            // Where the last bytes start can't be known without the file's length. One byte is asked for to learn it.
            let total = match server.stream_part(id, 0, 0) {
                Ok(first) => first.total,
                Err(why) => return failed(&why),
            };
            let Some(total) = total else { return not_that_part(None) };
            (total.saturating_sub(count), None)
        }
        None => return not_that_part(None),
    };
    let to = to.unwrap_or(u64::MAX).min(from.saturating_add(PART - 1));
    match server.stream_part(id, from, to) {
        Ok(part) if part.bytes.is_empty() => not_that_part(part.total),
        Ok(part) => {
            let last = part.from + part.bytes.len() as u64 - 1;
            let total = part.total.map_or("*".to_string(), |total| total.to_string());
            Answer {
                status: 206,
                headers: vec![
                    ("Content-Type", part.content_type.unwrap_or_else(|| "application/octet-stream".to_string())),
                    ("Content-Range", format!("bytes {}-{last}/{total}", part.from)),
                    ("Content-Length", part.bytes.len().to_string()),
                    ("Accept-Ranges", "bytes".to_string()),
                    ("Cache-Control", "no-store".to_string()),
                ],
                body: part.bytes,
            }
        }
        Err(SubsonicError::Http(416)) => not_that_part(None),
        Err(why) => failed(&why),
    }
}

/// A song for a caller that asked for all of it at once. A player never does: it asks for parts.
fn whole_song(server: &Server, id: &str) -> Answer {
    let stream = match server.stream(id) {
        Ok(stream) => stream,
        Err(why) => return failed(&why),
    };
    if stream.length.is_some_and(|length| length > WHOLE) {
        return refuse(413, "that song is too big to send whole. Ask for it in parts");
    }
    let mut body = Vec::new();
    match stream.reader.take(WHOLE + 1).read_to_end(&mut body) {
        Ok(_) if body.len() as u64 > WHOLE => refuse(413, "that song is too big to send whole. Ask for it in parts"),
        Ok(_) if stream.length.is_some_and(|length| length != body.len() as u64) => refuse(502, "the connection to Navidrome dropped before the whole song arrived"),
        Ok(_) => Answer {
            status: 200,
            headers: vec![
                ("Content-Type", stream.content_type.unwrap_or_else(|| "application/octet-stream".to_string())),
                ("Content-Length", body.len().to_string()),
                ("Accept-Ranges", "bytes".to_string()),
                ("Cache-Control", "no-store".to_string()),
            ],
            body,
        },
        Err(_) => refuse(502, "the connection to Navidrome dropped before the whole song arrived"),
    }
}

/// "The file has no such part": the answer to a Range that can't be met. Says the file's length when it is known.
fn not_that_part(total: Option<u64>) -> Answer {
    let mut answer = refuse(416, "the song has no such part");
    answer.headers.push(("Content-Range", format!("bytes */{}", total.map_or("*".to_string(), |total| total.to_string()))));
    answer
}

/// A failure of a call to Navidrome, as an answer. The sentence never holds the password or a signed address:
/// `SubsonicError` sees to that.
fn failed(why: &SubsonicError) -> Answer {
    let status = match why {
        SubsonicError::Setup(_) => 400,
        SubsonicError::Refused { code: 70, .. } => 404,
        SubsonicError::Refused { code: 40, .. } => 401,
        SubsonicError::Unreachable(_) | SubsonicError::Http(_) | SubsonicError::Refused { .. } | SubsonicError::BadAnswer(_) => 502,
    };
    refuse(status, &why.to_string())
}

fn refuse(status: u16, why: &str) -> Answer {
    let stop = if why.ends_with(['.', '?', '!']) { "" } else { "." };
    let mut sentence = why.to_string();
    if let Some(first) = sentence.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    Answer {
        status,
        headers: vec![("Content-Type", "text/plain; charset=utf-8".to_string()), ("Cache-Control", "no-store".to_string())],
        body: format!("{sentence}{stop}").into_bytes(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_header_is_read_as_a_span_or_the_last_bytes() {
        assert_eq!(wanted("bytes=0-1"), Some(Wanted::Span(0, Some(1))));
        assert_eq!(wanted("bytes=500-"), Some(Wanted::Span(500, None)));
        assert_eq!(wanted("bytes=-200"), Some(Wanted::Last(200)));
        assert_eq!(wanted(" Bytes = 7 - 7 "), Some(Wanted::Span(7, Some(7))));
        assert_eq!(wanted("bytes=18446744073709551615-"), Some(Wanted::Span(u64::MAX, None)));
        // Not a part of a file: backwards, nothing, no bytes, another unit, two parts, not numbers, too big.
        for wrong in ["bytes=5-2", "bytes=-", "bytes=-0", "items=0-1", "bytes=0-1,5-6", "bytes=a-b", "bytes=+1-2", "bytes=1", "", "bytes=18446744073709551616-"] {
            assert_eq!(wanted(wrong), None, "{wrong:?}");
        }
    }

    #[test]
    fn an_id_is_anything_short_that_can_be_printed() {
        for id in ["5cP5wqqyag6qJBNCXn3yH0", "al-2Zn8mPq0_66f1a2b3", "dc-2Zn8mPq0:2_0", "a b", "a/b", "a&u=someone", "é", &"a".repeat(MAX_ID)] {
            assert!(is_an_id(id), "{id}");
        }
        for wrong in ["", "a\nb", "a\0b", "\u{7f}", &"a".repeat(MAX_ID + 1)] {
            assert!(!is_an_id(wrong), "{wrong:?}");
        }
    }

    #[test]
    fn marks_written_as_percent_and_two_digits_are_turned_back() {
        assert_eq!(plain("mf-abc_66f1").as_deref(), Some("mf-abc_66f1"));
        assert_eq!(plain("dc-abc%3A2_0").as_deref(), Some("dc-abc:2_0"));
        assert_eq!(plain("a%2Fb%20c%26d%3De%25").as_deref(), Some("a/b c&d=e%"));
        assert_eq!(plain("%C3%A9").as_deref(), Some("é"));
        assert_eq!(plain("%c3%a9").as_deref(), Some("é"));
        assert_eq!(plain("").as_deref(), Some(""));
        // A % with no two hex digits after it, or bytes that are not text.
        for wrong in ["%", "a%2", "%zz", "%2G", "%+1", "%C3", "%FF", "é%"] {
            assert_eq!(plain(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn an_answer_is_described_in_a_line() {
        let answer = |status, kind: &str, body: &[u8]| Answer { status, headers: vec![("Content-Type", kind.to_string())], body: body.to_vec() };
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0];
        jpeg.resize(34_112, 0);
        assert_eq!(describe(&answer(200, "image/jpeg", &jpeg)), "200, image/jpeg, 34,112 bytes, a JPEG picture");
        assert_eq!(describe(&answer(200, "image/png", b"\x89PNG\r\n\x1a\n....")), "200, image/png, 12 bytes, a PNG picture");
        assert_eq!(describe(&answer(200, "image/webp", b"RIFF\x10\x00\x00\x00WEBPVP8 ")), "200, image/webp, 16 bytes, a WebP picture");
        assert_eq!(describe(&answer(200, "image/gif", b"GIF89a")), "200, image/gif, 6 bytes, a GIF picture");
        assert_eq!(describe(&answer(206, "audio/flac", b"fLaC\x00")), "206, audio/flac, 5 bytes, the start of a FLAC file");
        assert_eq!(describe(&answer(200, "image/jpeg", b"")), "200, image/jpeg, 0 bytes, nothing in it");
        assert_eq!(describe(&answer(200, "text/html", b"<")), "200, text/html, 1 byte, not a kind of file this knows by its first bytes");
        assert_eq!(describe(&Answer { status: 200, headers: Vec::new(), body: b"GIF8".to_vec() }), "200, no kind given, 4 bytes, a GIF picture");
        assert_eq!(describe(&refuse(400, "that is not a size a cover can have")), "400: That is not a size a cover can have.");
        // A big answer's size is grouped in threes.
        assert_eq!(describe(&answer(200, "x", &vec![1; 1_048_576])), "200, x, 1,048,576 bytes, not a kind of file this knows by its first bytes");
    }

    #[test]
    fn a_refusal_is_one_sentence() {
        let answer = refuse(404, "there is nothing at that address");
        assert_eq!((answer.status, answer.body.as_slice()), (404, &b"There is nothing at that address."[..]));
        assert_eq!(answer.header("content-type"), Some("text/plain; charset=utf-8"));
        assert_eq!(refuse(502, "it broke. Try again").body, b"It broke. Try again.");
        assert_eq!(refuse(502, "Navidrome said no!").body, b"Navidrome said no!");
        assert_eq!(not_that_part(Some(900)).header("Content-Range"), Some("bytes */900"));
        assert_eq!(not_that_part(None).header("Content-Range"), Some("bytes */*"));
    }
}
