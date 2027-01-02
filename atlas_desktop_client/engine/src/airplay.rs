//! AirPlay: a speaker in the house as one more sound output. The Mac has Apple's own way for it. This is the one for Windows,
//! which has none, and it is written from what is known in public of AirPlay's first form (RAOP), which Apple's own speakers,
//! Sonos and most others still take beside the newer one.
//!
//! - `Air::look` asks the network which speakers there are (mDNS, `_raop._tcp`). It asks from a port of its own, so that the
//!   answers come straight back and nothing has to be opened in Windows' firewall.
//! - `Speaker` is a `play::Output`, so everything that plays goes through it as through any device. It takes 44.1 kHz with
//!   16 bits and two channels, and nothing else: the engine takes a song there first, as it does for AirPods.
//! - The samples go out as they are, in Apple's lossless form without the squeezing. What the speaker does with them is its own
//!   business, and it follows its own clock, so nothing here is called bit-perfect.
//! - A speaker plays what it gets two seconds later. A pause and a jump are said to it, so they are heard at once. What was sent
//!   and not heard by then is sent again when the music goes on.
//! - The line stays open from song to song, and for `RESTS` after the last one.
//! - A speaker that goes away leaves the song waiting (`Output::waits_for`): it does not come out of the computer instead.
//!
//! What needs a password or a pairing is not done, and the speaker says so in the list. No test ever sends to a real speaker:
//! they stand in the family's rooms. `tests/airplay.rs` has a pretend one, and `tools/nas-try-airplay.sh` a real receiver
//! (shairport-sync) on a network of its own.

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::awake;
use crate::play::{Feed, Listed, Offer, Output, Plan, Wire};
use crate::source::lock;

/// What stands behind a speaker's name in the list of outputs.
pub const MARK: &str = " (AirPlay)";
pub const RATE: u32 = 44_100;
/// Frames in one packet. Every receiver takes this many.
const FRAMES: usize = 352;
/// How long after it is sent a sample is heard, in frames, and how much of that every receiver adds by itself.
const LATE: u32 = 88_200;
const ADDED: u32 = 11_025;
/// How long the line stays open with nothing to play.
const RESTS: Duration = Duration::from_secs(20);
/// Packets that are kept, to be sent again when one got lost: five seconds.
const KEPT: usize = 640;
/// How long a speaker is given to answer.
const PATIENCE: Duration = Duration::from_secs(6);
/// What is sent this many frames later than it was due comes too late to be heard, or nearly.
const TOO_LATE: u64 = LATE as u64 * 3 / 4;
/// How loud a speaker is when ATLAS plays to it the first time, out of 100. A room should not be frightened.
pub const FIRST_VOLUME: u32 = 35;


// ---- Which speakers there are

/// A speaker that answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub at: SocketAddr,
    /// It wants a key to be shown before anything else (`/auth-setup`). Whose it is doesn't matter to it.
    pub greets: bool,
    /// Why nothing can be played to it, when that is so.
    pub wont: Option<&'static str>,
}

const ASKED: &str = "_raop._tcp.local";

fn put_name(out: &mut Vec<u8>, name: &str) {
    for part in name.split('.') {
        out.push(part.len().min(63) as u8);
        out.extend(&part.as_bytes()[..part.len().min(63)]);
    }
    out.push(0);
}

/// The question: who has this service?
pub fn question() -> Vec<u8> {
    let mut out = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    put_name(&mut out, ASKED);
    // A pointer record, and the answer straight to whoever asks.
    out.extend([0, 12, 0x80, 1]);
    out
}

/// Reads a name in an answer, and says where it ends. A name may go on elsewhere in the packet.
fn name_at(packet: &[u8], mut at: usize) -> Option<(Vec<Vec<u8>>, usize)> {
    let (mut parts, mut end, mut hops) = (Vec::new(), None, 0);
    loop {
        let length = *packet.get(at)? as usize;
        if length == 0 {
            return Some((parts, end.unwrap_or(at + 1)));
        }
        if length & 0xc0 == 0xc0 {
            let to = (length & 0x3f) << 8 | *packet.get(at + 1)? as usize;
            end.get_or_insert(at + 2);
            hops += 1;
            if hops > 16 {
                return None;
            }
            at = to;
            continue;
        }
        parts.push(packet.get(at + 1..at + 1 + length)?.to_vec());
        at += 1 + length;
    }
}

fn small(name: &[Vec<u8>]) -> Vec<Vec<u8>> {
    name.iter().map(|part| part.to_ascii_lowercase()).collect()
}

/// The speakers in one answer. `from` is where it came from: the speaker is there when the answer doesn't say otherwise.
pub fn answer(packet: &[u8], from: Ipv4Addr) -> Vec<Found> {
    read_answer(packet, from).unwrap_or_default()
}

