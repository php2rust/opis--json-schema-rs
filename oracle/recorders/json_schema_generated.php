<?php
// Records PHP's answers for generated schemas and values: every keyword of
// every draft (also with values that the parsers refuse), references,
// $data pointers, $filters, $pragma, $error and $map. The generator has a
// fixed seed. The formats that need ext/intl are not used here.
//
// Output: a JSON list with one case per line. `schema` and `value` are JSON
// texts. `result` is {valid: true}, {errors: {format, detailed}} (JSON texts
// of ErrorFormatter::format() and formatOutput(..., 'verbose')) or
// {throws: short class, message}; `after` is the value after the validation
// (the keyword default changes it).
//
//   json_schema_generated.php [COUNT] [SEED]
declare(strict_types=1);

$upstream = __DIR__ . '/../../upstream/opis';
spl_autoload_register(function (string $class) use ($upstream): void {
    $map = [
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

use Opis\JsonSchema\Errors\ErrorFormatter;
use Opis\JsonSchema\{SchemaLoader, Validator};
use Opis\JsonSchema\Parsers\SchemaParser;
use Opis\JsonSchema\Resolvers\SchemaResolver;

const FLAGS = JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE;

$count = (int) ($argv[1] ?? 6000);
mt_srand((int) ($argv[2] ?? 2612));

function chance(int $percent): bool
{
    return mt_rand(1, 100) <= $percent;
}

function pick(array $list)
{
    return $list[mt_rand(0, count($list) - 1)];
}

function some(array $list, int $max): array
{
    $out = [];
    for ($i = mt_rand(0, $max); $i > 0; $i--) {
        $out[] = pick($list);
    }
    return $out;
}

const NAMES = ['a', 'b', 'c', 'ab', '0', '1', 'a/b', 'x~y', 'é', ''];
const STRINGS = ['', 'a', 'ab', 'abc', 'A1', '12', 'é', '日本語', '😀x', '2020-01-02', '10:00:00Z', '2020-01-02T03:04:05Z',
    'P1D', 'http://a.b/c', 'a@b.co', '1.2.3.4', '::1', '/a/b', '1/a', 'eyJhIjoxfQ==', '{"a":1}', 'x=41', 'true', '0', '1.5', "a\nb"];
const NUMBERS = [0, 1, 2, 3, 5, 10, -1, -7, 0.5, 1.5, 2.0, 0.1, 0.3, 4.2, 1e20, 100, 1e-7, 9007199254740993];
const TYPES = ['string', 'number', 'integer', 'boolean', 'null', 'object', 'array'];
const PATTERNS = ['a', '^a', 'b$', '^[a-c]+$', '\\d', '^$', '^.{2,}$', '(a|b)c?', '\\p{L}+', '^\\S+$', '[^0-9]', '(?i)A'];
const FORMATS = ['date', 'time', 'date-time', 'duration', 'uri', 'uri-reference', 'uri-template', 'regex', 'ipv4', 'ipv6',
    'uuid', 'email', 'hostname', 'json-pointer', 'relative-json-pointer', 'iri', 'iri-reference', 'unknown'];
const POINTERS = ['/a', '/b', '1/a', '0', '1/b', '/a/b', '/0', '2/c', '0#', '1#', '/', '', 'bad pointer', '/a~1b', '/x~0y'];

function value(int $depth = 0)
{
    $kind = mt_rand(0, $depth >= 3 ? 4 : 9);
    switch ($kind) {
        case 0:
            return pick([null, true, false]);
        case 1:
        case 2:
            return pick(STRINGS);
        case 3:
        case 4:
            return pick(NUMBERS);
        case 5:
        case 6:
            $list = [];
            for ($i = mt_rand(0, 4); $i > 0; $i--) {
                $list[] = value($depth + 1);
            }
            return $list;
        default:
            $object = new stdClass();
            foreach (some(NAMES, 5) as $name) {
                $object->{$name} = value($depth + 1);
            }
            return $object;
    }
}

function map(callable $f, array $names = NAMES, int $max = 3): object
{
    $object = new stdClass();
    foreach (some($names, $max) as $name) {
        $object->{$name} = $f();
    }
    return $object;
}

function schema(int $depth)
{
    if (chance(8)) {
        return chance(70);
    }
    $schema = new stdClass();
    for ($i = mt_rand(1, $depth === 0 ? 5 : 3); $i > 0; $i--) {
        keyword($schema, $depth);
    }
    return $schema;
}

function schemas(int $depth): array
{
    $list = [];
    for ($i = mt_rand(1, 3); $i > 0; $i--) {
        $list[] = schema($depth);
    }
    return $list;
}

function data_ref(): object
{
    return (object) ['$data' => pick(POINTERS)];
}

function count_value()
{
    return chance(80) ? mt_rand(0, 4) : (chance(60) ? data_ref() : pick([-1, 1.5, 2.0, 'x', null]));
}

function number_value()
{
    return chance(85) ? pick(NUMBERS) : (chance(60) ? data_ref() : pick(['x', null, true]));
}

function ref(): string
{
    return pick(['#', '#/$defs/a', '#/$defs/b', '#/definitions/a', '#/definitions/a', '#named', '#/$defs/missing', '#/$defs/c',
        'other#', 'http://e.x/other#/$defs/z', '/other', '0', '1', '0/not', '#/properties/a']);
}

function keyword(object $schema, int $depth): void
{
    $next = $depth + 1;
    $sub = fn () => $depth >= 3 ? pick([true, false, (object) ['type' => pick(TYPES)]]) : schema($next);
    $list = fn () => $depth >= 3 ? [true, (object) ['type' => pick(TYPES)]] : schemas($next);
    switch (mt_rand(0, 53)) {
        case 0:
        case 1:
        case 2:
            $schema->type = chance(70) ? pick(TYPES) : (chance(90) ? some(TYPES, 3) : pick(['foo', 1, null, ['x']]));
            break;
        case 3:
            $schema->const = chance(80) ? value(2) : data_ref();
            break;
        case 4:
            $schema->enum = chance(85) ? [value(2), value(2), pick(STRINGS)] : pick([[], 'x', data_ref()]);
            break;
        case 5:
        case 6:
            $schema->format = chance(85) ? pick(FORMATS) : pick([1, data_ref()]);
            break;
        case 7:
            $schema->minLength = count_value();
            break;
        case 8:
            $schema->maxLength = count_value();
            break;
        case 9:
            $schema->pattern = chance(85) ? pick(PATTERNS) : pick(['(', 1, data_ref()]);
            break;
        case 10:
            $schema->contentEncoding = pick(['base64', 'binary', 'quoted-printable', 'unknown', 1]);
            break;
        case 11:
            $schema->contentMediaType = pick(['application/json', 'application/json', 1]);
            break;
        case 12:
            $schema->contentSchema = $sub();
            break;
        case 13:
            $schema->minimum = number_value();
            break;
        case 14:
            $schema->maximum = number_value();
            break;
        case 15:
            $schema->exclusiveMinimum = chance(80) ? number_value() : chance(50);
            break;
        case 16:
            $schema->exclusiveMaximum = chance(80) ? number_value() : chance(50);
            break;
        case 17:
            $schema->multipleOf = number_value();
            break;
        case 18:
            $schema->minItems = count_value();
            break;
        case 19:
            $schema->maxItems = count_value();
            break;
        case 20:
            $schema->uniqueItems = chance(90) ? chance(80) : pick([1, data_ref()]);
            break;
        case 21:
        case 22:
            $schema->contains = $sub();
            if (chance(40)) {
                $schema->minContains = count_value();
            }
            if (chance(40)) {
                $schema->maxContains = count_value();
            }
            break;
        case 23:
        case 24:
            $schema->items = chance(65) ? $sub() : $list();
            break;
        case 25:
            $schema->prefixItems = $list();
            break;
        case 26:
            $schema->additionalItems = $sub();
            break;
        case 27:
            $schema->minProperties = count_value();
            break;
        case 28:
            $schema->maxProperties = count_value();
            break;
        case 29:
        case 30:
            $schema->required = chance(90) ? some(NAMES, 3) : pick(['a', [1], data_ref()]);
            break;
        case 31:
            $schema->dependencies = map(fn () => chance(50) ? some(NAMES, 2) : $sub());
            break;
        case 32:
            $schema->dependentRequired = map(fn () => some(NAMES, 2));
            break;
        case 33:
            $schema->dependentSchemas = map($sub);
            break;
        case 34:
            $schema->propertyNames = $sub();
            break;
        case 35:
        case 36:
        case 37:
        case 38:
            $schema->properties = map($sub, NAMES, 4);
            break;
        case 39:
            $schema->patternProperties = map($sub, chance(95) ? PATTERNS : ['('], 2);
            break;
        case 40:
            $schema->additionalProperties = $sub();
            break;
        case 41:
            $schema->if = $sub();
            if (chance(70)) {
                $schema->then = $sub();
            }
            if (chance(70)) {
                $schema->else = $sub();
            }
            break;
        case 42:
            $schema->anyOf = $list();
            break;
        case 43:
            $schema->allOf = $list();
            break;
        case 44:
            $schema->oneOf = $list();
            break;
        case 45:
            $schema->not = $sub();
            break;
        case 46:
            $schema->unevaluatedProperties = $sub();
            break;
        case 47:
            $schema->unevaluatedItems = $sub();
            break;
        case 48:
            $schema->default = value(2);
            break;
        case 49:
        case 50:
            $schema->{pick(['$ref', '$ref', '$ref', '$dynamicRef', '$recursiveRef'])} = ref();
            if (chance(25)) {
                $schema->{'$ref'} = pick(['#/$defs/{n}', '#/$defs/{n}', 'other#/$defs/{n}', '/{+n}#']);
                $schema->{'$vars'} = pick([(object) ['n' => 'a'], (object) ['n' => variables()], (object) [], 1]);
            }
            if (chance(25)) {
                $schema->{'$map'} = variables();
            }
            if (chance(15)) {
                $schema->{'$globals'} = (object) ['n' => pick(['b', variables()])];
            }
            if (chance(20)) {
                $schema->{'$inject'} = pick([(object) ['s' => $sub(), 't' => $sub()], (object) ['s' => 't', 't' => 's'],
                    ['s', 't'], (object) ['s' => $sub(), 'u' => 'missing'], 'x', true]);
            }
            break;
        case 51:
            $schema->{'$filters'} = pick(['schema-exists', 'unknown', ['equals'],
                (object) ['$func' => 'min-date', '$vars' => (object) ['value' => '2020-01-01']],
                (object) ['$func' => 'equals', '$vars' => (object) ['value' => value(2)]],
                (object) ['$func' => 'equals', '$vars' => (object) ['value' => (object) ['$ref' => pick(POINTERS)], 'strict' => true]],
                (object) ['$func' => 'data-exists', '$vars' => (object) ['ref' => pick(POINTERS)]],
                (object) ['$func' => 'format-exists', '$vars' => (object) ['format' => pick(FORMATS)]],
                (object) ['$func' => 'regex', '$vars' => (object) ['pattern' => pick(PATTERNS)]],
            ]);
            break;
        case 52:
            if (chance(50)) {
                $schema->{'$pragma'} = pick([(object) ['maxErrors' => pick([1, 3, -1, 'x'])],
                    (object) ['cast' => pick(['string', 'number', 'integer', 'boolean', 'object', 'array', 'x'])],
                    (object) ['globals' => (object) ['g' => pick(NUMBERS)]]]);
            } else {
                $schema->{'$error'} = pick(['Bad {data:type} at {data:path}', (object) ['*' => 'Any: {schema:keyword}'],
                    (object) ['type' => 'Want {expected}, got {type}', 'required' => (object) ['a' => 'No a', '*' => 'Some: {missing}']],
                    (object) ['properties' => (object) ['a' => 'Bad a', '*' => 'Bad property'], 'minimum' => '{min}']]);
            }
            break;
        case 53:
            $schema->{'$slots'} = pick([(object) ['s' => $sub()], (object) ['s' => 't', 't' => $sub()],
                (object) ['s' => $sub(), 'u' => false], (object) ['s' => 's'], 1, (object) []]);
            break;
    }
}

/** The value of $map, $vars or $globals: constants and pointers. */
function variables()
{
    $pointer = fn () => (object) ['$ref' => pick(POINTERS)];
    return pick([
        $pointer(),
        (object) ['$ref' => pick(POINTERS), 'default' => pick(['a', null, 1])],
        (object) ['$ref' => pick(POINTERS), '$each' => (object) ['v' => (object) ['$ref' => pick(['0', '0/a', '0#'])]]],
        (object) ['a' => $pointer(), 'b' => pick(STRINGS), 'c' => [$pointer(), pick(NUMBERS)]],
        [$pointer(), 'x', $pointer()],
        (object) [],
    ]);
}

function root(): object
{
    $schema = schema(0);
    if (!is_object($schema)) {
        $schema = (object) ['not' => $schema];
    }
    // An id gives stable names in the output (upstream makes them from
    // spl_object_id()).
    $schema->{'$id'} = 'http://e.x/s';
    if (chance(60)) {
        $defs = new stdClass();
        foreach (['a', 'b', 'c'] as $name) {
            $defs->{$name} = schema(2);
        }
        if (is_object($defs->c)) {
            $defs->c->{'$anchor'} = 'named';
            if (chance(40)) {
                $defs->c->{'$dynamicAnchor'} = 'named2';
            }
        }
        $schema->{chance(70) ? '$defs' : 'definitions'} = $defs;
    }
    if (chance(20)) {
        $schema->{'$recursiveAnchor'} = true;
    }
    return $schema;
}

/**
 * Whether a schema can reach itself again for the same value (PHP then
 * uses all its memory). References are resolved in a simple way: one that
 * depends on the evaluation path also counts as one to the root.
 */
function loops(object $root): bool
{
    $at = function (array $path) use ($root) {
        $node = $root;
        foreach ($path as $key) {
            if (is_object($node) && isset($node->{$key})) {
                $node = $node->{$key};
            } elseif (is_array($node) && isset($node[$key])) {
                $node = $node[$key];
            } else {
                return null;
            }
        }
        return $node;
    };
    $state = [];
    $visit = function (array $path) use (&$visit, &$state, $at): bool {
        $node = $at($path);
        if (!is_object($node)) {
            return false;
        }
        $id = json_encode($path);
        if (isset($state[$id])) {
            return $state[$id] === 1;
        }
        $state[$id] = 1;
        $next = [];
        foreach (['not', 'if', 'then', 'else', 'contentSchema', 'propertyNames'] as $key) {
            $next[] = [...$path, $key];
        }
        foreach (['allOf', 'anyOf', 'oneOf', 'dependencies', 'dependentSchemas', '$slots', '$inject'] as $key) {
            if (isset($node->{$key})) {
                foreach ((array) $node->{$key} as $name => $_) {
                    $next[] = [...$path, $key, $name];
                }
            }
        }
        foreach (['$ref', '$dynamicRef', '$recursiveRef'] as $key) {
            $ref = $node->{$key} ?? null;
            if ($ref === null) {
                continue;
            }
            if ($key !== '$ref' || $ref === '#') {
                $next[] = [];
            }
            if (str_contains($ref, '{')) {
                array_push($next, [], ['$defs', 'a'], ['$defs', 'b'], ['$defs', 'c']);
            } elseif ($ref === '#named') {
                $next[] = ['$defs', 'c'];
                $next[] = ['definitions', 'c'];
            } elseif (str_starts_with($ref, '#/')) {
                $next[] = explode('/', substr($ref, 2));
            } elseif (preg_match('~^([01])(/not)?$~', $ref, $m)) {
                $next[] = [...($m[1] === '1' ? array_slice($path, 0, -1) : $path), ...(isset($m[2]) ? ['not'] : [])];
                $next[] = [];
            }
        }
        foreach ($next as $path) {
            if ($visit($path)) {
                return true;
            }
        }
        $state[$id] = 2;
        return false;
    };
    foreach (paths($root, []) as $path) {
        if ($visit($path)) {
            return true;
        }
    }
    return false;
}

/** The paths of all the objects in a schema. */
function paths($node, array $path): iterable
{
    if (is_object($node)) {
        yield $path;
    }
    if (is_object($node) || is_array($node)) {
        foreach ((array) $node as $key => $child) {
            yield from paths($child, [...$path, $key]);
        }
    }
}

$other = '{"$id":"http://e.x/other","type":["object","array"],"$defs":{"z":{"type":"string","minLength":2}}}';

$out = [];
$drafts = ['06', '07', '2019-09', '2020-12'];
for ($i = 0; $i < $count; $i++) {
    $draft = $drafts[$i % 4];
    $max = pick([1, 1, 3, -1]);
    $stop = chance(70);
    do {
        $root = root();
    } while (loops($root));
    $schema = json_encode($root, FLAGS);
    $json = json_encode(value(), FLAGS);
    $resolver = new SchemaResolver();
    $resolver->registerRaw($other);
    $parser = new SchemaParser([], ['defaultDraft' => $draft]);
    $validator = new Validator(new SchemaLoader($parser, $resolver), $max, $stop);
    $data = json_decode($json);
    $error = null;
    try {
        $error = $validator->dataValidation($data, json_decode($schema));
        if ($error === null) {
            $result = ['valid' => true];
        } else {
            $formatter = new ErrorFormatter();
            $result = ['errors' => [
                'format' => json_encode($formatter->format($error), FLAGS),
                'verbose' => json_encode($formatter->formatOutput($error, 'verbose'), FLAGS),
            ]];
        }
    } catch (Throwable $e) {
        $result = ['throws' => (new ReflectionClass($e))->getShortName(), 'message' => $e->getMessage()];
    }
    $case = compact('draft', 'max', 'stop', 'schema') + ['value' => $json, 'result' => $result];
    if (($after = json_encode($data, FLAGS)) !== $json) {
        $case['after'] = $after;
    }
    $out[] = json_encode($case, FLAGS | JSON_INVALID_UTF8_SUBSTITUTE);
}
echo "[\n", implode(",\n", $out), "\n]\n";
