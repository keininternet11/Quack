//! Schaut auf GitHub nach, ob es eine neuere Quack-Version gibt.

use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const RELEASES_SEITE: &str = "https://github.com/keininternet11/Quack/releases/latest";
const API: &str = "https://api.github.com/repos/keininternet11/Quack/releases/latest";

/// Startet die Prüfung im Hintergrund. Das Ergebnis (neuere Version, z. B. "2.3")
/// landet später im zurückgegebenen Fach – oder bleibt leer.
pub fn im_hintergrund_pruefen() -> Arc<Mutex<Option<String>>> {
    let fach = Arc::new(Mutex::new(None));
    let f = fach.clone();
    std::thread::spawn(move || {
        if let Some(v) = neuere_version() {
            *f.lock().unwrap() = Some(v);
        }
    });
    fach
}

fn neuere_version() -> Option<String> {
    let antwort = ureq::get(API)
        .set("User-Agent", "Quack-Updatepruefung")
        .set("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(8))
        .call()
        .ok()?
        .into_string()
        .ok()?;
    let tag = tag_name(&antwort)?;
    let neu = tag.trim_start_matches(['v', 'V']).to_string();
    (version(&neu) > version(env!("CARGO_PKG_VERSION"))).then_some(neu)
}

/// Holt "tag_name" aus der JSON-Antwort (ohne extra JSON-Bibliothek).
fn tag_name(json: &str) -> Option<String> {
    let rest = &json[json.find("\"tag_name\"")? + 10..];
    let rest = &rest[rest.find('"')? + 1..];
    Some(rest[..rest.find('"')?].to_string())
}

/// "2.10.1" -> [2, 10, 1] (fehlende Stellen = 0), damit man richtig vergleichen kann.
fn version(t: &str) -> [u32; 3] {
    let mut v = [0u32; 3];
    for (i, teil) in t.split('.').take(3).enumerate() {
        v[i] = teil.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versionen_vergleichen() {
        assert!(version("2.10") > version("2.9.5"));
        assert!(version("2.2") == version("2.2.0"));
        assert_eq!(tag_name(r#"{"url":"x","tag_name":"v2.3","name":"Quack"}"#).as_deref(), Some("v2.3"));
    }
}
