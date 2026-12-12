<?php
// Records opis/string UnicodeString answers for generated inputs: the
// methods with offsets, lengths and case flags the upstream tests only
// sample (lastIndexOf()'s PHP warnings for keys past the end go to
// stderr). Output: a JSON list of {method, string, args, result} where a
// result is {ok: value} or {error: [short class, message]}.
declare(strict_types=1);

foreach (['Exception/UnicodeException', 'Exception/InvalidStringException',
          'Exception/InvalidCodePointException', 'UnicodeString'] as $file) {
    require __DIR__ . "/../../upstream/opis/string/src/$file.php";
}

use Opis\String\UnicodeString as W;

$strings = ['', 'a', 'ab', 'abc', 'aAbB', 'abcabc', 'ĂăÂâ', 'xîÎx', 'id_', '_id', 'aaa'];
$texts = ['', 'a', 'A', 'b', 'ab', 'Ab', 'bc', 'abc', 'ă', 'Ă', 'Îî', 'id_', '_id', 'xab', 'abx', 'aaaa'];
$ints = [-5, -3, -2, -1, 0, 1, 2, 3, 5];
$lengths = [null, -4, -2, -1, 0, 1, 2, 4];
$modes = [W::KEEP_CASE, W::LOWER_CASE, W::UPPER_CASE, W::FOLD_CASE, W::ASCII_CONV];

$out = [];
$run = function (string $method, string $string, array $args, callable $f) use (&$out) {
    try {
        $value = $f(W::from($string));
        if ($value instanceof W) {
            $value = (string) $value;
        } elseif (is_array($value)) {
            $value = array_map(fn ($v) => $v instanceof W ? (string) $v : $v, $value);
        }
        $result = ['ok' => $value];
    } catch (Throwable $e) {
        $result = ['error' => [(new ReflectionClass($e))->getShortName(), $e->getMessage()]];
    }
    $out[] = ['method' => $method, 'string' => $string, 'args' => $args, 'result' => $result];
};

foreach ($strings as $s) {
    foreach ($texts as $t) {
        foreach ([false, true] as $ic) {
            $run('compareTo', $s, [$t, $ic], fn ($w) => $w->compareTo($t, $ic));
            $run('startsWith', $s, [$t, $ic], fn ($w) => $w->startsWith($t, $ic));
            $run('endsWith', $s, [$t, $ic], fn ($w) => $w->endsWith($t, $ic));
            $run('split', $s, [$t, $ic], fn ($w) => $w->split($t, $ic));
            foreach ([false, true] as $allow) {
                $run('ensurePrefix', $s, [$t, $ic, $allow], fn ($w) => $w->ensurePrefix($t, $ic, $allow));
                $run('ensureSuffix', $s, [$t, $ic, $allow], fn ($w) => $w->ensureSuffix($t, $ic, $allow));
            }
            foreach ($ints as $o) {
                $run('indexOf', $s, [$t, $o, $ic], fn ($w) => $w->indexOf($t, $o, $ic));
                $run('lastIndexOf', $s, [$t, $o, $ic], fn ($w) => $w->lastIndexOf($t, $o, $ic));
                $run('replace', $s, [$t, 'XY', $o, $ic], fn ($w) => $w->replace($t, 'XY', $o, $ic));
                $run('replaceAll', $s, [$t, 'XY', $o, $ic], fn ($w) => $w->replaceAll($t, 'XY', $o, $ic));
            }
        }
        foreach ($ints as $o) {
            $run('insert', $s, [$t, $o], fn ($w) => $w->insert($t, $o));
        }
        $run('trim', $s, [$t], fn ($w) => $w->trim($t));
        $run('trimLeft', $s, [$t], fn ($w) => $w->trimLeft($t));
        $run('trimRight', $s, [$t], fn ($w) => $w->trimRight($t));
        $run('pad', $s, [5, $t], fn ($w) => $w->pad(5, $t));
        $run('pad', $s, [-5, $t], fn ($w) => $w->pad(-5, $t));
    }
    foreach ($ints as $o) {
        foreach ($lengths as $l) {
            $run('substring', $s, [$o, $l], fn ($w) => $w->substring($o, $l));
            $run('remove', $s, [$o, $l], fn ($w) => $w->remove($o, $l));
        }
        $run('charAt', $s, [$o], fn ($w) => $w->charAt($o));
        $run('codePointAt', $s, [$o], fn ($w) => $w->codePointAt($o));
        $run('repeat', $s, [$o], fn ($w) => $w->repeat($o));
    }
    foreach ($modes as $m) {
        $run('append', $s, ['ÂăZz', $m], fn ($w) => $w->append('ÂăZz', $m));
    }
    $run('toLower', $s, [], fn ($w) => $w->toLower());
    $run('toUpper', $s, [], fn ($w) => $w->toUpper());
    $run('toAscii', $s, [], fn ($w) => $w->toAscii());
    $run('isLowerCase', $s, [], fn ($w) => $w->isLowerCase());
    $run('isUpperCase', $s, [], fn ($w) => $w->isUpperCase());
}

// Every code point of the case maps, through each mode.
$mapped = [];
foreach (['lower', 'upper', 'fold', 'ascii'] as $file) {
    $mapped += include __DIR__ . "/../../upstream/opis/string/res/$file.php";
}
$all = '';
foreach (array_keys($mapped) as $code) {
    $all .= W::getCharFromCodePoint($code);
}
foreach ($modes as $m) {
    $run('from', $all, [null, $m], fn () => W::from($all, null, $m));
}

// One case per line keeps diffs readable.
$lines = array_map(fn ($case) => json_encode($case, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), $out);
echo "[\n", implode(",\n", $lines), "\n]\n";
