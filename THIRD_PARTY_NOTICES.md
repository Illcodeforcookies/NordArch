# Tredjepartslicenser (Third Party Notices)

Endast tillåtna öppna licenser används: **MIT**, **BSD**, **Apache-2.0**, **Boost**, **ISC**, **Unlicense** och **CC0-1.0** (samt `Unicode-3.0` / `Unicode-DFS-2016` transitivt i Unicode-tabellcrates). **GPL**, **LGPL** och **EPL** (t.ex. ELK, Graphviz eller `malachite-bigint`) är förbjudna utan uttryckligt godkännande från produktägaren.

## Direkta tredjepartsbibliotek & paket

| Bibliotek / Paket | Version | Licens | Syfte |
| :--- | :--- | :--- | :--- |
| `serde` | `1.0.230` | MIT OR Apache-2.0 | Serialisering & deserialisering av `docs/arch.json` och cache |
| `serde_json` | `1.0.157` | MIT OR Apache-2.0 | Deterministisk JSON-läsning och skrivning |
| `walkdir` | `2.5.1` | Unlicense/MIT | Snabb, plattformsneutral filskanning |
| `globset` | `0.4.22` | Unlicense OR MIT | Matchning av klossarnas `paths`-globbar |
| `syn` | `3.0.10` | MIT OR Apache-2.0 | Exakt Rust-AST-skanning (`mod`, `#[path]`, `use`, `pub use`, `#[cfg(test)]`) |
| `rustpython-parser` | `0.4.0` | MIT | Exakt Python-AST-skanning utan regex-gissningar *(byggd med `default-features = false, features = ["num-bigint"]` för att utesluta LGPL-3.0 `malachite-bigint`)* |
| `tiny_http` | `0.12.0` | MIT OR Apache-2.0 | Lätt lokal HTTP-server (`127.0.0.1`) för byggfri HTML5-vy i Edge `--app` |

## Transitiva crates verifierade via `cargo metadata` (Etapp 4, 2026-12-17)
Samtliga `71` tredjepartspaket (`72` paket totalt i `Cargo.lock` inkl. `nordarch`) är kontrollerade med **0 GPL/LGPL/EPL-träffar** (samt skyddade av automatiskt test mot `malachite`/`elk`/`graphviz` i `tests/architecture_guard_tests.rs`):
- **MIT / Apache-2.0 / Unlicense / BSD-2-Clause / CC0-1.0:** `aho-corasick 1.1.5`, `anyhow 1.0.105`, `ascii 1.1.0`, `autocfg 1.5.2`, `bstr 1.14.0`, `cfg-if 1.0.5`, `chunked_transfer 1.5.0`, `crunchy 0.2.4`, `either 1.19.0`, `getopts 0.2.24`, `getrandom 0.2.17`, `globset 0.4.22`, `heck 0.5.0`, `httpdate 1.0.4`, `is-macro 0.3.8`, `itertools 0.11.0`, `itoa 1.0.19`, `lalrpop-util 0.20.2`, `libc 0.2.191`, `log 0.4.35`, `memchr 2.8.4`, `num-bigint 0.4.8`, `num-integer 0.1.47`, `num-traits 0.2.19`, `once_cell 1.21.4`, `phf 0.11.3`, `phf_codegen 0.11.3`, `phf_generator 0.11.3`, `phf_shared 0.11.3`, `ppv-lite86 0.2.21`, `proc-macro2 1.0.107`, `quote 1.0.47`, `rand 0.8.8`, `rand_chacha 0.3.1`, `rand_core 0.6.4`, `regex-automata 0.4.19`, `regex-syntax 0.8.12`, `rustc-hash 1.1.0`, `rustpython-ast 0.4.0`, `rustpython-parser 0.4.0`, `rustpython-parser-core 0.4.0`, `rustpython-parser-vendored 0.4.0`, `same-file 1.0.6`, `serde 1.0.230`, `serde_core 1.0.230`, `serde_derive 1.0.230`, `serde_json 1.0.157`, `siphasher 1.0.5`, `static_assertions 1.1.0`, `syn 2.0.119`, `syn 3.0.10`, `tiny-keccak 2.0.2` (`CC0-1.0`), `tiny_http 0.12.0`, `unic-char-property 0.9.0`, `unic-char-range 0.9.0`, `unic-common 0.9.0`, `unic-emoji-char 0.9.0`, `unic-ucd-ident 0.9.0`, `unic-ucd-version 0.9.0`, `unicode-width 0.2.3`, `unicode_names2_generator 1.3.0`, `walkdir 2.5.1`, `wasi 0.11.1+wasi-snapshot-preview1` (`Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT`), `winapi-util 0.1.11`, `windows-link 0.2.1`, `windows-sys 0.61.2`, `zerocopy 0.8.66` (`BSD-2-Clause OR Apache-2.0 OR MIT`), `zerocopy-derive 0.8.66`, `zmij 1.0.23`.
- **Unicode-tabeller (transitivt via `syn`/`rustpython-parser`):** `unicode-ident 1.0.27` (`(MIT OR Apache-2.0) AND Unicode-3.0`), `unicode_names2 1.3.0` (`(MIT OR Apache-2.0) AND Unicode-DFS-2016`).
