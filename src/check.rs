//! Run the rules of one field.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use php_std::value::{Number, numeric, numeric_str};
use serde_json::Value;

use crate::data::{child, find, find_dotted};
use crate::message::{self, Kind};
use crate::rule::{Limit, Rule};
use crate::url::is_url;
use crate::value::{self, Tally, is_filled, text};
use crate::{Errors, Lookup};

pub struct Field<'r> {
    pub name: String,
    pub path: Vec<String>,
    pub rules: Vec<&'r Rule>,
    /// The path with `*` that this field comes from, and the keys in the place of each `*`.
    pub pattern: Option<&'r str>,
    pub keys: Vec<String>,
}

pub struct Check<'c> {
    pub data: &'c Value,
    pub messages: &'c [(String, String)],
    pub is_date: fn(&str) -> bool,
    /// The names of the fields that come from a path with `*`.
    pub wildcards: HashSet<&'c str>,
    pub tallies: &'c HashMap<&'c str, Tally>,
}

impl Check<'_> {
    pub fn field(&self, field: &Field, lookup: &mut impl FnMut(&Lookup) -> bool, errors: &mut Errors) {
        let value = find(self.data, &field.path);
        let has = |test: fn(&Rule) -> bool| field.rules.iter().any(|rule| test(rule));
        if value.is_none() && has(|rule| matches!(rule, Rule::Sometimes)) {
            return;
        }
        let bail = has(|rule| matches!(rule, Rule::Bail));
        let nullable = has(|rule| matches!(rule, Rule::Nullable));
        let skip = value.is_none_or(|value| value::is_blank_text(value) || (nullable && value.is_null()));

        let mut failed = false;
        for rule in &field.rules {
            if skip && !rule.is_implicit() {
                continue;
            }
            let passes = match rule {
                Rule::Exists(arguments) | Rule::Unique(arguments) => {
                    // An empty list has nothing to look up.
                    failed
                        || matches!(value, Some(Value::Array(_) | Value::Object(_))) && !is_filled(value)
                        || value.is_some_and(|value| {
                            lookup(&Lookup {
                                rule: rule.name(),
                                arguments,
                                field: &field.name,
                                value,
                            })
                        })
                }
                _ => self.passes(rule, value, field),
            };
            if !passes {
                failed = true;
                errors.add(field.name.as_str(), self.message(rule, field));
                if bail || rule.is_implicit() {
                    return;
                }
            }
        }
    }

    fn passes(&self, rule: &Rule, value: Option<&Value>, field: &Field) -> bool {
        let filled = |name: &String| is_filled(find_dotted(self.data, &with_keys(name, &field.keys)));
        let present = |name: &String| find_dotted(self.data, &with_keys(name, &field.keys)).is_some();
        // The implicit rules, which also run without a value.
        match rule {
            Rule::Required => return is_filled(value),
            Rule::RequiredWith(others) => return !others.iter().any(filled) || is_filled(value),
            Rule::RequiredWithAll(others) => return !others.iter().all(filled) || is_filled(value),
            Rule::RequiredWithout(others) => return others.iter().all(filled) || is_filled(value),
            Rule::Filled => return value.is_none() || is_filled(value),
            Rule::Present => return value.is_some(),
            Rule::Missing => return value.is_none(),
            Rule::MissingWith(others) => return value.is_none() || !others.iter().any(present),
            Rule::MissingIf(other, values) => {
                let other = find_dotted(self.data, &with_keys(other, &field.keys));
                return value.is_none() || !is_one_of(other, values);
            }
            _ => {}
        }
        let Some(value) = value else { return true };
        let as_text = |test: fn(&str) -> bool| value.as_str().is_some_and(test);

        match rule {
            Rule::AlphaDash => value::is_alpha_dash(value),
            Rule::Array(keys) => match value {
                Value::Array(items) => keys.is_empty() || items.is_empty(),
                Value::Object(map) => keys.is_empty() || map.keys().all(|key| keys.contains(key)),
                _ => false,
            },
            Rule::Between(low, high) => {
                let size = size(value, field);
                at_least(size, low) && at_most(size, high)
            }
            Rule::Boolean => value::is_boolean(value),
            Rule::Date => {
                matches!(value, Value::String(_) | Value::Number(_))
                    && text(value).is_some_and(|text| (self.is_date)(&text))
            }
            Rule::Distinct => {
                let tally = field.pattern.and_then(|pattern| self.tallies.get(pattern));
                !tally.is_some_and(|tally| tally.repeats(value))
            }
            Rule::Email => as_text(value::is_email),
            Rule::In(options) => is_in(value, options, field),
            Rule::NotIn(options) => !is_in(value, options, field),
            Rule::Integer => value::is_integer(value),
            Rule::Json => value::is_json(value),
            Rule::Max(limit) => at_most(size(value, field), limit),
            Rule::Min(limit) => at_least(size(value, field), limit),
            Rule::Numeric => numeric(value).is_some(),
            Rule::Regex(pattern) | Rule::NotRegex(pattern) => {
                matches!(value, Value::String(_) | Value::Number(_))
                    && text(value)
                        .is_some_and(|text| pattern.is_match(text.as_bytes()) == matches!(rule, Rule::Regex(_)))
            }
            Rule::RequiredArrayKeys(keys) => {
                (value.is_array() || value.is_object()) && keys.iter().all(|key| child(value, key).is_some())
            }
            Rule::String => value.is_string(),
            Rule::Timezone => as_text(value::is_timezone),
            Rule::Url => as_text(is_url),
            Rule::Uuid => as_text(value::is_uuid),
            _ => true,
        }
    }

    fn message(&self, rule: &Rule, field: &Field) -> String {
        let kind = kind(field);
        let message =
            message::custom(self.messages, &field.name, rule.name()).unwrap_or_else(|| message::default(rule, kind));
        let message = message::replace(message, "attribute", &self.display(&field.name));
        let names = |others: &[String]| {
            let names: Vec<_> = others
                .iter()
                .map(|other| self.display(&with_keys(other, &field.keys)))
                .collect();
            names.join(" / ")
        };

        match rule {
            Rule::Min(limit) => message.replace(":min", &limit.text),
            Rule::Max(limit) => message.replace(":max", &limit.text),
            Rule::Between(low, high) => message.replace(":min", &low.text).replace(":max", &high.text),
            Rule::In(options) | Rule::NotIn(options) | Rule::RequiredArrayKeys(options) => {
                message::replace(&message, "values", &options.join(", "))
            }
            Rule::MissingWith(others)
            | Rule::RequiredWith(others)
            | Rule::RequiredWithAll(others)
            | Rule::RequiredWithout(others) => message::replace(&message, "values", &names(others)),
            Rule::MissingIf(other, _) => {
                let other = with_keys(other, &field.keys);
                let value = message::display_value(find_dotted(self.data, &other));
                message::replace(
                    &message::replace(&message, "other", &self.display(&other)),
                    "value",
                    &value,
                )
            }
            _ => message,
        }
    }

    /// A field from a path with `*` keeps its name as it is.
    fn display(&self, name: &str) -> String {
        if self.wildcards.contains(name) {
            name.to_owned()
        } else {
            message::display(name)
        }
    }
}

