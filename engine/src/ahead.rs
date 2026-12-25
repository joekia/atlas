//! A song's file as far as it has arrived: which bytes are here, and where the next ones should come from.
//!
//! The app fetches a song ahead of the player and keeps it (`media::Desk`), so that a line that drops for a
//! while does not stop the song. This is the part of that with no network in it: a file's bytes, laid out at
//! their places, with a list of the stretches that have arrived.

/// One song's file, with the parts of it that have arrived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    total: u64,
    bytes: Vec<u8>,
    /// The stretches that are here, each from its first byte to one past its last. In order, and no two
    /// touch: stretches that meet are made one.
    have: Vec<(u64, u64)>,
}

impl Held {
    /// A file of `total` bytes, none of them here yet.
    pub fn new(total: u64) -> Held {
        Held { total, bytes: vec![0; total as usize], have: Vec::new() }
    }

    /// How long the whole file is.
    pub fn total(&self) -> u64 {
        self.total
    }

    /// How many of its bytes are here.
    pub fn here(&self) -> u64 {
        self.have.iter().map(|(from, to)| to - from).sum()
    }

    /// True when all of it is here.
    pub fn whole(&self) -> bool {
        self.here() == self.total
    }

    /// Puts bytes at their place, `from` being where the first one sits. What would lie past the file's end
    /// is left out.
    pub fn put(&mut self, from: u64, bytes: &[u8]) {
        if from >= self.total || bytes.is_empty() {
            return;
        }
        let to = self.total.min(from.saturating_add(bytes.len() as u64));
        self.bytes[from as usize..to as usize].copy_from_slice(&bytes[..(to - from) as usize]);
        // Every stretch that meets the new one becomes part of it.
        let (mut start, mut end) = (from, to);
        self.have.retain(|&(first, last)| {
            let meets = first <= end && start <= last;
            if meets {
                start = start.min(first);
                end = end.max(last);
            }
            !meets
        });
        let at = self.have.partition_point(|&(first, _)| first < start);
        self.have.insert(at, (start, end));
    }

    /// The bytes that are here in a row from `from`, `most` of them at the most. Empty when the byte at
    /// `from` is not here.
    pub fn read(&self, from: u64, most: u64) -> &[u8] {
        match self.have.iter().find(|&&(first, last)| first <= from && from < last) {
            Some(&(_, last)) => &self.bytes[from as usize..last.min(from.saturating_add(most)) as usize],
            None => &[],
        }
    }

    /// The next stretch to fetch: the first one that is not here at or after `wanted`, and when there is
    /// none, the first one that is not here at all. Handed back as where it starts and how long it is. None
    /// when all of it is here.
    pub fn gap(&self, wanted: u64) -> Option<(u64, u64)> {
        self.gap_from(wanted.min(self.total)).or_else(|| self.gap_from(0))
    }

    /// True when everything from `from` to the end of the file is here.
    pub fn rest(&self, from: u64) -> bool {
        self.gap_from(from).is_none()
    }

    fn gap_from(&self, from: u64) -> Option<(u64, u64)> {
        // Step over the stretch that `from` is in, when it is in one.
        let start = self.have.iter().find(|&&(first, last)| first <= from && from < last).map_or(from, |&(_, last)| last);
        if start >= self.total {
            return None;
        }
        let end = self.have.iter().map(|&(first, _)| first).find(|&first| first > start).unwrap_or(self.total);
        Some((start, end - start))
    }
}
