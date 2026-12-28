# validation

[![CI](https://github.com/lavluda/validation-rs/actions/workflows/test.yml/badge.svg?branch=main)](https://github.com/lavluda/validation-rs/actions/workflows/test.yml)
[![Version](https://img.shields.io/github/v/tag/lavluda/validation-rs?label=version&sort=semver)](https://github.com/lavluda/validation-rs/tags)
[![Rust version](https://img.shields.io/badge/rust-1.100%2B-orange)](https://github.com/lavluda/validation-rs/blob/main/Cargo.toml)
[![License](https://img.shields.io/github/license/lavluda/validation-rs)](https://github.com/lavluda/validation-rs/blob/main/LICENSE)
[![Dependencies](https://deps.rs/repo/github/lavluda/validation-rs/status.svg)](https://deps.rs/repo/github/lavluda/validation-rs)
[![Open issues](https://img.shields.io/github/issues/lavluda/validation-rs)](https://github.com/lavluda/validation-rs/issues)

**Check JSON data in Rust with rule strings such as `required|string|max:255`.**

The rules, the answers and the English messages are those of Laravel. It needs no web framework.

[Install](#install) · [Quick start](#quick-start) · [Rules](#rules) · [Database rules](#database-rules) · [Messages](#messages) · [Differences from Laravel](#differences-from-laravel) · [Tests](#tests) · [License](#license)

## Install

```toml
[dependencies]
validation = { git = "https://github.com/lavluda/validation-rs", tag = "v0.1.0" }
```

The crate is not on crates.io. The crate `validation` there is another project.

## Quick start

```rust
use serde_json::json;
use validation::Rules;

let rules = Rules::parse([
    ("email", "required|email"),
    ("items", "required|array|max:50"),
    ("items.*.id", "required|integer|distinct"),
])?;

match rules.validate(&json!({"items": [{"id": 1}, {"id": "x"}]})) {
    Ok(data) => println!("{data}"),       // only the fields that have a rule
    Err(errors) => {
        println!("{errors}");             // The email field is required. (and 1 more error)
        println!("{}", errors.to_json()); // {"email": [..], "items.1.id": [..]}
    }
}
```

`Rules::parse` fails for an unknown rule or a wrong argument, so a typo never turns a check off.

## Rules

| For | Rules |
| --- | --- |
| Presence | `required`, `required_with`, `required_with_all`, `required_without`, `filled`, `present`, `missing`, `missing_if`, `missing_with` |
| Flow | `bail`, `nullable`, `sometimes` |
| Type | `string`, `integer` (`int`), `numeric`, `boolean` (`bool`), `array`, `json` |
| Size | `min`, `max`, `between` |
| Text | `email`, `url`, `uuid`, `alpha_dash`, `date`, `timezone`, `regex`, `not_regex` |
| Lists | `in`, `not_in`, `distinct`, `required_array_keys` |
| Database | `exists`, `unique` |

A field is a path with dots. `*` stands for each element of a list or an object.

`date` takes every date that PHP reads, such as `31 Jan 2026`. Use `Rules::dates` when your program reads fewer formats.

## Database rules

The crate has no database code. Your function answers `exists` and `unique`:

```rust
let answer = rules.validate_with(&data, |lookup| {
    // lookup.rule, lookup.arguments, lookup.field, lookup.value
    is_in_my_table(lookup.arguments, lookup.value)
});
```

Without a function these two rules fail. With an async database, call `validate_with` twice: collect the questions and answer `true`, get the answers, then validate with them.

## Messages

```rust
let rules = rules.messages([
    ("email.required", "Please fill in your :attribute."),
    ("items.*.id.integer", "This id is not a number."),
    ("max", "Too long, :max is the limit."),
]);
```

## Differences from Laravel

- `$` in a pattern matches only at the end of the text. In PHP it also matches before a line break at the end. The rule `url` follows the same line.
- Patterns use the [`regex`](https://docs.rs/regex) crate: no look-around and no backreferences. `Rules::parse` refuses them.
- When a key of the data has a dot, a message shows the path as it is.
- Files, translations, attribute names, the placeholders `:input`, `:index` and `:position`, and the arguments of `email`, `distinct`, `integer` and `timezone` are not supported.

## Tests

`tests/laravel/expected.json` holds the answers of a real Laravel 13.40 for 2882 cases. To make them again:

```sh
php tests/laravel/generate.php /path/to/laravel-app/vendor/autoload.php
```

## License

MIT. The pattern of `url` comes from Laravel and Symfony, both MIT.
