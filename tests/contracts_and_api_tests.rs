mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::agent_format::{estimate_tokens, format_api, FormatOptions, OutputLang};
use nordarch::analyzer::{compute_api_report, evaluate_architecture_with_docs};
use nordarch::local_server::{start_ui_server, UiServerConfig};
use nordarch::scanner_cs::scan_csharp_source;
use nordarch::scanner_py::scan_python_source;
use nordarch::scanner_rs::scan_rust_source;
use nordarch::scanner_ts::scan_ts_source;
use nordarch::schema::{ContractItem, ContractKind, OBSERVED_SCANNER_VERSION};
use nordarch::storage::{load_arch_spec, load_or_scan_project};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::Command;
use std::time::Duration;

fn find_contract<'a>(items: &'a [ContractItem], name: &str) -> &'a ContractItem {
    items
        .iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("Saknar kontrakt '{name}' i: {items:?}"))
}

#[test]
fn python_extracts_public_contracts_lines_docs_and_respects_dunder_all() {
    let src = r#"
"""Modul-doc."""

# Beräknar ränta för år och månad
def calc_rate(amount: float, label: str = "År") -> float:
    return amount * 1.1

def _internal_helper() -> None:
    pass

class AccountService:
    """Hanterar konton och saldon."""

    balance: float = 0.0
    _secret: str = "x"

    def __init__(self, owner: str) -> None:
        self.owner = owner

    @property
    def display_name(self) -> str:
        return self.owner

    async def sync_async(self, force: bool = False) -> bool:
        return force

    def _private_method(self) -> None:
        pass

API_VERSION: str = "2.0"
"#;

    let res = scan_python_source("src/service.py", src).expect("python scan");
    assert!(res.contracts.iter().all(|c| !c.name.starts_with('_')));

    let calc = find_contract(&res.contracts, "calc_rate");
    assert_eq!(calc.kind, ContractKind::Function);
    assert_eq!(calc.line, 5);
    assert!(calc.signature.contains("def calc_rate(amount: float, label: str = \"År\") -> float"));
    assert_eq!(calc.doc.as_deref(), Some("Beräknar ränta för år och månad"));

    let svc = find_contract(&res.contracts, "AccountService");
    assert_eq!(svc.kind, ContractKind::Class);
    assert_eq!(svc.line, 11);
    assert_eq!(svc.doc.as_deref(), Some("Hanterar konton och saldon."));
    assert!(svc.members.iter().all(|m| m.name == "__init__" || !m.name.starts_with('_')));
    assert!(svc.members.iter().any(|m| m.name == "balance" && m.kind == ContractKind::Field && m.line == 14));
    assert!(svc.members.iter().any(|m| m.name == "__init__" && m.kind == ContractKind::Method && m.line == 17));
    assert!(svc.members.iter().any(|m| m.name == "display_name" && m.kind == ContractKind::Property && m.line == 21));
    assert!(svc.members.iter().any(|m| m.name == "sync_async" && m.kind == ContractKind::Method && m.line == 24));

    let ver = find_contract(&res.contracts, "API_VERSION");
    assert_eq!(ver.kind, ContractKind::Const);
    assert_eq!(ver.line, 30);

    // Med __all__ ska bara listade publika namn ingå.
    let src_all = "__all__ = [\"exported_fn\"]\n\ndef exported_fn(x: int) -> int:\n    return x\n\ndef hidden_fn() -> None:\n    pass\n";
    let res_all = scan_python_source("src/mod_all.py", src_all).expect("python __all__");
    assert_eq!(res_all.contracts.len(), 1);
    assert_eq!(res_all.contracts[0].name, "exported_fn");
    assert_eq!(res_all.contracts[0].line, 3);
}

