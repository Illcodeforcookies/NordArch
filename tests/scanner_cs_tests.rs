use nordarch::analyzer::evaluate_architecture;
use nordarch::scanner_cs::scan_csharp_source;
use nordarch::schema::{ArchSpec, ObservedFile, Severity};

fn cs_file(path: &str, src: &str) -> ObservedFile {
    let scanned = scan_csharp_source(path, src).expect("giltig C#-kod i test");
    ObservedFile {
        path: scanned.path,
        lines: src.lines().count(),
        block_id: None,
        language: Some("csharp".into()),
        imports: scanned.imports,
        reexports: scanned.reexports,
        modules: scanned.modules,
        symbols: scanned.symbols,
        ignored_test_items: scanned.ignored_test_items,
        ..ObservedFile::default()
    }
}

fn csharp_arch_spec() -> ArchSpec {
    let raw = r#"{
      "schema_version": 1,
      "meta": { "project": "DemoCs", "languages": ["csharp"], "roots": ["src"] },
      "rules": {
        "max_file_lines": 600,
        "allow_cycles": false,
        "unmapped_file_mode": "warn_quarantine",
        "forbid_tag_deps": [
          { "from_tag": "pure", "to_tags": ["io"], "reason": "Ren C#-domän får inte dra in I/O." }
        ]
      },
      "zones": [
        { "id": "foundation", "name": "Grundplatta", "layer": 0, "allowed_deps": [], "display": "bus" },
        { "id": "domain",     "name": "Domän",       "layer": 1, "allowed_deps": ["foundation"] },
        { "id": "infra",      "name": "Infra",       "layer": 1, "allowed_deps": ["foundation", "domain"] },
        { "id": "app",        "name": "App",         "layer": 2, "allowed_deps": ["foundation", "domain", "infra"] }
      ],
      "blocks": [
        { "id": "shared", "zone": "foundation", "status": "active", "tags": ["pure"],
          "summary": "Delade bastypkontrakt (åäö).",
          "paths": ["src/Shared/*.cs"],
          "symbols": ["ResultValue", "MathHelpers", "StringExtensions"] },
        { "id": "domain", "zone": "domain", "status": "active", "tags": ["pure"],
          "summary": "Domänmodell med partial class.",
          "paths": ["src/Domain/*.cs"],
          "facade": "src/Domain/Order.cs",
          "symbols": ["Order", "OrderStatus"] },
        { "id": "infra", "zone": "infra", "status": "active", "tags": ["io"],
          "summary": "Disk- och nätverksadapter.",
          "paths": ["src/Infra/*.cs"],
          "facade": "src/Infra/OrderStore.cs",
          "symbols": ["OrderStore", "FileLogger"] },
        { "id": "app", "zone": "app", "status": "active", "tags": ["io"],
          "summary": "Applikationsskal och global usings.",
          "paths": ["src/App/*.cs"],
          "symbols": ["Program", "Runner"] }
      ]
    }"#;
    ArchSpec::from_json_str(raw).unwrap()
}

