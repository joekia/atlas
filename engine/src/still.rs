//! Covers that move, made still.
//!
//! Some albums in Joey's library have a moving cover: Apple Music's, saved by Atlas as an animated `cover.webp`.
//! They are 1.5 MB to 79 MB each, 16 MB in the middle. Navidrome scales a cover that stands still down to the
//! size asked for. A moving one it hands over whole. (Found on Joey's Mac, Dec 12: a grid of sixty albums was
//! sent a dozen of them, 10 to 19 MB each, all moving at once. The page stood still for seconds at a time and
//! the sound broke up.)
//!
//! A grid needs a small picture that stands still. A moving cover holds one: its first picture, in the first
//! 7 to 161 KB of the file. `look` is shown what has arrived of a cover so far and says when that first picture
//! is all there, as a file of its own. The caller can stop fetching right then.
//!
//! Nothing is decoded here. A moving WebP keeps each picture as a whole WebP picture inside a frame, and a
//! moving GIF keeps its first picture ahead of the others. Both are lifted out as they are, byte for byte.
//!
//! What this does not do: scale the picture down (it keeps the size it has in the file, 360 to 2048 pixels
//! in Joey's library), or carry a colour profile over.

/// The first picture of a moving cover must end this far into the file at the latest: 8 MB.
pub const FARTHEST: usize = 8 * 1024 * 1024;

/// What the bytes of a cover that have arrived so far show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seen {
    /// Not enough has arrived to tell. Never said once all of it has arrived.
    More,
    /// A picture that stands still, or a kind of file this does not know. To be taken as it is.
    AsItIs,
    /// A cover that moves, and its first picture is all there. This is that picture, as a file of its own.
    First(Vec<u8>),
    /// A cover whose first picture cannot be had, and which is not to be handed over whole. The words say why.
    No(&'static str),
}

/// Looks at what has arrived of a cover. `all` says that nothing more will come.
pub fn look(so_far: &[u8], all: bool) -> Seen {
    let seen = if so_far.starts_with(b"GIF87a") || so_far.starts_with(b"GIF89a") {
        gif(so_far)
    } else if so_far.len() < 12 {
        Step::Short(false)
    } else if &so_far[..4] == b"RIFF" && &so_far[8..12] == b"WEBP" {
        webp(so_far)
    } else {
        Step::Is(Seen::AsItIs)
    };
    match seen {
        Step::Is(seen) => seen,
        Step::Short(true) if all => Seen::No("the cover's file ends before its first picture does"),
        Step::Short(true) if so_far.len() > FARTHEST => Seen::No(TOO_BIG),
        // A file that ended before it could be told what it is: there is little of it, whatever it is.
        Step::Short(false) if all => Seen::AsItIs,
        Step::Short(_) => Seen::More,
    }
}

/// How far a look got.
enum Step {
    Is(Seen),
    /// More bytes are needed. True when it is already known that the file is not to be handed over whole.
    Short(bool),
}

const TOO_BIG: &str = "the cover's first picture is far too big";

fn number(bytes: &[u8]) -> usize {
    bytes.iter().rev().fold(0, |sum, byte| (sum << 8) | *byte as usize)
}

/// One chunk of a WebP file at `at`: its four-letter name, its contents if they have all arrived, and where
/// the chunk after it starts. None when the chunk's first eight bytes have not arrived.
fn chunk(bytes: &[u8], at: usize) -> Option<(&[u8], Option<&[u8]>, usize)> {
    let head = bytes.get(at..at.checked_add(8)?)?;
    let size = number(&head[4..]);
    let end = (at + 8).saturating_add(size);
    // A chunk of an odd length is followed by one byte that means nothing.
    Some((&head[..4], bytes.get(at + 8..end), end.saturating_add(size & 1)))
}

