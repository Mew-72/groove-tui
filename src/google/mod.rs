//! Read-only Google import. Keep remote snapshots outside the editable library.
mod api;
mod auth;
use crate::types::Track;
use anyhow::{bail, ensure, Context, Result};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Serialize, Deserialize)]
pub struct Collection {
    pub id: String,
    pub name: String,
    pub tracks: Vec<Track>,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Snapshot {
    pub collections: Vec<Collection>,
}
impl Snapshot {
    pub fn summary(&self) -> String {
        format!(
            "YouTube · {} likes · {} playlists",
            self.collections.first().map_or(0, |l| l.tracks.len()),
            self.collections.len().saturating_sub(1)
        )
    }
}

fn http() -> Result<Client> {
    Ok(Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .https_only(true)
        .timeout(Duration::from_secs(30))
        .build()?)
}

fn directory() -> Result<PathBuf> {
    let path = crate::paths::data_dir();
    ensure!(path.is_absolute(), "Cannot open your Groove data directory");
    Ok(path)
}

fn lock(dir: &Path) -> Result<File> {
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("google.lock"))?;
    file.try_lock()
        .context("Another Google operation is running")?;
    Ok(file)
}

const CACHE: &str = "google-library.json";
fn clear(dir: &Path) -> Result<()> {
    match fs::remove_file(dir.join(CACHE)) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}
fn cached(dir: &Path) -> Result<Snapshot> {
    let file = match File::open(dir.join(CACHE)) {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Snapshot::default()),
        Err(e) => return Err(e.into()),
    };
    if file
        .metadata()?
        .modified()?
        .elapsed()
        .unwrap_or(Duration::MAX)
        >= Duration::from_secs(30 * 86400)
    {
        drop(file);
        clear(dir)?;
        return Ok(Snapshot::default());
    }
    Ok(serde_json::from_reader(std::io::BufReader::new(file))?)
}
pub fn load() -> Snapshot {
    directory().and_then(|dir| cached(&dir)).unwrap_or_default()
}

fn persist(dir: &Path, snapshot: &Snapshot) -> Result<()> {
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(&serde_json::to_vec(snapshot)?)?;
    temp.as_file().sync_all()?;
    temp.persist(dir.join(CACHE))?;
    Ok(())
}

pub fn sync(config: Option<&Path>) -> Result<Snapshot> {
    let dir = directory()?;
    let _lock = lock(&dir)?;
    let http = http()?;
    let access = match config {
        Some(path) => {
            let token = auth::login(&http, path)?;
            clear(&dir)?;
            token
        }
        None => match auth::refresh(&http) {
            Ok(token) => token,
            Err(e) if e.is::<auth::Expired>() => {
                clear(&dir)?;
                auth::forget(false)?;
                return Err(e);
            }
            Err(e) => return Err(e),
        },
    };
    let snapshot = api::download(&http, &access)?;
    persist(&dir, &snapshot)?;
    Ok(snapshot)
}

pub fn logout() -> Result<()> {
    let dir = directory()?;
    let _lock = lock(&dir)?;
    let removed = clear(&dir);
    let revoked = auth::forget(true);
    removed.context("Remove google-library.json from the Groove data directory")?;
    revoked
}

pub fn command(args: &[String]) -> Result<()> {
    let snapshot = match args {
        [cmd, path] if cmd == "--google-login" => sync(Some(Path::new(path)))?,
        [cmd] if cmd == "--google-sync" => sync(None)?,
        [cmd] if cmd == "--google-logout" => {
            logout()?;
            println!("Disconnected Google and removed the YouTube cache.");
            return Ok(());
        }
        _ => bail!(
            "Usage: groove --google-login <desktop-client.json> | --google-sync | --google-logout"
        ),
    };
    println!(
        "{}\nOpen Groove and press 3 to browse your Library.",
        snapshot.summary()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_is_replaced_expires_and_never_changes_local_library() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        fs::write(path.join("library.json"), "original").unwrap();
        for name in ["Before", "After"] {
            persist(
                path,
                &Snapshot {
                    collections: vec![Collection {
                        id: "likes".into(),
                        name: name.into(),
                        tracks: vec![],
                    }],
                },
            )
            .unwrap();
            assert_eq!(cached(path).unwrap().collections[0].name, name);
        }
        File::options()
            .write(true)
            .open(path.join(CACHE))
            .unwrap()
            .set_modified(std::time::UNIX_EPOCH)
            .unwrap();
        assert!(cached(path).unwrap().collections.is_empty());
        assert!(!path.join(CACHE).exists());
        assert_eq!(
            fs::read_to_string(path.join("library.json")).unwrap(),
            "original"
        );
    }
}
