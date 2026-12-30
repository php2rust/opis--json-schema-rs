<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php2rs-opis-json-schema

A Rust port of [opis/json-schema](https://github.com/opis/json-schema) 2.6.3
(`parity/packages.tsv`): a JSON Schema validator for drafts 06, 07,
2019-09 and 2020-12. It uses the `php2rs-opis-string` and `php2rs-opis-uri` crates of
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
- 2,000 generated schemas with a value
  (`scripts/record.sh json-schema json_schema_generated`): every keyword of
  every draft, references, `$data`, `$filters`, `$pragma`, `$map` and
  `$error`; the result, the formatted errors, the exception and the value
  after the validation. 45,000 more gave the same answers, apart from the
  differences in the list below.
- 5,000 generated host names (`scripts/record.sh json-schema
  idn_generated`, PHP 8.3 with ICU 74.2).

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
| `Errors\*` | `errors`, `error_formatter` | `ErrorFormatter` returns `PhpArray`s / `Value`s like PHP. |
| `Exceptions\*` | `exceptions` | One `SchemaException` enum with PHP's class names and messages. |
| `Info\*`, `Variables\*`, `JsonPointer`, `Uri`, `Helper` | `info`, `variables`, `json_pointer`, `uri`, `helper` | |

JSON data is a `Value` of `php2rs-compatibility-tools`, as `json_decode()` gives it (objects
are `stdClass`).

The known differences from PHP are in
[docs/differences.md](https://github.com/php2rust/opis--json-schema-rs/blob/main/docs/differences.md).

Upstream quirk kept: PHPUnit runs the data providers of `AbstractTest`
with one shared validator. The Rust tests run each draft with a fresh
cache, and the recorded answers are per draft.
