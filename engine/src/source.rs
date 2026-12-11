//! Where the bytes come from: a local file or a Navidrome stream.
//!
//! Both are read front to back, once. Every byte is counted and hashed on the way through, so a file on disk and
//! the same song streamed from Navidrome can be compared: equal counts and equal hashes mean Navidrome sent the
//! file untouched.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use md5::{Digest, Md5};
use symphonia::core::io::{MediaSource, ReadOnlySource};

/// What passed through a counted source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bytes {
    pub count: u64,
    /// MD5 of the bytes, as 32 hex digits. The same thing `md5 <file>` prints on a Mac.
    pub md5: String,
    /// True once the source was read to its end. Until then the count and the hash cover only part of it.
    pub complete: bool,
}

/// Lets the caller ask what passed through, after the decoder has taken the source itself.
#[derive(Clone)]
pub struct Tally(Arc<Mutex<Inner>>);

impl Tally {
    pub fn bytes(&self) -> Bytes {
        let inner = lock(&self.0);
        Bytes { count: inner.count, md5: hex(&inner.md5.clone().finalize()), complete: inner.at_end }
    }
}

struct Inner {
    reader: Box<dyn Read + Send>,
    md5: Md5,
    count: u64,
    at_end: bool,
}

struct Counted(Arc<Mutex<Inner>>);

impl Read for Counted {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut inner = lock(&self.0);
        let n = inner.reader.read(buf)?;
        if n == 0 && !buf.is_empty() {
            inner.at_end = true;
        }
        inner.md5.update(&buf[..n]);
        inner.count += n as u64;
        Ok(n)
    }
}

/// Wraps any reader as a source for the decoder, plus the tally of what it reads.
pub fn counted(reader: Box<dyn Read + Send>) -> (Box<dyn MediaSource>, Tally) {
    let inner = Arc::new(Mutex::new(Inner { reader, md5: Md5::new(), count: 0, at_end: false }));
    (Box::new(ReadOnlySource::new(Counted(inner.clone()))), Tally(inner))
}

/// Opens a local file as a counted source. Also gives its extension, lower-cased, as a hint for the decoder.
pub fn open_file(path: &Path) -> io::Result<(Box<dyn MediaSource>, Tally, Option<String>)> {
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "it is not a file"));
    }
    let extension = path.extension().and_then(|ext| ext.to_str()).map(|ext| ext.to_lowercase());
    let (source, tally) = counted(Box::new(file));
    Ok((source, tally, extension))
}

/// Bytes as lower-case hex.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn lock(inner: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_is_lower_case_and_two_digits_a_byte() {
        assert_eq!(hex(&[0x00, 0x0f, 0xa0, 0xff]), "000fa0ff");
    }
}
