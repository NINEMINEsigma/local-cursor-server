//! Resolves one data root per process and persists the next startup location.
use std::{
    env, fs,
    io::{ErrorKind, Write},
    path::{Component, Path, PathBuf},
    sync::{Mutex, OnceLock},
};

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

const DATA_DIR_NAME: &str = ".cursor-byok-v3";
const SETTINGS_DIR_NAME: &str = ".local-cursor-server";
const SETTINGS_FILE_NAME: &str = "storage.json";
pub const DATA_DIR_ENV: &str = "CURSOR_DATA_DIR";

static ACTIVE: OnceLock<std::result::Result<ActiveLocation, String>> = OnceLock::new();
static SETTINGS_WRITE: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LocationSource {
    Default,
    Environment,
    Settings,
}

struct ActiveLocation {
    directory: PathBuf,
    default_directory: PathBuf,
    source: LocationSource,
    settings_file: PathBuf,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SavedLocation {
    data_dir: PathBuf,
}

#[derive(Serialize)]
pub struct StorageLocation {
    pub current_dir: String,
    pub next_dir: String,
    pub source: LocationSource,
    pub settings_file: String,
    pub restart_required: bool,
    pub database_overridden: bool,
    pub search_cache_dir: String,
}

fn active() -> Result<&'static ActiveLocation> {
    ACTIVE
        .get_or_init(|| load_active().map_err(|error| error.to_string()))
        .as_ref()
        .map_err(|message| Error::Config(message.clone()))
}

fn load_active() -> Result<ActiveLocation> {
    let home = dirs::home_dir()
        .ok_or_else(|| Error::Config("cannot resolve user home directory".into()))?;
    let location = resolve(&home, env::var_os(DATA_DIR_ENV).map(PathBuf::from))?;
    ensure_directory(&location.directory)?;
    Ok(location)
}

pub fn managed_data_dir() -> Result<PathBuf> {
    Ok(active()?.directory.clone())
}

pub fn search_cache_dir() -> Result<PathBuf> {
    match env::var_os("SEMBLE_CACHE_LOCATION") {
        Some(path) => absolute_directory(Path::new(&path), "SEMBLE_CACHE_LOCATION"),
        None => Ok(managed_data_dir()?.join("cache/semble")),
    }
}

pub fn storage_location() -> Result<StorageLocation> {
    let location = active()?;
    let next = if location.source == LocationSource::Environment {
        location.directory.clone()
    } else {
        read_saved(&location.settings_file)?.unwrap_or_else(|| location.default_directory.clone())
    };
    Ok(StorageLocation {
        current_dir: display_path(&location.directory),
        next_dir: display_path(&next),
        source: location.source,
        settings_file: display_path(&location.settings_file),
        restart_required: !same_directory(&location.directory, &next),
        database_overridden: env::var_os("CURSOR_DATABASE_URL").is_some(),
        search_cache_dir: display_path(&search_cache_dir()?),
    })
}

pub fn set_storage_location(path: &Path) -> Result<StorageLocation> {
    let location = active()?;
    if location.source == LocationSource::Environment {
        return Err(Error::Config(format!(
            "data directory is controlled by {DATA_DIR_ENV}; change that environment variable and restart"
        )));
    }
    let _write = SETTINGS_WRITE
        .lock()
        .map_err(|_| Error::Config("storage settings lock is poisoned".into()))?;
    save_next_location(&location.settings_file, path)?;
    storage_location()
}

fn resolve(home: &Path, environment: Option<PathBuf>) -> Result<ActiveLocation> {
    let settings_file = home.join(SETTINGS_DIR_NAME).join(SETTINGS_FILE_NAME);
    let (directory, source) = match environment {
        Some(directory) => (
            absolute_directory(&directory, DATA_DIR_ENV)?,
            LocationSource::Environment,
        ),
        None => match read_saved(&settings_file)? {
            Some(directory) => (directory, LocationSource::Settings),
            None => (home.join(DATA_DIR_NAME), LocationSource::Default),
        },
    };
    Ok(ActiveLocation {
        directory,
        default_directory: home.join(DATA_DIR_NAME),
        source,
        settings_file,
    })
}

fn read_saved(path: &Path) -> Result<Option<PathBuf>> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let saved: SavedLocation = serde_json::from_slice(&bytes).map_err(|error| {
        Error::Config(format!(
            "invalid storage settings {}: {error}",
            path.display()
        ))
    })?;
    absolute_directory(&saved.data_dir, "saved data directory").map(Some)
}

fn absolute_directory(path: &Path, label: &str) -> Result<PathBuf> {
    let normalized: PathBuf = path.components().collect();
    if !normalized.is_absolute() || normalized.parent().is_none() {
        return Err(Error::Config(format!(
            "{label} must be an absolute directory path, not a filesystem root"
        )));
    }
    if path.components().any(|part| part == Component::ParentDir) {
        return Err(Error::Config(format!(
            "{label} must not contain parent-directory components (..)"
        )));
    }
    Ok(normalized)
}

