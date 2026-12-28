//! Behaviour that the Laravel cases do not cover.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use validation::Rules;

#[test]
fn a_mistake_in_a_rule_is_an_error() {
    for (rule, reason) in [
        ("requird", "not supported"),
        ("required_if:a,1", "not supported"),
        ("email:dns", "arguments"),
        ("min", "one number"),
        ("min:x", "not a number"),
        ("between:1", "two numbers"),
        ("missing_if:a", "a field and a value"),
        ("in", "needs an argument"),
        ("regex", "needs a pattern"),
        ("regex:abc", "delimiters"),
        ("regex:/a|b/", "cannot contain `|`"),
        ("regex:/(/", "unclosed"),
        ("regex:/a/e", "flag `e`"),
        ("regex:/(?=a)/", "look-around"),
        ("regex:\u{e9}a\u{e9}", "delimiters"),
    ] {
        let error = Rules::parse([("name", rule)]).unwrap_err();
        assert_eq!(error.field, "name");
        assert!(error.reason.contains(reason), "{rule}: {error}");
    }
}

#[test]
fn database_rules_ask_the_program_once_per_clean_field() {
    let rules = Rules::parse([("id", "integer|exists:users,id"), ("name", "string|unique:users,name")]).unwrap();
    let mut asked = Vec::new();
    let answer = rules.validate_with(&json!({"id": "x", "name": "Ada"}), |lookup| {
        asked.push(format!(
            "{} {:?} {} {}",
            lookup.rule, lookup.arguments, lookup.field, lookup.value
        ));
        false
    });

    assert_eq!(asked, [r#"unique ["users", "name"] name "Ada""#]);
    let errors = answer.unwrap_err();
    assert_eq!(errors.get("id"), ["The id field must be an integer."]);
    assert_eq!(errors.get("name"), ["The name has already been taken."]);
}

#[test]
fn a_database_rule_without_a_lookup_fails() {
    let rules = Rules::parse([("id", "exists:users,id")]).unwrap();

    assert!(rules.validate(&json!({"id": 1})).is_err());
}

#[test]
fn a_program_can_read_fewer_dates() {
    let data = json!({"day": "31 Jan 2026"});
    let rules = Rules::parse([("day", "date")]).unwrap();
    assert!(rules.validate(&data).is_ok());
    assert!(rules.dates(|text| text.len() == 10).validate(&data).is_err());
}

#[test]
fn errors_show_the_first_message_and_the_count() {
    let text = |data: Value| {
        let rules = Rules::parse([("a", "required"), ("b", "required"), ("c", "required")]).unwrap();
        rules.validate(&data).unwrap_err().to_string()
    };

    assert_eq!(text(json!({"b": 1, "c": 1})), "The a field is required.");
    assert_eq!(text(json!({"c": 1})), "The a field is required. (and 1 more error)");
    assert_eq!(text(json!({})), "The a field is required. (and 2 more errors)");
}

/// The time must grow with the size of the data, not with its square.
#[test]
fn large_lists_are_fast() {
    let start = Instant::now();
    let list: Vec<Value> = (0..200_000).map(|id| json!({"id": id})).collect();
    let rules = Rules::parse([("list", "required|array"), ("list.*.id", "required|integer|distinct")]).unwrap();
    let data = json!({"list": list});
    assert_eq!(rules.validate(&data).unwrap(), data);

    let bad = Rules::parse([("list.*.id", "string")])
        .unwrap()
        .validate(&data)
        .unwrap_err();
    assert_eq!(bad.iter().count(), 200_000);
    assert!(start.elapsed() < Duration::from_secs(20), "{:?}", start.elapsed());
}

/// Long and strange texts may not panic or hang.
#[test]
fn hostile_texts_do_no_harm() {
    let start = Instant::now();
    let rule = "date|email|url|uuid|timezone|json|alpha_dash|integer|numeric|between:1,2|regex:/^(a+)+$/";
    let rules = Rules::parse([("x", rule)]).unwrap();
    for part in [
        "a",
        "1",
        "9",
        ".",
        "@",
        "\"",
        "(",
        "[",
        "{",
        "%",
        "\u{0}",
        "\u{e9}",
        "+1 day ",
        "http://a.",
        "a@b.",
        "1e",
        "-",
    ] {
        for count in [1, 2, 50, 20_000] {
            let data = json!({"x": part.repeat(count)});
            // Only the NUL text passes: it is blank, so no rule runs.
            assert_eq!(rules.validate(&data).is_ok(), part == "\u{0}", "{part}");
        }
    }
    assert!(start.elapsed() < Duration::from_secs(30), "{:?}", start.elapsed());
}
