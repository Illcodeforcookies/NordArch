use nordarch::scanner_rs::scan_rust_source;
use nordarch::schema::{ModuleDecl, ReexportRef};
use std::collections::BTreeSet;
use std::path::Path;
use walkdir::WalkDir;

#[test]
fn extracts_nested_uses_reexports_mods_with_path_attr_inline_paths_and_symbols() {
    let src = r#"
//! Doc-kommentar med fake `use fake::Nope;`
// Kommentar med `use fake::Commented;`

#[path = "core/error.rs"]
pub mod error;
mod helper;

extern crate alloc as my_alloc;

use crate::a::{b, c::{self, d as e}, *};
use engine_world::WorldRecipe;
pub use vec3::{Vec3, dot as vec_dot};
pub(crate) use helper::InternalItem;

pub const MAX_N: usize = 64;
static COUNTER: usize = 0;
pub type Score = f32;
pub struct Engine;
pub enum Mode { Fast, Safe }
pub trait Runner {}

macro_rules! make_id {
    () => { 1 };
}

pub fn run(t: f32) -> f32 {
    let fake_str = "use fake::InString; engine_bad::call();";
    let _ = fake_str;
    use crate::lazy_mod::LazyType;
    let _ = std::mem::size_of::<LazyType>();
    let clamped = crate::clamp_unit(t);
    super::sibling::finish(clamped)
}

#[cfg(not(test))]
pub mod prod_inline {
    use crate::prod_only::ProdDep;
    pub fn keep_me() -> ProdDep { todo!() }
}
"#;

    let res = scan_rust_source("crates/demo/src/lib.rs", src)
        .expect("giltig Rust-kod ska parsa rent");
    assert_eq!(res.path, "crates/demo/src/lib.rs");
    assert_eq!(res.language, "rust");
    assert_eq!(res.ignored_test_items, 0);

    assert_eq!(
        res.modules,
        vec![
            ModuleDecl {
                name: "error".into(),
                is_pub: true,
                path_attr: Some("core/error.rs".into()),
            },
            ModuleDecl {
                name: "helper".into(),
                is_pub: false,
                path_attr: None,
            },
        ]
    );

    assert_eq!(
        res.reexports,
        vec![
            ReexportRef {
                source: "helper".into(),
                symbol: Some("InternalItem".into()),
                alias: None,
            },
            ReexportRef {
                source: "vec3".into(),
                symbol: Some("Vec3".into()),
                alias: None,
            },
            ReexportRef {
                source: "vec3".into(),
                symbol: Some("dot".into()),
                alias: Some("vec_dot".into()),
            },
        ]
    );

    for expected in [
        "alloc",
        "crate::a::*",
        "crate::a::b",
        "crate::a::c",
        "crate::a::c::d",
        "crate::clamp_unit",
        "crate::lazy_mod::LazyType",
        "crate::prod_only::ProdDep",
        "engine_world::WorldRecipe",
        "super::sibling::finish",
    ] {
        assert!(
            res.imports.iter().any(|i| i == expected),
            "Saknade förväntad import '{expected}' i {:?}",
            res.imports
        );
    }
    assert!(
        !res.imports.iter().any(|i| i.contains("fake") || i.contains("engine_bad")),
        "Kommentarer och strängliteraler får aldrig bli importer: {:?}",
        res.imports
    );
    assert!(
        !res.imports.iter().any(|i| i.starts_with("vec3::")),
        "pub use ska ligga i reexports, inte dubblas i imports: {:?}",
        res.imports
    );

    for sym in [
        "COUNTER", "Engine", "MAX_N", "Mode", "Runner", "Score", "keep_me", "make_id", "run",
    ] {
        assert!(
            res.symbols.iter().any(|s| s == sym),
            "Saknade symbol '{sym}' i {:?}",
            res.symbols
        );
    }
}

