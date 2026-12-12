# opis-uri

A Rust port of [opis/uri](https://github.com/opis/uri) 1.2.0
(`parity/packages.tsv`). opis/json-schema uses it.

## Contract

What is ported and checked against PHP 8.4 (the upstream tests, and
1,754 answers recorded with `scripts/record.sh uri uri`: generated URIs,
references, hosts, query strings, components, templates and Punycode
labels for each public method):

| Upstream | Rust | Notes |
| --- | --- | --- |
| `Uri` | `Uri`, `Components` | The components array is `Components` (`None` for a missing or `null` key; `authority` for the extra key of `parseComponents($uri, $expand_authority = false)`). A `string\|array` argument is a `UriRef`. `__toString()` is `Display`. The query string arrays of `parseQueryString()` / `buildQueryString()` are php-value `PhpArray`s. |
| `UriTemplate` | `UriTemplate` | Variables are a php-value `PhpArray`. Errors are `TemplateError`. |
| `Punycode`, `PunycodeException` | `Punycode`, `PunycodeError` | On bytes, as PHP strings. Bad UTF-8 is `PunycodeError::Unicode` (opis/string's exception in PHP). |

`isValidHost()` checks IP literals with php-value's `net::validate_ip`
(PHP's `filter_var($ip, FILTER_VALIDATE_IP)`). `UriTemplate` finds the
expressions and the literal characters to encode by hand, because the
upstream pattern uses PCRE subroutine calls and `(*SKIP)(*FAIL)` verbs;
the recorded answers check that the results are the same. The other
patterns are upstream's, compiled with php-pcre.

Upstream quirks kept: `Punycode::decodePart()` keeps the `-` delimiter
in the output, `normalizePart()` checks for a `45` prefix (the code of
`-`), and the template encoder does not reset its buffer between `%XX`
triples, like upstream.
