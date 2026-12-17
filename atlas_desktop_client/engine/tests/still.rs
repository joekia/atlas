//! Covers that move, made still: the first picture of an animated WebP or GIF, lifted out of what has
//! arrived of the file. The files here are put together by hand, byte by byte. Nothing in `still` decodes
//! a picture, so the "pictures" are any bytes.

mod common;

use audio_probe::still::{look, Seen, FARTHEST};
use common::noise;

/// One chunk of a WebP file: four letters, the length, the contents, and a byte after an odd length.
fn chunk(name: &[u8; 4], inside: &[u8]) -> Vec<u8> {
    let mut made = name.to_vec();
    made.extend_from_slice(&(inside.len() as u32).to_le_bytes());
    made.extend_from_slice(inside);
    if inside.len() % 2 == 1 {
        made.push(0);
    }
    made
}

/// A WebP file of these chunks.
fn webp(chunks: &[Vec<u8>]) -> Vec<u8> {
    let inside: Vec<u8> = chunks.concat();
    let mut made = b"RIFF".to_vec();
    made.extend_from_slice(&(inside.len() as u32 + 4).to_le_bytes());
    made.extend_from_slice(b"WEBP");
    made.extend_from_slice(&inside);
    made
}

fn three(number: u32) -> [u8; 3] {
    let bytes = number.to_le_bytes();
    [bytes[0], bytes[1], bytes[2]]
}

/// The chunk a file that moves starts with. 0x02 says that it moves, 0x10 that it can be seen through.
fn says(flags: u8, wide: u32, high: u32) -> Vec<u8> {
    let mut inside = vec![flags, 0, 0, 0];
    inside.extend_from_slice(&three(wide - 1));
    inside.extend_from_slice(&three(high - 1));
    chunk(b"VP8X", &inside)
}

/// One frame of a file that moves: where it goes, its size, how long it shows, and the picture's chunks.
fn frame(wide: u32, high: u32, chunks: &[Vec<u8>]) -> Vec<u8> {
    let mut inside = vec![0, 0, 0, 0, 0, 0];
    inside.extend_from_slice(&three(wide - 1));
    inside.extend_from_slice(&three(high - 1));
    inside.extend_from_slice(&[40, 0, 0, 0]);
    inside.extend_from_slice(&chunks.concat());
    chunk(b"ANMF", &inside)
}

/// How a moving cover starts in Joey's library: it says it moves, then how often, then the frames.
fn start(wide: u32, high: u32) -> Vec<Vec<u8>> {
    vec![says(0x12, wide, high), chunk(b"ANIM", &[0, 0, 0, 0, 0, 0])]
}

/// Shows `look` every start of the file, a byte longer each time. Before `whole` bytes it must say
/// `before`, from then on `then`. With nothing more to come, it must never ask for more.
fn every_start(file: &[u8], whole: usize, before: &Seen, then: &Seen) {
    for arrived in 0..=file.len() {
        let seen = look(&file[..arrived], false);
        assert_eq!(&seen, if arrived < whole { before } else { then }, "{arrived} bytes arrived of {}", file.len());
        assert_ne!(look(&file[..arrived], true), Seen::More, "{arrived} bytes arrived, and that is all");
    }
    assert_eq!(&look(file, true), then, "all of it");
}

#[test]
fn the_first_picture_of_a_moving_webp_is_lifted_out_as_soon_as_it_has_arrived() {
    // A picture of an odd length, so that the byte after it is put to the test too.
    let first = chunk(b"VP8 ", b"picture");
    let mut chunks = start(1080, 1080);
    let before: usize = 12 + chunks.iter().map(Vec::len).sum::<usize>();
    chunks.push(frame(1080, 1080, std::slice::from_ref(&first)));
    chunks.push(frame(1080, 1080, &[chunk(b"VP8 ", b"the second picture")]));
    chunks.push(frame(1080, 1080, &[chunk(b"VP8 ", &noise(5000, 4))]));
    let file = webp(&chunks);

    // The first frame is all there when the last byte it says it has is: 8 for its name and length, 16 about
    // the picture, then the picture's chunk: 8, the 7 of "picture", and the byte after an odd length.
    let whole = before + 8 + 16 + 8 + 7 + 1;
    let still = b"RIFF\x14\0\0\0WEBPVP8 \x07\0\0\0picture\0".to_vec();
    assert_eq!(still, webp(&[first]), "what is written out above is a WebP file with that one picture");
    every_start(&file, whole, &Seen::More, &Seen::First(still));

    // All of it arrived, and it stops inside the first frame: there is no picture to be had.
    for arrived in 21..whole {
        assert_eq!(look(&file[..arrived], true), Seen::No("the cover's file ends before its first picture does"), "{arrived}");
    }
    // Stopped before it could be told that it moves: so little of it that it is handed on as it is.
    for arrived in 0..21 {
        assert_eq!(look(&file[..arrived], true), Seen::AsItIs, "{arrived}");
    }
}