fn clean_cs_files() -> Vec<ObservedFile> {
    vec![
        cs_file(
            "src/Shared/SharedFacade.cs",
            r#"
namespace DemoCs.Shared;
public readonly record struct ResultValue(string Text, bool Ok);
public static class MathHelpers
{
    public static int ClampScore(int v) => v < 0 ? 0 : v;
}
"#,
        ),
        cs_file(
            "src/Shared/StringExtensions.cs",
            r#"
namespace DemoCs.Shared;
public static class StringExtensions
{
    public static string NormalizeSwe(this string input) => input.Trim();
}
"#,
        ),
        cs_file(
            "src/Domain/Order.cs",
            r#"
// Falsk using i kommentar: using DemoCs.Infra; using DemoCs.App;
/* Blockkommentar: using DemoCs.App; */
using DemoCs.Shared;
using static DemoCs.Shared.MathHelpers;

namespace DemoCs.Domain;

public enum OrderStatus { Draft, Confirmed }

public partial class Order
{
    public ResultValue Validate()
    {
        var s1 = "using DemoCs.App; string fake";
        var s2 = @"using DemoCs.Infra; ""citat""";
        var s3 = """
            using DemoCs.Infra;
            public class FakeInRaw {}
            """;
        var s4 = $"Värde åäö: {ClampScore(5)} {{ \"using DemoCs.App;\" }}";
        var s5 = $$"""
            Rå interpolering: {{s1.NormalizeSwe()}}
            using DemoCs.App;
            """;
        using var localResource = new System.IO.MemoryStream();
        using (var scoped = new System.IO.MemoryStream())
        {
            _ = scoped.Length + localResource.Length + s2.Length + s3.Length + s4.Length + s5.Length;
        }
        return new ResultValue("OK", true);
    }
}
"#,
        ),
        cs_file(
            "src/Domain/Order.Partial.cs",
            r#"
namespace DemoCs.Domain;

public partial class Order
{
    public OrderStatus Status { get; private set; } = OrderStatus.Draft;

#if false
    private DemoCs.App.Runner _disabled = null!;
#endif

#if DEBUG
    public string DebugTag() => "dbg";
#else
    public string DebugTag() => "rel";
#endif

    [Xunit.Fact]
    public void Fake_Test_Must_Not_Link_App()
    {
        var _ = typeof(DemoCs.App.Runner);
    }
}

[Microsoft.VisualStudio.TestTools.UnitTesting.TestClass]
public class OrderUnitTests
{
    [TestMethod]
    public void CallsApp_Ignored()
    {
        DemoCs.App.Runner.Ping();
    }
}
"#,
        ),
        cs_file(
            "src/Infra/OrderStore.cs",
            r#"
using DomAlias = DemoCs.Domain.Order;
namespace DemoCs.Infra;

public class OrderStore
{
    public void Save(DomAlias order)
    {
        _ = order.Status;
        FileLogger.WriteLine("sparad åäö");
    }
}
"#,
        ),
        cs_file(
            "src/Infra/FileLogger.cs",
            r#"
namespace DemoCs.Infra
{
    public static class FileLogger
    {
        public static void WriteLine(string msg) { }
    }
}
"#,
        ),
        cs_file(
            "src/App/GlobalUsings.cs",
            r#"
global using DemoCs.Domain;
global using StoreAlias = DemoCs.Infra.OrderStore;
"#,
        ),
        cs_file(
            "src/App/Program.cs",
            r#"
namespace DemoCs.App;

public class Runner
{
    public static void Ping() { }
    public void Execute()
    {
        var order = new Order();
        var store = new StoreAlias();
        store.Save(order);
    }
}

public static class Program
{
    public static void Main() => new Runner().Execute();
}
"#,
        ),
    ]
}

