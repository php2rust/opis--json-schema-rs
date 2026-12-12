# opis-json-schema

A Rust port of [opis/json-schema](https://github.com/opis/json-schema) 2.6.3
(`parity/packages.tsv`): a JSON Schema validator for drafts 06, 07,
2019-09 and 2020-12. It uses the `opis-string` and `opis-uri` crates of
this repository.

## Contract

What is ported and checked against PHP 8.4:

- All 40 upstream test methods (`parity/opis/json-schema.tsv`). The
  15 data-driven `*Test::testValidations` / `testFormatter` classes run
  each schema and value for every supported draft, and compare the result
  with the answer that PHP gave for the same draft
  (`scripts/record.sh json-schema json_schema_validations`). The official
  JSON-Schema-Test-Suite files of the upstream tests are in
  `tests/data/official`.
- 2,161 recorded answers for the hand-written parts
  (`scripts/record.sh json-schema json_schema_functions`): every string
  format of the format resolver, IDN host names and e-mail addresses,
  `Helper::isMultipleOf()` with and without bcmath,
  `quoted_printable_decode()` and the date-time filters.

| Upstream | Rust | Notes |
| --- | --- | --- |
| `Validator`, `CompliantValidator`, `ValidationResult` | `validator::{Validator, ValidationResult, StopAt, SchemaSource}` | `CompliantValidator` is `Validator::compliant()`. The `$schema` argument (`string\|object\|bool\|Uri\|Schema`) is `SchemaSource`. |
| `SchemaLoader` | `SchemaLoader` | |
| `ValidationContext` | `ValidationContext` | |
| `Schema`, `Schemas\*` | `schema`, `schemas` | |
| `Keyword`, `Keywords\*` | `keywords` | |
| `KeywordValidator`, `KeywordValidators\*` | `keyword_validators` | |
| `Parsers\*` | `parsers` | |
| `Pragma`, `Pragmas\*` | `pragmas` | |
| `Resolvers\*`, `Format`, `Filter`, `ContentEncoding`, `ContentMediaType` | `resolvers` | A PHP callable is a Rust closure. |
| `Formats\*`, `Filters\*` | `formats`, `filters` | |
| `Errors\*` | `errors`, `error_formatter` | `ErrorFormatter` returns php-value `PhpArray`s / `Value`s like PHP. |
| `Exceptions\*` | `exceptions` | One `SchemaException` enum with PHP's class names and messages. |
| `Info\*`, `Variables\*`, `JsonPointer`, `Uri`, `Helper` | `info`, `variables`, `json_pointer`, `uri`, `helper` | |

JSON data is a php-value `Value`, as `json_decode()` gives it (objects
are `stdClass`).

## Differences from PHP

- `contentMediaType` checks only `application/json` like upstream; for
  other types upstream asks `finfo`, which is not ported. Such content is
  valid only when it is empty.
- `SchemaLoader` gives each schema without an id a counter-based id
  (upstream uses `spl_object_id()`), and its URI cache uses the full URI
  as key (upstream uses its `md5()`). The ids are internal.
- php-pcre does not translate a few PCRE features (for example POSIX
  classes such as `[[:alpha:]]` with `/u`). The `regex` format counts
  such a pattern as valid, as PHP does; the `pattern` and
  `patternProperties` keywords cannot use it and give an error.
- IDN: the Rust `idna` crate always does the bidi check, which PHP's
  ICU default does not do. Host names that fail only that check go
  through a second path without it.
- Exceptions have no file, line or stack trace.

Upstream quirk kept: PHPUnit runs the data providers of `AbstractTest`
with one shared validator. The Rust tests run each draft with a fresh
cache, and the recorded answers are per draft.
