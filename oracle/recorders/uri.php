<?php
// Records opis/uri answers for generated inputs: Uri parsing, validation,
// resolution and normalization, query strings, encodeComponent(),
// Punycode and URI templates. Output: a JSON list of {fn, args, result}
// where a result is {ok: value} or {error: [short class, message]}; one
// case per line.
declare(strict_types=1);

foreach (['opis/string/src/Exception/UnicodeException', 'opis/string/src/Exception/InvalidStringException',
          'opis/string/src/Exception/InvalidCodePointException', 'opis/string/src/UnicodeString',
          'opis/uri/src/PunycodeException', 'opis/uri/src/Punycode', 'opis/uri/src/Uri',
          'opis/uri/src/UriTemplate'] as $file) {
    require __DIR__ . "/../../upstream/$file.php";
}

use Opis\Uri\{Punycode, Uri, UriTemplate};

$out = [];
$run = function (string $fn, array $args, callable $f) use (&$out) {
    try {
        $value = $f(...$args);
        if ($value instanceof Uri) {
            $value = ['uri' => (string) $value, 'components' => $value->components()];
        }
        $result = ['ok' => $value];
    } catch (Throwable $e) {
        $result = ['error' => [(new ReflectionClass($e))->getShortName(), $e->getMessage()]];
    }
    $out[] = ['fn' => $fn, 'args' => $args, 'result' => $result];
};

$uris = [
    '', '#', '#frag', '?', '?q', '/', '//', '///', 'a', 'a/b', './a', '../a', '/a/./b/../c', 'a/..', '.', '..',
    'http://example.com', 'HTTP://Example.COM:80/a?b=2&a=1#F', 'http://example.com:8080/', 'https://example.com:443',
    'http://user@host', 'http://user:pass@host:21/p', 'http://u:@host', 'http://:p@host', 'http://[::1]/',
    'http://[::1', 'http://[1:2:3:4:5:6:7:8]:99/', 'http://[fe80::1%25eth0]/', 'http://127.0.0.1/', 'http://999.1.1.1/',
    'http://1.2.3.4$/', 'http://-a.com/', 'http://a-.com/', 'http://a..com/', 'http://a%41.com/', 'http://ex ample.com/',
    'http://host:99999/', 'http://host:65535/', 'http://host:/', 'http://host:abc/', 'urn:isbn:0451450523',
    'mailto:john@example.com', 'file:///etc/hosts', 'g:h', '1http://x', 'ht tp://x', 'h+t-t.p://x', 'a:b:c',
    'http://example.com/a b', 'http://example.com/%zz', 'http://example.com/%41', 'http://example.com/?a[]=1&a[]=2',
    'http://example.com/?x="y"', 'http://example.com/#a#b', 'http://example.com/?a=1&a=2&b&=c&d=',
    'http://example.com/?%7E=%41&z=%ff', 'http://example.com/?0=a&1=b&x=&y', "http://e.com/\nx", 'http://ä.com/',
    'http://example.com/a/b/../../../c', 'http://example.com/./a/./', 'http://example.com/a/..', 'http://example.com/a/.',
    'tag:example.com,2004:fred', 'http://a/b/c/d;p?q', '//example.com/path', 'urn:example:animal:ferret:nose',
    'http://user%20name@host/', 'http://us er@host/', 'http://' . str_repeat('a', 64) . '.com/',
    'http://' . str_repeat('a.', 127) . 'com/',
];

foreach ($uris as $u) {
    foreach ([[true, true], [false, true], [true, false], [false, false]] as [$expand, $validate]) {
        $run('parseComponents', [$u, $expand, $validate], fn ($u, $e, $v) => Uri::parseComponents($u, $e, $v));
    }
    $run('create', [$u, false], fn ($u, $n) => Uri::create($u, $n));
    $run('create', [$u, true], fn ($u, $n) => Uri::create($u, $n));
    $run('removeDotSegmentsFromPath', [$u], fn ($u) => Uri::removeDotSegmentsFromPath($u));
    $run('isValidAuthority', [$u], fn ($u) => Uri::isValidAuthority($u));
    $run('isValidHost', [$u], fn ($u) => Uri::isValidHost($u));
    $run('isValidPath', [$u], fn ($u) => Uri::isValidPath($u));
    $run('isValidQuery', [$u], fn ($u) => Uri::isValidQuery($u));
    $run('isValidUserInfo', [$u], fn ($u) => Uri::isValidUserInfo($u));
    $run('parseQueryString', [$u], fn ($u) => Uri::parseQueryString($u));
    $run('normalizeQueryString', [$u], fn ($u) => Uri::normalizeQueryString($u));
    $run('encodeComponent', [$u, null], fn ($u, $s) => Uri::encodeComponent($u, $s));
    $run('encodeComponent', [$u, [0x23, 0x26, 0x2F, 0x3A, 0x3D, 0x3F, 0x40, 0x5B, 0x5C, 0x5D]],
        fn ($u, $s) => Uri::encodeComponent($u, $s));
}