#[test]
fn a_first_picture_that_can_be_seen_through_keeps_that() {
    // What can be seen through is a chunk of its own, in front of the picture. A file with both must say so
    // first, and say the picture's size: the frame's, not the size of the whole cover.
    let (alpha, picture) = (chunk(b"ALPH", b"see"), chunk(b"VP8 ", b"picture!"));
    let mut chunks = start(1080, 720);
    chunks.push(frame(600, 300, &[alpha.clone(), picture.clone()]));
    chunks.push(frame(600, 300, &[chunk(b"VP8 ", b"next")]));
    let still = [
        b"RIFF\x32\0\0\0WEBP".as_slice(),
        b"VP8X\x0a\0\0\0\x10\0\0\0\x57\x02\0\x2b\x01\0",
        b"ALPH\x03\0\0\0see\0",
        b"VP8 \x08\0\0\0picture!",
    ]
    .concat();
    assert_eq!(still, webp(&[says(0x10, 600, 300), alpha, picture]));
    assert_eq!(look(&webp(&chunks), false), Seen::First(still));

    // A frame that ends on a picture of an odd length, without the byte that should follow it. The file
    // made of it has that byte.
    let bare = [&[0u8; 16], b"VP8 \x07\0\0\0picture".as_slice()].concat();
    let mut chunks = start(8, 8);
    chunks.push(chunk(b"ANMF", &bare));
    assert_eq!(look(&webp(&chunks), false), Seen::First(b"RIFF\x14\0\0\0WEBPVP8 \x07\0\0\0picture\0".to_vec()));

    // The other kind of picture says what can be seen through by itself. It goes in a file alone.
    let lossless = chunk(b"VP8L", b"lossless");
    let mut chunks = start(64, 64);
    chunks.push(frame(64, 64, &[chunk(b"ALPH", b"left over"), lossless.clone()]));
    assert_eq!(look(&webp(&chunks), true), Seen::First(webp(&[lossless])));
}

#[test]
fn what_stands_before_the_first_picture_is_stepped_over() {
    // A colour profile of an odd length before the frames, and something unknown inside the frame.
    let picture = chunk(b"VP8 ", b"picture");
    let chunks = vec![
        says(0x22, 10, 10),
        chunk(b"ICCP", b"a profile"),
        chunk(b"ANIM", &[0; 6]),
        chunk(b"WHAT", b"?"),
        frame(10, 10, &[chunk(b"WHAT", b"odd"), picture.clone()]),
    ];
    let file = webp(&chunks);
    every_start(&file, file.len(), &Seen::More, &Seen::First(webp(&[picture])));
}

#[test]
fn a_picture_that_stands_still_is_taken_as_it_is() {
    let stills: Vec<Vec<u8>> = vec![
        webp(&[chunk(b"VP8 ", &noise(300, 1))]),
        webp(&[chunk(b"VP8L", &noise(300, 2))]),
        // Says more about itself, and does not move: see-through, with a profile, with notes.
        webp(&[says(0x10, 400, 400), chunk(b"ALPH", b"see"), chunk(b"VP8 ", &noise(300, 3))]),
        webp(&[says(0x2C, 400, 400), chunk(b"ICCP", b"profile"), chunk(b"VP8 ", &noise(300, 3)), chunk(b"EXIF", b"notes")]),
        // A file that says it moves in the wrong place: the bit is read from the first chunk only.
        webp(&[chunk(b"VP8 ", &noise(30, 5)), says(0x02, 400, 400), frame(4, 4, &[chunk(b"VP8 ", b"x")])]),
        [b"\xFF\xD8\xFF\xE0".as_slice(), &noise(300, 6)].concat(),
        [b"\x89PNG\r\n\x1a\n".as_slice(), &noise(300, 7)].concat(),
        // Sound, in the same kind of wrapping as a WebP.
        [b"RIFF\x24\x08\0\0WAVEfmt ".as_slice(), &noise(300, 8)].concat(),
        b"not a picture at all, only words that go on for a while".to_vec(),
    ];
    for (which, file) in stills.iter().enumerate() {
        // It is known by the first 12 bytes, or the first 21 of a WebP.
        let known = if file.starts_with(b"RIFF") && &file[8..12] == b"WEBP" { 21 } else { 12 };
        for arrived in 0..=file.len() {
            let seen = look(&file[..arrived], false);
            assert_eq!(seen, if arrived < known { Seen::More } else { Seen::AsItIs }, "file {which}, {arrived} bytes");
            assert_eq!(look(&file[..arrived], true), Seen::AsItIs, "file {which}, {arrived} bytes and no more");
        }
    }
    assert_eq!(look(b"", true), Seen::AsItIs);
    assert_eq!(look(b"", false), Seen::More);
}

