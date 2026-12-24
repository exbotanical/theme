use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::error::Error;

/// The base directories that relative and `~` paths resolve against, read from the environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dirs {
    pub home: PathBuf,
    pub config: PathBuf,
    pub state: PathBuf,
}

impl Dirs {
    /// Reads `HOME`, `XDG_CONFIG_HOME`, and `XDG_STATE_HOME`. The XDG Base Directory
    /// specification makes a relative XDG path invalid, so such a value is ignored.
    pub fn from_env() -> Result<Self, Error> {
        Self::from_vars(
            env::var_os("HOME"),
            env::var_os("XDG_CONFIG_HOME"),
            env::var_os("XDG_STATE_HOME"),
        )
    }

    fn from_vars(
        home: Option<OsString>,
        config: Option<OsString>,
        state: Option<OsString>,
    ) -> Result<Self, Error> {
        let home = home
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .ok_or(Error::NoHome)?;
        let base = |value: Option<OsString>, fallback: &str| {
            value
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .unwrap_or_else(|| home.join(fallback))
        };
        Ok(Self {
            config: base(config, ".config"),
            state: base(state, ".local/state"),
            home,
        })
    }

    /// Replaces a leading `~` with the home directory, and joins a relative path onto `base`.
    pub fn expand(&self, path: &str, base: &Path) -> PathBuf {
        if path == "~" {
            return self.home.clone();
        }
        if let Some(rest) = path.strip_prefix("~/") {
            return self.home.join(rest);
        }
        base.join(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dirs() -> Dirs {
        Dirs::from_vars(Some("/home/u".into()), None, None).unwrap()
    }

    #[test]
    fn xdg_values_replace_the_defaults_only_when_absolute() {
        let cases = [
            (None, None, "/home/u/.config", "/home/u/.local/state"),
            (Some("/x/config"), Some("/x/state"), "/x/config", "/x/state"),
            (
                Some("relative"),
                Some(""),
                "/home/u/.config",
                "/home/u/.local/state",
            ),
        ];
        for (config, state, expected_config, expected_state) in cases {
            let dirs = Dirs::from_vars(
                Some("/home/u".into()),
                config.map(Into::into),
                state.map(Into::into),
            )
            .unwrap();
            assert_eq!(
                (dirs.config, dirs.state),
                (expected_config.into(), expected_state.into()),
                "{config:?} {state:?}"
            );
        }
    }

    #[test]
    fn a_missing_or_empty_home_is_an_error() {
        for home in [None, Some(OsString::new())] {
            assert!(matches!(
                Dirs::from_vars(home, None, None),
                Err(Error::NoHome)
            ));
        }
    }

    #[test]
    fn expand_resolves_tilde_absolute_and_relative_paths() {
        let cases = [
            ("~", "/home/u"),
            ("~/a/b", "/home/u/a/b"),
            ("/abs/c", "/abs/c"),
            ("rel/d", "/base/rel/d"),
            ("~user/e", "/base/~user/e"),
        ];
        for (path, expected) in cases {
            assert_eq!(
                dirs().expand(path, Path::new("/base")),
                PathBuf::from(expected),
                "{path}"
            );
        }
    }
}
