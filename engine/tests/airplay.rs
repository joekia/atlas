//! AirPlay (`src/airplay.rs`) against a pretend speaker on this computer. Nothing here looks for real ones.
//! The one test that is left out plays to a real receiver: `tools/nas-try-airplay.sh` runs it, on a network of its own.
#![cfg(feature = "navidrome")]

mod common;

use std::io::{BufRead, BufReader, Cursor, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use audio_probe::airplay::{Air, Found, MARK, RATE, answer, lossless, question};
use audio_probe::deck::Deck;
use audio_probe::play::{Feed, Offer, Output, Plan, Wire};
use common::plain_flac;

/// What the speaker was told, and the packets it got: number, time, samples.
#[derive(Default)]
struct Heard {
    told: Mutex<Vec<(String, String)>>,
    sound: Mutex<Vec<(u16, u32, Vec<i16>)>>,
    syncs: Mutex<Vec<(u32, u32)>>,
    again: Mutex<Vec<u16>>,
    time_told: AtomicBool,
    refuses: AtomicBool,
    /// It hangs up, and answers nobody: switched off, or out of the house.
    gone: AtomicBool,
    /// Its next answer comes so many milliseconds late.
    late: AtomicU64,
}

/// Reads the samples out of a packet that was not squeezed.
fn samples(body: &[u8]) -> Vec<i16> {
    let bits = |from: usize, count: usize| (from..from + count).fold(0u32, |all, at| all << 1 | u32::from(body[at / 8] >> (7 - at % 8) & 1));
    assert_eq!((bits(0, 3), bits(3, 16), bits(19, 1), bits(20, 2), bits(22, 1)), (1, 0, 1, 0, 1));
    let frames = bits(23, 32) as usize;
    assert_eq!(bits(55 + frames * 32, 3), 7);
    (0..frames * 2).map(|nth| bits(55 + nth * 16, 16) as u16 as i16).collect()
}

fn speaker() -> (Found, Arc<Heard>) {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let to = Found { name: "Kitchen".into(), at: door.local_addr().unwrap(), greets: true, wont: None };
    let heard = Arc::new(Heard::default());
    let its = heard.clone();
    thread::spawn(move || {
        for stream in door.incoming() {
            let (mut stream, its) = (stream.unwrap(), its.clone());
            thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                loop {
                    let mut head = String::new();
                    while !head.ends_with("\r\n\r\n") {
                        if reader.read_line(&mut head).unwrap_or(0) == 0 || its.gone.load(Ordering::SeqCst) {
                            return;
                        }
                    }
                    thread::sleep(Duration::from_millis(its.late.swap(0, Ordering::SeqCst)));
                    let header = |name: &str| head.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(": ")).map(str::to_string);
                    let mut body = vec![0; header("Content-Length").map_or(0, |length| length.parse().unwrap())];
                    reader.read_exact(&mut body).unwrap();
                    let method = head.split(' ').next().unwrap().to_string();
                    let mut more = String::new();
                    if method == "SETUP" {
                        let theirs = header("Transport").unwrap();
                        let port = |name: &str| theirs.split(';').find_map(|part| part.strip_prefix(name)).unwrap().parse::<u16>().unwrap();
                        let (sound, control, timing) = (bound(), bound(), bound());
                        let at = |socket: &UdpSocket| socket.local_addr().unwrap().port();
                        more = format!("Session: 7\r\nTransport: RTP/AVP/UDP;unicast;mode=record;server_port={};control_port={};timing_port={}\r\n", at(&sound), at(&control), at(&timing));
                        listens(its.clone(), sound, control, timing, port("control_port="), port("timing_port="));
                    }
                    let words = head.clone() + &String::from_utf8_lossy(&body);
                    let status = if method == "ANNOUNCE" && its.refuses.load(Ordering::SeqCst) { "453 Not Enough Bandwidth" } else { "200 OK" };
                    its.told.lock().unwrap().push((method, words));
                    stream.write_all(format!("RTSP/1.0 {status}\r\nCSeq: 1\r\n{more}\r\n").as_bytes()).unwrap();
                }
            });
        }
    });
    (to, heard)
}

fn bound() -> UdpSocket {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
    socket
}