#[test]
fn rust_extracts_public_contracts_impls_and_excludes_cfg_test() {
    let src = r#"
/// Publik gräns för å/ä/ö-vägar.
pub const MAX_ÅR: usize = 42;

pub type PathAlias = String;

/// Representerar en byggsten.
pub struct BlockNode {
    pub id: String,
    secret_count: usize,
}

impl BlockNode {
    /// Skapar en ny nod.
    pub fn new(id: String) -> Self {
        Self { id, secret_count: 0 }
    }

    fn private_reset(&mut self) {}
}

pub enum Health {
    Green,
    Red,
}

pub trait Evaluable {
    fn score(&self) -> u32;
}

pub fn run_check(input: &str) -> bool {
    !input.is_empty()
}

fn private_helper() {}

#[cfg(test)]
mod tests {
    pub fn test_only_helper() {}
}
"#;

    let res = scan_rust_source("src/model.rs", src).expect("rust scan");
    assert!(!res.contracts.iter().any(|c| c.name == "private_helper" || c.name == "test_only_helper"));

    let max_c = find_contract(&res.contracts, "MAX_ÅR");
    assert_eq!(max_c.kind, ContractKind::Const);
    assert_eq!(max_c.line, 3);
    assert_eq!(max_c.doc.as_deref(), Some("Publik gräns för å/ä/ö-vägar."));

    let alias = find_contract(&res.contracts, "PathAlias");
    assert_eq!(alias.kind, ContractKind::Type);
    assert_eq!(alias.line, 5);

    let bn = find_contract(&res.contracts, "BlockNode");
    assert_eq!(bn.kind, ContractKind::Struct);
    assert_eq!(bn.line, 8);
    assert_eq!(bn.doc.as_deref(), Some("Representerar en byggsten."));
    assert!(bn.members.iter().any(|m| m.name == "id" && m.kind == ContractKind::Field && m.line == 9));
    assert!(!bn.members.iter().any(|m| m.name == "secret_count"));
    assert!(bn.members.iter().any(|m| m.name == "new" && m.kind == ContractKind::Method && m.line == 15 && m.doc.as_deref() == Some("Skapar en ny nod.")));
    assert!(!bn.members.iter().any(|m| m.name == "private_reset"));

    let health = find_contract(&res.contracts, "Health");
    assert_eq!(health.kind, ContractKind::Enum);
    assert_eq!(health.members.len(), 2);

    let trait_c = find_contract(&res.contracts, "Evaluable");
    assert_eq!(trait_c.kind, ContractKind::Trait);
    assert!(trait_c.members.iter().any(|m| m.name == "score" && m.kind == ContractKind::Method));

    let fn_c = find_contract(&res.contracts, "run_check");
    assert_eq!(fn_c.kind, ContractKind::Function);
    assert_eq!(fn_c.line, 31);
}

#[test]
fn csharp_extracts_public_contracts_and_excludes_test_attrs() {
    let src = r#"
namespace DemoApp.Core;

/// <summary>Beräknar vägprofil för å/ä/ö.</summary>
public interface ICalcEngine
{
    double ComputeLength(int count);
}

public record RoadPoint(double X, double Y);

public enum RoadStatus { Ready, Blocked }

public class CalcEngine : ICalcEngine
{
    public const int MaxPoints = 500;
    private int _hidden;

    /// <summary>Aktuellt namn.</summary>
    public string Name { get; set; } = "";

    public CalcEngine(string name) { Name = name; }

    public double ComputeLength(int count) => count * 1.5;

    private void Helper() {}

    [Fact]
    public void TestOnlyMethod() {}
}

internal class InternalOnly {}
"#;

    let res = scan_csharp_source("src/CalcEngine.cs", src).expect("cs scan");
    assert!(!res.contracts.iter().any(|c| c.name == "InternalOnly"));

    let iface = find_contract(&res.contracts, "ICalcEngine");
    assert_eq!(iface.kind, ContractKind::Interface);
    assert_eq!(iface.line, 5);
    assert_eq!(iface.doc.as_deref(), Some("Beräknar vägprofil för å/ä/ö."));
    assert!(iface.members.iter().any(|m| m.name == "ComputeLength" && m.kind == ContractKind::Method && m.line == 7));

    let rec = find_contract(&res.contracts, "RoadPoint");
    assert_eq!(rec.kind, ContractKind::Record);
    assert_eq!(rec.line, 10);

    let enm = find_contract(&res.contracts, "RoadStatus");
    assert_eq!(enm.kind, ContractKind::Enum);
    assert_eq!(enm.members.len(), 2);

    let cls = find_contract(&res.contracts, "CalcEngine");
    assert_eq!(cls.kind, ContractKind::Class);
    assert_eq!(cls.line, 14);
    assert!(cls.members.iter().any(|m| m.name == "MaxPoints" && m.kind == ContractKind::Const && m.line == 16));
    assert!(cls.members.iter().any(|m| m.name == "Name" && m.kind == ContractKind::Property && m.line == 20 && m.doc.as_deref() == Some("Aktuellt namn.")));
    assert!(cls.members.iter().any(|m| m.name == "CalcEngine" && m.kind == ContractKind::Method && m.line == 22));
    assert!(cls.members.iter().any(|m| m.name == "ComputeLength" && m.kind == ContractKind::Method && m.line == 24));
    assert!(!cls.members.iter().any(|m| m.name == "_hidden" || m.name == "Helper" || m.name == "TestOnlyMethod"));
}

