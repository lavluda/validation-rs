//! Paths into JSON data: find a value, expand `*`, and build the validated data.

use std::collections::HashMap;

use serde_json::{Map, Value};

pub fn child<'v>(value: &'v Value, key: &str) -> Option<&'v Value> {
    match value {
        Value::Object(map) => map.get(key),
        Value::Array(items) => {
            let index: usize = key.parse().ok()?;
            // PHP reads `05` and `+5` as other keys than `5`.
            (index.to_string() == key).then(|| items.get(index))?
        }
        _ => None,
    }
}

pub fn find<'v>(data: &'v Value, path: &[String]) -> Option<&'v Value> {
    path.iter().try_fold(data, |value, key| child(value, key))
}

pub fn find_dotted<'v>(data: &'v Value, path: &str) -> Option<&'v Value> {
    path.split('.').try_fold(data, child)
}

/// A path that a pattern with `*` covers, and the keys that stand in the place of each `*`.
pub struct Match {
    pub path: Vec<String>,
    pub keys: Vec<String>,
}

/// The paths of `pattern`. A path below an element that exists is listed even when its own value is missing.
pub fn expand(data: &Value, pattern: &str) -> Vec<Match> {
    let mut found = Vec::new();
    let segments: Vec<&str> = pattern.split('.').collect();
    walk(Some(data), &segments, &mut Vec::new(), &mut Vec::new(), &mut found);

    found
}

fn walk(
    value: Option<&Value>,
    segments: &[&str],
    path: &mut Vec<String>,
    keys: &mut Vec<String>,
    found: &mut Vec<Match>,
) {
    let Some((segment, rest)) = segments.split_first() else {
        found.push(Match {
            path: path.clone(),
            keys: keys.clone(),
        });
        return;
    };
    let mut step = |key: String, value: Option<&Value>, wildcard: bool| {
        if wildcard {
            keys.push(key.clone());
        }
        path.push(key);
        walk(value, rest, path, keys, found);
        path.pop();
        if wildcard {
            keys.pop();
        }
    };

    if *segment != "*" {
        step(
            (*segment).to_owned(),
            value.and_then(|value| child(value, segment)),
            false,
        );
        return;
    }
    match value {
        Some(Value::Array(items)) => {
            for (index, item) in items.iter().enumerate() {
                step(index.to_string(), Some(item), true);
            }
        }
        Some(Value::Object(map)) => {
            for (key, item) in map {
                step(key.clone(), Some(item), true);
            }
        }
        _ => {}
    }
}

/// The validated data while it grows.
#[derive(Default)]
pub struct Tree {
    entries: Vec<(String, Node)>,
    index: HashMap<String, usize>,
}

enum Node {
    Leaf(Value),
    Branch(Tree),
}

impl Tree {
    pub fn set(&mut self, path: &[String], value: Value) {
        let Some((key, rest)) = path.split_first() else { return };
        let position = *self.index.entry(key.clone()).or_insert_with(|| {
            self.entries.push((key.clone(), Node::Branch(Self::default())));
            self.entries.len() - 1
        });
        let node = &mut self.entries[position].1;
        if rest.is_empty() {
            *node = Node::Leaf(value);
            return;
        }
        match node {
            Node::Branch(tree) => tree.set(rest, value),
            // The leaf is the whole parent from the same data, so it already holds this value.
            Node::Leaf(Value::Array(_) | Value::Object(_)) => {}
            Node::Leaf(_) => {
                let mut tree = Self::default();
                tree.set(rest, value);
                *node = Node::Branch(tree);
            }
        }
    }

    /// A branch with the keys 0, 1, 2 and so on in this order is a list, as in PHP.
    pub fn into_value(self) -> Value {
        let is_list = !self.entries.is_empty()
            && self
                .entries
                .iter()
                .enumerate()
                .all(|(index, (key, _))| *key == index.to_string());
        let entries = self.entries.into_iter().map(|(key, node)| {
            let value = match node {
                Node::Leaf(value) => value,
                Node::Branch(tree) => tree.into_value(),
            };
            (key, value)
        });

        if is_list {
            Value::Array(entries.map(|(_, value)| value).collect())
        } else {
            Value::Object(entries.collect::<Map<_, _>>())
        }
    }
}
