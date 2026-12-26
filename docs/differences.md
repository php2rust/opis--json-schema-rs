# Differences from PHP

This is the complete list of the known differences between `php2rs-opis-json-schema`
and `opis/json-schema` 2.6.3, `php2rs-opis-uri` and `opis/uri` 1.2.0, and
`php2rs-opis-string` and `opis/string` 2.2.0. Each one has its reason, and the test that
fixes the behaviour of the port. "Types" in the last column means that the compiler
enforces it.

Review: tests and source compared with the PHP source on 2026-12-26
(`parity/ported-test-audit.tsv`). The recorded data in `crates/*/tests/data` gives the same
results as PHP 8.4. In the review, 45,000 more generated schemas, 141,000 function calls,
50,000 URIs and templates, and 380,000 host names were compared with PHP; they are not in the
repository. They gave no difference that is not in this list.
Approved by the owner on 2026-12-26.

## opis/json-schema

| No. | In PHP | In this port | Reason | Test |
|---|---|---|---|---|
| 1 | `contentMediaType` asks `finfo` for the type of the content. | It knows only `application/json`. Content of another type is valid only when it is empty. A program can register its own check. See [issue 4](https://github.com/php2rust/opis--json-schema-rs/issues/4). | `finfo` uses a large database of file types. | `generated_recorded_test.rs::differences_from_php` |
| 2 | `pattern`, `patternProperties` and the filter `regex` can use each PCRE feature. | A pattern with a feature that `php2rs-compatibility-tools` does not translate (recursion, conditionals, some verbs) stops the validation with an error (`Error::Runtime`). | The Rust regular expression crates do not have these features. | `differences_from_php` |
| 3 | The format `regex` refuses each pattern that PCRE refuses. | A pattern with a feature of No. 2 is valid, also when PCRE finds an error in it: `(?(/`. | The port cannot check such a pattern. | `differences_from_php` |
| 4 | The date filters read each text that `new DateTime()` reads. | Some unusual texts (`1.2.3.4`) stop the validation with an error. | `php2rs-compatibility-tools` refuses these texts and does not guess. | `differences_from_php` |
| 5 | `$pragma: {"cast": "null"}` throws a `TypeError`, because the method `toNull()` does not exist. | The value changes to `null`. | This is an error in the PHP package. | `differences_from_php` |
| 6 | A schema that refers to itself for the same value stops PHP when the memory is full. | It gives an error (`Error::Runtime`) after 10,000 levels. | A program must not stop because of a schema. | `deep_data_and_loops` |
| 7 | When a `patternProperties` schema is used again inside itself, the error message can have an empty pattern: PHP keeps the pattern in the keyword object. | The message has the pattern. | This is an error in the PHP package. | None |
| 8 | A `TypeError` from a filter says where the call is (`, called in … on line …`). Exceptions have a file, a line and a trace. | They have the class and the message. | Rust errors have no such data. | `generated_schemas_match_php` |
| 9 | A schema without an id gets an id from `spl_object_id()`, and the cache uses `md5()` of a long URI. | The id comes from a counter, and the cache uses the full URI. | Rust objects have no id. The values are internal. | `basic_test.rs` |
| 10 | Exceptions are classes, and a program can add its own keywords, formats and filters as classes or callables. | Exceptions are enums (`Result`), with the PHP class names in `class_name()`. The program gives traits and closures. | Rust has no exceptions and no class hierarchy. | Types |
| 11 | `__serialize()` and `__unserialize()` exist on the resolvers. | They are not there. | A closure cannot be serialized. | None |

## opis/uri and opis/string

| No. | In PHP | In this port | Reason | Test |
|---|---|---|---|---|
| 12 | Text arguments are a string, a list or an object. Errors are exceptions. | They are the enums `Text` and `UriRef`. Errors are `Result`, one variant for each class. | Rust types. | Types |
| 13 | `UnicodeString::from($string, $encoding)` uses `iconv()`. | It uses the crate `encoding_rs`, with the encodings and names of the WHATWG standard. Another encoding gives the same exception message as an unknown one. | There is no `iconv()` in Rust, and the crate has the encodings of the Web. | `unicode_string_test.rs::testFromInvalidEncoding` |
| 14 | `UnicodeString` has `__serialize()` and `__unserialize()`. | It does not have them. | The port has no PHP serialization of objects. | None |