#[test]
fn ts_and_js_extract_exported_contracts_and_members() {
    let ts_src = r#"
/** Representerar en användar-ID för å/ä/ö. */
export type UserId = string;

export interface UserRepo {
  findById(id: UserId): Promise<string | null>;
  readonly count: number;
}

export enum Role {
  Admin = "admin",
  Viewer = "viewer",
}

export class MemoryRepo implements UserRepo {
  readonly count: number = 0;
  private secret: string = "no";

  /** Hämtar användare. */
  async findById(id: UserId): Promise<string | null> {
    return id;
  }

  private hiddenMethod(): void {}
}

export const formatLabel = (name: string): string => {
  return name.trim();
};

function localOnly(): void {}
"#;

    let res = scan_ts_source("src/repo.ts", ts_src).expect("ts scan");
    assert!(!res.contracts.iter().any(|c| c.name == "localOnly"));

    let tid = find_contract(&res.contracts, "UserId");
    assert_eq!(tid.kind, ContractKind::Type);
    assert_eq!(tid.line, 3);
    assert_eq!(tid.doc.as_deref(), Some("Representerar en användar-ID för å/ä/ö."));

    let iface = find_contract(&res.contracts, "UserRepo");
    assert_eq!(iface.kind, ContractKind::Interface);
    assert!(iface.members.iter().any(|m| m.name == "findById" && m.kind == ContractKind::Method));
    assert!(iface.members.iter().any(|m| m.name == "count" && m.kind == ContractKind::Property));

    let role = find_contract(&res.contracts, "Role");
    assert_eq!(role.kind, ContractKind::Enum);
    assert_eq!(role.members.len(), 2);

    let cls = find_contract(&res.contracts, "MemoryRepo");
    assert_eq!(cls.kind, ContractKind::Class);
    assert!(cls.members.iter().any(|m| m.name == "count" && m.kind == ContractKind::Property));
    assert!(cls.members.iter().any(|m| m.name == "findById" && m.kind == ContractKind::Method && m.doc.as_deref() == Some("Hämtar användare.")));
    assert!(!cls.members.iter().any(|m| m.name == "secret" || m.name == "hiddenMethod"));

    let arrow = find_contract(&res.contracts, "formatLabel");
    assert_eq!(arrow.kind, ContractKind::Function);
    assert_eq!(arrow.line, 27);

    let js_src = r#"
// CommonJS-export för JS
exports.buildCard = function(id) {
  return { id };
};
"#;
    let js_res = scan_ts_source("ui/card.js", js_src).expect("js scan");
    let cjs = find_contract(&js_res.contracts, "buildCard");
    assert_eq!(cjs.kind, ContractKind::Function);
    assert_eq!(cjs.line, 3);
    assert_eq!(cjs.doc.as_deref(), Some("CommonJS-export för JS"));

    // Kontrollera även TempDirGuard-importen ej ger unused varning.
    let tmp = TempDirGuard::new("contracts_smoke");
    write_utf8(&tmp.path().join("ok.txt"), "ok");
    assert_eq!(snapshot_tree(tmp.path()).len(), 1);
}

