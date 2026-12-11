//! Talking to Navidrome over its Subsonic API.
//!
//! Sign-in is the API's token scheme: each call sends the user name, a fresh random salt, and md5(password +
//! salt). The password itself is never sent, never printed, and never put in an error message. Neither is the
//! address of a call, because the address carries the salt and the token.

use std::fmt;
use std::io::Read;
use std::time::Duration;

use md5::{Digest, Md5};
use serde_json::Value;

use crate::source::hex;

/// The Subsonic API version asked for. Navidrome accepts it; Doctor uses the same.
const API_VERSION: &str = "1.16.1";
/// The name Navidrome lists this program under in its Players list.
const CLIENT_NAME: &str = "audio-probe";
/// The most a JSON answer may weigh. Real ones are a few hundred bytes.
const MAX_ANSWER_BYTES: u64 = 4 * 1024 * 1024;

/// Why a call to Navidrome failed. The text never holds the password, the token or the address called.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubsonicError {
    /// Something is missing or wrong on this side, before any call was made.
    Setup(String),
    /// The server could not be reached.
    Unreachable(String),
    /// The server answered, but not with HTTP 200.
    Http(u16),
    /// Navidrome understood the call and refused it. `code` is the Subsonic error code (40: wrong sign-in,
    /// 70: not found).
    Refused { code: i64, message: String },
    /// The answer was not what the API promises.
    BadAnswer(String),
}

impl fmt::Display for SubsonicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SubsonicError::Setup(why) => write!(f, "{why}"),
            SubsonicError::Unreachable(why) => write!(f, "couldn't reach Navidrome: {why}"),
            SubsonicError::Http(status) => write!(f, "Navidrome's address answered with HTTP {status}"),
            SubsonicError::Refused { code: 40, .. } => {
                write!(f, "Navidrome refused the sign-in. Check NAVIDROME_USER and NAVIDROME_PASSWORD")
            }
            SubsonicError::Refused { code, message } => write!(f, "Navidrome said no: {message} (code {code})"),
            SubsonicError::BadAnswer(why) => write!(f, "Navidrome's answer wasn't what was expected: {why}"),
        }
    }
}

impl std::error::Error for SubsonicError {}

/// What `ping` learns about the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerInfo {
    /// "navidrome", when the server says.
    pub kind: Option<String>,
    /// The server's own version, such as "0.65.0", when it says.
    pub version: Option<String>,
    /// True when the server speaks the OpenSubsonic extensions.
    pub open_subsonic: bool,
}

/// What Navidrome knows about one song.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Song {
    pub id: String,
    pub title: String,
    pub artist: String,
    /// The file's extension: "flac", "mp3".
    pub suffix: Option<String>,
    /// The file's size on the server, in bytes.
    pub size: Option<u64>,
    pub bit_depth: Option<u32>,
    pub sampling_rate: Option<u32>,
    pub channel_count: Option<u32>,
}

/// A song's bytes on their way from Navidrome.
pub struct Stream {
    pub reader: Box<dyn Read + Send>,
    pub content_type: Option<String>,
    /// The length the server announced, when it did.
    pub length: Option<u64>,
}

/// One Navidrome server and the account to use on it.
pub struct Server {
    base: String,
    user: String,
    password: String,
    agent: ureq::Agent,
}

impl fmt::Debug for Server {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Server").field("base", &self.base).field("user", &self.user).field("password", &"(hidden)").finish()
    }
}

impl Server {
    /// `base` is the server's address without `/rest`, such as `https://music.example.ts.net`.
    /// It must be https, so the sign-in can't be read on the way. Plain http is allowed only to this same
    /// machine, which is what the tests use.
    pub fn new(base: &str, user: &str, password: &str) -> Result<Server, SubsonicError> {
        let base = base.trim().trim_end_matches('/').to_string();
        if !(base.starts_with("https://") || is_local_http(&base)) {
            return Err(SubsonicError::Setup(
                "NAVIDROME_URL must start with https://, so the sign-in can't be read on the way".into(),
            ));
        }
        if user.is_empty() || password.is_empty() {
            return Err(SubsonicError::Setup("the Navidrome user name and password can't be empty".into()));
        }
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .user_agent(concat!("audio-probe/", env!("CARGO_PKG_VERSION")))
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_per_read(Some(Duration::from_secs(30)))
            .build()
            .into();
        Ok(Server { base, user: user.to_string(), password: password.to_string(), agent })
    }

