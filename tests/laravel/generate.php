<?php

// Write expected.json with the answers of a real Laravel. Usage:
//   php tests/laravel/generate.php /path/to/laravel-app/vendor/autoload.php

use Illuminate\Container\Container;
use Illuminate\Foundation\Application;
use Illuminate\Translation\ArrayLoader;
use Illuminate\Translation\Translator;
use Illuminate\Validation\PresenceVerifierInterface;
use Illuminate\Validation\Validator;

require $argv[1];

$lines = require dirname((new ReflectionClass(Translator::class))->getFileName()).'/lang/en/validation.php';
$loader = (new ArrayLoader)->addMessages('en', 'validation', $lines);
Container::setInstance(new Container);

// The rows of every table: the ids 1 and 5. The tests of the Rust side use the same rule.
$presence = new class implements PresenceVerifierInterface
{
    public function getCount($collection, $column, $value, $excludeId = null, $idColumn = null, array $extra = [])
    {
        return in_array($value, [1, 5, '1', '5'], true) ? 1 : 0;
    }

    public function getMultiCount($collection, $column, array $values, array $extra = [])
    {
        return 0;
    }
};

$answers = [];
foreach (require __DIR__.'/cases.php' as $case) {
    $validator = new Validator(new Translator($loader, 'en'), json_decode($case['json'], true), $case['rules'], $case['messages']);
    $validator->setPresenceVerifier($presence);
    $answer = [
        'rules' => array_map(null, array_keys($case['rules']), array_values($case['rules'])),
        'json' => $case['json'],
        'messages' => array_map(null, array_keys($case['messages']), array_values($case['messages'])),
    ];
    try {
        $failed = $validator->fails();
        $errors = $validator->errors()->toArray();
        $answer['errors'] = array_map(fn ($key) => [(string) $key, $errors[$key]], array_keys($errors));
        if (! $failed) {
            $answer['validated'] = $validator->validated();
        }
    } catch (Throwable $error) {
        $answer['throws'] = get_class($error).': '.$error->getMessage();
    }
    $answers[] = json_encode($answer, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION | JSON_THROW_ON_ERROR);
}

file_put_contents(__DIR__.'/expected.json', '{"laravel":"'.Application::VERSION.'","php":"'.PHP_VERSION."\",\"cases\":[\n".implode(",\n", $answers)."\n]}\n");
file_put_contents(dirname(__DIR__, 2).'/src/timezones.txt', implode("\n", timezone_identifiers_list())."\n");
echo count($answers), " cases\n";
