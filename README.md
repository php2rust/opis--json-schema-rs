<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# opis--json-schema-rs

## Purpose

The main purpose of php2rust is to support the migration of applications
built on PHP's Symfony framework to Rust. The long-term goal is to replace
all non-Rust code in those applications while preserving application behavior.

Dependencies are ported as separate projects to keep the code modular,
reduce complexity, and make each component easier to develop and maintain.

**These ports are migration components, not drop-in replacements for PHP
packages.** They provide building blocks for converting applications to Rust;
they are not intended to be installed in an existing PHP application as
package substitutes. Supported behavior is limited to each project's
documented scope.

An unofficial Rust port of [opis/json-schema](https://github.com/opis/json-schema)
and the two Opis packages it needs, [opis/string](https://github.com/opis/string)
and [opis/uri](https://github.com/opis/uri). The upstream revisions are
recorded in `parity/packages.tsv`; the current scope is in each crate README:

| Package | Crate |
| --- | --- |
| opis/string | [`php2rs-opis-string`](crates/string/README.md) |
| opis/uri | [`php2rs-opis-uri`](crates/uri/README.md) |
| opis/json-schema | [`php2rs-opis-json-schema`](crates/json-schema/README.md) |

The known differences from PHP are in [docs/differences.md](docs/differences.md).
The old names (`opis-string`, `opis-uri`, `opis-json-schema`) forward to these
crates (`old-names/`).

The YAML loader tests of symfony/validator, symfony/routing and
symfony/dependency-injection (in symfony--symfony-rs) check their schema
files with it.

## Checks

There is no hosted CI. Run every gate locally, from any directory:

```sh
python scripts/port_check.py
```

It runs `cargo +nightly fmt --check` (rustfmt.toml has nightly-only options),
clippy with `-D warnings`, `cargo test --workspace --all-features`,
the script tests and the sources, parity and classes checks.
Every check runs even after a failure; the failures are listed at the end.

Not affiliated with or endorsed by Zindex Software or the Opis projects.
The upstream packages and this port are licensed under the Apache License,
Version 2.0 (LICENSE); see NOTICE for the upstream notices.
