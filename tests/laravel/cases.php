<?php

// Each case: [rules, data, custom messages]. JSON text keeps the difference between `1` and `1.0`, and `[]` and `{}`.

$cases = [];
$add = function (array $rules, string $json, array $messages = []) use (&$cases) {
    $cases[] = ['rules' => $rules, 'json' => $json, 'messages' => $messages];
};

// Every single rule against the same awkward values.
$values = [
    'null', 'true', 'false', '0', '1', '-1', '5', '12', '4.5', '1.0', '0.1', '1e25', '1e15', '9223372036854775807', '18446744073709551615',
    '""', '" "', '"\\u00a0"', '"0"', '"1"', '"5"', '" 5 "', '"+5"', '"-0"', '"-5"', '"012"', '"1e3"', '".5"', '"5."', '"0x1A"', '"4.50"',
    '"9223372036854775808"', '"true"', '"false"', '"yes"', '"abc"', '"abcdef"', '"\\u00e9\\u00e9\\u00e9"', '"a-b_c"', '"a b"', '"abc\\n"',
    '[]', '{}', '[1,2,3]', '["abc","x"]', '[[1]]', '{"a":1,"b":2}', '{"a":null}',
];
$rules = [
    'required', 'filled', 'present', 'missing', 'string', 'numeric', 'integer', 'int', 'boolean', 'bool', 'array', 'array:a,b', 'json', 'uuid', 'alpha_dash',
    'date', 'email', 'url', 'timezone', 'min:3', 'max:3', 'between:2,4', 'numeric|min:3', 'numeric|max:3', 'integer|between:1,5', 'array|min:2', 'array|max:2',
    'array|between:2,3', 'numeric|max:4.50', 'in:abc,1,5', 'in:"a,b",abc', 'array|in:1,2,3', 'not_in:abc,1', 'regex:/^[a-c]+$/', 'not_regex:/^[a-c]+$/', 'regex:/^A/i', 'regex:#^\d+$#',
    'required_array_keys:a', 'nullable|string', 'nullable|integer|min:3', 'required|string|max:3', 'nullable|required|string', 'bail|string|min:9|max:1',
    'string|min:9|max:1', 'sometimes|required|string', 'required|nullable|in:abc', 'exists:t,id', 'unique:t,id', 'string|exists:t,id', 'required|exists:t,id',
];
foreach ($rules as $rule) {
    $add(['value' => $rule], '{}');
    foreach ($values as $value) {
        $add(['value' => $rule], '{"value":'.$value.'}');
    }
}