fn listens(its: Arc<Heard>, sound: UdpSocket, control: UdpSocket, timing: UdpSocket, controls: u16, times: u16) {
    let here = |port: u16| SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    // It asks for the time, and has to get an answer to its own question.
    let mut ask = [0u8; 32];
    ask[..4].copy_from_slice(&[0x80, 0xd2, 0, 7]);
    ask[24..].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
    timing.send_to(&ask, here(times)).unwrap();
    let heard = its.clone();
    thread::spawn(move || {
        let mut packet = [0; 256];
        for _ in 0..10 {
            if let Ok((32, _)) = timing.recv_from(&mut packet)
                && packet[1] == 0xd3
                && packet[8..16] == [1, 2, 3, 4, 5, 6, 7, 8]
            {
                heard.time_told.store(true, Ordering::SeqCst);
            }
        }
    });
    let heard = its.clone();
    thread::spawn(move || {
        let mut packet = [0; 2048];
        for _ in 0..200 {
            let Ok((length, _)) = control.recv_from(&mut packet) else { continue };
            let four = |at: usize| u32::from_be_bytes(packet[at..at + 4].try_into().unwrap());
            match packet[1] & 0x7f {
                0x54 => {
                    heard.syncs.lock().unwrap().push((four(4), four(16)));
                    // It says that it missed the packet before the last one.
                    let last = heard.sound.lock().unwrap().iter().rev().nth(1).map(|one| one.0);
                    if let Some(last) = last {
                        let mut ask = vec![0x80, 0xd5, 0, 1];
                        ask.extend(last.to_be_bytes());
                        ask.extend(1u16.to_be_bytes());
                        control.send_to(&ask, here(controls)).unwrap();
                    }
                }
                0x56 => {
                    let number = u16::from_be_bytes([packet[6], packet[7]]);
                    let had = heard.sound.lock().unwrap().iter().find(|one| one.0 == number).cloned();
                    assert_eq!(had.unwrap().2, samples(&packet[16..length]));
                    heard.again.lock().unwrap().push(number);
                }
                _ => {}
            }
        }
    });
    thread::spawn(move || {
        let mut packet = [0; 2048];
        // A line can be open for a while before there is music.
        while let Some(length) = (0..60).find_map(|_| sound.recv(&mut packet).ok()) {
            let four = |at: usize| u32::from_be_bytes(packet[at..at + 4].try_into().unwrap());
            its.sound.lock().unwrap().push((u16::from_be_bytes([packet[2], packet[3]]), four(4), samples(&packet[12..length])));
        }
    });
}

const PLAN: Plan = Plan { rate: RATE, device_channels: 2, file_channels: 2, wire: Wire::I16 };

/// Samples that say which they are, never silence: 1, 2, 3 ... as whole 32-bit numbers with 16 bits in them.
fn counted(from: usize, count: usize) -> Vec<i32> {
    (from..from + count).map(|nth| ((nth % 30_000 + 1) as i32) << 16).collect()
}

fn music(heard: &Heard) -> Vec<i16> {
    heard.sound.lock().unwrap().iter().flat_map(|one| one.2.clone()).filter(|sample| *sample != 0).collect()
}

fn until(what: impl Fn() -> bool) -> bool {
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(8) {
        if what() {
            return true;
        }
        thread::sleep(Duration::from_millis(10));
    }
    false
}

fn had(speaker: &Found) -> Arc<Air> {
    let air = Arc::new(Air::default());
    air.know(speaker.clone());
    air
}