fn read_answer(packet: &[u8], from: Ipv4Addr) -> Option<Vec<Found>> {
    let two = |at: usize| Some(u16::from_be_bytes([*packet.get(at)?, *packet.get(at + 1)?]));
    let (questions, records) = (two(4)?, usize::from(two(6)?) + usize::from(two(8)?) + usize::from(two(10)?));
    let mut at = 12;
    for _ in 0..questions {
        at = name_at(packet, at)?.1 + 4;
    }
    let (mut places, mut says, mut hosts) = (Vec::new(), HashMap::new(), HashMap::new());
    for _ in 0..records {
        // One that is cut off ends the reading, and what was read counts.
        let Some((name, next)) = name_at(packet, at) else { break };
        let (Some(kind), Some(length)) = (two(next), two(next + 8)) else { break };
        let (data, end) = (next + 10, next + 10 + usize::from(length));
        let Some(body) = packet.get(data..end) else { break };
        match kind {
            1 if body.len() == 4 => {
                hosts.insert(small(&name), Ipv4Addr::new(body[0], body[1], body[2], body[3]));
            }
            16 => {
                let (mut words, mut at) = (HashMap::new(), 0);
                while let Some(length) = body.get(at).map(|length| usize::from(*length)) {
                    let word = String::from_utf8_lossy(body.get(at + 1..at + 1 + length).unwrap_or_default()).into_owned();
                    if let Some((key, value)) = word.split_once('=') {
                        words.insert(key.to_ascii_lowercase(), value.to_string());
                    }
                    at += 1 + length;
                }
                says.insert(small(&name), words);
            }
            33 if body.len() > 6 => {
                if let Some((host, _)) = name_at(packet, data + 6) {
                    places.push((name, small(&host), u16::from_be_bytes([body[4], body[5]])));
                }
            }
            _ => {}
        }
        at = end;
    }
    let ours = |name: &[Vec<u8>]| small(name).get(1..).is_some_and(|rest| rest == [b"_raop".to_vec(), b"_tcp".to_vec(), b"local".to_vec()]);
    let found = places.into_iter().filter(|(name, ..)| ours(name)).map(|(name, host, port)| {
        let called = String::from_utf8_lossy(&name[0]).into_owned();
        // "AABBCCDDEEFF@Kitchen"
        let called = called.split_once('@').map_or(called.clone(), |(_, called)| called.to_string());
        let none = HashMap::new();
        let words = says.get(&small(&name)).unwrap_or(&none);
        let has = |key: &str, what: &str| words.get(key).map(|list| list.split(',').any(|one| one.trim() == what));
        let wont = if words.get("pw").is_some_and(|pw| pw == "true" || pw == "1") {
            Some("It asks for a password, which ATLAS can't give")
        } else if has("et", "0") == Some(false) || has("cn", "1") == Some(false) {
            Some("It only takes a kind of AirPlay that ATLAS doesn't have")
        } else {
            None
        };
        Found { name: called, at: SocketAddr::new(IpAddr::V4(hosts.get(&host).copied().unwrap_or(from)), port), greets: has("et", "4") == Some(true), wont }
    });
    Some(found.collect())
}

/// This computer's own addresses, one for each network it is in.
fn own_addresses() -> Vec<Ipv4Addr> {
    let mut own: Vec<Ipv4Addr> = Vec::new();
    // Nothing is sent by this: it only asks which way something would go.
    let out = UdpSocket::bind("0.0.0.0:0").and_then(|socket| socket.connect("224.0.0.251:5353").and_then(|()| socket.local_addr()));
    let named = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).ok().and_then(|name| std::net::ToSocketAddrs::to_socket_addrs(&(name.as_str(), 0)).ok()).into_iter().flatten();
    for at in out.into_iter().chain(named) {
        if let IpAddr::V4(at) = at.ip()
            && !at.is_loopback()
            && !at.is_unspecified()
            && !own.contains(&at)
        {
            own.push(at);
        }
    }
    own
}

/// Has the question to everybody go out by this network. Else Windows picks one, and that may be a VPN.
#[cfg(target_os = "windows")]
fn goes_out_by(socket: &UdpSocket, own: Ipv4Addr) {
    use std::os::windows::io::AsRawSocket;
    use windows::Win32::Networking::WinSock::{IP_MULTICAST_IF, IPPROTO_IP, SOCKET, setsockopt};
    unsafe { setsockopt(SOCKET(socket.as_raw_socket() as usize), IPPROTO_IP.0, IP_MULTICAST_IF, Some(&own.octets())) };
}

/// Elsewhere the address it is bound to does that.
#[cfg(not(target_os = "windows"))]
fn goes_out_by(_socket: &UdpSocket, _own: Ipv4Addr) {}

