//! How PHP reads a JSON value.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::LazyLock;

use email_core::{EmailValidator, RfcValidation};
use laravel_rust_email_validation_core as email_core;
use php_std::value::{Number, json_number, numeric, numeric_str};
use regex::Regex;
use serde_json::Value;

/// PHP `trim()`.
pub fn trim(text: &str) -> &str {
    text.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

pub fn is_blank_text(value: &Value) -> bool {
    value.as_str().is_some_and(|text| trim(text).is_empty())
}

/// The rule `required`: not null, not blank, not an empty list or object.
pub fn is_filled(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(map)) => !map.is_empty(),
        Some(value) => !is_blank_text(value),
    }
}

/// PHP `(string)`. `None` for a list or an object.
pub fn text(value: &Value) -> Option<String> {
    Some(match value {
        Value::Null | Value::Bool(false) => String::new(),
        Value::Bool(true) => "1".to_owned(),
        Value::String(text) => text.clone(),
        Value::Number(number) => match json_number(number) {
            Number::Int(int) => int.to_string(),
            // 14 digits is the default `precision` of PHP.
            Number::Float(float) => php_std::number::gcvt(float, 14, 'E'),
        },
        Value::Array(_) | Value::Object(_) => return None,
    })
}

pub fn compare(left: Number, right: Number) -> Option<Ordering> {
    match (left, right) {
        (Number::Int(left), Number::Int(right)) => Some(left.cmp(&right)),
        _ => left.as_f64().partial_cmp(&right.as_f64()),
    }
}

/// PHP `==` between a value and the text of a rule.
pub fn equals_text(value: &Value, other: &str) -> bool {
    match (numeric(value), numeric_str(other)) {
        (Some(left), Some(right)) => compare(left, right) == Some(Ordering::Equal),
        _ => text(value).is_some_and(|value| value == other),
    }
}

/// PHP `FILTER_VALIDATE_INT`: no leading zero, and inside the range of `i64`.
pub fn is_integer(value: &Value) -> bool {
    let Some(text) = text(value) else { return false };
    let text = trim(&text);
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);

    digits.bytes().all(|byte| byte.is_ascii_digit())
        && (digits == "0" || !digits.starts_with('0'))
        && text.parse::<i64>().is_ok()
}

pub fn is_boolean(value: &Value) -> bool {
    match value {
        Value::Bool(_) => true,
        Value::Number(number) => matches!(number.as_i64(), Some(0 | 1)),
        Value::String(text) => text == "0" || text == "1",
        _ => false,
    }
}

pub fn is_json(value: &Value) -> bool {
    !value.is_null() && text(value).is_some_and(|text| serde_json::from_str::<Value>(&text).is_ok())
}

pub fn is_uuid(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(index, byte)| match index {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
}

pub fn is_alpha_dash(value: &Value) -> bool {
    static PATTERN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\A[\pL\pM\pN_-]+\z").expect("the pattern is valid"));

    matches!(value, Value::String(_) | Value::Number(_)) && text(value).is_some_and(|text| PATTERN.is_match(&text))
}

/// The RFC check of Laravel, without a DNS query.
pub fn is_email(text: &str) -> bool {
    !text.contains(['\r', '\n'])
        && EmailValidator::new()
            .validate(text, &RfcValidation::default())
            .is_valid()
}

pub fn is_timezone(text: &str) -> bool {
    include_str!("timezones.txt").lines().any(|zone| zone == text)
}

/// A date that PHP `strtotime()` reads and that has a year, a month and a day that exist.
pub fn is_date(text: &str) -> bool {
    let parsed = php_std::datetime::date_parse(text.as_bytes()).to_php();
    let part = |name: &str| parsed[name].as_i64().unwrap_or(0);
    let (year, month, day) = (part("year"), part("month"), part("day"));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 31,
    };

    part("error_count") == 0 && (1..=32767).contains(&year) && (1..=12).contains(&month) && (1..=days).contains(&day)
}

/// The values of a list that `distinct` looks at, counted so that each check is fast.
#[derive(Default)]
pub struct Tally {
    same: HashMap<Key, usize>,
    nulls: usize,
    /// The number 0. `null == 0` is true in PHP, but `null == "0"` is false.
    zeros: usize,
    bools: [usize; 2],
    truthy: [usize; 2],
}

#[derive(PartialEq, Eq, Hash)]
enum Key {
    Int(i64),
    Float(u64),
    Text(String),
}

fn key(value: &Value) -> Key {
    match numeric(value) {
        Some(Number::Int(int)) => Key::Int(int),
        #[expect(clippy::cast_possible_truncation, reason = "the guard keeps the value inside i64")]
        Some(Number::Float(float)) if float.fract() == 0.0 && float.abs() < 9.0e18 => Key::Int(float as i64),
        Some(Number::Float(float)) => Key::Float(float.to_bits()),
        None => Key::Text(value.as_str().unwrap_or_default().to_owned()),
    }
}

fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !text.is_empty() && text != "0",
        Value::Array(_) | Value::Object(_) => true,
    }
}

impl Tally {
    pub fn add(&mut self, value: &Value) {
        match value {
            Value::Array(_) | Value::Object(_) => return,
            Value::Null => self.nulls += 1,
            Value::Bool(flag) => self.bools[usize::from(*flag)] += 1,
            _ => {
                self.zeros += usize::from(value.as_f64() == Some(0.0));
                *self.same.entry(key(value)).or_default() += 1;
            }
        }
        self.truthy[usize::from(is_truthy(value))] += 1;
    }

    /// Whether another value of the list equals this one with PHP `==`.
    pub fn repeats(&self, value: &Value) -> bool {
        let count = |key: &Key| self.same.get(key).copied().unwrap_or(0);
        match value {
            Value::Array(_) | Value::Object(_) => false,
            Value::Bool(flag) => self.truthy[usize::from(*flag)] > 1,
            Value::Null => {
                self.nulls > 1 || self.bools[0] > 0 || count(&Key::Text(String::new())) > 0 || self.zeros > 0
            }
            _ => {
                count(&key(value)) > 1
                    || self.bools[usize::from(is_truthy(value))] > 0
                    || (self.nulls > 0 && (value == "" || value.as_f64() == Some(0.0)))
            }
        }
    }
}