fn setup_api_repo() -> TempDirGuard {
    let repo = TempDirGuard::new("api_cli_repo");
    let root = repo.path();
    write_utf8(
        &root.join("docs/arch.json"),
        r#"{
          "schema_version": 1,
          "meta": { "project": "ApiTest", "languages": ["python"], "roots": ["src"] },
          "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine", "forbid_tag_deps": [] },
          "zones": [
            { "id": "core", "name": "Grund", "layer": 0, "allowed_deps": [], "display": "bus" },
            { "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }
          ],
          "blocks": [
            { "id": "core_mod", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Kärna", "paths": ["src/core/*.py"], "facade": "src/core/api.py" },
            { "id": "app_svc", "zone": "app", "status": "active", "tags": ["io"], "summary": "Tjänst", "paths": ["src/app/*.py"] }
          ]
        }"#,
    );
    write_utf8(&root.join("src/core/api.py"), "from core.internal import build_item\n\n# Publik fasad\ndef get_item(key: str) -> str:\n    return build_item(key)\n");
    write_utf8(&root.join("src/core/internal.py"), "def build_item(key: str) -> str:\n    return key.upper()\n");
    write_utf8(&root.join("src/app/runner.py"), "from core.api import get_item\n\ndef run_job(name: str) -> str:\n    return get_item(name)\n");
    repo
}

#[test]
fn api_report_formats_sv_en_respects_budget_and_cli_stays_read_only() {
    let repo = setup_api_repo();
    let root = repo.path();
    let before = snapshot_tree(root);
    let cache_dir = TempDirGuard::new("api_ext_cache");
    let cache_file = cache_dir.path().join("observed.json");

    let spec = load_arch_spec(&root.join("docs/arch.json")).unwrap();
    let snap = load_or_scan_project(root, &spec, Some(&cache_file)).unwrap();
    assert_eq!(snap.scanner_version, OBSERVED_SCANNER_VERSION);
    let analysis = evaluate_architecture_with_docs(&spec, &snap.files, &snap.docs, true).unwrap();

    // Fasadfilen ska alltid komma först för byggkloss.
    let rep = compute_api_report(&analysis, "core_mod").unwrap();
    assert_eq!(rep.files.len(), 2);
    assert_eq!(rep.files[0].path, "src/core/api.py");
    assert!(rep.files[0].is_facade);

    let sv = format_api(&rep, &FormatOptions { max_tokens: 400, json: false, lang: OutputLang::Sv });
    assert!(sv.contains("API core_mod (kloss=core_mod · zon=core") && sv.contains("FIL src/core/api.py [fasad]"));
    assert!(sv.contains("L4 [fn] def get_item(key: str) -> str — Publik fasad"));

    let capped = format_api(&rep, &FormatOptions { max_tokens: 35, json: false, lang: OutputLang::En });
    assert!(estimate_tokens(&capped) <= 35, "Budget överskreds: {capped}");

    // Enskild fil och CLI med --root (skrivskyddat) + varm cache.
    let bin = env!("CARGO_BIN_EXE_nordarch");
    let out = Command::new(bin)
        .args(["api", "src/core/api.py", "--lang", "en", "--root"])
        .arg(root)
        .args(["--cache"])
        .arg(&cache_file)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("FILE src/core/api.py [facade]") && stdout.contains("L4 [fn]"));

    let json_out = Command::new(bin)
        .args(["api", "core_mod", "--json", "--root"])
        .arg(root)
        .args(["--cache"])
        .arg(&cache_file)
        .output()
        .unwrap();
    assert!(json_out.status.success());
    let parsed: serde_json::Value = serde_json::from_slice(&json_out.stdout).unwrap();
    assert_eq!(parsed["contract_count"], 2);

    // focus ska förbli rent utan kontraktsspam.
    let focus_out = Command::new(bin)
        .args(["focus", "core_mod", "--root"])
        .arg(root)
        .args(["--cache"])
        .arg(&cache_file)
        .output()
        .unwrap();
    assert!(focus_out.status.success());
    assert!(!String::from_utf8_lossy(&focus_out.stdout).contains("def get_item("));

    assert_eq!(before, snapshot_tree(root), "--root får aldrig skriva i målmappen");
}

#[test]
fn local_server_serves_contracts_bundle_and_validates_target() {
    let repo = setup_api_repo();
    let root = repo.path();
    let cache_dir = TempDirGuard::new("api_srv_cache");

    let handle = start_ui_server(UiServerConfig {
        project_root: root.to_path_buf(),
        arch_path: root.join("docs/arch.json"),
        cache_path: Some(cache_dir.path().join("observed.json")),
        layout_read_path: None,
        layout_write_path: None,
        proposals_dir: None,
        user_prefs_path: None,
        arch_write_enabled: false,
        default_base_ref: None,
        port: 0,
    })
    .unwrap();
    let port = handle.port();

    let send_get = |path: &str| -> (u16, String) {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        write!(s, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n").unwrap();
        let mut raw = Vec::new();
        s.read_to_end(&mut raw).unwrap();
        let sep = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let head = String::from_utf8_lossy(&raw[..sep]);
        let code: u16 = head.lines().next().unwrap().split_whitespace().nth(1).unwrap().parse().unwrap();
        (code, String::from_utf8(raw[sep + 4..].to_vec()).unwrap())
    };

    let (st, body) = send_get("/api/contracts?target=app_svc&neighbors=1");
    assert_eq!(st, 200);
    let val: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(val["block"]["block_id"], "app_svc");
    assert_eq!(val["neighbors"][0]["block_id"], "core_mod");
    assert_eq!(val["neighbors"][0]["files"][0]["contracts"][0]["name"], "get_item");

    assert_eq!(send_get("/api/contracts").0, 400);
    assert_eq!(send_get("/api/contracts?target=missing_block").0, 404);
    handle.shutdown();
}