/// Asks all networks this computer is in, and listens for so long.
fn ask_around(wait: Duration) -> Vec<Found> {
    let sockets: Vec<UdpSocket> = own_addresses().into_iter().filter_map(|own| UdpSocket::bind((own, 0)).ok().inspect(|socket| goes_out_by(socket, own))).collect();
    let (began, mut found) = (Instant::now(), Vec::<Found>::new());
    for socket in &sockets {
        let _ = socket.set_read_timeout(Some(Duration::from_millis(40)));
    }
    let mut asked = 0;
    while began.elapsed() < wait && !sockets.is_empty() {
        // Twice: such a question can get lost.
        if asked < 2 && began.elapsed() >= wait / 3 * asked {
            asked += 1;
            for socket in &sockets {
                let _ = socket.send_to(&question(), "224.0.0.251:5353");
            }
        }
        let mut packet = [0; 9000];
        for socket in &sockets {
            if let Ok((length, SocketAddr::V4(from))) = socket.recv_from(&mut packet) {
                for one in answer(&packet[..length], *from.ip()) {
                    if !found.iter().any(|had| had.name == one.name) {
                        found.push(one);
                    }
                }
            }
        }
    }
    found.sort_by_key(|one| one.name.to_lowercase());
    found
}

/// The one that ATLAS has while it runs: whatever plays, there is one line to one speaker.
pub fn air() -> &'static Arc<Air> {
    static AIR: OnceLock<Arc<Air>> = OnceLock::new();
    AIR.get_or_init(Arc::default)
}

/// The speakers of the house, and the line to the one that plays.
#[derive(Default)]
pub struct Air {
    found: Mutex<Vec<Found>>,
    looked: Mutex<Option<Instant>>,
    /// Held while the network is asked: one look at a time.
    looks: Mutex<()>,
    /// One for each speaker that played lately: while a song goes from one to another, both are open.
    lines: Mutex<Vec<Arc<Line>>>,
    /// How loud each speaker is, out of 100, by its name.
    loud: Mutex<HashMap<String, u32>>,
}

impl Air {
    /// Whether it is time to look again: the last look is half a minute old.
    pub fn is_due(&self) -> bool {
        lock(&self.looked).is_none_or(|at| at.elapsed() >= Duration::from_secs(30))
    }

    /// Looks for speakers, unless it did so just now. Takes as long as `wait`. True when it looked.
    pub fn look(&self, wait: Duration) -> bool {
        let Ok(_one) = self.looks.try_lock() else { return false };
        let is_due = self.is_due();
        if is_due {
            self.ask(wait);
        }
        is_due
    }

    /// Asks the network, whenever it was asked last. `looks` is held.
    fn ask(&self, wait: Duration) {
        let found = ask_around(wait);
        // The one that plays stays in the list, also when its answer got lost.
        let open: Vec<Found> = lock(&self.lines).iter().filter(|line| line.is_open()).map(|line| line.to.clone()).collect();
        let mut all = lock(&self.found);
        *all = found;
        for one in open {
            if !all.iter().any(|other| other.name == one.name) {
                all.push(one);
            }
        }
        drop(all);
        *lock(&self.looked) = Some(Instant::now());
    }

    /// Tells it of a speaker without looking.
    pub fn know(&self, one: Found) {
        lock(&self.found).push(one);
    }

    pub fn found(&self) -> Vec<Found> {
        lock(&self.found).clone()
    }

    /// The speakers that can be played to, as sound outputs.
    pub fn listed(&self) -> Vec<Listed> {
        let speakers = self.found().into_iter().filter(|one| one.wont.is_none());
        speakers.map(|one| Listed { name: one.name + MARK, is_default: false, rate_now: Ok(RATE), offers: Ok(offers()) }).collect()
    }

    /// The speaker of this name, as `listed` gives it, to play to. One that isn't known is looked for, also when the last look was
    /// just now: its answer to that one can have got lost. One that does not answer then is a speaker too, which can't be had: the
    /// song is to wait for it, and not to go to this computer's own output.
    pub fn open(self: &Arc<Self>, name: &str) -> Option<Speaker> {
        let called = name.strip_suffix(MARK)?;
        let known = || self.found().into_iter().find(|one| one.name == called && one.wont.is_none());
        let to = known().or_else(|| {
            let _one = lock(&self.looks);
            // A look that was under way may have found it.
            known().or_else(|| {
                self.ask(Duration::from_millis(1500));
                known()
            })
        });
        let gone = || Found { name: called.to_string(), at: (Ipv4Addr::UNSPECIFIED, 0).into(), greets: false, wont: Some("it is not on this network any more") };
        let to = to.unwrap_or_else(gone);
        Some(Speaker { air: self.clone(), to, line: None })
    }

    /// How loud a speaker is, out of 100.
    pub fn volume(&self, name: &str) -> u32 {
        lock(&self.loud).get(name.trim_end_matches(MARK)).copied().unwrap_or(FIRST_VOLUME)
    }

