use std::fs;
use std::io;
use std::path::Path;

use super::error::Error;
use super::output;
use super::palette::Palettes;

/// The palette a run uses, and the stored name it replaced when that name named no palette.
#[derive(Debug, PartialEq, Eq)]
pub struct Selection {
    pub name: String,
    pub replaced: Option<String>,
}

/// Reads the stored palette name; a missing or blank file stores none.
pub fn read(path: &Path) -> Result<Option<String>, Error> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text.trim().to_owned()).filter(|name| !name.is_empty())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(Error::Read {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// Selects the stored palette, or the default palette when none is stored or the stored name
/// names no palette.
pub fn choose(stored: Option<String>, palettes: &Palettes) -> Result<Selection, Error> {
    match stored {
        Some(name) if palettes.get(&name).is_ok() => Ok(Selection {
            name,
            replaced: None,
        }),
        stored => Ok(Selection {
            name: palettes.default_name()?.to_owned(),
            replaced: stored,
        }),
    }
}

pub fn write(path: &Path, name: &str) -> Result<(), Error> {
    output::write_atomic(path, format!("{name}\n").as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palettes(dir: &Path) -> Palettes {
        fs::write(dir.join("a.toml"), "").unwrap();
        fs::write(dir.join("b.toml"), "default = true").unwrap();
        Palettes::load(dir).unwrap()
    }

    #[test]
    fn choose_falls_back_to_the_default_palette() {
        let dir = tempfile::tempdir().unwrap();
        let palettes = palettes(dir.path());
        let cases = [
            (Some("a"), "a", None),
            (None, "b", None),
            (Some("gone"), "b", Some("gone")),
        ];
        for (stored, name, replaced) in cases {
            let expected = Selection {
                name: name.into(),
                replaced: replaced.map(Into::into),
            };
            assert_eq!(
                choose(stored.map(Into::into), &palettes).unwrap(),
                expected,
                "{stored:?}"
            );
        }
    }

    #[test]
    fn write_then_read_round_trips_and_blank_files_store_none() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state/selected");
        assert_eq!(read(&path).unwrap(), None);
        write(&path, "a").unwrap();
        assert_eq!(read(&path).unwrap(), Some("a".into()));
        fs::write(&path, " \n").unwrap();
        assert_eq!(read(&path).unwrap(), None);
        assert!(matches!(read(dir.path()), Err(Error::Read { .. })));
    }
}