#[test]
fn what_is_played_gets_there_as_it_is_and_the_line_stays_for_the_next_song() {
    let (to, heard) = speaker();
    let air = had(&to);
    assert_eq!(air.listed()[0].name, format!("Kitchen{MARK}"));
    air.set_volume("Kitchen (AirPlay)", 50);
    let mut out = air.open("Kitchen (AirPlay)").unwrap();
    let feed = Feed::new(RATE, 2);
    assert_eq!(out.start(&PLAN, feed.clone()).unwrap(), Some(RATE));
    let first = counted(0, 60_000);
    feed.push(&first).unwrap();
    feed.finish().unwrap();
    out.stop();
    // The next song, at once.
    let mut out = air.open("Kitchen (AirPlay)").unwrap();
    let feed = Feed::new(RATE, 2);
    out.start(&PLAN, feed.clone()).unwrap();
    let second = counted(7, 60_000);
    feed.push(&second).unwrap();
    feed.finish().unwrap();
    let wanted: Vec<i16> = first.iter().chain(&second).map(|sample| (sample >> 16) as i16).collect();
    assert!(until(|| music(&heard).len() >= wanted.len()));
    assert_eq!(music(&heard), wanted);
    let told: Vec<String> = heard.told.lock().unwrap().iter().map(|(method, _)| method.clone()).collect();
    assert_eq!(told[..5], ["POST", "ANNOUNCE", "SETUP", "RECORD", "SET_PARAMETER"]);
    assert_eq!(told.iter().filter(|method| *method == "ANNOUNCE").count(), 1);
    assert!(!told.contains(&"FLUSH".to_string()));
    assert!(heard.told.lock().unwrap()[4].1.contains("volume: -15.000000"));
    // The packets follow on in number and time, and the speaker is told the time and which sample is due.
    let sound = heard.sound.lock().unwrap();
    assert!(sound.windows(2).all(|two| two[1].0 == two[0].0.wrapping_add(1) && two[1].1 == two[0].1.wrapping_add(352)));
    drop(sound);
    assert!(heard.time_told.load(Ordering::SeqCst));
    assert!(heard.syncs.lock().unwrap().iter().all(|(plays, due)| due.wrapping_sub(*plays) == 77_175));
    assert!(until(|| !heard.again.lock().unwrap().is_empty()), "a packet that got lost comes again");
    air.set_volume("Kitchen (AirPlay)", 0);
    assert!(until(|| heard.told.lock().unwrap().iter().any(|(_, words)| words.contains("volume: -144.000000"))));
    let kept = Air::default();
    kept.had_volumes(&air.volumes());
    assert_eq!((kept.volume("Kitchen"), kept.volume("Bath (AirPlay)")), (0, 35));
    air.let_go();
    assert!(until(|| heard.told.lock().unwrap().last().unwrap().0 == "TEARDOWN"));
}

#[test]
fn a_pause_is_heard_at_once_and_loses_nothing() {
    let (to, heard) = speaker();
    let air = had(&to);
    let mut out = air.open("Kitchen (AirPlay)").unwrap();
    let feed = Feed::new(RATE, 2);
    out.start(&PLAN, feed.clone()).unwrap();
    let all = counted(0, 150_000);
    let pushes = { let (feed, all) = (feed.clone(), all.clone()); thread::spawn(move || feed.push(&all).and_then(|()| feed.finish())) };
    assert!(until(|| music(&heard).len() > 60_000));
    feed.hold();
    assert!(until(|| heard.told.lock().unwrap().iter().any(|(method, _)| method == "FLUSH")));
    thread::sleep(Duration::from_millis(100));
    let before = music(&heard).len();
    thread::sleep(Duration::from_millis(300));
    assert_eq!(music(&heard).len(), before, "nothing is sent in a pause");
    // Less than two seconds had gone out, so nobody has heard any of it: it all comes again, and then the rest.
    feed.go_on();
    pushes.join().unwrap().unwrap();
    assert!(until(|| music(&heard).len() >= before + all.len()));
    let wanted: Vec<i16> = all.iter().map(|sample| (sample >> 16) as i16).collect();
    assert_eq!(music(&heard)[before..], wanted);
    assert_eq!(feed.gaps(), 0);
}

#[test]
fn after_a_jump_nothing_of_the_old_place_is_heard() {
    let (to, heard) = speaker();
    let air = had(&to);
    let mut out = air.open("Kitchen (AirPlay)").unwrap();
    let feed = Feed::new(RATE, 2);
    out.start(&PLAN, feed.clone()).unwrap();
    feed.push(&counted(0, 80_000)).unwrap();
    assert!(until(|| music(&heard).len() > 30_000));
    feed.flush();
    feed.refill();
    assert!(until(|| heard.told.lock().unwrap().iter().any(|(method, _)| method == "FLUSH")));
    thread::sleep(Duration::from_millis(100));
    let before = music(&heard).len();
    feed.push(&vec![-(5i32 << 16); 40_000]).unwrap();
    feed.finish().unwrap();
    assert!(until(|| music(&heard).len() >= before + 40_000));
    assert!(music(&heard)[before..].iter().all(|sample| *sample == -5));
}