/// A WebP file. Its first twelve bytes have arrived and say that it is one.
fn webp(bytes: &[u8]) -> Step {
    // Only a file that starts with the chunk "VP8X" can move, and one of that chunk's bits says whether it does.
    let Some(flags) = bytes.get(20) else { return Step::Short(false) };
    if &bytes[12..16] != b"VP8X" || flags & 0x02 == 0 {
        return Step::Is(Seen::AsItIs);
    }
    // It moves. Its pictures are in chunks named "ANMF", one each, after a few others.
    let mut at = 12;
    loop {
        if at > FARTHEST {
            return Step::Is(Seen::No(TOO_BIG));
        }
        let Some((name, inside, next)) = chunk(bytes, at) else { return Step::Short(true) };
        if name == b"ANMF" {
            if next > FARTHEST {
                return Step::Is(Seen::No(TOO_BIG));
            }
            let Some(inside) = inside else { return Step::Short(true) };
            return Step::Is(frame(inside));
        }
        at = next;
    }
}

/// The picture in one frame of a moving WebP, as a WebP file of its own.
fn frame(inside: &[u8]) -> Seen {
    // Sixteen bytes say where the picture goes and how big and how long it is on show. Its chunks follow.
    if inside.len() < 16 {
        return Seen::No("the cover's first picture is cut short");
    }
    let (wide, high) = (&inside[6..9], &inside[9..12]);
    let (mut at, mut see_through) = (16, None);
    while let Some((name, Some(data), next)) = chunk(inside, at) {
        let whole = &inside[at..(at + 8 + data.len() + (data.len() & 1)).min(inside.len())];
        match name {
            // What can be seen through, for the picture that follows it.
            b"ALPH" => see_through = Some(whole),
            // A picture that says what can be seen through by itself.
            b"VP8L" => return Seen::First(file(&[whole])),
            b"VP8 " => {
                return Seen::First(match see_through {
                    None => file(&[whole]),
                    Some(see_through) => {
                        // A picture in two chunks needs a "VP8X" chunk in front that says so (0x10), and its size.
                        let mut says = Vec::from(*b"VP8X\x0a\0\0\0\x10\0\0\0");
                        says.extend_from_slice(wide);
                        says.extend_from_slice(high);
                        file(&[&says, see_through, whole])
                    }
                });
            }
            _ => {}
        }
        at = next;
    }
    Seen::No("the cover's first picture is of a kind this does not know")
}

/// A WebP file made of these chunks.
fn file(chunks: &[&[u8]]) -> Vec<u8> {
    let mut made = Vec::from(*b"RIFF\0\0\0\0WEBP");
    for chunk in chunks {
        made.extend_from_slice(chunk);
        if chunk.len() % 2 == 1 {
            made.push(0);
        }
    }
    let size = (made.len() - 8) as u32;
    made[4..8].copy_from_slice(&size.to_le_bytes());
    made
}

/// A GIF file. Its first picture is taken out whether or not others follow: with one picture, that is the
/// file itself.
fn gif(bytes: &[u8]) -> Step {
    // How many bytes a table of colours takes, from the byte that says whether there is one and how big.
    let colours = |packed: u8| if packed & 0x80 != 0 { 3 << ((packed & 7) + 1) } else { 0 };
    // Skips a run of blocks, each led by its length, the last one empty. None when it has not all arrived.
    let blocks = |mut at: usize| loop {
        let size = *bytes.get(at)? as usize;
        at += 1 + size;
        if size == 0 {
            return Some(at);
        }
    };
    // Six bytes of name, seven about the screen, then maybe a table of colours.
    let Some(packed) = bytes.get(10) else { return Step::Short(false) };
    let mut at = 13 + colours(*packed);
    loop {
        let end = match bytes.get(at) {
            None => None,
            // Something said about the picture that follows, or about the file: a label, then blocks.
            Some(0x21) => blocks(at + 2),
            // A picture: nine bytes about it, maybe its own table of colours, one byte, then its blocks.
            Some(0x2C) => {
                let Some(end) = bytes.get(at + 9).and_then(|packed| blocks(at + 10 + colours(*packed) + 1)) else {
                    return Step::Short(true);
                };
                // The file up to here, and the byte that ends a GIF.
                let mut first = bytes[..end].to_vec();
                first.push(0x3B);
                return Step::Is(Seen::First(first));
            }
            // The end of the file with no picture before it, or something that is not in a GIF.
            Some(_) => return Step::Is(Seen::AsItIs),
        };
        match end {
            Some(end) => at = end,
            None => return Step::Short(true),
        }
    }
}