    /// Reads NAVIDROME_URL, NAVIDROME_USER and NAVIDROME_PASSWORD from the environment.
    /// That is for Phase 0 only; the app will keep them in the system keychain.
    pub fn from_env() -> Result<Server, SubsonicError> {
        let read = |name: &str| std::env::var(name).ok().filter(|value| !value.trim().is_empty());
        let (url, user, password) = (read("NAVIDROME_URL"), read("NAVIDROME_USER"), read("NAVIDROME_PASSWORD"));
        let missing: Vec<&str> = [("NAVIDROME_URL", &url), ("NAVIDROME_USER", &user), ("NAVIDROME_PASSWORD", &password)]
            .iter()
            .filter(|(_, value)| value.is_none())
            .map(|(name, _)| *name)
            .collect();
        match (url, user, password) {
            (Some(url), Some(user), Some(password)) => Server::new(&url, &user, &password),
            _ => Err(SubsonicError::Setup(format!(
                "to reach Navidrome, set NAVIDROME_URL, NAVIDROME_USER and NAVIDROME_PASSWORD. Not set: {}",
                missing.join(", ")
            ))),
        }
    }

    /// Checks the address and the sign-in.
    pub fn ping(&self) -> Result<ServerInfo, SubsonicError> {
        let answer = self.call_json("ping", &[])?;
        Ok(ServerInfo {
            kind: text(&answer, "type"),
            version: text(&answer, "serverVersion"),
            open_subsonic: answer.get("openSubsonic").and_then(Value::as_bool).unwrap_or(false),
        })
    }

    /// Looks one song up by its Navidrome id.
    pub fn song(&self, id: &str) -> Result<Song, SubsonicError> {
        let answer = self.call_json("getSong", &[("id", id)])?;
        let song = answer.get("song").ok_or_else(|| SubsonicError::BadAnswer("no song in it".into()))?;
        let number = |key: &str| song.get(key).and_then(Value::as_u64);
        Ok(Song {
            id: text(song, "id").unwrap_or_else(|| id.to_string()),
            title: text(song, "title").unwrap_or_default(),
            artist: text(song, "artist").unwrap_or_default(),
            suffix: text(song, "suffix").map(|suffix| suffix.to_lowercase()),
            size: number("size"),
            bit_depth: number("bitDepth").and_then(|n| u32::try_from(n).ok()),
            sampling_rate: number("samplingRate").and_then(|n| u32::try_from(n).ok()),
            channel_count: number("channelCount").and_then(|n| u32::try_from(n).ok()),
        })
    }

    /// Starts streaming a song's file as it is on the server: `format=raw` asks for no transcoding.
    pub fn stream(&self, id: &str) -> Result<Stream, SubsonicError> {
        let mut response = self.call("stream", &[("id", id), ("format", "raw")])?;
        let content_type = header(&response, "content-type");
        // A refused stream comes back as an API answer where the audio should be.
        let kind = content_type.as_deref().unwrap_or("").to_ascii_lowercase();
        if kind.starts_with("application/json") || kind.starts_with("text/xml") || kind.starts_with("application/xml") {
            let body = read_text(&mut response)?;
            return match unwrap_answer(&body) {
                Err(refused) => Err(refused),
                Ok(_) => Err(SubsonicError::BadAnswer("it sent no audio".into())),
            };
        }
        let length = header(&response, "content-length").and_then(|value| value.parse().ok());
        Ok(Stream { reader: Box::new(response.into_body().into_reader()), content_type, length })
    }

    fn call_json(&self, method: &str, params: &[(&str, &str)]) -> Result<Value, SubsonicError> {
        let mut response = self.call(method, params)?;
        let body = read_text(&mut response)?;
        unwrap_answer(&body)
    }

    fn call(&self, method: &str, params: &[(&str, &str)]) -> Result<ureq::http::Response<ureq::Body>, SubsonicError> {
        let salt = new_salt()?;
        let mut request = self
            .agent
            .get(format!("{}/rest/{method}", self.base))
            .query("u", &self.user)
            .query("t", token(&self.password, &salt))
            .query("s", &salt)
            .query("v", API_VERSION)
            .query("c", CLIENT_NAME)
            .query("f", "json");
        for (key, value) in params {
            request = request.query(*key, *value);
        }
        let response = request.call().map_err(unreachable)?;
        match response.status().as_u16() {
            200 => Ok(response),
            status => Err(SubsonicError::Http(status)),
        }
    }
}

/// The API's sign-in token: md5(password + salt), as hex.
pub fn token(password: &str, salt: &str) -> String {
    let mut md5 = Md5::new();
    md5.update(password.as_bytes());
    md5.update(salt.as_bytes());
    hex(&md5.finalize())
}

fn new_salt() -> Result<String, SubsonicError> {
    let mut bytes = [0u8; 12];
    getrandom::fill(&mut bytes)
        .map_err(|_| SubsonicError::Setup("the system gave no random numbers for the sign-in".into()))?;
    Ok(hex(&bytes))
}

/// True for plain http to this same machine: `http://127.0.0.1`, `http://localhost`, `http://[::1]`.
fn is_local_http(base: &str) -> bool {
    let Some(rest) = base.strip_prefix("http://") else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    // Anything before an @ is a user name, not the host.
    let host_and_port = authority.rsplit('@').next().unwrap_or("");
    let host = match host_and_port.strip_prefix('[') {
        Some(bracketed) => bracketed.split(']').next().unwrap_or(""),
        None => host_and_port.split(':').next().unwrap_or(""),
    };
    matches!(host, "127.0.0.1" | "localhost" | "::1")
}