foreach ([
    'a@b.co', 'a.b+c@example.com', 'A@localhost', 'a@1.2', 'a', 'a@', '@b.c', 'a@@b.c', ' a@b.c', 'a@b.c ', '.a@b.c', 'a.@b.c', 'a..b@c.d', 'a@b..c', 'a@b.c.',
    'a@-b.c', 'a@b-.c', 'é@b.c', 'a@bücher.de', '"a b"@b.c', '"a@b"@c.d', 'a(note)@b.c', 'a@[127.0.0.1]', 'a@[IPv6:::1]', 'a b@c.d', 'a,b@c.d', 'a;b@c.d', "a@b.c\n", "a\n@b.c",
    'a@b_c.d', "o'neil@x.ie", str_repeat('a', 64).'@b.c', str_repeat('a', 65).'@b.c', 'a@'.str_repeat('b', 63).'.c', 'a@'.str_repeat('b', 64).'.c', 'a@'.str_repeat('b.', 130).'c', '<a@b.c>', 'a@b.c, d@e.f', 'a\\@b.c', 'a@b,c',
] as $email) {
    $add(['email' => 'required|email'], json_encode(['email' => $email]));
}
foreach ([
    'http://a.b', 'https://example.com/a?b=c#d', 'example.com', 'ftp://x.y', 'mailto:a@b.c', 'mailto://a', 'javascript://x', 'http://', 'http:///a', 'http://a b', 'http://a.b/c d',
    'HTTP://A.B', 'http://localhost:8080', 'http://127.0.0.1', 'http://[::1]/', 'http://[zz]/', 'http://user:pass@a.b', 'http://bücher.de/ü', 'http://a_b.c', 'http://a..b', 'http://a.b.', 'http://a.b:x',
    'http://a.b/%zz', 'http://a.b/%20', "http://a.b\n", 'https://a.b/?q[]=1', 'http://-a.b', 'https://a.b/(x)', 'app://x', 'foo://x', 'http://a.b?c', 'http://a.b/|', 'http://xn--bcher-kva.de',
] as $url) {
    $add(['url' => 'url'], json_encode(['url' => $url]));
}
foreach ([
    '2026-01-31', '2026-02-30', '2026-13-01', '2026-1-2', '2026-01-31 10:00:00', '2026-01-31T10:00:00Z', '2026-01-31T10:00:00.123+02:00', '2026-01-31 10:00', '2026-01-31 25:00:00', '01/31/2026', '31/01/2026', '31.01.2026',
    '31-01-2026', 'January 31, 2026', '31 Jan 2026', 'tomorrow', 'now', '+1 day', '10:00', '20260131', '1700000000', '@1700000000', 'yesterday-ish', 'x', '2024-02-29', '2026-02-29', '2026-W05-1', '2026-01-31x', '0000-00-00', 'Sat, 31 Jan 2026 10:00:00 GMT', '2026-01-31 ',
] as $date) {
    $add(['date' => 'date'], json_encode(['date' => $date]));
}
foreach (['UTC', 'utc', 'GMT', 'Europe/Paris', 'europe/paris', 'Asia/Dhaka', 'Asia/Calcutta', 'US/Pacific', 'EST', '+02:00', 'Mars/Phobos', 'America/Argentina/Buenos_Aires'] as $zone) {
    $add(['zone' => 'timezone'], json_encode(['zone' => $zone]));
}
foreach (['550e8400-e29b-41d4-a716-446655440000', '550E8400-E29B-41D4-A716-446655440000', '550e8400e29b41d4a716446655440000', "550e8400-e29b-41d4-a716-446655440000\n", '550e8400-e29b-41d4-a716-44665544000g'] as $uuid) {
    $add(['trace_id' => 'required|uuid'], json_encode(['trace_id' => $uuid]));
}
foreach (['{"a":1}', '[1', 'null', '"x"', '1', ' {} ', "{'a':1}", ''] as $json) {
    $add(['data_json' => 'nullable|json'], json_encode(['data_json' => $json]));
}

// Rules that read other fields.
$dependent = [
    ['b' => 'required_with:a'], ['b' => 'required_with:a,c'], ['b' => 'required_with_all:a,c'], ['b' => 'required_without:a'], ['b' => 'required_without:a,c|string'],
    ['b' => 'missing_with:a'], ['b' => 'missing_with:a,first_name|sometimes|numeric'], ['b' => 'missing_if:a,true'], ['b' => 'missing_if:a,true|sometimes|numeric'], ['b' => 'missing_if:a,1,2'], ['b' => 'missing_if:a,null'], ['b' => 'missing_if:a,x'],
    ['a' => 'required_without:b|string', 'b' => 'required_without:a|string'],
];
foreach ($dependent as $rules) {
    foreach (['{}', '{"a":1}', '{"b":1}', '{"a":1,"b":2}', '{"a":true,"b":2}', '{"a":false,"b":2}', '{"a":"true","b":2}', '{"a":"1.0","b":2}', '{"a":null,"b":2}', '{"a":"","b":2}', '{"a":"x","b":""}', '{"a":"x","b":null}', '{"a":1,"c":[]}', '{"a":1,"c":2}', '{"b":"x","first_name":1}', '{"a":[1],"b":1}'] as $json) {
        $add($rules, $json);
    }
}