/// A PC that slept, or a network that stood still. What was due meanwhile would come too late to be heard.
#[test]
fn after_a_long_stop_the_music_goes_on_where_it_was() {
    let (to, heard) = speaker();
    let air = had(&to);
    let mut out = air.open("Kitchen (AirPlay)").unwrap();
    let feed = Feed::new(RATE, 2);
    out.start(&PLAN, feed.clone()).unwrap();
    let all = counted(0, 5 * 2 * RATE as usize);
    let pushes = { let (feed, all) = (feed.clone(), all.clone()); thread::spawn(move || feed.push(&all).and_then(|()| feed.finish())) };
    assert!(until(|| music(&heard).len() > 40_000));
    heard.late.store(4_000, Ordering::SeqCst);
    assert!(until(|| heard.told.lock().unwrap().iter().any(|(method, _)| method == "FLUSH")), "it began anew");
    let sent = music(&heard).len();
    assert!(sent < 3 * 2 * RATE as usize, "{sent} samples: nothing was sent that nobody can hear");
    pushes.join().unwrap().unwrap();
    assert!(until(|| music(&heard).len() >= all.len()));
    let wanted: Vec<i16> = all.iter().map(|sample| (sample >> 16) as i16).collect();
    assert_eq!(music(&heard), wanted);
}

/// It would come out of the computer itself otherwise, with everybody asleep or out.
#[test]
fn a_song_waits_when_its_speaker_goes_away() {
    let (to, heard) = speaker();
    let air = had(&to);
    let airs = air.clone();
    let deck = Deck::new(Box::new(move || Ok((Box::new(airs.open("Kitchen (AirPlay)").unwrap()) as Box<dyn Output>, None))));
    let file = plain_flac(&counted(0, 12 * 2 * RATE as usize).iter().map(|sample| sample >> 16).collect::<Vec<_>>(), 2, 4096).0;
    let play = || deck.play("a song", Box::new(Cursor::new(file.clone())), Arc::default());
    assert_eq!(play()["then"], "engine");
    assert!(until(|| music(&heard).len() > 3 * 2 * RATE as usize));
    assert!(deck.told(0)["waits_for"].is_null());
    heard.gone.store(true, Ordering::SeqCst);
    assert!(until(|| deck.told(0)["state"] == "failed"));
    let told = deck.told(0);
    assert_eq!((told["device_lost"].clone(), told["waits_for"].clone()), (true.into(), "Kitchen".into()));
    // It goes on from what was heard of it. The speaker had two seconds more.
    let (at, sent) = (told["at"].as_f64().unwrap(), music(&heard).len() as f64 / 2.0 / f64::from(RATE));
    assert!((sent - 2.0 - at).abs() < 0.3, "{at}, and {sent} were sent");
    // It is still gone, and then it is back.
    let answer = play();
    assert_eq!((answer["then"].clone(), answer["waits_for"].clone()), ("waits".into(), "Kitchen".into()));
    assert!(answer["said"].as_str().unwrap().contains("Kitchen could not be had"), "{answer}");
    heard.gone.store(false, Ordering::SeqCst);
    assert_eq!(play()["then"], "engine");
    assert!(deck.told(0)["waits_for"].is_null());
    // One that nobody knows of any more is not passed over for the computer's own output either.
    let why = air.open("Bath (AirPlay)").unwrap().start(&PLAN, Feed::new(RATE, 2)).unwrap_err();
    assert_eq!(why, "Bath could not be had: it is not on this network any more");
}

/// The sound card of this computer: it takes the music in its own time.
#[derive(Default)]
struct Card(Option<(Arc<AtomicBool>, thread::JoinHandle<()>)>);

