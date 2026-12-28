//! Every case of `laravel/cases.php` has the answer of a real Laravel in `laravel/expected.json`.

use serde_json::{Value, json};
use validation::Rules;

/// PHP has one array type: `{}` is `[]`, and an object with the keys 0, 1, 2 is a list.
fn as_php(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let is_list = map.keys().enumerate().all(|(index, key)| *key == index.to_string());
            let entries = map.into_iter().map(|(key, value)| (key, as_php(value)));
            if is_list {
                entries.map(|(_, value)| value).collect()
            } else {
                Value::Object(entries.collect())
            }
        }
        Value::Array(items) => items.into_iter().map(as_php).collect(),
        // An integer above `i64::MAX` is a float in PHP.
        Value::Number(number) if number.is_u64() && !number.is_i64() => json!(number.as_f64()),
        other => other,
    }
}

fn pairs(value: &Value) -> Vec<(String, String)> {
    serde_json::from_value(value.clone()).unwrap()
}

/// The differences that the README names.
fn is_known_difference(case: &Value) -> bool {
    let data = case["json"].as_str().unwrap();
    let rules = case["rules"].to_string();
    // A `$` in PHP also matches before a line break at the end of the text.
    let line_break = (rules.contains("regex:/^[a-c]+$/") && data == r#"{"value":"abc\n"}"#)
        || (rules.contains(r#""url""#) && data == r#"{"url":"http:\/\/a.b\n"}"#);
    // Laravel does not see that a field comes from a path with `*` when a key of the data has a dot.
    let dotted_key =
        data.contains(r#""a.b":{"first_name":1}"#) && rules.contains(r#""items.*.first_name","required|string""#);

    line_break || dotted_key
}

#[test]
fn answers_like_laravel() {
    let expected: Value = serde_json::from_str(include_str!("laravel/expected.json")).unwrap();
    let cases = expected["cases"].as_array().unwrap();
    let mut wrong = Vec::new();
    for case in cases {
        let data: Value = serde_json::from_str(case["json"].as_str().unwrap()).unwrap();
        let rules = Rules::parse(pairs(&case["rules"]))
            .unwrap()
            .messages(pairs(&case["messages"]));
        // The rows of every table in `laravel/generate.php`.
        let is_row = |value: &Value| *value == 1 || *value == 5 || *value == "1" || *value == "5";
        let answer = rules.validate_with(&data, |lookup| is_row(lookup.value) == (lookup.rule == "exists"));

        let (errors, validated) = match answer {
            Ok(validated) => (json!([]), as_php(validated)),
            Err(errors) => (
                errors
                    .into_iter()
                    .map(|(field, messages)| json!([field, messages]))
                    .collect(),
                Value::Null,
            ),
        };
        let same = errors == case["errors"] && validated == as_php(case["validated"].clone());
        if same == is_known_difference(case) {
            wrong.push(format!("{case}\n   got {errors} {validated}"));
        }
    }

    assert!(cases.len() > 2800);
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(25)].join("\n")
    );
}