$bases = ['http://a/b/c/d;p?q', 'http://a', 'http://a/', 'urn:x', 'a/b', '', 'HTTP://A:80/b/../c?z=1&a=2', '//h/p'];
$refs = ['', '#', '#f', '?y', 'g', './g', '../g', '/g', '//g', '//u@g:1/x', 'g:h', 'G:H/./x', '../../../g', 'g?b=1&a=2#x', '.', '..'];
foreach ($bases as $b) {
    foreach ($refs as $r) {
        $run('resolveRef', [$b, $r, false], fn ($b, $r, $n) => Uri::create($b)?->resolveRef($r, $n));
        $run('resolveRef', [$b, $r, true], fn ($b, $r, $n) => Uri::create($b)?->resolveRef($r, $n));
        $run('resolve', [$r, $b, false], fn ($r, $b, $n) => Uri::create($r)?->resolve($b, $n));
    }
}

$qs = [
    [['a' => '1', 'b' => null, 'c' => ['x', 'y'], 'd' => ['k' => 'v', 'n' => ['m' => 'z']]], null, '&', false],
    [['b' => 'x y', 'a' => 'é', 0 => 'zero', 1 => null, 'e' => '', '' => 'v', 'f' => true, 'g' => false, 'h' => 1.5], null, '&', true],
    [[0 => 'a', 1 => 'b'], 'p', ';', false],
    [[1 => 'a', 2 => 'b'], 'p', '&', false],
    [[10 => null, 2 => null, 'a' => null, 'B' => null, '10' => 'x', '9' => 'y'], null, '&', true],
    [[], null, '&', true],
];
foreach ($qs as [$q, $p, $s, $sort]) {
    $run('buildQueryString', [$q, $p, $s, $sort], fn ($q, $p, $s, $sort) => Uri::buildQueryString($q, $p, $s, $sort));
}

$labels = ['opis.io', 'șăîț.example.com', 'ȘĂÎȚ.Example.com', 'xn--fda5bx8cka.example.com', 'XN--FDA5BX8CKA.com',
    'xn--xn', 'xn--șțăî', 'xn--abc-', 'xn--a-b-c', 'xn--', 'xn--9', 'xn--zzzzzzzzzzzzzz', 'abc' . "\x7F",
    'münchen', 'xn--mnchen-3ya', 'Bücher.de', '45abc', '45xn--zz', 'a.b.c', '', '.', 'xn--ls8h', '💩.la', 'ab-ü-cd',
    'xn--a!', 'xn--A', 'xn--' . "\x01\x02", 'ÄÖÜ'];
foreach ($labels as $l) {
    $run('Punycode::encode', [$l], fn ($l) => Punycode::encode($l));
    $run('Punycode::decode', [$l], fn ($l) => Punycode::decode($l));
    $run('Punycode::normalize', [$l], fn ($l) => Punycode::normalize($l));
}

$templates = ['{var}', '{+var}', '{#var}', '{.var}', '{/var}', '{;var}', '{?var}', '{&var}', '{var:2}', '{var*}',
    '{list}', '{list*}', '{+list*}', '{;list*}', '{?list*}', '{keys}', '{keys*}', '{;keys*}', '{?keys*}', '{&keys}',
    '{empty}', '{;empty}', '{?empty}', '{?empty*}', '{undef}', '{?undef,var}', '{nulls}', '{nulls*}', '{?nulls*}',
    '{mixed}', '{mixed*}', '{+pct}', '{pct}', '{+pct2}', '{uni:2}', '{uni:30}', '{num}', '{bool}', '{f}',
    'x{var}y', 'a b{var}', 'a%20b{var}', 'a%2xb{var}', 'é{var}', '{}', '{,}', '{var,}', '{va r}', '{var:0}', '{var:10000}',
    '{var:1234}', '{a.b}', '{a..b}', '{.a}', '{%41}', '{%4}', '{{var}}', '{var}{var}', '{var', 'var}', '{=var}', '{!var}',
    '{@var}', '{|var}', '{var}x{bad }y{list}', 'no templates', '', '{keys:3}', '{list:3}', '{deep}', '{deep*}', '{?deep*}'];
$vars = [
    'var' => 'value', 'list' => ['red', 'green', 'blue'], 'keys' => ['semi' => ';', 'dot' => '.', 'comma' => ','],
    'empty' => '', 'nulls' => [null, 'a', null], 'mixed' => [1, 'b' => 2.5, true, false], 'pct' => '%41%zz%4a a',
    'pct2' => 'a b%41c d', 'uni' => 'ăĂâ', 'num' => 42, 'bool' => true, 'f' => 1.0, 'a.b' => 'dot', '%41' => 'pa',
    'deep' => ['x' => ['y' => 'z'], 'w' => 'v'], 'undefined' => null,
];
foreach ($templates as $t) {
    $run('UriTemplate::isTemplate', [$t], fn ($t) => UriTemplate::isTemplate($t));
    $run('UriTemplate::resolve', [$t], fn ($t) => (new UriTemplate($t))->resolve($vars));
}

$lines = array_map(fn ($case) => json_encode($case, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE | JSON_THROW_ON_ERROR), $out);
echo "[\n", implode(",\n", $lines), "\n]\n";
