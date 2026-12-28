//! One rule of a rule string.

use std::fmt;

use php_std::value::{Number, numeric_str};
use regex::bytes::{Regex, RegexBuilder};

/// A mistake in a rule string. It is a mistake of the program, not of the data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleError {
    /// The field of the rule string.
    pub field: String,
    /// The rule with the mistake.
    pub rule: String,
    /// What is wrong.
    pub reason: String,
}

impl fmt::Display for RuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "rule `{}` of field `{}`: {}", self.rule, self.field, self.reason)
    }
}

impl std::error::Error for RuleError {}

#[derive(Debug, Clone)]
pub struct Limit {
    pub text: String,
    pub number: Number,
}

#[derive(Debug, Clone)]
pub enum Rule {
    AlphaDash,
    Array(Vec<String>),
    Bail,
    Between(Limit, Limit),
    Boolean,
    Date,
    Distinct,
    Email,
    Exists(Vec<String>),
    Filled,
    In(Vec<String>),
    Integer,
    Json,
    Max(Limit),
    Min(Limit),
    Missing,
    MissingIf(String, Vec<String>),
    MissingWith(Vec<String>),
    NotIn(Vec<String>),
    NotRegex(Regex),
    Nullable,
    Numeric,
    Present,
    Regex(Regex),
    Required,
    RequiredArrayKeys(Vec<String>),
    RequiredWith(Vec<String>),
    RequiredWithAll(Vec<String>),
    RequiredWithout(Vec<String>),
    Sometimes,
    String,
    Timezone,
    Unique(Vec<String>),
    Url,
    Uuid,
}

impl Rule {
    pub fn parse(text: &str) -> Result<Self, String> {
        let (name, argument) = match text.split_once(':') {
            Some((name, argument)) => (name.trim(), Some(argument)),
            None => (text.trim(), None),
        };
        if let "regex" | "not_regex" = name {
            let regex = pattern(argument.unwrap_or_default())?;

            return Ok(if name == "regex" {
                Self::Regex(regex)
            } else {
                Self::NotRegex(regex)
            });
        }

        let arguments = argument.map(list).unwrap_or_default();
        let some = |arguments: Vec<String>| {
            if arguments.is_empty() {
                Err("it needs an argument".to_owned())
            } else {
                Ok(arguments)
            }
        };
        let rule = match name {
            "array" => return Ok(Self::Array(arguments)),
            "in" => return some(arguments).map(Self::In),
            "not_in" => return some(arguments).map(Self::NotIn),
            "exists" => return some(arguments).map(Self::Exists),
            "unique" => return Ok(Self::Unique(arguments)),
            "missing_with" => return some(arguments).map(Self::MissingWith),
            "required_array_keys" => return some(arguments).map(Self::RequiredArrayKeys),
            "required_with" => return some(arguments).map(Self::RequiredWith),
            "required_with_all" => return some(arguments).map(Self::RequiredWithAll),
            "required_without" => return some(arguments).map(Self::RequiredWithout),
            "missing_if" => {
                return match arguments.split_first() {
                    Some((other, values)) if !values.is_empty() => Ok(Self::MissingIf(other.clone(), values.to_vec())),
                    _ => Err("it needs a field and a value".to_owned()),
                };
            }
            "min" | "max" => {
                let [text] = arguments.as_slice() else {
                    return Err("it needs one number".to_owned());
                };
                let limit = limit(text)?;

                return Ok(if name == "min" {
                    Self::Min(limit)
                } else {
                    Self::Max(limit)
                });
            }
            "between" => {
                let [low, high] = arguments.as_slice() else {
                    return Err("it needs two numbers".to_owned());
                };

                return Ok(Self::Between(limit(low)?, limit(high)?));
            }
            "alpha_dash" => Self::AlphaDash,
            "bail" => Self::Bail,
            "bool" | "boolean" => Self::Boolean,
            "date" => Self::Date,
            "distinct" => Self::Distinct,
            "email" => Self::Email,
            "filled" => Self::Filled,
            "int" | "integer" => Self::Integer,
            "json" => Self::Json,
            "missing" => Self::Missing,
            "nullable" => Self::Nullable,
            "numeric" => Self::Numeric,
            "present" => Self::Present,
            "required" => Self::Required,
            "sometimes" => Self::Sometimes,
            "string" => Self::String,
            "timezone" => Self::Timezone,
            "url" => Self::Url,
            "uuid" => Self::Uuid,
            _ => return Err("this rule is not supported".to_owned()),
        };

        if argument.is_some() {
            return Err("arguments are not supported for this rule".to_owned());
        }

        Ok(rule)
    }

