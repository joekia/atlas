//! Folders for playlists. Navidrome has none. Atlas keeps them (`GET` and `POST /api/playlist-folders`), so
//! that every device has the same ones; what can be done with them is decided here.
//!
//! The whole set is read, changed and sent back, with the version it started from. When another device saved
//! one in between, Atlas says so and sends nothing to lose: the set is read again and the same change made to
//! that one. A playlist that is in no folder stands at the top. A folder that is deleted leaves what was in it
//! to the folder it was in.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::atlas::{self, Saved};
use crate::browse::Json;
use crate::subsonic::{self, Server};

/// How deep folders may stand in each other. Atlas refuses more.
pub const DEEPEST: usize = 8;
/// How often a change is tried when others keep saving in between.
const TRIES: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    pub id: String,
    pub name: String,
    /// The folder it is in, or none at the top.
    pub parent: Option<String>,
}

/// The folders, and which playlist is in which.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Folders {
    v: u64,
    pub folders: Vec<Folder>,
    #[serde(rename = "in")]
    pub held: BTreeMap<String, String>,
}

const GONE: &str = "That folder isn't there any more.";

impl Folders {
    fn find(&self, id: &str) -> Result<&Folder, String> {
        self.folders.iter().find(|folder| folder.id == id).ok_or_else(|| GONE.to_string())
    }

    /// The folder and the ones it is in, from itself up. The steps are counted: what Atlas keeps has no
    /// rings in it, and one that had would not hold this up.
    fn upward<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a str> {
        std::iter::successors(Some(id), |id| self.find(id).ok()?.parent.as_deref()).take(DEEPEST + 1)
    }

    /// How many folders stand in each other from this one down, itself counted.
    fn height(&self, id: &str) -> usize {
        self.folders.iter().filter_map(|folder| self.upward(&folder.id).position(|above| above == id)).max().unwrap_or(0) + 1
    }

    /// Nothing when a folder of this height fits in `parent`.
    fn fits(&self, parent: Option<&str>, height: usize) -> Result<(), String> {
        let Some(parent) = parent else { return Ok(()) };
        self.find(parent)?;
        if self.upward(parent).count() + height > DEEPEST { Err(format!("Folders can be {DEEPEST} deep at most.")) } else { Ok(()) }
    }

    fn make(&mut self, id: &str, name: &str, parent: Option<&str>) -> Result<(), String> {
        self.fits(parent, 1)?;
        self.folders.push(Folder { id: id.to_string(), name: name.to_string(), parent: parent.map(str::to_string) });
        Ok(())
    }

    fn rename(&mut self, id: &str, name: &str) -> Result<(), String> {
        self.folders.iter_mut().find(|folder| folder.id == id).ok_or(GONE)?.name = name.to_string();
        Ok(())
    }

    fn shift(&mut self, id: &str, parent: Option<&str>) -> Result<(), String> {
        self.find(id)?;
        if parent.is_some_and(|parent| self.upward(parent).any(|above| above == id)) {
            return Err("A folder can't go into itself.".to_string());
        }
        self.fits(parent, self.height(id))?;
        if let Some(folder) = self.folders.iter_mut().find(|folder| folder.id == id) {
            folder.parent = parent.map(str::to_string);
        }
        Ok(())
    }

    fn delete(&mut self, id: &str) -> Result<(), String> {
        let parent = self.find(id)?.parent.clone();
        self.folders.retain(|folder| folder.id != id);
        for folder in self.folders.iter_mut().filter(|folder| folder.parent.as_deref() == Some(id)) {
            folder.parent = parent.clone();
        }
        match parent {
            Some(parent) => self.held.values_mut().filter(|folder| *folder == id).for_each(|folder| *folder = parent.clone()),
            None => self.held.retain(|_, folder| folder != id),
        }
        Ok(())
    }

    fn put(&mut self, playlist: &str, folder: Option<&str>) -> Result<(), String> {
        match folder {
            Some(folder) => {
                self.find(folder)?;
                self.held.insert(playlist.to_string(), folder.to_string());
            }
            None => {
                self.held.remove(playlist);
            }
        }
        Ok(())
    }

    /// For a page: `[{id, name, parent, depth, holds, counted}]`, each folder followed by the ones in it, by
    /// name. `holds` are the first four playlists in it or in folders in it, of `lists`, and `counted` says
    /// how many there are: "3 playlists".
    pub fn told(&self, lists: &[&str]) -> Json {
        let mut rows = Vec::new();
        self.tell(None, 0, lists, &mut rows);
        rows.into()
    }

    fn tell(&self, parent: Option<&str>, depth: usize, lists: &[&str], rows: &mut Vec<Json>) {
        if depth > DEEPEST {
            return;
        }
        let mut here: Vec<&Folder> = self.folders.iter().filter(|folder| folder.parent.as_deref() == parent).collect();
        here.sort_by_key(|folder| folder.name.to_lowercase());
        for folder in here {
            let holds: Vec<&str> = lists.iter().copied().filter(|list| self.held.get(*list).is_some_and(|held| self.upward(held).any(|above| above == folder.id))).collect();
            rows.push(json!({
                "id": folder.id, "name": folder.name, "parent": folder.parent, "depth": depth,
                "holds": holds.iter().take(4).collect::<Vec<_>>(), "counted": crate::browse::counted(holds.len() as u64, "playlist", "playlists"),
            }));
            self.tell(Some(&folder.id), depth + 1, lists, rows);
        }
    }
}

/// The folders as Atlas has them now.
pub fn read(server: &Server) -> Result<Folders, String> {
    serde_json::from_value(atlas::get(server, "/api/playlist-folders")?).map_err(|_| "Atlas answered, but with no folders.".to_string())
}

/// Reads the folders, makes a change, and has Atlas keep them.
fn change(server: &Server, what: impl Fn(&mut Folders) -> Result<(), String>) -> Result<(), String> {
    for _ in 0..TRIES {
        let was = read(server)?;
        let mut now = was.clone();
        what(&mut now)?;
        if now == was {
            return Ok(());
        }
        match atlas::post(server, "/api/playlist-folders", &json!(now))? {
            Saved::Kept => return Ok(()),
            Saved::Older => {}
        }
    }
    Err("The folders are being changed from somewhere else. Try again in a moment.".to_string())
}

/// Makes a folder in `parent`, or at the top: `{id}`.
pub fn make(server: &Server, name: &str, parent: Option<&str>) -> Result<Json, String> {
    let name = crate::playlists::named(name)?;
    let id = subsonic::new_salt().map_err(crate::browse::in_words)?;
    change(server, |folders| folders.make(&id, &name, parent))?;
    Ok(json!({"id": id}))
}

pub fn rename(server: &Server, id: &str, name: &str) -> Result<Json, String> {
    let name = crate::playlists::named(name)?;
    change(server, |folders| folders.rename(id, &name)).map(|()| Json::Null)
}

/// Puts a folder into another, or at the top.
pub fn shift(server: &Server, id: &str, parent: Option<&str>) -> Result<Json, String> {
    change(server, |folders| folders.shift(id, parent)).map(|()| Json::Null)
}

/// Deletes a folder. What was in it goes to the folder it was in. No playlist is deleted.
pub fn delete(server: &Server, id: &str) -> Result<Json, String> {
    change(server, |folders| folders.delete(id)).map(|()| Json::Null)
}

/// Puts a playlist into a folder, or at the top.
pub fn put(server: &Server, playlist: &str, folder: Option<&str>) -> Result<Json, String> {
    change(server, |folders| folders.put(playlist, folder)).map(|()| Json::Null)
}
