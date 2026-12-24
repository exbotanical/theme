use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use tempfile::NamedTempFile;

use super::error::Error;

const NEW_FILE_MODE: u32 = 0o644;

/// Returns the file to write for the output `path`. Without `follow_symlinks`, an output that is
/// a symbolic link, or whose path below `home` passes through one, is an error, so that a write
/// never lands in a directory that a link points elsewhere. With it, a link output resolves to
/// its target, which the write then replaces.
pub fn destination(path: &Path, home: &Path, follow_symlinks: bool) -> Result<PathBuf, Error> {
    if follow_symlinks {
        return if is_symlink(path) {
            fs::canonicalize(path).map_err(|source| Error::Read {
                path: path.to_path_buf(),
                source,
            })
        } else {
            Ok(path.to_path_buf())
        };
    }
    let linked = path
        .ancestors()
        .take_while(|ancestor| ancestor.starts_with(home) && *ancestor != home)
        .any(is_symlink);
    if linked {
        return Err(Error::SymlinkedOutput {
            path: path.to_path_buf(),
        });
    }
    Ok(path.to_path_buf())
}

/// Replaces `path` with `contents` by renaming a file written beside it, so that a reader sees
/// either the old or the new contents. The file keeps the mode of the file it replaces.
pub fn write_atomic(path: &Path, contents: &[u8]) -> Result<(), Error> {
    let error = |source| Error::Write {
        path: path.to_path_buf(),
        source,
    };
    let parent = path
        .parent()
        .ok_or_else(|| error(io::Error::from(io::ErrorKind::InvalidInput)))?;
    fs::create_dir_all(parent).map_err(error)?;
    let mode = fs::metadata(path).map_or(NEW_FILE_MODE, |metadata| metadata.permissions().mode());
    let mut file = NamedTempFile::new_in(parent).map_err(error)?;
    file.write_all(contents).map_err(error)?;
    file.as_file()
        .set_permissions(fs::Permissions::from_mode(mode))
        .map_err(error)?;
    file.persist(path).map_err(|persist| error(persist.error))?;
    Ok(())
}

fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink())
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    /// A home directory with `real/`, `linked -> real`, `real/file`, and `link-file -> real/file`.
    fn home() -> tempfile::TempDir {
        let home = tempfile::tempdir().unwrap();
        fs::create_dir(home.path().join("real")).unwrap();
        fs::write(home.path().join("real/file"), "old").unwrap();
        symlink(home.path().join("real"), home.path().join("linked")).unwrap();
        symlink(home.path().join("real/file"), home.path().join("link-file")).unwrap();
        home
    }

    #[test]
    fn destination_refuses_links_below_home_unless_following_them() {
        let home = home();
        let real_file = fs::canonicalize(home.path().join("real/file")).unwrap();
        let cases = [
            ("real/file", false, Some(home.path().join("real/file"))),
            (
                "real/new/deeper",
                false,
                Some(home.path().join("real/new/deeper")),
            ),
            ("linked/file", false, None),
            ("linked/new/deeper", false, None),
            ("link-file", false, None),
            ("link-file", true, Some(real_file)),
            ("linked/new", true, Some(home.path().join("linked/new"))),
        ];
        for (relative, follow, expected) in cases {
            let result = destination(&home.path().join(relative), home.path(), follow);
            match expected {
                Some(expected) => assert_eq!(result.unwrap(), expected, "{relative}"),
                None => assert!(
                    matches!(result, Err(Error::SymlinkedOutput { .. })),
                    "{relative}"
                ),
            }
        }
    }

    #[test]
    fn destination_ignores_links_at_or_above_home() {
        let outer = home();
        let home = outer.path().join("linked");
        assert_eq!(
            destination(&home.join("file"), &home, false).unwrap(),
            home.join("file")
        );
    }

    #[test]
    fn write_atomic_creates_directories_and_keeps_the_replaced_mode() {
        let dir = tempfile::tempdir().unwrap();
        let new = dir.path().join("a/b/new");
        write_atomic(&new, b"one").unwrap();
        assert_eq!(
            (
                fs::read_to_string(&new).unwrap(),
                fs::metadata(&new).unwrap().permissions().mode() & 0o777
            ),
            ("one".into(), 0o644)
        );

        fs::set_permissions(&new, fs::Permissions::from_mode(0o600)).unwrap();
        write_atomic(&new, b"two").unwrap();
        assert_eq!(
            (
                fs::read_to_string(&new).unwrap(),
                fs::metadata(&new).unwrap().permissions().mode() & 0o777
            ),
            ("two".into(), 0o600)
        );
    }

    #[test]
    fn write_atomic_reports_an_unwritable_directory() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("file"), "").unwrap();
        assert!(matches!(
            write_atomic(&dir.path().join("file/child"), b"x"),
            Err(Error::Write { .. })
        ));
    }
}