#[test]
fn a_moving_cover_with_no_first_picture_to_be_had_is_not_handed_over() {
    let unknown = Seen::No("the cover's first picture is of a kind this does not know");
    // A frame with no picture in it, and one whose picture is of no known kind.
    for chunks in [vec![], vec![chunk(b"ALPH", b"see")], vec![chunk(b"AV1 ", b"new")]] {
        let mut file = start(8, 8);
        file.push(frame(8, 8, &chunks));
        assert_eq!(look(&webp(&file), false), unknown);
    }
    // A frame whose picture says it is longer than the frame.
    let mut cut = frame(8, 8, &[chunk(b"VP8 ", b"picture")]);
    cut[8 + 16 + 4] = 200;
    let mut file = start(8, 8);
    file.push(cut);
    assert_eq!(look(&webp(&file), false), unknown);
    // A frame too short to say where its picture goes.
    let mut file = start(8, 8);
    file.push(chunk(b"ANMF", &[0; 15]));
    assert_eq!(look(&webp(&file), false), Seen::No("the cover's first picture is cut short"));
    let mut file = start(8, 8);
    file.push(chunk(b"ANMF", &[0; 16]));
    assert_eq!(look(&webp(&file), false), unknown);
}

#[test]
fn a_first_picture_that_is_far_too_big_is_given_up_on_at_once() {
    let too_big = Seen::No("the cover's first picture is far too big");
    // Only the frame's first eight bytes have arrived. They say how long it is, and that is enough.
    let lead: Vec<u8> = [b"RIFF\0\0\0\x10WEBP".to_vec(), start(8, 8).concat()].concat();
    let claims = |size: u32| [lead.as_slice(), b"ANMF", &size.to_le_bytes()].concat();
    let fits = (FARTHEST - lead.len() - 8) as u32;
    assert_eq!(look(&claims(fits), false), Seen::More, "a frame that ends 8 MB in, to the byte");
    assert_eq!(look(&claims(fits + 1), false), too_big, "one byte more");
    assert_eq!(look(&claims(u32::MAX), false), too_big);
    // Something else in front of the frames that reaches past 8 MB.
    let far = |size: u32| [lead.as_slice(), b"ICCP", &size.to_le_bytes()].concat();
    assert_eq!(look(&far(fits), false), Seen::More);
    assert_eq!(look(&far(fits + 2), false), too_big);
    assert_eq!(look(&far(u32::MAX), false), too_big);
}

/// A GIF: a screen of `wide` by `high` with a table of two colours, then what is given.
fn gif(name: &[u8; 6], parts: &[&[u8]]) -> Vec<u8> {
    let mut made = name.to_vec();
    made.extend_from_slice(&[4, 0, 3, 0, 0x80, 0, 0]);
    made.extend_from_slice(&[0, 0, 0, 255, 255, 255]);
    made.extend_from_slice(&parts.concat());
    made
}

/// "Go round for ever", which a moving GIF says before its first picture.
const ROUND: &[u8] = b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\0\0\0";
/// How long the picture that follows is on show.
const SHOWN: &[u8] = b"\x21\xF9\x04\x04\x0A\0\0\0";
/// A picture with a table of four colours of its own, and its data in two blocks.
const ONE: &[u8] = b"\x2C\0\0\0\0\x04\0\x03\0\x81aaabbbcccddd\x02\x03abc\x02de\0";
/// A picture with no table of its own.
const TWO: &[u8] = b"\x2C\0\0\0\0\x04\0\x03\0\0\x02\x04wxyz\0";

