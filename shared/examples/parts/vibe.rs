//! What the pretend Atlas makes of a few words: each stretch of them is a part, and sixty songs fit.

use std::collections::HashSet;

use serde_json::{Value as Json, json};

use crate::common::{Call, Reply};

const FIT: usize = 60;
const AT_ONCE: usize = 25;

/// None when it is not about a vibe. `songs` are the ids of all there are.
pub fn answer(call: &Call, songs: &[&str]) -> Option<Reply> {
    if call.path != "/atlas/api/vibe" {
        return None;
    }
    if call.request_line.starts_with("GET") {
        return Some(Reply::json(r#"{"ready":true,"why":""}"#));
    }
    let asked: Json = serde_json::from_slice(&call.body).ok()?;
    let words = asked["words"].as_str()?.to_string();
    // To see that said: nobody can look.
    if words.eq_ignore_ascii_case("nobody") {
        return Some(Reply::page(503, "application/json", br#"{"error":"the songs are being listened to"}"#));
    }
    let named = |list: &str| asked[list].as_array().into_iter().flatten().filter_map(|id| Some(id.as_str()?.to_string())).collect::<HashSet<_>>();
    let (off, seen) = (named("off"), named("seen"));
    let parts: Vec<Json> = words
        .split([',', '.'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            let small = part.to_lowercase();
            let (kind, label, not) = match (small.strip_prefix("like "), small.strip_prefix("no ")) {
                (Some(_), _) => ("like", part[5..].to_string(), false),
                (_, Some(rest)) => ("genre", rest.to_string(), true),
                _ => ("mood", part[..1].to_uppercase() + &part[1..], false),
            };
            let id = format!("{kind}:{small}");
            json!({"id": id, "kind": kind, "label": label, "not": not, "off": off.contains(&id)})
        })
        .collect();
    let on: Vec<usize> = (0..parts.len()).filter(|at| parts[*at]["off"] != true).collect();
    let fitting: Vec<&&str> = if on.is_empty() { Vec::new() } else { songs.iter().skip(off.len() * 30).step_by(3).take(FIT).filter(|id| !seen.contains(**id)).collect() };
    let told: Vec<Json> = fitting.iter().take(AT_ONCE).enumerate().map(|(at, id)| json!({"id": id, "fits": on.iter().enumerate().filter(|(nth, _)| (at + nth) % 2 == 0).map(|(_, part)| part).collect::<Vec<_>>()})).collect();
    let missing: &[&str] = if words.to_lowercase().contains("smiths") { &["the Smiths"] } else { &[] };
    Some(Reply::json(&json!({"parts": parts, "missing": missing, "songs": told, "left": fitting.len().saturating_sub(AT_ONCE)}).to_string()))
}