#[test]
fn ignores_cfg_test_all_test_and_test_fns_without_ignoring_cfg_not_test() {
    let src = r#"
use crate::real_dep::Real;

#[cfg(test)]
use crate::test_only_top::ShouldSkipTop;

#[cfg(all(test, target_os = "windows"))]
mod win_tests {
    use crate::test_only_win::ShouldSkipWin;
    fn helper() {}
}

#[cfg(all(not(feature = "extra"), test))]
mod nested_not_and_test {
    use crate::test_only_nested::ShouldSkipNested;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cycle_back::ForbiddenInProd;

    #[test]
    fn checks_something() {
        let _ = crate::cycle_back::call_in_test();
    }
}

#[test]
fn standalone_test_fn() {
    use crate::standalone_test_dep::SkipMe;
    let _ = SkipMe;
}

#[cfg(not(test))]
use crate::prod_not_test::MustKeep;

pub fn prod_fn() -> Real {
    let _ = MustKeep;
    todo!()
}
"#;

    let res = scan_rust_source("src/mod_a.rs", src).unwrap();
    assert_eq!(res.ignored_test_items, 5);
    assert!(res.imports.iter().any(|i| i == "crate::real_dep::Real"));
    assert!(res.imports.iter().any(|i| i == "crate::prod_not_test::MustKeep"));
    assert!(
        !res.imports.iter().any(|i| {
            i.contains("ShouldSkip")
                || i.contains("cycle_back")
                || i.contains("standalone_test_dep")
        }),
        "Test-importer får aldrig läcka in i produktionsgrafen: {:?}",
        res.imports
    );
    assert_eq!(res.symbols, vec!["prod_fn"]);
}

#[test]
fn captures_all_inline_path_positions_and_filters_primitives_and_aliases() {
    let src = r#"
use core::fmt;
use std::fs;
use ash::vk;
use crate::storage as st;

const _: () = assert!(1 + 1 == 2);

pub struct Local;

impl crate::io::Sink for Local {}

pub fn inspect<T: super::io::Marker>(x: T, v: crate::io::Wrap) -> fmt::Result {
    let _ = f32::MAX;
    let _ = f64::INFINITY;
    let _ = usize::MAX;
    let _ = u16::try_from(1usize);
    let _ = char::from_u32(65);
    let _ = str::from_utf8(b"hej");
    let _ = bool::then(true, || 1);
    let _ = fs::read_to_string("x");
    let _ = vk::ApplicationInfo::default();
    let _ = st::load_arch_spec();
    let _ = crate::io::Config { flag: true };
    let _ = <Local as crate::io::TraitCall>::write();
    if let crate::io::Wrap(inner) = v {
        let _ = inner;
    }
    let crate::io::Rec { id } = crate::io::make_rec();
    let _ = (x, id);
    Ok(())
}
"#;

    let res = scan_rust_source("src/all_inline.rs", src).unwrap();

    for expected in [
        "ash::vk",
        "ash::vk::ApplicationInfo",
        "crate::io::Config",
        "crate::io::Rec",
        "crate::io::Sink",
        "crate::io::TraitCall",
        "crate::io::Wrap",
        "crate::io::make_rec",
        "crate::storage",
        "crate::storage::load_arch_spec",
        "super::io::Marker",
    ] {
        assert!(
            res.imports.iter().any(|i| i == expected),
            "Saknade förväntad inline-import '{expected}' i {:?}",
            res.imports
        );
    }

    for forbidden_prefix in [
        "f32::", "f64::", "usize::", "u16::", "char::", "str::", "bool::", "fmt::", "fs::",
        "vk::", "st::",
    ] {
        assert!(
            !res.imports.iter().any(|i| i.starts_with(forbidden_prefix)),
            "Falsk primitiv- eller alias-import med prefix '{forbidden_prefix}' hittades i {:?}",
            res.imports
        );
    }

    assert!(
        !res.symbols.iter().any(|s| s == "_"),
        "`const _:` får aldrig läcka '_' till symbols: {:?}",
        res.symbols
    );
}