fn ensure_directory(path: &Path) -> Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path).map_err(|error| {
        Error::Config(format!(
            "cannot create data directory {}: {error}",
            path.display()
        ))
    })?;
    Ok(())
}

fn save_next_location(settings_file: &Path, path: &Path) -> Result<()> {
    let directory = absolute_directory(path, "data directory")?;
    ensure_directory(&directory)?;
    // Probe the selected directory without touching any existing database or files.
    let probe_path = directory.join(format!(".storage-probe-{}", uuid::Uuid::new_v4()));
    let probe = create_private_file(&probe_path)?;
    drop(probe);
    fs::remove_file(&probe_path)?;

    let parent = settings_file
        .parent()
        .ok_or_else(|| Error::Config("storage settings path has no parent".into()))?;
    ensure_directory(parent)?;
    let temporary = parent.join(format!(".storage-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> Result<()> {
        let mut file = create_private_file(&temporary)?;
        file.write_all(&serde_json::to_vec_pretty(&SavedLocation {
            data_dir: directory,
        })?)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, settings_file)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn create_private_file(path: &Path) -> Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    Ok(options.open(path)?)
}

fn same_directory(left: &Path, right: &Path) -> bool {
    match (fs::canonicalize(left), fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => left == right,
    }
}

fn display_path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_location_does_not_create_directories_while_resolving() {
        let home = tempfile::tempdir().unwrap();
        let location = resolve(home.path(), None).unwrap();
        assert_eq!(location.directory, home.path().join(DATA_DIR_NAME));
        assert_eq!(location.source, LocationSource::Default);
        assert!(!location.directory.exists());
    }

    #[test]
    fn saved_location_changes_only_the_next_startup_and_preserves_source_data() {
        let home = tempfile::tempdir().unwrap();
        let active = resolve(home.path(), None).unwrap();
        ensure_directory(&active.directory).unwrap();
        fs::write(active.directory.join("cursor-byok.db"), b"original data").unwrap();
        let destination = home.path().join("data on another disk");
        save_next_location(&active.settings_file, &destination).unwrap();
        assert_eq!(active.directory, home.path().join(DATA_DIR_NAME));
        assert_eq!(
            fs::read(active.directory.join("cursor-byok.db")).unwrap(),
            b"original data"
        );
        assert!(!destination.join("cursor-byok.db").exists());
        let restarted = resolve(home.path(), None).unwrap();
        assert_eq!(restarted.directory, destination);
        assert_eq!(restarted.source, LocationSource::Settings);
        // Repeated saves replace the marker atomically, including on Windows.
        save_next_location(&active.settings_file, &active.directory).unwrap();
        assert_eq!(
            resolve(home.path(), None).unwrap().directory,
            active.directory
        );
    }

    #[test]
    fn environment_has_priority_over_saved_location() {
        let home = tempfile::tempdir().unwrap();
        let initial = resolve(home.path(), None).unwrap();
        save_next_location(&initial.settings_file, &home.path().join("saved")).unwrap();
        let environment = home.path().join("environment");
        let location = resolve(home.path(), Some(environment.clone())).unwrap();
        assert_eq!(location.directory, environment);
        assert_eq!(location.source, LocationSource::Environment);
    }

    #[test]
    fn malformed_and_relative_locations_fail_instead_of_falling_back() {
        let home = tempfile::tempdir().unwrap();
        assert!(resolve(home.path(), Some(PathBuf::from("relative"))).is_err());
        assert!(resolve(home.path(), Some(PathBuf::new())).is_err());
        let initial = resolve(home.path(), None).unwrap();
        ensure_directory(initial.settings_file.parent().unwrap()).unwrap();
        fs::write(&initial.settings_file, br#"{"data_dir":"relative"}"#).unwrap();
        assert!(resolve(home.path(), None).is_err());
        fs::write(&initial.settings_file, b"not json").unwrap();
        assert!(resolve(home.path(), None).is_err());
        // An explicit environment path remains usable even if the saved file is damaged.
        assert!(resolve(home.path(), Some(home.path().join("override"))).is_ok());
    }

    #[test]
    fn invalid_destinations_preserve_the_saved_location() {
        let home = tempfile::tempdir().unwrap();
        let initial = resolve(home.path(), None).unwrap();
        let target = home.path().join("valid");
        save_next_location(&initial.settings_file, &target).unwrap();
        let occupied = home.path().join("file");
        fs::write(&occupied, b"keep").unwrap();
        assert!(save_next_location(&initial.settings_file, &occupied).is_err());
        assert!(save_next_location(&initial.settings_file, Path::new("relative")).is_err());
        assert!(save_next_location(&initial.settings_file, &home.path().join("x/../y")).is_err());
        assert_eq!(read_saved(&initial.settings_file).unwrap(), Some(target));
        assert_eq!(fs::read(occupied).unwrap(), b"keep");
    }
}