    /// Makes a speaker this loud, also when it plays now.
    pub fn set_volume(&self, name: &str, percent: u32) {
        let (name, percent) = (name.trim_end_matches(MARK), percent.min(100));
        lock(&self.loud).insert(name.to_string(), percent);
        for line in lock(&self.lines).iter().filter(|line| line.to.name == name) {
            line.loud.store(percent, Ordering::Relaxed);
        }
    }

    /// The volumes, to be kept, and as they were kept.
    pub fn volumes(&self) -> String {
        serde_json::to_string(&*lock(&self.loud)).unwrap_or_default()
    }

    pub fn had_volumes(&self, kept: &str) {
        let kept: HashMap<String, u32> = serde_json::from_str(kept).unwrap_or_default();
        *lock(&self.loud) = kept.into_iter().map(|(name, percent)| (name, percent.min(100))).collect();
    }

    /// Whether this speaker can be played to: the line to it is open then, and waits for the song. Nothing is heard yet. It takes a
    /// moment. An error is why not: a sentence without its full stop.
    pub fn reach(self: &Arc<Self>, name: &str) -> Result<(), String> {
        let speaker = self.open(name).ok_or("it is no speaker")?;
        self.line_to(&speaker.to).map(|_| ())
    }

    /// Lets go of the speakers, for when ATLAS closes.
    pub fn let_go(&self) {
        for line in lock(&self.lines).drain(..) {
            line.close();
        }
    }

    fn line_to(&self, to: &Found) -> Result<Arc<Line>, String> {
        if let Some(why) = to.wont {
            return Err(format!("{} could not be had: {why}", to.name));
        }
        let mut lines = lock(&self.lines);
        lines.retain(|line| line.is_open());
        // By its name: a second line to a speaker that has one would throw the first one out.
        if let Some(open) = lines.iter().find(|line| line.to.name == to.name) {
            return Ok(open.clone());
        }
        let loud = lock(&self.loud).get(&to.name).copied().unwrap_or(FIRST_VOLUME);
        let new = Line::open(to, loud).map_err(|why| format!("{} could not be had: {why}", to.name))?;
        lines.push(new.clone());
        Ok(new)
    }
}

fn offers() -> Vec<Offer> {
    vec![Offer { channels: 2, min_rate: RATE, max_rate: RATE, wire: Wire::I16 }]
}

/// A speaker, as the engine plays to any device.
pub struct Speaker {
    air: Arc<Air>,
    to: Found,
    line: Option<Arc<Line>>,
}

impl Output for Speaker {
    fn name(&self) -> String {
        self.to.name.clone() + MARK
    }

    fn offers(&self) -> Result<Vec<Offer>, String> {
        Ok(offers())
    }

    fn start(&mut self, plan: &Plan, feed: Arc<Feed>) -> Result<Option<u32>, String> {
        if plan.rate != RATE || plan.device_channels != 2 {
            return Err("AirPlay takes 44.1 kHz in stereo and nothing else".to_string());
        }
        let line = self.air.line_to(&self.to)?;
        line.play(Some(feed));
        self.line = Some(line);
        Ok(Some(RATE))
    }

    fn stop(&mut self) {
        // What was sent is played to its end, and the line stays for the next song.
        if let Some(line) = self.line.take() {
            line.play(None);
        }
    }

    fn rate_now(&self) -> Option<u32> {
        Some(RATE)
    }

    fn late(&self) -> Duration {
        Duration::from_secs(u64::from(LATE / RATE))
    }

    fn waits_for(&self) -> Option<String> {
        Some(self.to.name.clone())
    }

    fn never_exact(&self) -> Option<&'static str> {
        Some("over AirPlay the speaker follows its own clock")
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        self.stop();
    }
}

// ---- What goes over the line

