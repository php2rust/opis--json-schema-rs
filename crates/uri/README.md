<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php2rs-opis-uri

A Rust port of [opis/uri](https://github.com/opis/uri) 1.2.0
(`parity/packages.tsv`). opis/json-schema uses it.

## Contract

What is ported and checked against PHP 8.4 (the upstream tests, and
1,754 answers recorded with `scripts/record.sh uri uri`: generated URIs,
references, hosts, query strings, components, templates and Punycode
labels for each public method):

| Upstream | Rust | Notes |
| --- | --- | --- |
| `Uri` | `Uri`, `Components` | The components array is `Components` (`None` for a missing or `null` key; `authority` for the extra key of `parseComponents($uri, $expand_authority = false)`). A `string\|array` argument is a `UriRef`. `__toString()` is `Display`. The query string arrays of `parseQueryString()` / `buildQueryString()` are `PhpArray`s of `php2rs-compatibility-tools`. |
| `UriTemplate` | `UriTemplate` | Variables are a `PhpArray`. Errors are `TemplateError`. |
| `Punycode`, `PunycodeException` | `Punycode`, `PunycodeError` | On bytes, as PHP strings. Bad UTF-8 is `PunycodeError::Unicode` (opis/string's exception in PHP). |

`isValidHost()` checks IP literals with `php2rs_compatibility_tools::value`'s `net::validate_ip`
(PHP's `filter_var($ip, FILTER_VALIDATE_IP)`). `UriTemplate` finds the
expressions and the literal characters to encode by hand, because the
upstream pattern uses PCRE subroutine calls and `(*SKIP)(*FAIL)` verbs;
the recorded answers check that the results are the same. The other
patterns are upstream's, compiled with `php2rs_compatibility_tools::regex`.

Upstream quirks kept: `Punycode::decodePart()` keeps the `-` delimiter
in the output, `normalizePart()` checks for a `45` prefix (the code of
`-`), and the template encoder does not reset its buffer between `%XX`
triples, like upstream.

The known differences from PHP are in
[docs/differences.md](https://github.com/php2rust/opis--json-schema-rs/blob/main/docs/differences.md).
