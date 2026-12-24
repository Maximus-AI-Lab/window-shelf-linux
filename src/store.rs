//! Settings on disk: written whole or not at all, with the previous version kept next to them.
use crate::settings::{MAX_JSON, Settings};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Store {
    file: PathBuf,
}

impl Store {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self { file: folder.into().join("settings.json") }
    }

    pub fn default_folder() -> Option<PathBuf> {
        let absolute = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
        absolute("XDG_CONFIG_HOME").or_else(|| absolute("HOME").map(|h| h.join(".config"))).map(|p| p.join("window-shelf"))
    }

    fn backup(&self) -> PathBuf {
        self.file.with_extension("json.bak")
    }

    fn read(path: &Path) -> io::Result<Result<Settings, String>> {
        let mut text = Vec::new();
        File::open(path)?.take(MAX_JSON as u64 + 1).read_to_end(&mut text)?;
        Ok(String::from_utf8(text).map_err(|e| e.to_string()).and_then(|t| Settings::parse(&t)))
    }

    /// Never fails: a damaged file is set aside and the backup, or the defaults, are used.
    /// The message says what happened, when something did.
    pub fn load(&self) -> (Settings, Option<String>) {
        let problem = match Self::read(&self.file) {
            Ok(Ok(settings)) => return (settings, None),
            Err(e) if e.kind() == io::ErrorKind::NotFound && !self.backup().exists() => return (Settings::default(), None),
            Ok(Err(e)) => e,
            Err(e) => e.to_string(),
        };
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let _ = fs::rename(&self.file, self.file.with_extension(format!("damaged-{stamp}.json")));
        match Self::read(&self.backup()) {
            Ok(Ok(settings)) => (settings, Some(format!("{problem} The backup was used."))),
            _ => (Settings::default(), Some(format!("{problem} The defaults were used."))),
        }
    }

    pub fn save(&self, settings: &Settings) -> io::Result<()> {
        let folder = self.file.parent().ok_or(io::ErrorKind::NotFound)?;
        fs::DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
        let fresh = self.file.with_extension(format!("{}.tmp", std::process::id()));
        let _ = fs::remove_file(&fresh);
        let result = (|| {
            // create_new does not follow a link left in its place.
            let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&fresh)?;
            serde_json::to_writer_pretty(&mut file, settings)?;
            file.write_all(b"\n")?;
            file.sync_all()?;
            if matches!(Self::read(&self.file), Ok(Ok(_))) {
                fs::rename(&self.file, self.backup())?;
            }
            fs::rename(&fresh, &self.file)?;
            File::open(folder)?.sync_all()
        })();
        if result.is_err() {
            let _ = fs::remove_file(&fresh);
        }
        result
    }
}
