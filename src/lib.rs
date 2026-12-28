//! Check JSON data with rule strings such as `required|string|max:255`. The answers and the messages are those of
//! Laravel.
//!
//! ```
//! use serde_json::json;
//! use validation::Rules;
//!
//! let rules = Rules::parse([("email", "required|email"), ("tags.*", "string|max:10")])?;
//!
//! let valid = rules.validate(&json!({"email": "a@now-here.info", "tags": ["x"], "other": 1})).unwrap();
//! assert_eq!(valid, json!({"email": "a@now-here.info", "tags": ["x"]}));
//!
//! let errors = rules.validate(&json!({"tags": [5]})).unwrap_err();
//! assert_eq!(errors.get("email"), ["The email field is required."]);
//! assert_eq!(errors.get("tags.0"), ["The tags.0 field must be a string."]);
//! # Ok::<(), validation::RuleError>(())
//! ```

mod check;
mod data;
mod errors;
mod message;
mod rule;
mod url;
mod value;

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use check::{Check, Field};
use data::Tree;
pub use errors::Errors;
use rule::Rule;
pub use rule::RuleError;
use value::Tally;

/// A question of the rule `exists` or `unique` to your database.
#[derive(Debug, Clone, Copy)]
pub struct Lookup<'a> {
    /// `exists` or `unique`.
    pub rule: &'a str,
    /// The arguments of the rule, such as the table and the column.
    pub arguments: &'a [String],
    /// The path of the field.
    pub field: &'a str,
    /// The value of the field.
    pub value: &'a Value,
}

/// Rule strings, ready to check data. Build them once and use them many times.
#[derive(Debug, Clone)]
pub struct Rules {
    fields: Vec<(String, Vec<Rule>)>,
    messages: Vec<(String, String)>,
    is_date: fn(&str) -> bool,
}

impl Rules {
    /// Read `(field, rules)` pairs. A field is a path with dots, and `*` stands for each element of a list or object.
    ///
    /// # Errors
    ///
    /// Fails when a rule is unknown, or when its arguments or its pattern are wrong.
    pub fn parse<F: Into<String>, R: AsRef<str>>(fields: impl IntoIterator<Item = (F, R)>) -> Result<Self, RuleError> {
        let fields = fields
            .into_iter()
            .map(|(field, rules)| {
                let field = field.into();
                let rules = rules
                    .as_ref()
                    .split('|')
                    .filter(|rule| !rule.is_empty())
                    .map(|rule| {
                        Rule::parse(rule).map_err(|reason| RuleError {
                            field: field.clone(),
                            rule: rule.to_owned(),
                            reason,
                        })
                    })
                    .collect::<Result<_, _>>()?;

                Ok((field, rules))
            })
            .collect::<Result<_, _>>()?;

        Ok(Self {
            fields,
            messages: Vec::new(),
            is_date: value::is_date,
        })
    }

    /// Your own messages. The key is `field.rule`, `rule` or `field`, and `*` stands for one part of a path. The
    /// placeholders `:attribute`, `:min`, `:max`, `:values`, `:other` and `:value` work as in Laravel.
    #[must_use]
    pub fn messages<K: Into<String>, M: Into<String>>(mut self, messages: impl IntoIterator<Item = (K, M)>) -> Self {
        self.messages
            .extend(messages.into_iter().map(|(key, message)| (key.into(), message.into())));
        self
    }

    /// Replace the check of the rule `date`. By default it takes every date that PHP reads, such as `31 Jan 2026`. Use
    /// this when your program reads fewer formats.
    #[must_use]
    pub fn dates(mut self, is_date: fn(&str) -> bool) -> Self {
        self.is_date = is_date;
        self
    }

