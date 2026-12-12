<?php
// Records opis/json-schema's AbstractTest providers and PHP's answer for
// each case under each draft. Output: {class: [{args, results}]} where
// args is serialize() of the provider row (it keeps PHP types: lists,
// associative arrays, stdClass, int and float) and results maps a draft
// to "valid", "invalid" or "throws <short class>". Each class gets a new
// validator as AbstractTest::validator() builds it (FiltersTest adds its
// two filters), then for each draft: clearCache() and
// setDefaultDraftVersion() before its cases (the intent of
// draftValidationsProvider()). One case per line.
declare(strict_types=1);

$upstream = __DIR__ . '/../../upstream/opis';
spl_autoload_register(function (string $class) use ($upstream): void {
    $map = [
        'Opis\\JsonSchema\\Test\\' => "$upstream/json-schema/tests/",
        'Opis\\JsonSchema\\' => "$upstream/json-schema/src/",
        'Opis\\String\\' => "$upstream/string/src/",
        'Opis\\Uri\\' => "$upstream/uri/src/",
    ];
    foreach ($map as $prefix => $dir) {
        if (str_starts_with($class, $prefix)) {
            $file = $dir . str_replace('\\', '/', substr($class, strlen($prefix))) . '.php';
            if (is_file($file)) {
                require $file;
            }
            return;
        }
    }
});

// The test classes extend PHPUnit's TestCase; only their providers run here.
eval('namespace PHPUnit\\Framework; abstract class TestCase { public function __construct() {} }');

use Opis\JsonSchema\{SchemaLoader, Validator};
use Opis\JsonSchema\Exceptions\SchemaException;
use Opis\JsonSchema\Parsers\SchemaParser;
use Opis\JsonSchema\Resolvers\SchemaResolver;

$classes = ['ArrayTypeTest', 'BasicTest', 'BooleanTypeTest', 'DataTest', 'FiltersTest', 'IntegerTypeTest',
    'MapperTest', 'MultipleTypesTest', 'NullTypeTest', 'NumberTypeTest', 'ObjectTypeTest', 'PragmaTest',
    'RefTest', 'SlotTest', 'StringTypeTest'];

$out = [];
foreach ($classes as $short) {
    $class = "Opis\\JsonSchema\\Test\\$short";
    $test = new $class();

    $options = (new ReflectionMethod($class, 'parserOptions'))->invoke(null);
    $resolvers = (new ReflectionMethod($class, 'parserResolvers'))->invoke(null);
    $vocabulary = (new ReflectionMethod($class, 'parserVocabulary'))->invoke(null);

    $resolver = new SchemaResolver();
    $resolver->registerProtocolDir('file', '', "$upstream/json-schema/tests/schemas");
    $parser = new SchemaParser($resolvers, $options, $vocabulary);
    $validator = new Validator(new SchemaLoader($parser, $resolver));

    if ($short === 'FiltersTest') {
        $filters = $parser->getFilterResolver();
        $filters->registerCallable('string', 'oddLen', fn (string $value): bool => strlen($value) % 2 === 1);
        $filters->registerCallable('number', 'modulo',
            fn (float $number, array $args): bool => $number % $args['divisor'] == $args['reminder']);
    }

    $rows = $test->validationsProvider();
    $cases = [];
    foreach ($rows as $row) {
        $cases[] = ['args' => serialize($row), 'results' => []];
    }
    foreach ($parser->supportedDrafts() as $draft) {
        $validator->loader()->clearCache();
        $parser->setDefaultDraftVersion($draft);
        foreach ($rows as $i => $row) {
            [$uri, $data] = $row;
            $globals = $row[4] ?? null;
            $slots = $row[5] ?? null;
            try {
                $result = $validator->uriValidation($data, $uri, $globals ?? [], $slots);
                $answer = $result === null ? 'valid' : 'invalid';
            } catch (Throwable $e) {
                $answer = 'throws ' . (new ReflectionClass($e))->getShortName()
                    . ($e instanceof SchemaException ? ' (SchemaException)' : '');
            }
            $cases[$i]['results'][$draft] = $answer;
        }
    }
    $out[$short] = $cases;
}

echo "{\n";
$first = true;
foreach ($out as $short => $cases) {
    echo $first ? '' : ",\n";
    $first = false;
    echo json_encode($short), ": [\n";
    foreach ($cases as $i => $case) {
        echo '  ', json_encode($case, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE),
            $i + 1 < count($cases) ? ",\n" : "\n";
    }
    echo ']';
}
echo "\n}\n";