#[test]
fn the_first_picture_of_a_gif_is_lifted_out_as_soon_as_it_has_arrived() {
    for name in [b"GIF89a", b"GIF87a"] {
        let file = gif(name, &[ROUND, SHOWN, ONE, SHOWN, TWO, SHOWN, ONE, b"\x3B"]);
        let first = gif(name, &[ROUND, SHOWN, ONE]);
        let whole = first.len();
        let still = [first.as_slice(), b"\x3B"].concat();
        every_start(&file, whole, &Seen::More, &Seen::First(still.clone()));
        // All of it arrived, and it stops before the first picture does.
        for arrived in 11..whole {
            assert_eq!(look(&file[..arrived], true), Seen::No("the cover's file ends before its first picture does"), "{arrived}");
        }
        // A GIF with one picture comes out as it went in.
        assert_eq!(look(&still, true), Seen::First(still.clone()));
        // A picture with no table of its own, first.
        let plain = gif(name, &[TWO, SHOWN, ONE, b"\x3B"]);
        every_start(&plain, 13 + 6 + TWO.len(), &Seen::More, &Seen::First([gif(name, &[TWO]).as_slice(), b"\x3B"].concat()));
    }
    // No table of colours for the screen: the first picture starts six bytes sooner.
    let mut bare = b"GIF89a\x04\0\x03\0\0\0\0".to_vec();
    bare.extend_from_slice(TWO);
    let still = [bare.as_slice(), b"\x3B"].concat();
    bare.extend_from_slice(ONE);
    assert_eq!(look(&bare, false), Seen::First(still));
    // A bigger table: eight colours.
    let mut wide = b"GIF89a\x04\0\x03\0\x82\0\0".to_vec();
    wide.extend_from_slice(&[7; 24]);
    wide.extend_from_slice(TWO);
    assert_eq!(look(&wide, false), Seen::First([wide.as_slice(), b"\x3B"].concat()));
    // A GIF with no picture in it, and one with something in it that no GIF has.
    assert_eq!(look(&gif(b"GIF89a", &[ROUND, b"\x3B"]), false), Seen::AsItIs);
    assert_eq!(look(&gif(b"GIF89a", &[b"\x99\x2C"]), false), Seen::AsItIs);
}

#[test]
fn a_gif_whose_first_picture_goes_on_past_eight_megabytes_is_given_up_on() {
    // A picture whose blocks never end: 255 bytes each, on and on.
    let mut file = gif(b"GIF89a", &[b"\x2C\0\0\0\0\x04\0\x03\0\0\x02"]);
    let block = [[255u8].as_slice(), &[1; 255]].concat();
    while file.len() <= FARTHEST + 1000 {
        file.extend_from_slice(&block);
    }
    assert_eq!(look(&file[..FARTHEST], false), Seen::More);
    assert_eq!(look(&file[..FARTHEST + 1], false), Seen::No("the cover's first picture is far too big"));
    assert_eq!(look(&file[..FARTHEST], true), Seen::No("the cover's file ends before its first picture does"));
}

#[test]
fn no_bytes_at_all_make_it_fall_over() {
    // Whatever follows a start that looks right: an answer comes, and with nothing more to come it is never "more".
    let leads: [&[u8]; 6] =
        [b"RIFF\x10\0\0\0WEBPVP8X\x0a\0\0\0\x02", b"RIFF\x10\0\0\0WEBPVP8X\xff\xff\xff\xff\xff", b"GIF89a", b"GIF87a\x04\0\x03\0\xF7", b"RIFF", b""];
    for (which, lead) in leads.iter().enumerate() {
        for seed in 0..400 {
            let file = [*lead, &noise(40 + seed as usize % 300, seed + 1000 * which as u32)].concat();
            for arrived in (0..=file.len()).step_by(7) {
                look(&file[..arrived], false);
                assert_ne!(look(&file[..arrived], true), Seen::More);
            }
        }
    }
    // Lengths that reach as far as a length can say.
    let huge = [b"RIFF\xff\xff\xff\xffWEBPVP8X\x0a\0\0\0\x02\0\0\0\0\0\0\0\0\0ANMF\xff\xff\xff\xff".as_slice(), &[0; 64]].concat();
    assert_eq!(look(&huge, false), Seen::No("the cover's first picture is far too big"));
    let inside = frame(8, 8, &[[b"VP8 \xff\xff\xff\xff".as_slice(), &[0; 64]].concat()]);
    let mut file = start(8, 8);
    file.push(inside);
    assert_eq!(look(&webp(&file), false), Seen::No("the cover's first picture is of a kind this does not know"));
}
