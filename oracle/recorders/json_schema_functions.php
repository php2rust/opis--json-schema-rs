<?php
// Records the opis/json-schema parts the Rust port writes by hand: every
// string format of FormatResolver (FILTER_VALIDATE_EMAIL, idn_to_ascii(),
// the date, URI and IP checks), IriFormats::idn(), Helper::isMultipleOf()
// with and without bcmath, quoted_printable_decode(), the
// DateTimeFilters and ContentMediaTypeResolver::IsEncodedAsType(). Output: a JSON list of {fn, args, result} where a
// result is {ok: value} or {error: short class}; one case per line.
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

use Opis\JsonSchema\Filters\DateTimeFilters;
use Opis\JsonSchema\Formats\IriFormats;
use Opis\JsonSchema\Helper;
use Opis\JsonSchema\Resolvers\ContentMediaTypeResolver;
use Opis\JsonSchema\Resolvers\FormatResolver;

$out = [];
$run = function (string $fn, array $args, callable $f) use (&$out) {
    try {
        $result = ['ok' => $f(...$args)];
    } catch (Throwable $e) {
        $result = ['error' => (new ReflectionClass($e))->getShortName()];
    }
    $out[] = ['fn' => $fn, 'args' => $args, 'result' => $result];
};

$emails = [
    'a@b.co', 'a@b', 'a@b.c', 'a@localhost', 'a@b.com.', 'a@.b.com', 'a@b..com', 'a@-b.com', 'a@b-.com', 'a@b_c.com',
    'a@123.com', 'a@b.123', 'a@b.c1', 'a@b.1c', 'a@b.xn--p1ai', 'a@xn--80ak6aa92e.com', 'a@b.xn--', 'a.b@c.de',
    '.a@b.de', 'a.@b.de', 'a..b@c.de', 'a+b@c.de', "a!#$%&'*+/=?^_`{|}~-@c.de", 'a b@c.de', 'a"b@c.de', '"a b"@c.de',
    '"a\\"b"@c.de', '"a\\\\b"@c.de', '""@c.de', '"a"b@c.de', '"a".b@c.de', 'a."b"@c.de', '"a@b"@c.de',
    'a@[127.0.0.1]', 'a@[127.0.0.256]', 'a@[1.2.3]', 'a@[IPv6:::1]', 'a@[IPv6:1:2:3:4:5:6:7:8]', 'a@[IPv6:1:2:3:4:5:6:7]',
    'a@[IPv6:1:2:3:4:5:6:7:8:9]', 'a@[IPv6:1::8]', 'a@[IPv6:1:2:3:4:5:6::8]', 'a@[IPv6:1:2:3:4:5:6:7::]',
    'a@[IPv6:1:2:3:4:5:6:1.2.3.4]', 'a@[IPv6:1:2:3:4::1.2.3.4]', 'a@[IPv6:1:2:3:4:5::1.2.3.4]', 'a@[IPv6:::ffff:1.2.3.4]',
    'a@[ipv6:::1]', 'a@[::1]', 'a@[IPv6:12345::1]', 'a@[IPv6:g::1]', 'a@[]', 'a@[a]', '@b.de', 'a@', 'a', '', '@',
    'a@b@c.de', 'ä@b.de', 'a@ä.de', "a@b.de\n", "a\n@b.de", 'a@b.de ', ' a@b.de', 'A@B.DE', 'a@B.De',
    str_repeat('a', 64) . '@b.de', str_repeat('a', 65) . '@b.de', 'a@' . str_repeat('b', 63) . '.de',
    'a@' . str_repeat('b', 64) . '.de', 'a@' . str_repeat('b.', 125) . 'de', 'a@' . str_repeat('bc.', 84) . 'de',
    str_repeat('a', 64) . '@' . str_repeat('b', 60) . '.' . str_repeat('c', 60) . '.' . str_repeat('d', 60) . '.' . str_repeat('e', 60) . '.de',
    'a@b.c-d', 'a@b.-cd', 'a@b.cd-', 'a@b-c.d-e.fg', 'a(comment)@b.de', 'a@b.de(comment)', 'a\\b@c.de', 'a@b\\.de',
    "\"a\x7f\"@b.de", "\"a\tb\"@c.de", 'test@iana.org', 'test@nominet.org.uk', 'test@about.museum', 'a@iana.org',
    'test.test@iana.org', '!#$%&`*+/=?^`{|}~@iana.org', '123@iana.org', 'test@123.com', 'test@255.255.255.255',
    'test@[255.255.255.255]', 'test@[IPv6:1111:2222:3333:4444:5555:6666:7777:8888]', '"test"@iana.org', '"\\a"@iana.org',
    '"\\""@iana.org', '"\\\\"@iana.org', '""@iana.org', '"test\\ test"@iana.org', 'test@a.b.c.d.e.f.g.h.i.j.k.l.m.n.o.p.q',
];
$hosts = ['example.com', 'ex_ample.com', 'xn--bcher-kva.com', 'bücher.com', 'BÜCHER.com', 'straße.de', 'faß.de', 'ς.gr',
    'σ.gr', "a\u{200D}b.com", "a\u{200C}b.com", "\u{0646}\u{0627}\u{0645}\u{0647}\u{200C}\u{0627}\u{06CC}.com",
    '例え.テスト', 'Ⅻ.com', 'ａｂｃ.com', '-a.com', 'a-.com', 'a..com', '.a.com', 'a.com.', '', 'xn--', 'xn--a',
    'xn--ls8h.la', '💩.la', 'ab--c.com', 'a b.com', 'a@b.com', str_repeat('a', 63) . '.com', str_repeat('a', 64) . '.com',
    str_repeat('ä', 30) . '.com', 'ⓐ.com', "\u{05D0}\u{05D1}.com", "a\u{05D0}.com", "\u{0661}.com", '1.2.3.4', 'ŉ.com',
    'İ.com', 'ǅ.com', "a\u{0300}.com", "\u{0300}a.com", 'ﬃ.com', 'ꓸ.com', "\u{FFFD}.com", "a\u{00AD}b.com"];