impl Output for Card {
    fn name(&self) -> String {
        "Card".to_string()
    }
    fn offers(&self) -> Result<Vec<Offer>, String> {
        Ok(vec![Offer { channels: 2, min_rate: RATE, max_rate: RATE, wire: Wire::I16 }])
    }
    fn start(&mut self, _plan: &Plan, feed: Arc<Feed>) -> Result<Option<u32>, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let stops = stop.clone();
        let takes = thread::spawn(move || {
            let (began, mut taken) = (Instant::now(), 0);
            while !stops.load(Ordering::SeqCst) {
                let due = (began.elapsed().as_secs_f64() * f64::from(RATE)) as usize * 2;
                feed.pull_i16(&mut vec![0; due - taken], Instant::now());
                taken = due;
                thread::sleep(Duration::from_millis(5));
            }
        });
        self.0 = Some((stop, takes));
        Ok(Some(RATE))
    }
    fn stop(&mut self) {
        if let Some((stop, takes)) = self.0.take() {
            stop.store(true, Ordering::SeqCst);
            let _ = takes.join();
        }
    }
}

#[test]
fn a_song_goes_over_to_the_speaker_and_the_speaker_is_silent_as_soon_as_it_is_back() {
    let (to, heard) = speaker();
    let air = had(&to);
    air.reach("Kitchen (AirPlay)").unwrap();
    assert!(air.reach("Bath (AirPlay)").unwrap_err().contains("not on this network"));
    let there = Arc::new(AtomicBool::new(false));
    let (speaks, airs) = (there.clone(), air.clone());
    let deck = Deck::new(Box::new(move || {
        let out: Box<dyn Output> = if speaks.load(Ordering::SeqCst) { Box::new(airs.open("Kitchen (AirPlay)").unwrap()) } else { Box::new(Card::default()) };
        Ok((out, None))
    }));
    let song = plain_flac(&counted(0, 20 * 2 * RATE as usize).iter().map(|sample| sample >> 16).collect::<Vec<_>>(), 2, 4096).0;
    deck.play("a song", Box::new(Cursor::new(song)), Arc::default());
    let at = || deck.told(0)["at"].as_f64().unwrap();
    let flushes = || heard.told.lock().unwrap().iter().filter(|(method, _)| method == "FLUSH").count();
    thread::sleep(Duration::from_millis(800));
    there.store(true, Ordering::SeqCst);
    deck.move_there();
    assert!(until(|| music(&heard).len() > 3 * 2 * RATE as usize), "{} samples, {}", music(&heard).len(), deck.told(0));
    // It got the song from about where it was then, once, in one piece.
    let got = music(&heard);
    let wanted: Vec<i16> = counted(0, 20 * 2 * RATE as usize).iter().map(|sample| (sample >> 16) as i16).collect();
    assert!((0..30_000).step_by(2).any(|from| wanted[from..].starts_with(&got)), "the song as it is, from a place in it");
    assert_eq!(flushes(), 0);

    there.store(false, Ordering::SeqCst);
    let (was, began) = (at(), Instant::now());
    deck.move_there();
    assert!(until(|| flushes() == 1), "the speaker is hushed");
    assert!(began.elapsed() < Duration::from_millis(1500));
    let had = music(&heard).len();
    thread::sleep(Duration::from_millis(500));
    assert_eq!(music(&heard).len(), had, "it gets no more");
    assert!((at() - was - began.elapsed().as_secs_f64()).abs() < 0.12, "{was}, then {}", at());
}

#[test]
fn a_speaker_that_does_not_want_says_why() {
    let (to, heard) = speaker();
    heard.refuses.store(true, Ordering::SeqCst);
    let why = had(&to).open("Kitchen (AirPlay)").unwrap().start(&PLAN, Feed::new(RATE, 2)).unwrap_err();
    assert_eq!(why, "Kitchen could not be had: something else plays on it");
    let gone = Found { at: "127.0.0.1:1".parse().unwrap(), ..to };
    let why = had(&gone).open("Kitchen (AirPlay)").unwrap().start(&PLAN, Feed::new(RATE, 2)).unwrap_err();
    assert_eq!(why, "Kitchen could not be had: it does not answer");
}