// Paths, names in messages, and the validated data.
$add(['bodyText' => 'required', 'first_name' => 'required', 'URL' => 'required', 'a.b_c' => 'required', 'x-y' => 'required', 'user id' => 'required'], '{}');
foreach (['{}', '{"items":[]}', '{"items":null}', '{"items":"x"}', '{"items":[1,"x"]}', '{"items":[{},{"first_name":""},{"first_name":"A","extra":1,"age":3}]}', '{"items":{"k":{"first_name":"A"},"l_m":{}}}', '{"items":{"a.b":{"first_name":1}},"name":"n","other":2}', '{"items":[{"age":1},{"first_name":"B"}]}'] as $json) {
    $add(['items' => 'required|array', 'items.*.first_name' => 'required|string', 'items.*.age' => 'sometimes|integer', 'name' => 'required'], $json);
    $add(['items.*.first_name' => 'required|string', 'name' => 'required', 'items' => 'array'], $json);
    $add(['items' => 'nullable', 'items.*.first_name' => 'required_with:items.*.age,name'], $json);
    $add(['items.*' => 'required|array'], $json);
    $add(['items.*' => 'required_array_keys:first_name'], $json);
    $add(['items.0.first_name' => 'required'], $json);
}
foreach (['{"g":[{"t":["a",1]},{"t":[]},{}]}', '{"g":[{"t":{"x":"y"}}]}', '{"g":[[]]}', '{"g":[{"t":"s"}]}'] as $json) {
    $add(['g.*.t.*' => 'string'], $json);
    $add(['g.*.t.*.n' => 'required'], $json);
    $add(['g.*.t' => 'required|array', 'g.*.t.*' => 'required|integer'], $json);
}
foreach (['[1,2,1]', '["1",1,"1.0"]', '["a","A"]', '["abc",0]', '[null,""]', '[null,"0"]', '[null,0]', '[true,"x",""]', '[true,1,2]', '[false,null]', '[1.5,"1.5"]', '["1e1","10"]', '[" 1","1"]', '["a ","a"]', '[[1],[1]]', '[]', '[0,"-0"]', '[9007199254740993,9007199254740992]'] as $list) {
    $add(['v.*' => 'distinct'], '{"v":'.$list.'}');
}
$add(['m' => 'required|array', 'm.*.id' => 'required|distinct|exists:t,id'], '{"m":[{"id":1},{"id":1},{"id":7},{}]}');
$add(['ids' => 'required|array|min:1', 'ids.*' => 'integer', 'confirm' => 'required|in:DELETE'], '{"ids":[1,"2","x"],"confirm":"DELETE","more":1}');
$add(['ids' => 'required|array|min:1', 'ids.*' => 'integer', 'confirm' => 'required|in:DELETE'], '{"ids":[3,"2"],"confirm":"DELETE","more":1}');
$add(['a' => 'nullable|string', 'b' => 'nullable|string', 'c' => 'integer'], '{"a":null,"c":"5","d":1}');
$add(['e.*.a' => 'nullable', 'e.*.b' => 'nullable'], '{"e":[{"b":1},{"a":1,"b":2}]}');
$add(['e.*.a' => 'nullable'], '{"e":[{"b":1},{"a":1}]}');

// Custom messages.
$add(['name' => 'required|string', 'age' => 'integer|min:18', 'items.*.id' => 'required'], '{"age":3,"items":[{}]}', [
    'name.required' => 'Fill in :attribute.', 'age.min' => ':Attribute is under :min.', 'items.*.id.required' => 'Row without id: :attribute',
]);
$add(['name' => 'required|string', 'last_name' => 'required'], '{"name":5}', ['required' => ':ATTRIBUTE?', 'name' => 'Bad name', 'name.string' => 'Not text']);
$add(['name' => 'string|max:2'], '{"name":[]}', ['name' => 'Bad name']);
$add(['a' => 'between:3,4', 'b' => 'required_with:a'], '{"a":"x"}', ['a.between' => ':min to :max', 'b.required_with' => 'needs :values']);

return $cases;
