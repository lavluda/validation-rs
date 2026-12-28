use std::collections::HashMap;
use std::fmt;

use serde_json::Value;

/// The messages of the fields that failed, in the order of the rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Errors {
    entries: Vec<(String, Vec<String>)>,
    index: HashMap<String, usize>,
}

impl Errors {
    /// Add a message of your own, for example after a check that no rule covers. A message that
    /// the field already has is not added again.
    pub fn add(&mut self, field: impl Into<String>, message: impl Into<String>) {
        let field = field.into();
        let position = *self.index.entry(field.clone()).or_insert_with(|| {
            self.entries.push((field, Vec::new()));
            self.entries.len() - 1
        });
        let messages = &mut self.entries[position].1;
        let message = message.into();
        if !messages.contains(&message) {
            messages.push(message);
        }
    }

    /// Whether every field passed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The messages of one field. Empty when the field passed.
    #[must_use]
    pub fn get(&self, field: &str) -> &[String] {
        self.index.get(field).map_or(&[], |&position| &self.entries[position].1)
    }

    /// The first message of all.
    #[must_use]
    pub fn first(&self) -> Option<&str> {
        self.entries.first()?.1.first().map(String::as_str)
    }

    /// The fields with their messages.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &[String])> {
        self.entries
            .iter()
            .map(|(field, messages)| (field.as_str(), messages.as_slice()))
    }

    /// `{"field": ["message", ..], ..}`, the `errors` object of a Laravel 422 response.
    #[must_use]
    pub fn to_json(&self) -> Value {
        Value::Object(
            self.entries
                .iter()
                .map(|(field, messages)| (field.clone(), Value::from(messages.clone())))
                .collect(),
        )
    }
}

impl IntoIterator for Errors {
    type Item = (String, Vec<String>);
    type IntoIter = std::vec::IntoIter<Self::Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.into_iter()
    }
}

/// The first message and the count of the others, the `message` of a Laravel 422 response.
impl fmt::Display for Errors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let total: usize = self.entries.iter().map(|(_, messages)| messages.len()).sum();
        f.write_str(self.first().unwrap_or("The given data was invalid."))?;
        match total {
            0 | 1 => Ok(()),
            2 => f.write_str(" (and 1 more error)"),
            total => write!(f, " (and {} more errors)", total - 1),
        }
    }
}

impl std::error::Error for Errors {}
