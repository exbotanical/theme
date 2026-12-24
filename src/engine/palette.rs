use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

use super::error::Error;

const EXTENDS: &str = "extends";
const DEFAULT: &str = "default";

/// Every palette of a directory, by name, as written and resolved over the palettes it extends.
#[derive(Debug, Clone)]
pub struct Palettes {
    pub dir: PathBuf,
    raw: BTreeMap<String, Table>,
    resolved: BTreeMap<String, Table>,
}

impl Palettes {
    /// Loads each `*.toml` file of `dir`; the file name without `.toml` is the palette's name.
    pub fn load(dir: &Path) -> Result<Self, Error> {
        let raw = read_dir(dir)?
            .into_iter()
            .map(|(name, path)| {
                let text =
                    fs::read_to_string(&path).map_err(|source| Error::Read { path, source })?;
                let table = toml::from_str(&text).map_err(|source| Error::PaletteParse {
                    name: name.clone(),
                    source,
                })?;
                Ok((name, table))
            })
            .collect::<Result<BTreeMap<_, _>, Error>>()?;
        if raw.is_empty() {
            return Err(Error::NoPalettes {
                dir: dir.to_path_buf(),
            });
        }
        Self::from_raw(dir.to_path_buf(), raw)
    }

    fn from_raw(dir: PathBuf, raw: BTreeMap<String, Table>) -> Result<Self, Error> {
        let resolved = raw
            .keys()
            .map(|name| Ok((name.clone(), resolve(&raw, name)?)))
            .collect::<Result<_, Error>>()?;
        Ok(Self { dir, raw, resolved })
    }

    /// Returns these palettes with the file of `name` replaced by `table`, resolved again, so that
    /// an edit that would break a palette fails before it is written.
    pub fn with(&self, name: &str, table: Table) -> Result<Self, Error> {
        if table.get(DEFAULT).is_some_and(|value| !value.is_bool()) {
            return Err(Error::InvalidDefault {
                name: name.to_owned(),
            });
        }
        let mut raw = self.raw.clone();
        raw.insert(name.to_owned(), table);
        Self::from_raw(self.dir.clone(), raw)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.raw.keys().map(String::as_str)
    }

    pub fn resolved(&self) -> &BTreeMap<String, Table> {
        &self.resolved
    }

    pub fn get(&self, name: &str) -> Result<&Table, Error> {
        self.resolved
            .get(name)
            .ok_or_else(|| Error::UnknownPalette {
                name: name.to_owned(),
            })
    }

    pub fn path(&self, name: &str) -> Result<PathBuf, Error> {
        self.get(name)?;
        Ok(self.dir.join(format!("{name}.toml")))
    }

    /// Returns the one palette that sets `default = true` in its own file.
    pub fn default_name(&self) -> Result<&str, Error> {
        let mut names = Vec::new();
        for (name, table) in &self.raw {
            match table.get(DEFAULT) {
                None | Some(Value::Boolean(false)) => {}
                Some(Value::Boolean(true)) => names.push(name.as_str()),
                Some(_) => return Err(Error::InvalidDefault { name: name.clone() }),
            }
        }
        match names.as_slice() {
            [] => Err(Error::NoDefault),
            [name] => Ok(name),
            _ => Err(Error::MultipleDefaults {
                names: names.iter().map(ToString::to_string).collect(),
            }),
        }
    }
}

/// Lists the `*.toml` files of `dir` with their palette names.
fn read_dir(dir: &Path) -> Result<Vec<(String, PathBuf)>, Error> {
    let entries = fs::read_dir(dir).map_err(|source| Error::Read {
        path: dir.to_path_buf(),
        source,
    })?;
    let mut palettes = Vec::new();
    for entry in entries {
        let path = entry
            .map_err(|source| Error::Read {
                path: dir.to_path_buf(),
                source,
            })?
            .path();
        if path
            .extension()
            .is_some_and(|extension| extension == "toml")
            && path.is_file()
        {
            let name = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .ok_or_else(|| Error::NonUtf8Path { path: path.clone() })?;
            palettes.push((name.to_owned(), path));
        }
    }
    Ok(palettes)
}

/// Merges the palette over each palette it extends, from the root down. Only the palette's own
/// `default` survives, and `extends` is removed.
fn resolve(raw: &BTreeMap<String, Table>, name: &str) -> Result<Table, Error> {
    let chain = chain(raw, name)?;
    let mut merged = Table::new();
    for (depth, layer_name) in chain.iter().enumerate().rev() {
        let mut layer = raw[*layer_name].clone();
        layer.remove(EXTENDS);
        if depth > 0 {
            layer.remove(DEFAULT);
        }
        merge(&mut merged, layer);
    }
    Ok(merged)
}

/// Returns the palette's name followed by the names of the palettes it extends, nearest first.
fn chain<'a>(raw: &'a BTreeMap<String, Table>, name: &'a str) -> Result<Vec<&'a str>, Error> {
    let mut chain = vec![name];
    let mut current = &raw[name];
    while let Some(parent) = current.get(EXTENDS) {
        let parent = parent.as_str().ok_or_else(|| Error::InvalidExtends {
            name: chain[chain.len() - 1].to_owned(),
        })?;
        if chain.contains(&parent) {
            return Err(Error::ExtendsCycle {
                name: name.to_owned(),
            });
        }
        let (parent, table) = raw
            .get_key_value(parent)
            .ok_or_else(|| Error::MissingParent {
                name: chain[chain.len() - 1].to_owned(),
                parent: parent.to_owned(),
            })?;
        chain.push(parent);
        current = table;
    }
    Ok(chain)
}

