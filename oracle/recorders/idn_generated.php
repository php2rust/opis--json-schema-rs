<?php
// Records PHP's IriFormats::idn() (idn_to_ascii($value, 0,
// INTL_IDNA_VARIANT_UTS46)) for generated host names: right-to-left
// labels, joiners, ignored characters, `xn--` labels, hyphens, full stops
// and long labels. The generator has a fixed seed.
//
// Output: a JSON list with one [host name, result or null] per line.
declare(strict_types=1);

mt_srand((int) ($argv[2] ?? 77));
$count = (int) ($argv[1] ?? 6000);
$bidi = ['א', 'ב', 'ש', 'ا', '1', 'a', '.', '-', '١', "\u{200C}", 'xn--4dbrk0ce'];
$all = ['a', 'b', 'z', 'A', '0', '9', '-', '-', 'ß', 'ẞ', 'ς', 'Σ', 'σ', 'é', 'É', 'e', "\u{301}", 'ü', '中', '。',
    '.', 'א', 'ב', 'ש', 'ا', 'ب', '١', '۲', '1', '_', ' ', '%', "\u{200C}", "\u{200D}", 'क', "\u{94D}", 'न', 'ﬁ',
    '²', '㎏', "\u{FE00}", '😀', 'xn--', 'xn--mnchen-3ya', 'xn--4dbrk0ce', 'xn--a', 'ı', 'İ', "\u{AD}", 'ـ', 'ٱ',
    '·', 'l', '゛', "\u{600}", 'ﷺ', '＿', '٪', '€', '⒈', '≠', '=', "\u{338}", 'xn--fa-hia', 'xn--zca'];
$out = [];
for ($i = 0; $i < $count; $i++) {
    $characters = mt_rand(0, 2) === 1 ? $bidi : $all;
    $host = '';
    for ($n = mt_rand(1, 7); $n > 0; $n--) {
        $host .= $characters[mt_rand(0, count($characters) - 1)];
    }
    if (mt_rand(0, 60) === 0) {
        $host .= str_repeat('é', mt_rand(40, 70));
    }
    $result = idn_to_ascii($host, 0, INTL_IDNA_VARIANT_UTS46);
    $case = json_encode([$host, $result === false ? null : $result], JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE);
    $out[$case] = $case;
}
echo "[\n", implode(",\n", $out), "\n]\n";