    /// The name in the keys of the messages.
    pub fn name(&self) -> &'static str {
        match self {
            Self::AlphaDash => "alpha_dash",
            Self::Array(_) => "array",
            Self::Bail => "bail",
            Self::Between(..) => "between",
            Self::Boolean => "boolean",
            Self::Date => "date",
            Self::Distinct => "distinct",
            Self::Email => "email",
            Self::Exists(_) => "exists",
            Self::Filled => "filled",
            Self::In(_) => "in",
            Self::Integer => "integer",
            Self::Json => "json",
            Self::Max(_) => "max",
            Self::Min(_) => "min",
            Self::Missing => "missing",
            Self::MissingIf(..) => "missing_if",
            Self::MissingWith(_) => "missing_with",
            Self::NotIn(_) => "not_in",
            Self::NotRegex(_) => "not_regex",
            Self::Nullable => "nullable",
            Self::Numeric => "numeric",
            Self::Present => "present",
            Self::Regex(_) => "regex",
            Self::Required => "required",
            Self::RequiredArrayKeys(_) => "required_array_keys",
            Self::RequiredWith(_) => "required_with",
            Self::RequiredWithAll(_) => "required_with_all",
            Self::RequiredWithout(_) => "required_without",
            Self::Sometimes => "sometimes",
            Self::String => "string",
            Self::Timezone => "timezone",
            Self::Unique(_) => "unique",
            Self::Url => "url",
            Self::Uuid => "uuid",
        }
    }

    /// An implicit rule also runs on a missing or blank value. When it fails, the other rules of the field do not run.
    pub fn is_implicit(&self) -> bool {
        matches!(
            self,
            Self::Filled
                | Self::Missing
                | Self::MissingIf(..)
                | Self::MissingWith(_)
                | Self::Present
                | Self::Required
                | Self::RequiredWith(_)
                | Self::RequiredWithAll(_)
                | Self::RequiredWithout(_)
        )
    }

    /// With one of these rules the size of a numeric value is the number itself.
    pub fn is_numeric(&self) -> bool {
        matches!(self, Self::Integer | Self::Numeric)
    }
}

/// The arguments: comma separated, with `"` around an argument that has a comma.
fn list(text: &str) -> Vec<String> {
    php_std::csv::str_getcsv(text.as_bytes(), b',', b'"', Some(b'\\'))
        .into_iter()
        .map(|field| String::from_utf8_lossy(&field.unwrap_or_default()).into_owned())
        .collect()
}

fn limit(text: &str) -> Result<Limit, String> {
    let number = numeric_str(text).ok_or_else(|| format!("`{text}` is not a number"))?;

    Ok(Limit {
        text: text.to_owned(),
        number,
    })
}

/// A PHP pattern with delimiters and flags, such as `/^a/i`.
fn pattern(text: &str) -> Result<Regex, String> {
    let open = text.chars().next().ok_or("it needs a pattern")?;
    let close = match open {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '<' => '>',
        c if c.is_ascii_punctuation() && c != '\\' => c,
        _ => return Err("the pattern needs delimiters, such as `/^a/`".to_owned()),
    };
    let body = &text[1..];
    // Laravel splits the rule string at `|` first, so a pattern with `|` loses its end there too.
    let end = body
        .rfind(close)
        .ok_or("the pattern has no closing delimiter (a pattern cannot contain `|`)")?;
    let (body, flags) = (&body[..end], &body[end + 1..]);

    // Without the flag `u`, `\d` and `\w` match only ASCII.
    let mut builder = RegexBuilder::new(body);
    builder.unicode(false);
    for flag in flags.chars() {
        match flag {
            'i' => builder.case_insensitive(true),
            'm' => builder.multi_line(true),
            's' => builder.dot_matches_new_line(true),
            'x' => builder.ignore_whitespace(true),
            'u' => builder.unicode(true),
            'D' => &mut builder,
            _ => return Err(format!("the pattern flag `{flag}` is not supported")),
        };
    }

    builder.build().map_err(|error| error.to_string())
}