$dates = ['2016-01-01', '2016-02-29', '2015-02-29', '2016-13-01', '2016-00-01', '2016-01-32', '2016-1-1', '20160101',
    '0000-01-01', '9999-12-31', "2016-01-01\n", '2016-04-31', '1900-02-29', '2000-02-29'];
$times = ['10:00:00Z', '10:00:00z', '23:59:60Z', '24:00:00Z', '10:60:00Z', '10:00:00.1Z', '10:00:00.Z', '10:00:00+01:00',
    '10:00:00+1:00', '10:00:00+24:00', '10:00:00-23:59', '10:00:00', '10:00', '1:00:00Z', "10:00:00Z\n"];
$dateTimes = ['2016-01-01T10:00:00Z', '2016-01-01t10:00:00z', '2016-01-01 10:00:00Z', '2016-01-01T10:00:00',
    '2016-02-30T10:00:00Z', '2016-01-01T25:00:00Z', '1963-06-19T08:30:06.283185Z', '2016-01-01T10:00:00+05:30', 'x'];
$durations = ['P1D', 'P4Y', 'P1Y2M3D', 'PT1H', 'PT30M', 'PT0S', 'P1DT12H', 'P2W', 'P', 'PT', 'P1W2D', 'P1.5D', 'P1H',
    'PT1D', 'P1Y2M3DT4H5M6S', 'p1d', 'P1DT', '-P1D', 'P0D'];
$uris = ['http://a.com', 'http://a.com/b?c#d', '//a.com', '/a', 'a', '#', '', 'mailto:a@b.c', 'http://ä.com', 'http://a b',
    'http://[::1]', 'http://a.com/%zz', 'urn:a:b', 'http://a.com/ä', 'ä:b', 'http://a.com#ä', '\\\\a', 'http://a.com/{x}',
    '{x}', '{+x}', '{x', 'x}', '{/x*}', '{x:3}', '{x:10000}', '{=x}', '{x,y}'];