#[test]
fn csharp_scanner_handles_strings_comments_using_var_preprocessor_tests_and_errors() {
    let files = clean_cs_files();
    let order = files.iter().find(|f| f.path == "src/Domain/Order.cs").unwrap();
    assert_eq!(order.language.as_deref(), Some("csharp"));
    assert!(order.symbols.contains(&"Order".to_string()));
    assert!(order.symbols.contains(&"OrderStatus".to_string()));
    assert!(
        !order.imports.iter().any(|i| i.contains("Infra") || i.contains("App")),
        "Kommentarer, strängar och testattribut får aldrig skapa falska importer: {:?}",
        order.imports
    );

    let partial = files
        .iter()
        .find(|f| f.path == "src/Domain/Order.Partial.cs")
        .unwrap();
    assert!(partial.ignored_test_items >= 2);
    assert!(
        !partial.imports.iter().any(|i| i.contains("App")),
        "[Fact] och [TestClass] måste ignoreras: {:?}",
        partial.imports
    );

    // Obalanserade klamrar i #if/#else (split block header) och NUnit [Test]/[TestFixture]
    let split_if = scan_csharp_source(
        "src/Split.cs",
        r#"
using NUnit.Framework;
namespace DemoCs.Shared;
public class SplitÅÄÖ
{
#if NET8_0
    public void Run(int a) {
#else
    public void Run(string a) {
#endif
        _ = a;
    }

    [TestFixture]
    public class InnerTests
    {
        [Test]
        public void ShouldIgnore() => DemoCs.App.Runner.Ping();
    }
}
"#,
    )
    .expect("split #if/#else-header ska parsa utan klammerfel");
    assert!(split_if.symbols.contains(&"SplitÅÄÖ".to_string()));
    assert!(split_if.ignored_test_items >= 1);

    // Trasig C#-syntax ska ge ScanError (röd parse_error)
    assert!(scan_csharp_source("src/BrokenBrace.cs", "namespace X; class A { ").is_err());
    assert!(scan_csharp_source("src/BrokenStr.cs", "namespace X; class A { string s = \"unterminated; }").is_err());
    assert!(scan_csharp_source("src/BrokenComment.cs", "/* oavslutad kommentar").is_err());
}

#[test]
fn csharp_architecture_passes_clean_and_catches_cycle_zone_tag_facade_and_explicit_using() {
    let spec = csharp_arch_spec();
    let files = clean_cs_files();
    let clean = evaluate_architecture(&spec, &files, true).expect("ren C#-analys");
    assert_eq!(clean.report.red_count, 0, "Fynd: {:?}", clean.report.findings);
    assert_eq!(clean.report.yellow_count, 0, "Fynd: {:?}", clean.report.findings);
    assert!(clean.cycles.is_empty());

    // Kontrollera att parent-namespace + extension-method + global using + qualified ref upplöstes
    assert!(clean.file_edges.iter().any(|e| {
        e.from == "src/Domain/Order.cs" && e.to == "src/Shared/StringExtensions.cs"
    }));
    assert!(clean.file_edges.iter().any(|e| {
        e.from == "src/App/Program.cs" && e.to == "src/Infra/OrderStore.cs"
    }));

    // Fälla 1: Sidovärldsbrott (domain [pure] -> infra [io] via kvalificerad referens utan using)
    let mut trap_io = clean_cs_files();
    trap_io[2] = cs_file(
        "src/Domain/Order.cs",
        r#"
namespace DemoCs.Domain;
public partial class Order
{
    public void Bad() => DemoCs.Infra.FileLogger.WriteLine("läcka");
}
"#,
    );
    let r1 = evaluate_architecture(&spec, &trap_io, false).unwrap();
    assert!(
        r1.report.findings.iter().any(|f| f.severity == Severity::Red && f.rule == "forbid_tag_dep"),
        "pure -> io måste ge röd forbid_tag_dep: {:?}",
        r1.report.findings
    );

    // Fälla 2: Explicit using mot förbjuden zon utan använd symbol (får aldrig ge falsk grönflagg)
    let mut trap_using = clean_cs_files();
    trap_using[2] = cs_file(
        "src/Domain/Order.cs",
        r#"
using DemoCs.App;
namespace DemoCs.Domain;
public partial class Order { }
"#,
    );
    let r2 = evaluate_architecture(&spec, &trap_using, false).unwrap();
    assert!(
        r2.report.findings.iter().any(|f| f.severity == Severity::Red && f.rule == "zone_dep"),
        "Explicit `using DemoCs.App;` i domain måste ge röd zone_dep: {:?}",
        r2.report.findings
    );

    // Fälla 3: Cirkelberoende (SharedFacade -> Order -> SharedFacade)
    let mut trap_cycle = clean_cs_files();
    trap_cycle[0] = cs_file(
        "src/Shared/SharedFacade.cs",
        r#"
using DemoCs.Domain;
namespace DemoCs.Shared;
public readonly record struct ResultValue(string Text, bool Ok);
public static class MathHelpers
{
    public static int ClampScore(int v) => new Order() != null ? v : 0;
}
"#,
    );
    let r3 = evaluate_architecture(&spec, &trap_cycle, false).unwrap();
    assert!(
        r3.report.findings.iter().any(|f| f.severity == Severity::Red && f.rule == "cycle"),
        "Cirkel måste ge röd cycle: {:?}",
        r3.report.findings
    );

    // Fälla 4: Fasadbrott (App importerar Infra/FileLogger.cs förbi fasaden Infra/OrderStore.cs)
    assert!(!clean.report.findings.iter().any(|f| f.rule == "facade_bypass"));
    let mut trap_facade = clean_cs_files();
    trap_facade[7] = cs_file(
        "src/App/Program.cs",
        r#"
namespace DemoCs.App;
public class Runner
{
    public static void Ping() { }
    public void Execute() => DemoCs.Infra.FileLogger.WriteLine("förbi fasad");
}
public static class Program { public static void Main() {} }
"#,
    );
    let r4 = evaluate_architecture(&spec, &trap_facade, false).unwrap();
    assert!(
        r4.report.findings.iter().any(|f| f.severity == Severity::Red && f.rule == "facade_bypass"),
        "Kringgång av fasad måste ge röd facade_bypass: {:?}",
        r4.report.findings
    );
}

#[test]
fn cs_scanner_handles_comparison_and_shift_operators_without_hanging() {
    let src = r#"
namespace DemoCs.Geometry;

public readonly struct Station
{
    public double Value { get; }
    public Station(double value) => Value = value;

    public static bool operator <(Station a, Station b) => a.Value < b.Value;
    public static bool operator <=(Station a, Station b) => a.Value <= b.Value;
    public static bool operator >(Station a, Station b) => a.Value > b.Value;
    public static bool operator >=(Station a, Station b) => a.Value >= b.Value;
    public static Station operator <<(Station a, int shift) => new(a.Value * (shift + 1));
    public static Station operator >>(Station a, int shift) => new(a.Value / (shift + 1));

    public double ComputeDelta(Station other, double scale, double offset)
    {
        var diff = Value - other.Value;
        var scaled = diff * scale;
        var clamped = scaled < 0 ? 0 : scaled;
        var total = clamped + offset;
        return total;
    }

    public List<(double X, double Y)> Transform<T>(Dictionary<string, List<T>> items) where T : struct
    {
        var result = new List<(double X, double Y)>();
        foreach (var pair in items)
        {
            if (pair.Value.Count > 0)
            {
                result.Add((Value + pair.Value.Count, Value - pair.Value.Count));
            }
        }
        return result;
    }
}

internal struct InternalRange
{
    public int Start;
    public int End;
    public static bool operator <(InternalRange a, InternalRange b) => a.Start < b.Start;
    public static bool operator <=(InternalRange a, InternalRange b) => a.Start <= b.Start;
    public static bool operator >(InternalRange a, InternalRange b) => a.End > b.End;
}

class Broken
{
    Foo<Bar x;
    public int After(int v)
    {
        var a = v + 1;
        var b = a * 2;
        var c = b - 3;
        var d = c > 0 ? c : 0;
        return d;
    }
    [Obsolete]
}
"#;
    let scanned = scan_csharp_source("src/Geometry/Station.cs", src).unwrap();
    let contract_names: Vec<&str> = scanned.contracts.iter().map(|c| c.name.as_str()).collect();
    assert!(
        contract_names.contains(&"Station"),
        "Station-kontrakt ska extraheras: {contract_names:?}"
    );
    let fn_names: Vec<&str> = scanned.functions.iter().map(|f| f.name.as_str()).collect();
    assert!(
        fn_names.contains(&"ComputeDelta"),
        "ComputeDelta-funktion ska extraheras: {fn_names:?}"
    );
    assert!(
        fn_names.contains(&"Transform"),
        "Transform-funktion med generisk tuple-signatur ska extraheras: {fn_names:?}"
    );
    assert!(
        fn_names.contains(&"After"),
        "Funktion efter obalanserat '<' ska extraheras: {fn_names:?}"
    );
}