#[test]
fn normalizes_super_in_inline_modules_and_filters_file_and_subnode_cfg_test() {
    let inline_src = r#"
pub fn local_helper() {}

mod inner {
    use super::*;
    use super::local_helper;
    use super::super::parent_mod::ParentDep;

    pub fn call_both() {
        local_helper();
        let _ = super::local_helper();
        let _ = super::super::parent_mod::inline_parent_call();
        let _ = self::inner_only();
    }

    fn inner_only() {}
}
"#;
    let res = scan_rust_source("src/sub/foo.rs", inline_src).unwrap();
    assert!(
        res.imports.iter().any(|i| i == "super::parent_mod::ParentDep"),
        "super::super i djup 1 måste normaliseras till super::parent_mod::ParentDep: {:?}",
        res.imports
    );
    assert!(
        res.imports
            .iter()
            .any(|i| i == "super::parent_mod::inline_parent_call"),
        "Inline super::super i djup 1 måste normaliseras till super::parent_mod::inline_parent_call: {:?}",
        res.imports
    );
    assert!(
        !res.imports
            .iter()
            .any(|i| i == "super::*" || i.contains("local_helper") || i.contains("inner_only") || i.starts_with("super::super::")),
        "Samma-fil-referenser i inline-modul får ej skapa falska föräldraberoenden: {:?}",
        res.imports
    );

    // Filnivå #![cfg(test)] ignorerar hela filen
    let file_level_test = r#"
#![cfg(test)]
use crate::forbidden_in_prod::Boom;
pub fn only_test_file() {}
"#;
    let ft_res = scan_rust_source("src/only_tests.rs", file_level_test).unwrap();
    assert_eq!(ft_res.ignored_test_items, 1);
    assert!(ft_res.imports.is_empty());
    assert!(ft_res.symbols.is_empty());

    // Delnoder märkta med #[cfg(test)]: fält, enum-variant, match-arm, struct-fältvärde och unsafe/closure
    let subnode_test = r#"
pub struct Holder {
    pub real: crate::prod_ok::OkType,
    #[cfg(test)]
    pub test_only: crate::test_field::SkipField,
}

pub enum Choice {
    Real,
    #[cfg(test)]
    TestOnly(crate::test_variant::SkipVariant),
}

pub fn run(c: Choice) {
    match c {
        Choice::Real => {
            #[cfg(test)]
            unsafe {
                let _ = crate::test_unsafe::skip_unsafe();
            }
            let _ = Holder {
                real: crate::prod_ok::make(),
                #[cfg(test)]
                test_only: crate::test_fv::skip_fv(),
            };
        }
        #[cfg(test)]
        Choice::TestOnly(_) => {
            let _ = crate::test_arm::skip_arm();
        }
    }
}
"#;
    let sn_res = scan_rust_source("src/subnodes.rs", subnode_test).unwrap();
    assert!(sn_res.ignored_test_items >= 5);
    assert!(sn_res.imports.iter().any(|i| i == "crate::prod_ok::OkType"));
    assert!(sn_res.imports.iter().any(|i| i == "crate::prod_ok::make"));
    assert!(
        !sn_res.imports.iter().any(|i| i.contains("Skip") || i.contains("skip_") || i.contains("test_")),
        "#[cfg(test)] på fält/variant/arm/fältvärde/unsafe får inte läcka: {:?}",
        sn_res.imports
    );
}

#[test]
fn handles_empty_file_utf8_bom_and_syntax_error_cleanly() {
    let empty = scan_rust_source("src/empty.rs", "").unwrap();
    assert!(empty.imports.is_empty());
    assert!(empty.symbols.is_empty());

    let bom_src = "\u{FEFF}// ÅÄÖ\npub fn räkna() -> usize { 1 }\n";
    let bom_res = scan_rust_source("src/åäö.rs", bom_src).unwrap();
    assert_eq!(bom_res.symbols, vec!["räkna"]);

    let broken = scan_rust_source("src/broken.rs", "pub fn trasig( {");
    assert!(broken.is_err(), "ogiltig Rust-syntax måste ge ScanError");
}