$ips = ['1.2.3.4', '256.1.1.1', '01.2.3.4', '1.2.3', '::1', '::', '1::2::3', 'fe80::1%eth0', '::ffff:1.2.3.4',
    '1:2:3:4:5:6:7:8', '1:2:3:4:5:6:7:8:9', 'g::1', ' 1.2.3.4', "1.2.3.4\n", '0.0.0.0', '255.255.255.255'];
$uuids = ['123e4567-e89b-12d3-a456-426614174000', '123E4567-E89B-12D3-A456-426614174000', '123e4567e89b12d3a456426614174000',
    '123e4567-e89b-12d3-a456-42661417400', 'g23e4567-e89b-12d3-a456-426614174000', '{123e4567-e89b-12d3-a456-426614174000}'];
$pointers = ['', '/', '/a', 'a', '/a~0b', '/a~1b', '/a~2b', '/a~', '0', '1', '1#', '1/a', '0+1', '1-2#', '01', '-1', '/a/0',
    '#', '#/a', '2/foo/bar#', '0#a'];
$regexes = ['a', '^a$', '(', '[a', 'a{2,1}', '\\p{L}', '\\d+', '(?<n>a)', '\\', '/', '~', 'a|', '(?i)a', '\\Z', '[[:alpha:]]'];

$resolver = new FormatResolver();
$formats = [
    'date' => $dates, 'time' => $times, 'date-time' => $dateTimes, 'duration' => $durations,
    'uri' => $uris, 'uri-reference' => $uris, 'uri-template' => $uris, 'iri' => $uris, 'iri-reference' => $uris,
    'regex' => $regexes, 'ipv4' => $ips, 'ipv6' => $ips, 'uuid' => $uuids, 'email' => $emails,
    'hostname' => $hosts, 'idn-hostname' => $hosts, 'idn-email' => array_merge($emails, array_map(fn ($h) => "a@$h", $hosts)),
    'json-pointer' => $pointers, 'relative-json-pointer' => $pointers,
];
foreach ($formats as $name => $values) {
    $format = $resolver->resolve($name, 'string');
    foreach ($values as $value) {
        $run("format:$name", [$value], fn ($v) => $format($v));
    }
}

$idn = IriFormats::idn();
foreach ($hosts as $host) {
    $run('idn', [$host], fn ($h) => $idn($h));
}

$numbers = [0, 1, 2, 3, 7, 10, -10, 0.1, 0.2, 0.3, 0.5, 1.5, 4.5, 0.0075, 0.00751, 1e-10, 1e-15, 1e10, 1e300, 19.99, 3.3,
    0.01, 0.07, 1.1, 2.2, 100.01, 123456789, 0.333333333333333, 1e308, -0.5, 9007199254740993];
$divisors = [1, 2, 0.1, 0.01, 0.0001, 0.5, 1.5, 3, 0.3, 1e-10, 1e-15, 0.0075, 10, 0.07, 1.1, 1e300];
foreach ([true, false] as $bc) {
    Helper::$useBCMath = $bc;
    foreach ($numbers as $n) {
        foreach ($divisors as $d) {
            $run($bc ? 'isMultipleOf:bc' : 'isMultipleOf', [$n, $d], fn ($n, $d) => Helper::isMultipleOf($n, $d));
        }
    }
}
Helper::$useBCMath = true;

$qp = ['', 'abc', '=41', '=4a=4A', '=4', '=', 'a=', "a=\r\nb", "a=\nb", "a= \r\nb", "a=\t \nb", "a= x", '=XY', '==41',
    "=\r", "=\r\n", 'a=3d', '=E2=82=AC', "soft=\n", "x=  \n\ny", '=g1', '=1g'];
