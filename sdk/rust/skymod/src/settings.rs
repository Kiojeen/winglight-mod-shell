use std::collections::BTreeMap;
use std::fmt::Display;
use std::path::PathBuf;
use std::str::FromStr;
use std::{fs, io};

use crate::{Error, Result};

/// What a mod remembers, as lines of `name = value` in a file.
///
/// ```no_run
/// # fn load(loader: &skymod::Loader) -> skymod::Result<()> {
/// let mut settings = skymod::Settings::open(loader.data_folder().join("settings.txt"))?;
/// let rain = settings.get("rain", false);
/// settings.set("rain", !rain);
/// settings.save()?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct Settings {
    file: PathBuf,
    values: BTreeMap<String, String>,
    changed: bool,
}

impl Settings {
    /// Reads the file. Without one there is nothing in it yet. An error means that there is one that cannot be read.
    pub fn open(file: impl Into<PathBuf>) -> Result<Self> {
        let file = file.into();
        let bytes = match fs::read(&file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            read => read.map_err(|error| Error::new(format!("the settings could not be read: {error}")))?,
        };
        let values = String::from_utf8_lossy(&bytes)
            .lines()
            .filter_map(|line| line.split_once('='))
            .map(|(name, value)| (name.trim().to_owned(), readable(value.strip_prefix(' ').unwrap_or(value))))
            .collect();
        Ok(Self { file, values, changed: false })
    }

    /// The value kept under a name, or `otherwise` if there is none that fits its type.
    pub fn get<T: FromStr>(&self, name: &str, otherwise: T) -> T {
        self.values.get(name).and_then(|text| text.parse().ok()).unwrap_or(otherwise)
    }

    /// Remembers a value until [`save`](Self::save). A name has no `=` and no line break in it.
    pub fn set(&mut self, name: &str, value: impl Display) {
        let value = value.to_string();
        if self.values.get(name) != Some(&value) {
            self.values.insert(name.to_owned(), value);
            self.changed = true;
        }
    }

    /// Writes them if something changed. A crash cannot leave half a file.
    pub fn save(&mut self) -> Result<()> {
        if self.changed {
            self.write().map_err(|error| Error::new(format!("the settings could not be saved: {error}")))?;
            self.changed = false;
        }
        Ok(())
    }

    fn write(&self) -> io::Result<()> {
        let lines: String =
            self.values.iter().map(|(name, value)| format!("{name} = {}\n", writable(value))).collect();
        let mut fresh = self.file.clone().into_os_string();
        fresh.push(".new");
        fs::write(&fresh, lines)?;
        fs::rename(fresh, &self.file)
    }
}

/// A line break in a value would end it.
fn writable(value: &str) -> String {
    value.replace('\\', r"\\").replace('\n', r"\n").replace('\r', r"\r")
}

fn readable(text: &str) -> String {
    let mut value = String::with_capacity(text.len());
    let mut rest = text.chars();
    while let Some(each) = rest.next() {
        let next = rest.clone().next().filter(|_| each == '\\');
        value.push(match next {
            Some('\\') => '\\',
            Some('n') => '\n',
            Some('r') => '\r',
            _ => {
                value.push(each);
                continue;
            }
        });
        rest.next();
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("skymod-{name}-{}", std::process::id()));
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn what_is_saved_comes_back() {
        let folder = Folder::new("settings");
        let file = folder.0.join("settings.txt");
        let mut settings = Settings::open(&file).unwrap();
        assert_eq!(settings.get("size", 7), 7);
        settings.save().unwrap();
        assert!(!file.exists(), "nothing to write yet");

        let odd = " Sir = Pinch\n\\n\r 🦀 \\";
        settings.set("name", odd);
        settings.set("size", 12);
        settings.set("rain", true);
        settings.set("nothing", "");
        settings.set("light", 0.1_f32);
        settings.save().unwrap();
        settings.set("size", 13);
        settings.save().unwrap();

        let read = Settings::open(&file).unwrap();
        assert_eq!(read.get("name", String::new()), odd);
        assert_eq!(read.get("nothing", "something".to_owned()), "");
        assert_eq!((read.get("size", 0), read.get("rain", false), read.get("light", 0.0_f32)), (13, true, 0.1));
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 1);
    }

    #[test]
    fn nonsense_is_not_used() {
        let folder = Folder::new("nonsense");
        let file = folder.0.join("settings.txt");
        fs::write(&file, b"?\n\xff=1\nsize = big\r\n  by = hand\r\npath=C:\\dir\\").unwrap();
        let settings = Settings::open(&file).unwrap();
        assert_eq!(settings.get("size", 3), 3);
        assert_eq!(settings.get("by", String::new()), "hand");
        assert_eq!(settings.get("path", String::new()), r"C:\dir\");
    }

    #[test]
    fn a_file_that_cannot_be_read_is_not_taken_for_an_empty_one() {
        let folder = Folder::new("unreadable");
        assert!(Settings::open(&folder.0).is_err());
        let mut nowhere = Settings::open(folder.0.join("missing/settings.txt")).unwrap();
        nowhere.set("a", 1);
        assert!(nowhere.save().is_err());
    }
}
