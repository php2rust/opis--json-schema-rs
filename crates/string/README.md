<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php2rs-opis-string

An unofficial Rust port of [opis/string](https://github.com/opis/string)
2.2.0: a string as a list of Unicode code points. The ports of opis/uri and
opis/json-schema use it.

[Documentation](https://docs.rs/php2rs-opis-string) ·
[Source](https://github.com/php2rust/opis--json-schema-rs/tree/main/crates/string) ·
[Original PHP package](https://github.com/opis/string)

```toml
[dependencies]
php2rs-opis-string = "0.1.0"
```

```rust
use php2rs_opis_string::{Mode, UnicodeString};

let text = UnicodeString::from("Crème Brûlée", None, Mode::KeepCase)?;
assert_eq!(text.to_ascii(), "Creme Brulee");
```

## Contract

What is ported and checked against PHP 8.4 (the upstream tests, and
19,948 answers recorded with `scripts/record.sh string unicode_string`:
generated strings, offsets, lengths and case flags for each method, and
every code point of the case maps through each mode):

| Upstream | Rust | Notes |
| --- | --- | --- |
| `UnicodeString` | `UnicodeString` | A text argument (`string\|self\|int[]\|string[]`) is a `Text`. Methods that read a PHP string return `Err` where PHP throws on bad UTF-8. `$str($i)`, `$str[$i]`, `isset()`, `$str[$i] = $v` and `unset()` are `invoke()`, `offset_get()`, `offset_exists()`, `offset_set()` and `offset_unset()`. `__toString()` is `Display`. |
| `KEEP_CASE`, `LOWER_CASE`, `UPPER_CASE`, `FOLD_CASE`, `ASCII_CONV`; `INVALID_*` | `Mode`, `Invalid` | |
| `res/*.php` | `res/*.tsv` | The same pairs, as text (`scripts/string_maps.py` writes them; `--check` compares). |
| `Exception\UnicodeException`, `InvalidStringException`, `InvalidCodePointException` | `UnicodeError` | One variant per class. `OutOfBoundsException` and `RuntimeException` from array access are `AccessError`. |

`from($string, $encoding)` converts a non-UTF-8 encoding with
[`encoding_rs`](https://docs.rs/encoding_rs) (WHATWG labels) where PHP
calls `iconv()`: an encoding `encoding_rs` does not know gives the same
`UnicodeException` as an encoding `iconv()` does not know.

The known differences from PHP are in
[docs/differences.md](https://github.com/php2rust/opis--json-schema-rs/blob/main/docs/differences.md).

Upstream quirk kept: `fromCodePoints()` checks `is_int($codes)` (the
array), so it throws `InvalidCodePointException` for any non-empty list.
