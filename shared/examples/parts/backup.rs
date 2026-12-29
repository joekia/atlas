//! What Atlas hands out for a backup (`engine/src/backup.rs`): three files of the library, one of them in a folder whose name
//! is not Latin, and one file with everything else.

use std::collections::BTreeMap;

use serde_json::json;

use crate::common::{Call, Reply};

const MUSIC: [(&str, &str); 3] = [("Mira Vale/High Water/01 Lanterns.flac", "s-2.flac"), ("Mira Vale/High Water/cover.jpg", "c-1.jpg"), ("草東/醜奴兒/01 #1 & 50%.flac", "s-4.flac")];
const CHANGED: i64 = 1_700_000_000_000;

pub fn answer(call: &Call, files: &BTreeMap<String, Vec<u8>>) -> Option<Reply> {
    Some(match call.path.as_str() {
        "/atlas/api/backup" => {
            let music: Vec<_> = MUSIC.iter().map(|(path, file)| json!([path, files[*file].len(), CHANGED])).collect();
            Reply::json(&json!({"v": 1, "holds": {"playlists": 38, "loved": [412, 57, 9], "plays": 21304}, "music": music, "videos": []}).to_string())
        }
        "/atlas/api/backup/data" => Reply::file(call, "application/zip", b"PK the playlists"),
        "/atlas/api/backup/file" => match MUSIC.iter().find(|(path, _)| call.param("name") == Some(path)) {
            Some((_, file)) => {
                let bytes = &files[*file];
                let mut reply = Reply::file(call, "application/octet-stream", bytes);
                reply.more.push(("ETag", format!("\"{CHANGED}-{}\"", bytes.len())));
                reply
            }
            None => Reply::page(404, "application/json", br#"{"error":"That file isn't there any more."}"#),
        },
        _ => return None,
    })
}
