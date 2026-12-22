//! What there is to read about an album and an artist: Apple Music's note or biography, and the Wikipedia
//! article.
//!
//! Atlas finds them (`server/atlas_stories.py` in its repo), and lists whose each is by Navidrome's ids of the
//! albums. A story is fetched when its page is first opened, and kept, so it is there offline after that.
//!
//! A story is `{"facts": {..}, "parts": [{"by", "page", "url", "text": [block]}]}`, in blocks of plain words.
//! Atlas never sends HTML and the page never treats a story as any.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use crate::atlas;
use crate::browse::Json;
use crate::shelf::{self, Shelf};
use crate::subsonic::Server;

pub struct Stories {
    shelf: Shelf,
}

impl Default for Stories {
    fn default() -> Stories {
        Stories { shelf: Shelf::new("/api/stories", "stories.json", &["json"]) }
    }
}

impl Stories {
    /// Keeps what is fetched in this folder. Without one there is nothing to read.
    pub fn open(&self, dir: PathBuf) {
        self.shelf.open(dir);
    }

    /// The story of the album with this id of Navidrome's, or null when nobody has written about it. A failure is
    /// a sentence for the record: the page is fine without.
    pub fn album(&self, server: &Server, id: &str) -> Result<Json, String> {
        let list = self.shelf.list(server, named)?;
        self.read(server, list["albums"][id].as_str())
    }

    /// The story of the artist with this name and these albums, or null.
    pub fn artist(&self, server: &Server, name: &str, albums: &[String]) -> Result<Json, String> {
        let list = self.shelf.list(server, named)?;
        self.read(server, shelf::whose(&list, name, albums).and_then(|one| one["f"].as_str()))
    }

    fn read(&self, server: &Server, file: Option<&str>) -> Result<Json, String> {
        let Some(name) = file.filter(|name| self.shelf.is_a_file(name)) else { return Ok(Value::Null) };
        let path = self.shelf.dir()?.join(name);
        if let Some(kept) = fs::read(&path).ok().and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok()) {
            return Ok(without_label(kept));
        }
        let story = atlas::get_with_timeout(server, &format!("/stories/{name}"), shelf::WAIT)?;
        if !story["parts"].is_array() {
            return Err("Atlas sent something else than a story.".to_string());
        }
        // One that can't be kept is still read.
        let _ = shelf::put(&path, story.to_string().as_bytes());
        Ok(without_label(story))
    }
}

/// What Apple Music puts before the note of an album on its list of the hundred best. On its own page that is a
/// line above the text; in the text it runs into the first sentence.
const LABEL: &str = "100 Best Albums ";

/// The story with that label taken off the front of Apple's note.
fn without_label(mut story: Value) -> Value {
    for part in story["parts"].as_array_mut().into_iter().flatten().filter(|part| part["by"] == "Apple Music") {
        if let Some(Value::String(words)) = part.pointer_mut("/text/0/p/0") {
            if let Some(rest) = words.strip_prefix(LABEL) {
                *words = rest.to_string();
            }
        }
    }
    story
}

/// Whether a list has a story in the file of this name.
fn named(list: &Value, name: &str) -> bool {
    list["albums"].as_object().is_some_and(|albums| albums.values().any(|file| file == name))
        || list["artists"].as_array().is_some_and(|artists| artists.iter().any(|one| one["f"] == name))
}