foreach ($qp as $v) {
    $run('quoted_printable_decode', [$v], fn ($v) => base64_encode(quoted_printable_decode($v)));
}

$filterDates = ['2020-01-01', '2020-01-02', '2019-12-31', '2020-01-01T10:00:00Z', '2020-01-01 23:59:59', '2020-01-01T00:00:00+05:00',
    '2020-02-30', 'bad date', ''];
$zones = [null, 'UTC', 'Europe/Bucharest', 'America/New_York', 'Bad/Zone'];
foreach (['MinDate', 'MaxDate', 'NotDate', 'MinDateTime', 'MaxDateTime'] as $filter) {
    foreach ($filterDates as $date) {
        foreach (['2020-01-01', '2020-01-01T12:00:00+02:00'] as $value) {
            foreach ($zones as $tz) {
                $args = ['value' => $value] + ($tz === null ? [] : ['timezone' => $tz]);
                $run("filter:$filter", [$date, $args], fn ($d, $a) => DateTimeFilters::$filter($d, $a));
            }
        }
    }
}
$run('filter:NotDate', ['2020-01-01', ['value' => ['2019-01-01', '2020-01-01']]],
    fn ($d, $a) => DateTimeFilters::NotDate($d, $a));
$run('filter:NotDate', ['2020-01-02', ['value' => ['2019-01-01', '2020-01-01']]],
    fn ($d, $a) => DateTimeFilters::NotDate($d, $a));
foreach (['MinTime', 'MaxTime'] as $filter) {
    foreach (['10:00:00', '09:59:59', '10:00', '23:59:59.5', '10:00:00+01:00', 'bad'] as $time) {
        foreach (['10:00:00', '10:00:00Z'] as $value) {
            $run("filter:$filter", [$time, ['value' => $value]], fn ($t, $a) => DateTimeFilters::$filter($t, $a));
        }
    }
}

// The text is in base64
$contents = [
    '', 'a', "\0", 'Hello world', "caf\u{e9}", "caf\xe9", '{"a": 1}', '[1, 2', "a,b\n1,2\n3,4\n", "{\"a\":1}\n{\"a\":2}\n",
    '<?php echo 1;', '<!DOCTYPE html><html></html>', '<?xml version="1.0"?><a/>', '<svg xmlns="http://www.w3.org/2000/svg"/>',
    "#!/bin/sh\necho 1\n", "#!/usr/bin/env python3\nprint(1)\n", "BEGIN:VCALENDAR\r\nVERSION:2.0\r\n", '{\rtf1\ansi a}',
    "%PDF-1.4\n", 'GIF89a', "\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\1\0\0\0\1\x08\x06\0\0\0", "\xff\xd8\xff\xe0\0\x10JFIF\0",
    "RIFF\x24\0\0\0WEBPVP8 ", "RIFF\x24\0\0\0WAVEfmt ", "PK\x03\x04\x14\0\0\0\x08\0", "\x1f\x8b\x08\0\0\0\0\0\0\x03", "ID3\x03\0\0\0\0\0\0",
    "\x7fELF\2\1\1\0", "OggS\0\2", "\0\0\0\x18ftypmp42\0\0\0\0mp42isom", "\xfe\xff\0a\0b", "\1\2\3\4",
];
$finfo = new finfo(\FILEINFO_MIME_TYPE);
foreach ($contents as $content) {
    foreach (array_unique([$finfo->buffer($content), 'text/plain', 'TEXT/PLAIN', 'application/json', 'application/octet-stream', '']) as $type) {
        $run('IsEncodedAsType', [base64_encode($content), $type],
            fn ($v, $t) => ContentMediaTypeResolver::IsEncodedAsType(base64_decode($v), $t));
    }
}

echo "[\n";
foreach ($out as $i => $case) {
    echo json_encode($case, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_INVALID_UTF8_SUBSTITUTE),
        $i + 1 < count($out) ? ",\n" : "\n";
}
echo "]\n";