#[test]
fn an_answer_on_the_network_names_the_speakers() {
    let part = |name: &str| [&[name.len() as u8][..], name.as_bytes()].concat();
    let mut packet = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 3];
    let service = [part("_raop"), part("_tcp"), part("local"), vec![0]].concat();
    packet.extend(&service);
    let instance = [part("0011AABB@Living Room"), vec![0xc0, 12]].concat();
    packet.extend([0, 12, 0, 1, 0, 0, 0, 10, 0, instance.len() as u8]);
    let at = packet.len() as u8;
    packet.extend(&instance);
    let txt = [part("et=0,4"), part("cn=0,1"), part("am=One")].concat();
    packet.extend([0xc0, at, 0, 16, 0x80, 1, 0, 0, 0, 10, 0, txt.len() as u8]);
    packet.extend(&txt);
    let host = [part("speaker"), part("local"), vec![0]].concat();
    packet.extend([0xc0, at, 0, 33, 0x80, 1, 0, 0, 0, 10, 0, 6 + host.len() as u8, 0, 0, 0, 0, 0x1b, 0x58]);
    let named = packet.len() as u8;
    packet.extend(&host);
    packet.extend([0xc0, named, 0, 1, 0x80, 1, 0, 0, 0, 10, 0, 4, 10, 0, 0, 9]);
    let from = Ipv4Addr::new(10, 0, 0, 8);
    let living = Found { name: "Living Room".into(), at: "10.0.0.9:7000".parse().unwrap(), greets: true, wont: None };
    assert_eq!(answer(&packet, from), [living.clone()]);
    // Without its address it is where the answer came from, and one that is cut off harms nobody.
    assert_eq!(answer(&packet[..packet.len() - 16], from), [Found { at: "10.0.0.8:7000".parse().unwrap(), ..living }]);
    for length in 0..packet.len() {
        answer(&packet[..length], from);
    }
    answer(&[0xc0; 64], from);
    let locked: Vec<u8> = String::from_utf8_lossy(&packet).contains("et=0,4").then(|| packet.iter().copied().collect()).unwrap();
    let locked = { let mut locked = locked; let at = locked.windows(6).position(|six| six == b"et=0,4").unwrap(); locked[at..at + 6].copy_from_slice(b"et=1,4"); locked };
    assert!(answer(&locked, from)[0].wont.is_some());
    assert!(question().ends_with(&[0, 12, 0x80, 1]));
}

#[test]
fn samples_are_written_as_they_are() {
    let some: Vec<i16> = (0..704).map(|nth| (nth * 91 - 32_000) as i16).collect();
    assert_eq!(samples(&lossless(&some)), some);
}

/// Plays noise to a real receiver. What it wrote down is compared by the script.
#[test]
#[ignore = "needs tools/nas-try-airplay.sh"]
fn to_a_real_receiver() {
    // Its answer got lost: nobody has the time to answer here. It is found all the same when it is to be played to.
    let air = Arc::new(Air::default());
    assert!(air.look(Duration::ZERO) && air.found().is_empty() && !air.is_due());
    assert!(air.open(&format!("Pretend Kitchen{MARK}")).is_some(), "the music would go to the computer's own output");
    let air = Arc::new(Air::default());
    assert!(air.look(Duration::from_secs(4)));
    println!("found: {:?}", air.found());
    let name = air.listed().first().expect("a speaker").name.clone();
    air.set_volume(&name, 100);
    let mut out = air.open(&name).unwrap();
    let feed = Feed::new(RATE, 2);
    out.start(&PLAN, feed.clone()).unwrap();
    let mut state = 1u32;
    let noise: Vec<i32> = (0..RATE as usize * 2 * 12).map(|_| { state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (state >> 16 << 16) as i32 / 8 & !0xffff }).collect();
    std::fs::write("/out/sent.raw", noise.iter().flat_map(|sample| ((sample >> 16) as i16).to_le_bytes()).collect::<Vec<u8>>()).unwrap();
    let pushes = { let (feed, noise) = (feed.clone(), noise.clone()); thread::spawn(move || feed.push(&noise).and_then(|()| feed.finish())) };
    thread::sleep(Duration::from_secs(6));
    feed.hold();
    thread::sleep(Duration::from_secs(2));
    feed.go_on();
    pushes.join().unwrap().unwrap();
    out.stop();
    thread::sleep(Duration::from_secs(5));
    air.let_go();
    thread::sleep(Duration::from_secs(1));
    assert_eq!(feed.failure(), None);
}
