use toml_edit::{DocumentMut, Item, TableLike, Value};

use super::error::Error;

/// Sets the string at the dotted `key` of `document`, creating the tables on its path. An
/// existing value keeps its position, surrounding whitespace, and comments, and keeps a literal
/// (single-quoted) string literal. A new key copies the indentation of the table's last key and
/// is literal when that key's value is a literal string.
pub fn put(document: &mut DocumentMut, key: &str, value: &str) -> Result<(), Error> {
    let segments: Vec<&str> = key.split('.').collect();
    let Some((last, parents)) = segments
        .split_last()
        .filter(|_| segments.iter().all(|segment| !segment.is_empty()))
    else {
        return Err(Error::InvalidKey {
            key: key.to_owned(),
        });
    };
    let not_a_value = || Error::NotAValue {
        key: key.to_owned(),
    };
    let mut table: &mut dyn TableLike = document.as_table_mut();
    for segment in parents {
        let item = table.entry(segment).or_insert_with(implicit_table);
        table = item.as_table_like_mut().ok_or_else(not_a_value)?;
    }
    match table.get_mut(last) {
        Some(item) => {
            let old = item.as_value().ok_or_else(not_a_value)?;
            let mut new = string(value, is_literal(old));
            *new.decor_mut() = old.decor().clone();
            *item = Item::Value(new);
        }
        None => insert(table, last, value),
    }
    Ok(())
}

fn insert(table: &mut dyn TableLike, key: &str, value: &str) {
    let sibling = table.iter().last().map(|(name, _)| name.to_owned());
    let indent = sibling
        .as_deref()
        .and_then(|name| table.key(name))
        .and_then(|key| key.leaf_decor().prefix())
        .and_then(|raw| raw.as_str())
        .map(|prefix| prefix.rsplit('\n').next().unwrap_or_default().to_owned());
    let literal = sibling
        .as_deref()
        .and_then(|name| table.get(name))
        .and_then(Item::as_value)
        .is_some_and(is_literal);
    table.insert(key, Item::Value(string(value, literal)));
    if let (Some(indent), Some(mut key)) = (indent, table.key_mut(key)) {
        key.leaf_decor_mut().set_prefix(indent);
    }
}

fn implicit_table() -> Item {
    let mut table = toml_edit::Table::new();
    table.set_implicit(true);
    Item::Table(table)
}

/// A literal string when asked and when `value` can be one, else a basic string.
fn string(value: &str, literal: bool) -> Value {
    if literal
        && !value.contains(['\'', '\n', '\r'])
        && let Ok(parsed) = format!("'{value}'").parse::<Value>()
    {
        return parsed;
    }
    Value::from(value)
}

fn is_literal(value: &Value) -> bool {
    match value {
        Value::String(string) => string
            .as_repr()
            .and_then(|repr| repr.as_raw().as_str())
            .is_some_and(|raw| raw.starts_with('\'')),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edited(text: &str, key: &str, value: &str) -> Result<String, Error> {
        let mut document = text.parse::<DocumentMut>().unwrap();
        put(&mut document, key, value)?;
        Ok(document.to_string())
    }

    #[test]
    fn put_changes_only_the_value_and_keeps_its_formatting() {
        let cases = [
            (
                "[c]\n  # note\n  a = '#000000'   # trailing\n  b = 1\n",
                "c.a",
                "#ffffff",
                "[c]\n  # note\n  a = '#ffffff'   # trailing\n  b = 1\n",
            ),
            ("[c]\na = \"x\"\n", "c.a", "y", "[c]\na = \"y\"\n"),
            ("[c]\na = 'x'\n", "c.a", "it's", "[c]\na = \"it's\"\n"),
            ("top = 1\n", "top", "s", "top = \"s\"\n"),
            (
                "c = { a = 'x', b = 'y' }\n",
                "c.b",
                "z",
                "c = { a = 'x', b = 'z' }\n",
            ),
        ];
        for (text, key, value, expected) in cases {
            assert_eq!(
                edited(text, key, value).unwrap(),
                expected,
                "{key} in {text:?}"
            );
        }
    }

    #[test]
    fn put_adds_keys_and_tables_in_the_style_of_their_siblings() {
        let cases = [
            (
                "[c]\n  a = 'x'\n",
                "c.b",
                "y",
                "[c]\n  a = 'x'\n  b = 'y'\n",
            ),
            (
                "[c]\na = \"x\"\n",
                "c.b",
                "y",
                "[c]\na = \"x\"\nb = \"y\"\n",
            ),
            ("[c]\n", "c.b", "y", "[c]\nb = \"y\"\n"),
            (
                "x = 1\n",
                "new.deep.key",
                "v",
                "x = 1\n\n[new.deep]\nkey = \"v\"\n",
            ),
        ];
        for (text, key, value, expected) in cases {
            assert_eq!(
                edited(text, key, value).unwrap(),
                expected,
                "{key} in {text:?}"
            );
        }
    }

    #[test]
    fn put_rejects_invalid_keys_and_non_values() {
        for key in ["", ".", "a.", ".a", "a..b"] {
            assert!(
                matches!(edited("", key, "v"), Err(Error::InvalidKey { .. })),
                "{key:?}"
            );
        }
        for (text, key) in [
            ("[c]\na = 1\n", "c"),
            ("a = 1\n", "a.b"),
            ("[c.d]\n", "c.d"),
        ] {
            assert!(
                matches!(edited(text, key, "v"), Err(Error::NotAValue { .. })),
                "{key} in {text:?}"
            );
        }
    }
}
