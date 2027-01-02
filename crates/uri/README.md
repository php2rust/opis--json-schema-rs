<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php2rs-opis-uri

An unofficial Rust port of [opis/uri](https://github.com/opis/uri) 1.2.0: RFC
3986 URIs (parse, validate, resolve, normalize), RFC 6570 URI templates and
RFC 3492 Punycode.

[Documentation](https://docs.rs/php2rs-opis-uri) ·
[Source](https://github.com/php2rust/opis--json-schema-rs/tree/main/crates/uri) ·
[Original PHP package](https://github.com/opis/uri)

```toml
[dependencies]
php2rs-opis-uri = "0.1.0"
php2rs-compatibility-tools = "0.1.0"
```

```rust
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_opis_uri::{Uri, UriTemplate};

let base = Uri::create("https://example.com/docs/a/b.html", true).expect("a valid URI");
assert_eq!(base.host(), Some("example.com"));
assert_eq!(
    base.resolve_ref("../c.html?x=1", true).to_string(),
    "https://example.com/docs/c.html?x=1"
);

let mut variables = PhpArray::new();
variables.insert("id", Value::from("a b"));
let template = UriTemplate::new("https://example.com/users/{id}");
assert_eq!(template.resolve(&variables)?, "https://example.com/users/a%20b");
```

Not affiliated with or endorsed by the Opis project. Apache License 2.0, as
the original: see LICENSE and NOTICE.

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