/// Merges tables key by key, recursively; any other value of `overlay` replaces the base's.
fn merge(base: &mut Table, overlay: Table) {
    for (key, value) in overlay {
        match (base.get_mut(&key), value) {
            (Some(Value::Table(base_table)), Value::Table(overlay_table)) => {
                merge(base_table, overlay_table);
            }
            (_, value) => {
                base.insert(key, value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palettes(files: &[(&str, &str)]) -> Result<Palettes, Error> {
        let raw = files
            .iter()
            .map(|(name, text)| ((*name).to_owned(), toml::from_str(text).unwrap()))
            .collect();
        Palettes::from_raw(PathBuf::from("/p"), raw)
    }

    fn toml(text: &str) -> Table {
        toml::from_str(text).unwrap()
    }

    #[test]
    fn a_palette_merges_over_its_ancestors_table_by_table() {
        let palettes = palettes(&[
            ("base", "default = true\nlist = [1, 2]\n[colors]\na = 'base-a'\nb = 'base-b'\n[nested.deep]\nx = 1\ny = 2"),
            ("middle", "extends = 'base'\n[colors]\nb = 'middle-b'\nc = 'middle-c'\n[nested.deep]\ny = 3"),
            ("leaf", "extends = 'middle'\nlist = [3]\n[colors]\nc = 'leaf-c'"),
        ])
        .unwrap();
        let expected = toml(
            "list = [3]\n[colors]\na = 'base-a'\nb = 'middle-b'\nc = 'leaf-c'\n[nested.deep]\nx = 1\ny = 3",
        );
        assert_eq!(palettes.get("leaf").unwrap(), &expected);
        assert_eq!(
            palettes.get("base").unwrap().get(DEFAULT),
            Some(&Value::Boolean(true))
        );
    }

    #[test]
    fn a_merged_palette_keeps_the_key_order_of_its_ancestors() {
        let palettes = palettes(&[
            ("base", "[c]\nz = 1\na = 2"),
            ("leaf", "extends = 'base'\n[c]\nm = 3\nz = 4"),
        ])
        .unwrap();
        let keys: Vec<_> = palettes.get("leaf").unwrap()["c"]
            .as_table()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(keys, ["z", "a", "m"]);
    }

    #[test]
    fn invalid_extends_chains_are_errors() {
        let cycle = palettes(&[
            ("a", "extends = 'b'"),
            ("b", "extends = 'c'"),
            ("c", "extends = 'a'"),
        ]);
        assert!(matches!(cycle, Err(Error::ExtendsCycle { .. })));
        assert!(matches!(
            palettes(&[("a", "extends = 'a'")]),
            Err(Error::ExtendsCycle { .. })
        ));
        assert!(matches!(
            palettes(&[("a", "extends = 'nope'")]),
            Err(Error::MissingParent { .. })
        ));
        assert!(matches!(
            palettes(&[("a", "extends = 1")]),
            Err(Error::InvalidExtends { .. })
        ));
    }

    #[test]
    fn default_name_needs_exactly_one_default() {
        let one = palettes(&[
            ("a", "default = false"),
            ("b", "default = true"),
            ("c", "extends = 'b'"),
        ])
        .unwrap();
        assert_eq!(one.default_name().unwrap(), "b");
        assert!(matches!(
            palettes(&[("a", "")]).unwrap().default_name(),
            Err(Error::NoDefault)
        ));
        let two = palettes(&[("a", "default = true"), ("b", "default = true")]).unwrap();
        assert!(matches!(
            two.default_name(),
            Err(Error::MultipleDefaults { .. })
        ));
        assert!(matches!(
            palettes(&[("a", "default = 'yes'")])
                .unwrap()
                .default_name(),
            Err(Error::InvalidDefault { .. })
        ));
    }

    #[test]
    fn with_resolves_the_replaced_palette_and_rejects_breaking_edits() {
        let palettes = palettes(&[("a", "x = 1"), ("b", "extends = 'a'")]).unwrap();
        assert_eq!(
            palettes.with("a", toml("x = 2")).unwrap().get("b").unwrap(),
            &toml("x = 2")
        );
        assert!(matches!(
            palettes.with("b", toml("extends = 'gone'")),
            Err(Error::MissingParent { .. })
        ));
        assert!(matches!(
            palettes.with("a", toml("default = 'yes'")),
            Err(Error::InvalidDefault { .. })
        ));
    }

    #[test]
    fn get_and_path_reject_unknown_names() {
        let palettes = palettes(&[("a", "")]).unwrap();
        assert_eq!(palettes.path("a").unwrap(), PathBuf::from("/p/a.toml"));
        assert!(matches!(
            palettes.path("b"),
            Err(Error::UnknownPalette { .. })
        ));
    }

    #[test]
    fn load_reads_only_toml_files_and_names_them_by_stem() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("b.toml"), "x = 1").unwrap();
        fs::write(dir.path().join("a.toml"), "x = 2").unwrap();
        fs::write(dir.path().join("notes.txt"), "not a palette").unwrap();
        fs::create_dir(dir.path().join("dir.toml")).unwrap();
        let palettes = Palettes::load(dir.path()).unwrap();
        assert_eq!(palettes.names().collect::<Vec<_>>(), ["a", "b"]);
    }

    #[test]
    fn load_reports_empty_missing_and_unparsable_directories() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            Palettes::load(dir.path()),
            Err(Error::NoPalettes { .. })
        ));
        assert!(matches!(
            Palettes::load(&dir.path().join("missing")),
            Err(Error::Read { .. })
        ));
        fs::write(dir.path().join("bad.toml"), "x = ").unwrap();
        assert!(matches!(
            Palettes::load(dir.path()),
            Err(Error::PaletteParse { .. })
        ));
    }
}