    /// Check the data. The result holds only the fields that have a rule.
    ///
    /// The rules `exists` and `unique` fail here. Use [`validate_with`](Self::validate_with) for them.
    ///
    /// # Errors
    ///
    /// Fails with the messages of each field that broke a rule.
    pub fn validate(&self, data: &Value) -> Result<Value, Errors> {
        self.validate_with(data, |_| false)
    }

    /// As [`validate`](Self::validate). `lookup` answers the rules `exists` and `unique`: `true` when the value passes.
    /// It runs only for a field without another error.
    ///
    /// When your database is async, call this twice: first collect the questions and answer `true`, then get the
    /// answers, and then validate with them.
    ///
    /// # Errors
    ///
    /// Fails with the messages of each field that broke a rule.
    pub fn validate_with(&self, data: &Value, mut lookup: impl FnMut(&Lookup) -> bool) -> Result<Value, Errors> {
        let (fields, tallies) = self.fields_of(data);
        let check = Check {
            data,
            messages: &self.messages,
            is_date: self.is_date,
            wildcards: fields
                .iter()
                .filter(|field| field.pattern.is_some())
                .map(|field| field.name.as_str())
                .collect(),
            tallies: &tallies,
        };

        let mut errors = Errors::default();
        for field in &fields {
            check.field(field, &mut lookup, &mut errors);
        }

        if errors.is_empty() {
            Ok(validated(data, &fields))
        } else {
            Err(errors)
        }
    }

    /// The fields of this data: first the plain ones, then those of the paths with `*`, as in Laravel.
    fn fields_of<'r>(&'r self, data: &Value) -> (Vec<Field<'r>>, HashMap<&'r str, Tally>) {
        let mut fields: Vec<Field> = Vec::new();
        let mut index: HashMap<String, usize> = HashMap::new();
        let mut tallies: HashMap<&str, Tally> = HashMap::new();
        let mut add = |field: Field<'r>| match index.get(&field.name) {
            Some(&position) => {
                let known: &mut Field = &mut fields[position];
                known.rules.extend(field.rules);
                if known.pattern.is_none() {
                    known.pattern = field.pattern;
                    known.keys = field.keys;
                }
            }
            None => {
                index.insert(field.name.clone(), fields.len());
                fields.push(field);
            }
        };

        let is_wildcard = |name: &str| name.split('.').any(|part| part == "*");
        for (name, rules) in self.fields.iter().filter(|(name, _)| !is_wildcard(name)) {
            add(Field {
                name: name.clone(),
                path: name.split('.').map(str::to_owned).collect(),
                rules: rules.iter().collect(),
                pattern: None,
                keys: Vec::new(),
            });
        }
        for (pattern, rules) in self.fields.iter().filter(|(name, _)| is_wildcard(name)) {
            let matches = data::expand(data, pattern);
            if rules.iter().any(|rule| matches!(rule, Rule::Distinct)) {
                let tally = tallies.entry(pattern).or_default();
                for value in matches.iter().filter_map(|found| data::find(data, &found.path)) {
                    tally.add(value);
                }
            }
            for found in matches {
                add(Field {
                    name: found.path.join("."),
                    path: found.path,
                    rules: rules.iter().collect(),
                    pattern: Some(pattern),
                    keys: found.keys,
                });
            }
        }

        (fields, tallies)
    }
}

fn validated(data: &Value, fields: &[Field]) -> Value {
    let parents: HashSet<&[String]> = fields
        .iter()
        .flat_map(|field| (1..field.path.len()).map(|length| &field.path[..length]))
        .collect();
    let mut tree = Tree::default();
    for field in fields {
        let Some(value) = data::find(data, &field.path) else {
            continue;
        };
        // The rules of the elements decide what stays of an `array`.
        let is_array = field
            .rules
            .iter()
            .any(|rule| matches!(rule, Rule::Array(keys) if keys.is_empty()));
        if is_array && !value.is_null() && parents.contains(field.path.as_slice()) {
            continue;
        }
        tree.set(&field.path, value.clone());
    }

    tree.into_value()
}
