use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;

use chrono::{Local, NaiveDateTime};
use serde::{Deserialize, Serialize};

use crate::win::http;

const HOST: &str = "discord.com";
const PATH: &str = "/api/v9/applications/detectable";
const MAX_AGE_DAYS: i64 = 7;
const MAX_SUFFIX_PARTS: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetectedApp {
    pub id: String,
    pub name: String,
}

#[derive(Deserialize)]
struct RawApp {
    id: String,
    name: String,
    #[serde(default)]
    executables: Vec<RawExecutable>,
}

#[derive(Deserialize)]
struct RawExecutable {
    name: String,
    #[serde(default)]
    os: Option<String>,
    #[serde(default)]
    is_launcher: bool,
}

#[derive(Serialize, Deserialize)]
struct Cache {
    fetched: NaiveDateTime,
    apps: Vec<CachedApp>,
}

#[derive(Clone, Serialize, Deserialize)]
struct CachedApp {
    id: String,
    name: String,
    executables: Vec<String>,
}

#[derive(Default)]
pub struct Index {
    apps: Vec<DetectedApp>,
    by_executable: HashMap<String, usize>,
}

impl Index {
    pub fn load(cache_path: &Path) -> Option<Self> {
        let cached = fs::read(cache_path).ok().and_then(|bytes| serde_json::from_slice::<Cache>(&bytes).ok());
        let age = cached.as_ref().map(|c| (Local::now().naive_local() - c.fetched).num_days());
        if age.is_some_and(|days| days < MAX_AGE_DAYS) {
            return cached.map(|c| Self::build(c.apps));
        }
        match download() {
            Ok(apps) => {
                let cache = Cache { fetched: Local::now().naive_local(), apps };
                if let Ok(bytes) = serde_json::to_vec(&cache) {
                    let _ = fs::write(cache_path, bytes);
                }
                Some(Self::build(cache.apps))
            }
            Err(_) => cached.map(|c| Self::build(c.apps)),
        }
    }

    fn build(apps: Vec<CachedApp>) -> Self {
        let mut claims: HashMap<String, Option<usize>> = HashMap::new();
        for (i, app) in apps.iter().enumerate() {
            for executable in &app.executables {
                claims
                    .entry(executable.clone())
                    .and_modify(|owner| {
                        if *owner != Some(i) {
                            *owner = None;
                        }
                    })
                    .or_insert(Some(i));
            }
        }
        Self {
            by_executable: claims.into_iter().filter_map(|(exe, owner)| Some((exe, owner?))).collect(),
            apps: apps.into_iter().map(|a| DetectedApp { id: a.id, name: a.name }).collect(),
        }
    }

    pub fn find(&self, path: &str) -> Option<&DetectedApp> {
        let normalized = normalize(path);
        let parts: Vec<&str> = normalized.split('/').filter(|p| !p.is_empty()).collect();
        (1..=parts.len().min(MAX_SUFFIX_PARTS))
            .rev()
            .find_map(|n| self.by_executable.get(&parts[parts.len() - n..].join("/")))
            .map(|&i| &self.apps[i])
    }
}

fn download() -> io::Result<Vec<CachedApp>> {
    let body = http::get(HOST, PATH)?;
    let raw: Vec<RawApp> = serde_json::from_slice(&body)?;
    Ok(raw
        .into_iter()
        .filter_map(|app| {
            let executables: Vec<String> = app
                .executables
                .iter()
                .filter(|e| !e.is_launcher && e.os.as_deref().is_none_or(|os| os == "win32"))
                .map(|e| normalize(&e.name))
                .filter(|e| !e.is_empty())
                .collect();
            (!executables.is_empty()).then_some(CachedApp { id: app.id, name: app.name, executables })
        })
        .collect())
}

fn normalize(path: &str) -> String {
    path.to_lowercase().replace('\\', "/").trim_start_matches(['>', '/']).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, name: &str, executables: &[&str]) -> CachedApp {
        CachedApp { id: id.into(), name: name.into(), executables: executables.iter().map(|e| normalize(e)).collect() }
    }

    #[test]
    #[ignore = "downloads the live catalogue from discord.com"]
    fn downloads_the_live_catalogue() {
        let cache = std::env::temp_dir().join(format!("shanya-detectable-{}.json", std::process::id()));
        let index = Index::load(&cache).expect("catalogue downloaded");
        let dota = index.find(r"C:\Steam\steamapps\common\dota 2 beta\gamein\win64\dota2.exe").expect("dota 2 known");
        assert_eq!(dota.name, "Dota 2");
        assert!(fs::metadata(&cache).unwrap().len() > 1000);
        fs::remove_file(cache).unwrap();
    }

    #[test]
    fn matches_longest_suffix_and_skips_ambiguous_names() {
        let index = Index::build(vec![
            app("1", "Dota 2", &["dota2.exe"]),
            app("2", "Counter-Strike 2", &["win64/cs2.exe"]),
            app("3", "Game A", &["game.exe"]),
            app("4", "Game B", &["game.exe"]),
        ]);
        let dota = index.find(r"D:\Steam\steamapps\common\dota 2 beta\game\bin\win64\Dota2.exe").unwrap();
        assert_eq!(dota.name, "Dota 2");
        assert_eq!(index.find(r"C:\cs2\game\bin\win64\cs2.exe").unwrap().id, "2");
        assert!(index.find(r"C:\other\cs2.exe").is_none());
        assert!(index.find(r"C:\games\game.exe").is_none());
    }
}
