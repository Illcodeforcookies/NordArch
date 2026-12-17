# Tredjepartslicenser (Third Party Notices)

Endast tillåtna öppna licenser används: **MIT**, **BSD**, **Apache-2.0**, **Boost**, **ISC** och **Unlicense** (samt `Unicode-3.0` transitivt i `unicode-ident`). **GPL**, **LGPL** och **EPL** (t.ex. ELK eller Graphviz) är förbjudna utan uttryckligt godkännande från produktägaren.

## Direkta tredjepartsbibliotek & paket

| Bibliotek / Paket | Version | Licens | Syfte |
| :--- | :--- | :--- | :--- |
| `serde` | `1.0.230` | MIT OR Apache-2.0 | Serialisering & deserialisering av `docs/arch.json` och cache |
| `serde_json` | `1.0.157` | MIT OR Apache-2.0 | Deterministisk JSON-läsning och skrivning |
| `walkdir` | `2.5.1` | Unlicense/MIT | Snabb, plattformsneutral filskanning |
| `globset` | `0.4.22` | Unlicense OR MIT | Matchning av klossarnas `paths`-globbar |
| `syn` | Planerad (Etapp 2) | MIT / Apache-2.0 | Exakt Rust-AST-skanning (`mod`, `use`, `pub use`, `#[cfg(test)]`) *(redan transitivt granskad som `3.0.10` via `serde_derive`)* |
| `rustpython-parser` | Planerad (Etapp 2) | MIT | Exakt Python-AST-skanning utan regex-gissningar |
| `tiny_http` | Planerad (Etapp 4) | MIT / Apache-2.0 | Lätt lokal HTTP-server (`127.0.0.1`) för byggfri HTML5-vy i Edge `--app` |

## Transitiva crates verifierade via `cargo metadata` (Etapp 1, 2026-12-17)
Samtliga 22 beroendepaket i `Cargo.lock` är kontrollerade med 0 GPL/LGPL/EPL-träffar:
- `aho-corasick` `1.1.5` (`Unlicense OR MIT`), `bstr` `1.14.0` (`MIT OR Apache-2.0`), `itoa` `1.0.19` (`MIT OR Apache-2.0`), `log` `0.4.35` (`MIT OR Apache-2.0`), `memchr` `2.8.4` (`Unlicense OR MIT`), `proc-macro2` `1.0.107` (`MIT OR Apache-2.0`), `quote` `1.0.47` (`MIT OR Apache-2.0`), `regex-automata` `0.4.19` (`MIT OR Apache-2.0`), `regex-syntax` `0.8.12` (`MIT OR Apache-2.0`), `same-file` `1.0.6` (`Unlicense/MIT`), `serde_core` `1.0.230` (`MIT OR Apache-2.0`), `serde_derive` `1.0.230` (`MIT OR Apache-2.0`), `syn` `3.0.10` (`MIT OR Apache-2.0`), `unicode-ident` `1.0.27` (`(MIT OR Apache-2.0) AND Unicode-3.0`), `winapi-util` `0.1.11` (`Unlicense OR MIT`), `windows-link` `0.2.1` (`MIT OR Apache-2.0`), `windows-sys` `0.61.2` (`MIT OR Apache-2.0`), `zmij` `1.0.23` (`MIT`).