/// Put the keys of the field in the place of each `*` of another field.
fn with_keys(name: &str, keys: &[String]) -> String {
    let mut keys = keys.iter();
    let parts: Vec<&str> = name
        .split('.')
        .map(|part| {
            if part == "*" {
                keys.next().map_or(part, String::as_str)
            } else {
                part
            }
        })
        .collect();

    parts.join(".")
}

fn is_one_of(other: Option<&Value>, values: &[String]) -> bool {
    values.iter().any(|value| match other {
        None | Some(Value::Null) => value.eq_ignore_ascii_case("null"),
        Some(Value::Bool(flag)) => *value == flag.to_string(),
        Some(other) => value::equals_text(other, value),
    })
}

fn is_in(value: &Value, options: &[String], field: &Field) -> bool {
    let is_option = |value: &Value| text(value).is_some_and(|text| options.contains(&text));
    let is_list = field.rules.iter().any(|rule| matches!(rule, Rule::Array(_)));
    match value {
        Value::Array(items) => is_list && items.iter().all(is_option),
        Value::Object(map) => is_list && map.values().all(is_option),
        value => is_option(value),
    }
}

fn kind(field: &Field) -> Kind {
    if field.rules.iter().any(|rule| rule.is_numeric()) {
        Kind::Numeric
    } else if field.rules.iter().any(|rule| matches!(rule, Rule::Array(_))) {
        Kind::Array
    } else {
        Kind::Text
    }
}

fn size(value: &Value, field: &Field) -> Number {
    let count = |count: usize| Number::Int(i64::try_from(count).unwrap_or(i64::MAX));
    match value {
        Value::Array(items) => count(items.len()),
        Value::Object(map) => count(map.len()),
        value => {
            let text = text(value).unwrap_or_default();
            match numeric_str(&text) {
                Some(number) if matches!(kind(field), Kind::Numeric) && !value.is_boolean() => number,
                _ => count(text.chars().count()),
            }
        }
    }
}

fn at_least(size: Number, limit: &Limit) -> bool {
    value::compare(size, limit.number).is_some_and(Ordering::is_ge)
}

fn at_most(size: Number, limit: &Limit) -> bool {
    value::compare(size, limit.number).is_some_and(Ordering::is_le)
}