#[test]
fn scans_real_nordpillar_read_only_with_zero_parse_errors() {
    let crates_dir = Path::new(r"D:\Projects\NordPillar\crates");
    if !crates_dir.is_dir() {
        return;
    }

    let mut scanned_count = 0usize;
    let mut render_path_mods = BTreeSet::new();
    let mut world_reexports = BTreeSet::new();
    let mut studio_ui_imports = BTreeSet::new();
    let mut vec3_imports = BTreeSet::new();

    for entry in WalkDir::new(crates_dir).follow_links(false) {
        let entry = entry.unwrap();
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let rel = path
            .strip_prefix(Path::new(r"D:\Projects\NordPillar"))
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        // Ren testmapp (crates/*/tests/*) och build.rs ignoreras enligt ONEPAGE_03
        if rel.contains("/tests/") || rel.ends_with("/build.rs") {
            continue;
        }
        let source = std::fs::read_to_string(path).unwrap();
        let scanned = scan_rust_source(&rel, &source)
            .unwrap_or_else(|e| panic!("Parse-fel i riktiga {rel}: {e}"));
        scanned_count += 1;

        if rel == "crates/engine_render/src/lib.rs" {
            for m in &scanned.modules {
                if let Some(p) = &m.path_attr {
                    render_path_mods.insert((m.name.clone(), p.clone()));
                }
            }
        } else if rel == "crates/engine_world/src/lib.rs" {
            for r in &scanned.reexports {
                world_reexports.insert(r.source.clone());
            }
        } else if rel == "crates/engine_studio/src/studio_ui.rs" {
            for imp in &scanned.imports {
                studio_ui_imports.insert(imp.clone());
            }
        } else if rel == "crates/engine_math/src/vec3.rs" {
            for imp in &scanned.imports {
                vec3_imports.insert(imp.clone());
            }
        }
        // Verifiera att inga falska primitiv-/std-alias-importer eller '_' läcker på riktiga NordPillar-filer
        for imp in &scanned.imports {
            for bad in ["u16::", "u32::", "usize::", "f32::", "char::", "fmt::", "fs::"] {
                assert!(
                    !imp.starts_with(bad),
                    "Falsk primitiv-/alias-import '{imp}' i riktiga {rel}"
                );
            }
        }
        assert!(
            !scanned.symbols.iter().any(|s| s == "_"),
            "Anonym '_' läckte till symbols i riktiga {rel}"
        );
    }

    assert!(
        scanned_count >= 140,
        "Förväntade minst 140 Rust-källfiler i NordPillar, skannade {scanned_count}"
    );
    assert!(
        render_path_mods.contains(&("error".into(), "core/error.rs".into())),
        "engine_render/src/lib.rs måste fånga #[path = \"core/error.rs\"] mod error: {:?}",
        render_path_mods
    );
    assert!(
        world_reexports.contains("recipe") && world_reexports.contains("acoustic"),
        "engine_world/src/lib.rs måste fånga pub use re-exporter: {:?}",
        world_reexports
    );
    assert!(
        studio_ui_imports.contains("engine_render::StudioOverlay")
            && studio_ui_imports.contains("engine_world::WorldRecipe")
            && studio_ui_imports.contains("crate::StudioSession"),
        "engine_studio/src/studio_ui.rs måste fånga både cross-crate och re-export-import: {:?}",
        studio_ui_imports
    );
    assert!(
        vec3_imports.contains("crate::clamp_unit"),
        "engine_math/src/vec3.rs måste fånga inline-anropet crate::clamp_unit: {:?}",
        vec3_imports
    );

    // Verifiera även att #[test]-funktioner i en riktig NordPillar-testfil filtreras bort
    let math_tests = Path::new(r"D:\Projects\NordPillar\crates\engine_math\tests\math_tests.rs");
    if math_tests.is_file() {
        let src = std::fs::read_to_string(math_tests).unwrap();
        let scanned = scan_rust_source("crates/engine_math/tests/math_tests.rs", &src).unwrap();
        assert!(
            scanned.ignored_test_items > 0,
            "#[test]-funktioner i NordPillar math_tests.rs ska filtreras bort"
        );
    }
}