/// One packet's worth of samples in Apple's lossless form, as they are: with the mark that says that nothing was squeezed.
pub fn lossless(samples: &[i16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(samples.len() * 2 + 8);
    let (mut held, mut bits) = (0u64, 0u32);
    let mut put = |value: u32, count: u32, out: &mut Vec<u8>| {
        held = held << count | u64::from(value);
        bits += count;
        while bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
        held &= (1 << bits) - 1;
    };
    // Two channels, their number, nothing, the count of frames comes, no bits are left out, and not squeezed.
    for (value, count) in [(1, 3), (0, 4), (0, 12), (1, 1), (0, 2), (1, 1), ((samples.len() / 2) as u32, 32)] {
        put(value, count, &mut out);
    }
    for sample in samples {
        put(u32::from(*sample as u16), 16, &mut out);
    }
    // The end, and zeros up to a whole byte.
    put(7, 3, &mut out);
    put(0, 7, &mut out);
    out
}

/// The time as these packets have it: seconds since 1900 above, and parts of a second below. It never jumps, whatever is done to
/// the clock of the computer.
fn clock() -> u64 {
    static BEGAN: OnceLock<(Instant, Duration)> = OnceLock::new();
    let (at, since) = BEGAN.get_or_init(|| (Instant::now(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()));
    let now = *since + at.elapsed();
    (now.as_secs() + 2_208_988_800) << 32 | (u64::from(now.subsec_nanos()) << 32) / 1_000_000_000
}

fn random<const N: usize>() -> [u8; N] {
    let mut out = [0; N];
    let _ = getrandom::fill(&mut out);
    out
}

fn decibels(percent: u32) -> f64 {
    if percent == 0 { -144.0 } else { f64::from(percent.min(100)) * 0.3 - 30.0 }
}

/// What a speaker answered.
struct Reply {
    status: u32,
    headers: HashMap<String, String>,
}

/// The line on which a speaker is told what to do.
struct Talk {
    stream: BufReader<TcpStream>,
    number: u32,
    url: String,
    session: Option<String>,
    who: String,
    remote: u32,
}

impl Talk {
    fn ask(&mut self, method: &str, at: Option<&str>, more: &[(&str, String)], body: &[u8]) -> Result<Reply, String> {
        self.number += 1;
        let mut out = format!(
            "{method} {} RTSP/1.0\r\nCSeq: {}\r\nUser-Agent: AirPlay/550.10\r\nDACP-ID: {}\r\nClient-Instance: {}\r\nActive-Remote: {}\r\n",
            at.unwrap_or(&self.url),
            self.number,
            self.who,
            self.who,
            self.remote
        );
        if let Some(session) = &self.session {
            out += &format!("Session: {session}\r\n");
        }
        for (name, value) in more {
            out += &format!("{name}: {value}\r\n");
        }
        if !body.is_empty() {
            out += &format!("Content-Length: {}\r\n", body.len());
        }
        let mut out = (out + "\r\n").into_bytes();
        out.extend(body);
        self.stream.get_mut().write_all(&out).map_err(|_| "the line broke".to_string())?;
        let mut line = String::new();
        let mut next = |stream: &mut BufReader<TcpStream>| -> Result<String, String> {
            line.clear();
            match stream.read_line(&mut line) {
                Ok(0) => Err("it hung up".to_string()),
                Ok(_) => Ok(line.trim_end().to_string()),
                Err(_) => Err("it did not answer".to_string()),
            }
        };
        let first = next(&mut self.stream)?;
        let status = first.split(' ').nth(1).and_then(|status| status.parse().ok()).ok_or("it answered something else than AirPlay")?;
        let mut headers = HashMap::new();
        loop {
            let line = next(&mut self.stream)?;
            if line.is_empty() {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
            }
        }
        let length = headers.get("content-length").and_then(|length| length.parse::<u64>().ok()).unwrap_or(0).min(1 << 20);
        std::io::copy(&mut self.stream.by_ref().take(length), &mut std::io::sink()).map_err(|_| "it did not answer".to_string())?;
        Ok(Reply { status, headers })
    }

    fn must(&mut self, method: &str, at: Option<&str>, more: &[(&str, String)], body: &[u8]) -> Result<Reply, String> {
        let reply = self.ask(method, at, more, body)?;
        match reply.status {
            200 => Ok(reply),
            401 => Err("it asks for a password".to_string()),
            403 | 470 => Err("it lets only devices in that it knows. In Apple's Home app, Speaker access has to be \"Everyone on the same network\"".to_string()),
            453 => Err("something else plays on it".to_string()),
            other => Err(format!("it answered {method} with {other}")),
        }
    }

    fn volume(&mut self, percent: u32) -> Result<(), String> {
        let words = format!("volume: {:.6}\r\n", decibels(percent));
        self.ask("SET_PARAMETER", None, &[("Content-Type", "text/parameters".to_string())], words.as_bytes()).map(|_| ())
    }
}

/// A speaker that is had: the talk with it, and the threads that send to it.
struct Line {
    to: Found,
    feed: Mutex<Option<Arc<Feed>>>,
    loud: AtomicU32,
    open: AtomicBool,
    /// The packets that went out last, by their numbers.
    kept: Mutex<VecDeque<(u16, Vec<u8>)>>,
}

impl Line {
    fn is_open(&self) -> bool {
        self.open.load(Ordering::SeqCst)
    }

    fn close(&self) {
        self.open.store(false, Ordering::SeqCst);
    }

    /// What it plays from now on. None: what was sent is played to its end, and then it waits.
    fn play(&self, feed: Option<Arc<Feed>>) {
        *lock(&self.feed) = feed;
    }

    fn open(to: &Found, loud: u32) -> Result<Arc<Line>, String> {
        let stream = TcpStream::connect_timeout(&to.at, PATIENCE).map_err(|_| "it does not answer".to_string())?;
        let _ = stream.set_read_timeout(Some(PATIENCE));
        let _ = stream.set_write_timeout(Some(PATIENCE));
        let _ = stream.set_nodelay(true);
        let own = stream.local_addr().map_err(|_| "the line broke".to_string())?.ip();
        let bind = || UdpSocket::bind((own, 0)).map_err(|why| format!("this computer has no port for it ({why})"));
        let (sound, control, timing) = (bind()?, bind()?, bind()?);
        let port = |socket: &UdpSocket| socket.local_addr().map(|at| at.port()).unwrap_or_default();
        let id = u32::from_be_bytes(random());
        let mut talk = Talk {
            stream: BufReader::new(stream),
            number: 0,
            url: format!("rtsp://{own}/{id}"),
            session: None,
            who: random::<8>().iter().map(|byte| format!("{byte:02X}")).collect(),
            remote: u32::from_be_bytes(random()),
        };
        if to.greets {
            use aws_lc_rs::{agreement, rand::SystemRandom};
            let key = agreement::EphemeralPrivateKey::generate(&agreement::X25519, &SystemRandom::new()).and_then(|key| key.compute_public_key());
            let mut body = vec![1];
            body.extend(key.map_err(|_| "no key could be made for it".to_string())?.as_ref());
            talk.must("POST", Some("/auth-setup"), &[("Content-Type", "application/octet-stream".to_string())], &body)?;
        }
        let what = format!(
            "v=0\r\no=iTunes {id} 0 IN IP4 {own}\r\ns=iTunes\r\nc=IN IP4 {}\r\nt=0 0\r\nm=audio 0 RTP/AVP 96\r\na=rtpmap:96 AppleLossless\r\na=fmtp:96 {FRAMES} 0 16 40 10 14 2 255 0 0 {RATE}\r\n",
            to.at.ip()
        );
        talk.must("ANNOUNCE", None, &[("Content-Type", "application/sdp".to_string())], what.as_bytes())?;
        let transport = format!("RTP/AVP/UDP;unicast;interleaved=0-1;mode=record;control_port={};timing_port={}", port(&control), port(&timing));
        // The speaker may ask for the time before it answers, so somebody has to be there for that.
        let line = Arc::new(Line { to: to.clone(), feed: Mutex::default(), loud: AtomicU32::new(loud), open: AtomicBool::new(true), kept: Mutex::default() });
        let timing = Arc::new(timing);
        tells_the_time(line.clone(), timing.clone());
        let opened = (|| {
            let reply = talk.must("SETUP", None, &[("Transport", transport)], &[])?;
            talk.session = reply.headers.get("session").map(|session| session.split(';').next().unwrap_or_default().to_string());
            let transport = reply.headers.get("transport").cloned().unwrap_or_default();
            let its = |name: &str| transport.split(';').find_map(|part| part.trim().strip_prefix(name)?.strip_prefix('=')?.parse::<u16>().ok()).filter(|port| *port > 0);
            let there = |port: u16| SocketAddr::new(to.at.ip(), port);
            sound.connect(there(its("server_port").ok_or("it named no port for the sound")?)).map_err(|_| "the line broke".to_string())?;
            let controls = its("control_port").map(there);
            // A word to its own port first: Windows' firewall lets answers in, and nothing that comes unasked.
            if let Some(times) = its("timing_port").map(there) {
                let _ = timing.send_to(&time_question(), times);
            }
            let began = Began { number: u16::from_be_bytes(random()), stamp: u32::from_be_bytes(random()) };
            talk.must("RECORD", None, &[("Range", "npt=0-".to_string()), ("RTP-Info", began.words())], &[])?;
            talk.volume(loud)?;
            Ok::<_, String>((controls, began))
        })();
        let (controls, began) = opened.inspect_err(|_| line.close())?;
        let control = Arc::new(control);
        sends_again(line.clone(), control.clone());
        let sender = Sender { line: line.clone(), talk, sound, control, controls, next: began, mark: u32::from_be_bytes(random()), runs: None, sent: VecDeque::new(), again: VecDeque::new(), loud };
        thread::Builder::new().name("airplay".to_string()).spawn(move || sender.run()).map_err(|why| {
            line.close();
            format!("this computer has no thread for it ({why})")
        })?;
        Ok(line)
    }
}

/// A question for the time, as a speaker asks it. The answer is not needed.
fn time_question() -> [u8; 32] {
    let mut out = [0; 32];
    out[..4].copy_from_slice(&[0x80, 0xd2, 0, 7]);
    out[24..].copy_from_slice(&clock().to_be_bytes());
    out
}

/// A speaker asks what time it is here, again and again: so it knows when a sample is due.
fn tells_the_time(line: Arc<Line>, socket: Arc<UdpSocket>) {
    let _ = socket.set_read_timeout(Some(Duration::from_millis(500)));
    thread::spawn(move || {
        let mut packet = [0; 256];
        while line.is_open() {
            let Ok((length, from)) = socket.recv_from(&mut packet) else { continue };
            let came = clock();
            if length < 32 || packet[1] & 0x7f != 0x52 || from.ip() != line.to.at.ip() {
                continue;
            }
            let mut out = [0; 32];
            out[..4].copy_from_slice(&[0x80, 0xd3, packet[2], packet[3]]);
            out[8..16].copy_from_slice(&packet[24..32]);
            out[16..24].copy_from_slice(&came.to_be_bytes());
            out[24..].copy_from_slice(&clock().to_be_bytes());
            let _ = socket.send_to(&out, from);
        }
    });
}

/// A speaker that misses a packet asks for it.
fn sends_again(line: Arc<Line>, socket: Arc<UdpSocket>) {
    let _ = socket.set_read_timeout(Some(Duration::from_millis(500)));
    thread::spawn(move || {
        let mut packet = [0; 256];
        while line.is_open() {
            let Ok((length, from)) = socket.recv_from(&mut packet) else { continue };
            if length < 8 || packet[1] & 0x7f != 0x55 || from.ip() != line.to.at.ip() {
                continue;
            }
            let (first, count) = (u16::from_be_bytes([packet[4], packet[5]]), u16::from_be_bytes([packet[6], packet[7]]));
            for number in (0..count.min(KEPT as u16)).map(|nth| first.wrapping_add(nth)) {
                let had = lock(&line.kept).iter().find(|(its, _)| *its == number).map(|(_, had)| had.clone());
                if let Some(had) = had {
                    let mut out = vec![0x80, 0xd6, 0, 1];
                    out.extend(had);
                    let _ = socket.send_to(&out, from);
                }
            }
        }
    });
}

/// The number and the time of the next packet.
#[derive(Clone, Copy)]
struct Began {
    number: u16,
    stamp: u32,
}

impl Began {
    fn words(&self) -> String {
        format!("seq={};rtptime={}", self.number, self.stamp)
    }
}

/// A stretch of sound without a stop.
struct Runs {
    at: Instant,
    from: u32,
    sent: u64,
    /// When the speaker was last told which sample is due.
    told: Option<Instant>,
}

struct Sender {
    line: Arc<Line>,
    talk: Talk,
    sound: UdpSocket,
    control: Arc<UdpSocket>,
    controls: Option<SocketAddr>,
    next: Began,
    mark: u32,
    runs: Option<Runs>,
    /// The samples of the last two seconds: what the speaker has and nobody has heard yet.
    sent: VecDeque<i16>,
    /// Those of them that have to go out again after a pause.
    again: VecDeque<i16>,
    loud: u32,
}

impl Sender {
    fn run(mut self) {
        let why = self.sends();
        awake::at_work(false);
        self.line.close();
        if let (Err(why), Some(feed)) = (why, lock(&self.line.feed).take()) {
            feed.fail(format!("the speaker went away ({why})"));
        }
        let _ = self.talk.ask("TEARDOWN", None, &[], &[]);
    }

    fn sends(&mut self) -> Result<(), String> {
        let (mut plays, mut emptied): (Option<Arc<Feed>>, u32) = (None, 0);
        let mut holds = false;
        let (mut idle, mut alive, mut answers) = (Instant::now(), Instant::now(), true);
        while self.line.is_open() {
            let feed = lock(&self.line.feed).clone();
            // A jump, or a song that was stopped: what the speaker still has is not wanted any more.
            if let Some(before) = &plays
                && before.emptied() != emptied
            {
                emptied = before.emptied();
                self.hush()?;
                self.again.clear();
            }
            if let Some(feed) = &feed
                && !plays.as_ref().is_some_and(|plays| Arc::ptr_eq(plays, feed))
            {
                emptied = feed.emptied();
            }
            plays = feed.or(plays.filter(|_| self.runs.is_some()));
            let has = lock(&self.line.feed).is_some();
            if has {
                idle = Instant::now();
            } else if idle.elapsed() > RESTS {
                return Ok(());
            }
            let loud = self.line.loud.load(Ordering::Relaxed);
            if loud != self.loud {
                self.loud = loud;
                self.talk.volume(loud)?;
            }
            match plays.clone() {
                Some(feed) if feed.is_held() && has => {
                    if self.runs.is_some() {
                        self.hush()?;
                    }
                    // It goes on asking, as a device does: it gets silence.
                    feed.pull_i16(&mut [0; 2 * FRAMES], Instant::now());
                }
                Some(feed) => {
                    self.goes_on(&feed)?;
                    // The last song is over, and everything of it was heard.
                    if !has && idle.elapsed() > Duration::from_secs(u64::from(LATE / RATE) + 1) {
                        self.hush()?;
                        self.again.clear();
                        plays = None;
                    }
                }
                None => {}
            }
            // Windows stays awake by itself for a sound card that plays, and takes this for nothing.
            if self.runs.is_some() != holds {
                holds = !holds;
                awake::at_work(holds);
            }
            // A word now and then, or some speakers hang up. One that doesn't know the first question gets the other.
            if alive.elapsed() > Duration::from_secs(if answers { 2 } else { 15 }) {
                alive = Instant::now();
                if answers {
                    answers = self.talk.ask("POST", Some("/feedback"), &[], &[])?.status == 200;
                } else {
                    self.talk.ask("OPTIONS", Some("*"), &[], &[])?;
                }
            }
            thread::sleep(Duration::from_millis(6));
        }
        Ok(())
    }

    /// Sends as much as is due by now.
    fn goes_on(&mut self, feed: &Feed) -> Result<(), String> {
        let mut block = [0i16; 2 * FRAMES];
        feed.heard_after(Duration::from_secs_f64(f64::from(LATE) / f64::from(RATE)));
        if self.runs.is_none() {
            // Nothing runs before there is something to hear.
            if !self.fill(feed, &mut block) {
                return Ok(());
            }
            self.runs = Some(Runs { at: Instant::now(), from: self.next.stamp, sent: 0, told: None });
            self.tell(true)?;
            self.send(&block, true)?;
        }
        while let Some(runs) = &self.runs {
            let due = (runs.at.elapsed().as_secs_f64() * f64::from(RATE)) as u64;
            if due <= runs.sent {
                break;
            }
            // The computer slept, or the network stood still. The speaker has played what it had, and it goes on from there.
            if due - runs.sent > TOO_LATE {
                return self.hush();
            }
            if runs.told.is_none_or(|told| told.elapsed() >= Duration::from_secs(1)) {
                self.tell(false)?;
            }
            self.fill(feed, &mut block);
            self.send(&block, false)?;
        }
        Ok(())
    }

    /// The next samples: first those that have to go out again. True when any of them are music.
    fn fill(&mut self, feed: &Feed, block: &mut [i16]) -> bool {
        let again = self.again.len().min(block.len());
        for (to, from) in block.iter_mut().zip(self.again.drain(..again)) {
            *to = from;
        }
        let pulled = if again < block.len() { feed.pull_i16(&mut block[again..], Instant::now()) } else { 0 };
        again + pulled > 0
    }

    fn send(&mut self, block: &[i16], first: bool) -> Result<(), String> {
        let mut packet = vec![0x80, if first { 0xe0 } else { 0x60 }];
        packet.extend(self.next.number.to_be_bytes());
        packet.extend(self.next.stamp.to_be_bytes());
        packet.extend(self.mark.to_be_bytes());
        packet.extend(lossless(block));
        // One that can't go out now is missed like one that got lost: the speaker asks for it.
        let _ = self.sound.send(&packet);
        let mut kept = lock(&self.line.kept);
        if kept.len() >= KEPT {
            kept.pop_front();
        }
        kept.push_back((self.next.number, packet));
        drop(kept);
        self.sent.extend(block);
        let most = 2 * LATE as usize;
        if self.sent.len() > most {
            self.sent.drain(..self.sent.len() - most);
        }
        self.next = Began { number: self.next.number.wrapping_add(1), stamp: self.next.stamp.wrapping_add(FRAMES as u32) };
        if let Some(runs) = &mut self.runs {
            runs.sent += FRAMES as u64;
        }
        Ok(())
    }

    /// Tells the speaker which sample is due now.
    fn tell(&mut self, first: bool) -> Result<(), String> {
        let Some(runs) = &mut self.runs else { return Ok(()) };
        let due = runs.from.wrapping_add((runs.at.elapsed().as_secs_f64() * f64::from(RATE)) as u32);
        let mut out = vec![if first { 0x90 } else { 0x80 }, 0xd4, 0, 7];
        out.extend(due.wrapping_sub(LATE - ADDED).to_be_bytes());
        out.extend(clock().to_be_bytes());
        out.extend(due.to_be_bytes());
        if let Some(controls) = self.controls {
            let _ = self.control.send_to(&out, controls);
        }
        runs.told = Some(Instant::now());
        Ok(())
    }

    /// Has the speaker be silent at once. What it had and nobody heard goes out again when the music goes on.
    fn hush(&mut self) -> Result<(), String> {
        let Some(runs) = self.runs.take() else { return Ok(()) };
        // Everything up to two seconds ago was heard.
        let heard = ((runs.at.elapsed().as_secs_f64() * f64::from(RATE)) as u64).saturating_sub(u64::from(LATE));
        let unheard = (runs.sent.saturating_sub(heard) as usize * 2).min(self.sent.len());
        let mut again: VecDeque<i16> = self.sent.drain(self.sent.len() - unheard..).collect();
        again.append(&mut self.again);
        (self.again, self.sent) = (again, VecDeque::new());
        self.talk.ask("FLUSH", None, &[("RTP-Info", self.next.words())], &[]).map(|_| ())
    }
}