/// Takes the `subsonic-response` out of an answer, or the refusal it holds.
fn unwrap_answer(body: &str) -> Result<Value, SubsonicError> {
    let parsed: Value =
        serde_json::from_str(body).map_err(|_| SubsonicError::BadAnswer("it isn't JSON. Is the address right?".into()))?;
    let answer = parsed
        .get("subsonic-response")
        .ok_or_else(|| SubsonicError::BadAnswer("it isn't a Subsonic answer. Is the address right?".into()))?;
    match answer.get("status").and_then(Value::as_str) {
        Some("ok") => Ok(answer.clone()),
        _ => {
            let error = answer.get("error");
            Err(SubsonicError::Refused {
                code: error.and_then(|e| e.get("code")).and_then(Value::as_i64).unwrap_or(0),
                message: error.and_then(|e| text(e, "message")).unwrap_or_else(|| "no reason given".into()),
            })
        }
    }
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

fn header(response: &ureq::http::Response<ureq::Body>, name: &str) -> Option<String> {
    response.headers().get(name).and_then(|value| value.to_str().ok()).map(str::to_string)
}

fn read_text(response: &mut ureq::http::Response<ureq::Body>) -> Result<String, SubsonicError> {
    response
        .body_mut()
        .with_config()
        .limit(MAX_ANSWER_BYTES)
        .read_to_string()
        .map_err(|_| SubsonicError::BadAnswer("it couldn't be read as text".into()))
}

/// Says why a call didn't get through, in words that can't hold the address called.
/// (Some of ureq's own messages quote the address, and the address carries the salt and token.)
fn unreachable(err: ureq::Error) -> SubsonicError {
    let why = match err {
        ureq::Error::HostNotFound => "no server by that name. Is Tailscale on?".to_string(),
        ureq::Error::ConnectionFailed => "the connection was refused".to_string(),
        ureq::Error::Timeout(_) => "it took too long to answer".to_string(),
        ureq::Error::Io(err) => err.kind().to_string(),
        ureq::Error::Tls(what) => format!("the secure connection failed ({what})"),
        ureq::Error::Rustls(err) => format!("the secure connection failed ({err})"),
        ureq::Error::BadUri(_) => "NAVIDROME_URL isn't a web address".to_string(),
        ureq::Error::TooManyRedirects | ureq::Error::RedirectFailed => "it kept sending the call elsewhere".to_string(),
        _ => "the call failed".to_string(),
    };
    SubsonicError::Unreachable(why)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The worked example in the Subsonic API's own documentation.
    #[test]
    fn the_token_is_md5_of_password_then_salt() {
        assert_eq!(token("sesame", "c19b2d"), "26719a1196d2a940705a59634eb18eab");
    }

    #[test]
    fn salts_are_fresh_each_time() {
        let (first, second) = (new_salt().unwrap(), new_salt().unwrap());
        assert_eq!(first.len(), 24);
        assert!(first.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(first, second);
    }

    #[test]
    fn plain_http_is_only_for_this_machine() {
        assert!(is_local_http("http://127.0.0.1:4533"));
        assert!(is_local_http("http://localhost"));
        assert!(is_local_http("http://[::1]:4533/navidrome"));
        assert!(!is_local_http("http://music.example.ts.net"));
        assert!(!is_local_http("http://127.0.0.1.example.com"));
        assert!(!is_local_http("http://localhost@example.com"));
        assert!(!is_local_http("https://localhost"));
        assert!(Server::new("http://music.example.ts.net", "joey", "secret").is_err());
        assert!(Server::new("https://music.example.ts.net/", "joey", "secret").is_ok());
        assert!(Server::new("ftp://music.example.ts.net", "joey", "secret").is_err());
    }

    #[test]
    fn an_empty_user_or_password_is_refused_before_any_call() {
        assert!(Server::new("https://music.example.ts.net", "", "secret").is_err());
        assert!(Server::new("https://music.example.ts.net", "joey", "").is_err());
    }

    #[test]
    fn printing_a_server_hides_the_password() {
        let server = Server::new("https://music.example.ts.net", "joey", "open-sesame-42").unwrap();
        let printed = format!("{server:?}");
        assert!(printed.contains("joey"));
        assert!(!printed.contains("open-sesame-42"));
    }

    #[test]
    fn a_refusal_is_read_out_of_the_answer() {
        let body = r#"{"subsonic-response":{"status":"failed","version":"1.16.1","error":{"code":40,"message":"Wrong username or password"}}}"#;
        assert_eq!(
            unwrap_answer(body),
            Err(SubsonicError::Refused { code: 40, message: "Wrong username or password".into() })
        );
        assert!(unwrap_answer("<html>a sign-in page</html>").is_err());
        assert!(unwrap_answer(r#"{"something":"else"}"#).is_err());
    }
}
