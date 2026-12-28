//! The English messages of Laravel.

use serde_json::Value;

use crate::rule::Rule;
use crate::value::text;

/// How a size rule names its unit.
#[derive(Clone, Copy)]
pub enum Kind {
    Numeric,
    Array,
    Text,
}

/// The default message, with `:attribute` and the other placeholders.
pub fn default(rule: &Rule, kind: Kind) -> &'static str {
    match (rule, kind) {
        (Rule::AlphaDash, _) => "The :attribute field must only contain letters, numbers, dashes, and underscores.",
        (Rule::Array(_), _) => "The :attribute field must be an array.",
        (Rule::Between(..), Kind::Numeric) => "The :attribute field must be between :min and :max.",
        (Rule::Between(..), Kind::Array) => "The :attribute field must have between :min and :max items.",
        (Rule::Between(..), Kind::Text) => "The :attribute field must be between :min and :max characters.",
        (Rule::Boolean, _) => "The :attribute field must be true or false.",
        (Rule::Date, _) => "The :attribute field must be a valid date.",
        (Rule::Distinct, _) => "The :attribute field has a duplicate value.",
        (Rule::Email, _) => "The :attribute field must be a valid email address.",
        (Rule::Exists(_) | Rule::In(_) | Rule::NotIn(_), _) => "The selected :attribute is invalid.",
        (Rule::Filled, _) => "The :attribute field must have a value.",
        (Rule::Integer, _) => "The :attribute field must be an integer.",
        (Rule::Json, _) => "The :attribute field must be a valid JSON string.",
        (Rule::Max(_), Kind::Numeric) => "The :attribute field must not be greater than :max.",
        (Rule::Max(_), Kind::Array) => "The :attribute field must not have more than :max items.",
        (Rule::Max(_), Kind::Text) => "The :attribute field must not be greater than :max characters.",
        (Rule::Min(_), Kind::Numeric) => "The :attribute field must be at least :min.",
        (Rule::Min(_), Kind::Array) => "The :attribute field must have at least :min items.",
        (Rule::Min(_), Kind::Text) => "The :attribute field must be at least :min characters.",
        (Rule::Missing, _) => "The :attribute field must be missing.",
        (Rule::MissingIf(..), _) => "The :attribute field must be missing when :other is :value.",
        (Rule::MissingWith(_), _) => "The :attribute field must be missing when :values is present.",
        (Rule::NotRegex(_) | Rule::Regex(_), _) => "The :attribute field format is invalid.",
        (Rule::Numeric, _) => "The :attribute field must be a number.",
        (Rule::Present, _) => "The :attribute field must be present.",
        (Rule::Required, _) => "The :attribute field is required.",
        (Rule::RequiredArrayKeys(_), _) => "The :attribute field must contain entries for: :values.",
        (Rule::RequiredWith(_), _) => "The :attribute field is required when :values is present.",
        (Rule::RequiredWithAll(_), _) => "The :attribute field is required when :values are present.",
        (Rule::RequiredWithout(_), _) => "The :attribute field is required when :values is not present.",
        (Rule::String, _) => "The :attribute field must be a string.",
        (Rule::Timezone, _) => "The :attribute field must be a valid timezone.",
        (Rule::Unique(_), _) => "The :attribute has already been taken.",
        (Rule::Url, _) => "The :attribute field must be a valid URL.",
        (Rule::Uuid, _) => "The :attribute field must be a valid UUID.",
        (Rule::Bail | Rule::Nullable | Rule::Sometimes, _) => "The :attribute field is invalid.",
    }
}

/// The message of the program for this rule: `field.rule` before `rule` before `field`. A `*` stands for one part.
pub fn custom<'m>(messages: &'m [(String, String)], field: &str, rule: &str) -> Option<&'m str> {
    [&format!("{field}.{rule}"), rule, field].into_iter().find_map(|key| {
        messages
            .iter()
            .find(|(pattern, _)| {
                pattern.split('.').count() == key.split('.').count()
                    && pattern
                        .split('.')
                        .zip(key.split('.'))
                        .all(|(pattern, part)| pattern == "*" || pattern == part)
            })
            .map(|(_, message)| message.as_str())
    })
}

/// Replace `:name`, `:NAME` and `:Name`.
pub fn replace(message: &str, name: &str, value: &str) -> String {
    message
        .replace(&format!(":{name}"), value)
        .replace(&format!(":{}", name.to_uppercase()), &value.to_uppercase())
        .replace(&format!(":{}", capitalize(name)), &capitalize(value))
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The name of a field in a message: `bodyText` and `body_text` are both `body text`.
pub fn display(field: &str) -> String {
    if !field.is_empty() && field.bytes().all(|byte| byte.is_ascii_lowercase()) {
        return field.to_owned();
    }
    let mut words = String::new();
    let mut start = true;
    for c in field.chars() {
        if c.is_whitespace() {
            start = true;
            continue;
        }
        let c = if start { c.to_ascii_uppercase() } else { c };
        start = false;
        if c.is_ascii_uppercase() && !words.is_empty() {
            words.push(' ');
        }
        words.extend(c.to_lowercase());
    }

    words.replace('_', " ")
}

/// The value of another field in a message.
pub fn display_value(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => "empty".to_owned(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(value) => text(value).unwrap_or_else(|| "array".to_owned()),
    }
}
