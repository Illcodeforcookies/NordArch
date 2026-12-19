mod common;

use common::{write_utf8, TempDirGuard};
use nordarch::analyzer::{
    compute_impact, evaluate_architecture, generate_initial_arch,
};
use nordarch::scanner_cs::{scan_axaml_source, scan_csharp_source};
use nordarch::schema::{ArchSpec, ObservedFile, Severity};
use nordarch::storage::{discover_init_inputs, load_or_scan_project};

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

fn axaml_file(path: &str, src: &str) -> ObservedFile {
    let scanned = scan_axaml_source(path, src).expect("giltig AXAML-kod i test");
    ObservedFile {
        path: scanned.path,
        lines: src.lines().count(),
        block_id: None,
        language: Some("axaml".into()),
        imports: scanned.imports,
        reexports: scanned.reexports,
        modules: scanned.modules,
        symbols: scanned.symbols,
        ignored_test_items: scanned.ignored_test_items,
        ..ObservedFile::default()
    }
}

fn csproj_monorepo_spec() -> ArchSpec {
    let raw = r#"{
      "schema_version": 1,
      "meta": { "project": "NordCivilProto", "languages": ["csharp"], "roots": ["src"] },
      "rules": {
        "max_file_lines": 600,
        "allow_cycles": false,
        "unmapped_file_mode": "warn_quarantine",
        "forbid_tag_deps": [
          { "from_tag": "pure", "to_tags": ["io"], "reason": "Pure får aldrig dra in IO." }
        ]
      },
      "zones": [
        { "id": "shared", "name": "Delad", "layer": 0, "allowed_deps": [], "display": "bus" },
        { "id": "civil",  "name": "Civil", "layer": 1, "allowed_deps": ["shared"] },
        { "id": "geo",    "name": "Geo",   "layer": 1, "allowed_deps": ["shared"] },
        { "id": "io_mod", "name": "IO",    "layer": 2, "allowed_deps": ["shared", "civil"] }
      ],
      "blocks": [
        { "id": "shared_geom", "zone": "shared", "status": "active", "tags": ["pure"], "summary": "Delad geometri", "paths": ["src/SharedGeom/*.cs"] },
        { "id": "civil_core",  "zone": "shared", "status": "active", "tags": ["pure"], "summary": "Civil kärna",    "paths": ["src/CivilCore/*.cs"] },
        { "id": "extra_mod",   "zone": "shared", "status": "active", "tags": ["pure"], "summary": "Extra modul",    "paths": ["src/ExtraMod/*.cs"] },
        { "id": "nord_civil",  "zone": "civil",  "status": "active", "tags": ["pure"], "summary": "NordCivil",      "paths": ["src/NordCivil/**/*.cs"] },
        { "id": "nord_geo",    "zone": "geo",    "status": "active", "tags": ["pure"], "summary": "NordGeo",        "paths": ["src/NordGeo/**/*.cs"] },
        { "id": "forbidden",   "zone": "io_mod", "status": "active", "tags": ["io"],   "summary": "IO-modul",       "paths": ["src/Forbidden/*.cs"] }
      ]
    }"#;
    ArchSpec::from_json_str(raw).unwrap()
}

#[test]
fn csproj_scope_isolates_sibling_projects_handles_using_elements_and_invalidates_cache() {
    let dir = TempDirGuard::new("nordarch_csproj_scope");
    let root = dir.path();

    let spec = csproj_monorepo_spec();
    write_utf8(
        &root.join("docs/arch.json"),
        &spec.to_canonical_json().unwrap(),
    );
    write_utf8(
        &root.join("src/SharedGeom/Geom.cs"),
        "namespace Demo.SharedGeom;\npublic record struct Point2D(double X, double Y);\npublic static class GeomMath { public static double Clamp(double v) => v < 0 ? 0 : v; }\n",
    );
    write_utf8(
        &root.join("src/CivilCore/CivilCore.cs"),
        "namespace Demo.CivilCore;\npublic class RoadRule { public int Code => 1; }\n",
    );
    write_utf8(
        &root.join("src/ExtraMod/ExtraMod.cs"),
        "namespace Demo.ExtraMod;\npublic class ExtraHelper { public static int Ping() => 42; }\n",
    );
    write_utf8(
        &root.join("src/Forbidden/SecretGate.cs"),
        "namespace Demo.Forbidden;\npublic class SecretGate {}\n",
    );
    write_utf8(
        &root.join("src/NordCivil/NordCivil.csproj"),
        r#"<Project Sdk="Microsoft.NET.Sdk">
  <ItemGroup>
    <Using Include="Demo.SharedGeom" />
    <Using Include="Demo.SharedGeom.GeomMath" Static="true" />
    <Using Include="Demo.SharedGeom.Point2D" Alias="Pt2" />
    <Using Include="Demo.Forbidden" />
    <Using Remove="Demo.Forbidden" />
  </ItemGroup>
</Project>
"#,
    );
    write_utf8(
        &root.join("src/NordCivil/Common/GlobalUsings.cs"),
        "global using Demo.CivilCore;\n",
    );
    write_utf8(
        &root.join("src/NordCivil/Services/RoadCalc.cs"),
        r#"namespace Demo.NordCivil;
public class RoadCalc
{
    public Pt2 Run(RoadRule rule) => new Pt2(Clamp(rule.Code), 0);
}
"#,
    );
    write_utf8(
        &root.join("src/NordCivil/PureLeaf.cs"),
        "namespace Demo.NordCivil;\npublic class PureLeaf { public int Ok() => 1; }\n",
    );
    write_utf8(
        &root.join("src/NordCivil/ExtraClient.cs"),
        "namespace Demo.NordCivil;\npublic class ExtraClient { public int Go() => ExtraHelper.Ping(); }\n",
    );
    write_utf8(
        &root.join("src/NordGeo/NordGeo.csproj"),
        "<Project Sdk=\"Microsoft.NET.Sdk\"></Project>\n",
    );
    write_utf8(
        &root.join("src/NordGeo/GeoService.cs"),
        "namespace Demo.NordGeo;\npublic class GeoService { public object Make() => new RoadRule(); }\n",
    );

    let cache_path = root.join(".nordarch/observed.json");
    let snap1 = load_or_scan_project(root, &spec, Some(&cache_path)).unwrap();
    let eval1 = evaluate_architecture(&spec, &snap1.files, true).unwrap();

    // .csproj får aldrig skapa omapad drift eller röda fel
    assert_eq!(eval1.report.red_count, 0, "Fynd: {:?}", eval1.report.findings);
    assert_eq!(eval1.report.yellow_count, 0, "Fynd: {:?}", eval1.report.findings);
    assert!(!eval1.files.iter().any(|f| f.path.ends_with(".csproj")));

    // RoadCalc.cs i syskonundermapp använder både GlobalUsings.cs (i Common/) och .csproj <Using>
    assert!(eval1.file_edges.iter().any(|e| {
        e.from == "src/NordCivil/Services/RoadCalc.cs" && e.to == "src/CivilCore/CivilCore.cs"
    }));
    assert!(eval1.file_edges.iter().any(|e| {
        e.from == "src/NordCivil/Services/RoadCalc.cs" && e.to == "src/SharedGeom/Geom.cs"
    }));

    // Ärvda global usings får INTE skapa falska kanter från PureLeaf.cs
    assert!(!eval1.file_edges.iter().any(|e| e.from == "src/NordCivil/PureLeaf.cs"));

    // NordCivil GlobalUsings.cs får INTE läcka till NordGeo
    assert!(!eval1.file_edges.iter().any(|e| {
        e.from == "src/NordGeo/GeoService.cs" && e.to == "src/CivilCore/CivilCore.cs"
    }));

    // Ändra NordCivil.csproj utan att röra .cs-filer -> cachen måste invalideras och lösa ExtraHelper
    assert!(!eval1.file_edges.iter().any(|e| {
        e.from == "src/NordCivil/ExtraClient.cs" && e.to == "src/ExtraMod/ExtraMod.cs"
    }));
    write_utf8(
        &root.join("src/NordCivil/NordCivil.csproj"),
        r#"<Project Sdk="Microsoft.NET.Sdk">
  <ItemGroup>
    <Using Include="Demo.SharedGeom;Demo.ExtraMod" />
    <Using Include="Demo.SharedGeom.GeomMath" Static="true" />
    <Using Include="Demo.SharedGeom.Point2D" Alias="Pt2" />
    <Using Remove="Demo.Forbidden" />
  </ItemGroup>
</Project>
"#,
    );
    let snap2 = load_or_scan_project(root, &spec, Some(&cache_path)).unwrap();
    let eval2 = evaluate_architecture(&spec, &snap2.files, true).unwrap();
    assert!(
        eval2.file_edges.iter().any(|e| {
            e.from == "src/NordCivil/ExtraClient.cs" && e.to == "src/ExtraMod/ExtraMod.cs"
        }),
        "Ny <Using Include> i .csproj måste slå igenom via cache: {:?}",
        eval2.file_edges
    );

    // En fil som själv deklarerar `global using Demo.Forbidden;` måste få rött brott
    write_utf8(
        &root.join("src/NordCivil/BadGlobal.cs"),
        "global using Demo.Forbidden;\n",
    );
    let snap3 = load_or_scan_project(root, &spec, Some(&cache_path)).unwrap();
    let eval3 = evaluate_architecture(&spec, &snap3.files, true).unwrap();
    assert!(
        eval3
            .report
            .findings
            .iter()
            .any(|f| f.severity == Severity::Red && (f.rule == "zone_dep" || f.rule == "forbid_tag_dep")),
        "Explicit förbjuden global using måste fångas: {:?}",
        eval3.report.findings
    );
}

#[test]
fn multifile_partial_class_and_axaml_cs_primary_file() {
    let raw = r#"{
      "schema_version": 1,
      "meta": { "project": "AvaloniaPartials", "languages": ["csharp"], "roots": ["src"] },
      "rules": {
        "max_file_lines": 600,
        "allow_cycles": false,
        "unmapped_file_mode": "warn_quarantine",
        "forbid_tag_deps": []
      },
      "zones": [
        { "id": "controls",   "name": "Kontroller", "layer": 0, "allowed_deps": [], "display": "bus" },
        { "id": "viewmodels", "name": "ViewModels", "layer": 1, "allowed_deps": ["controls"] },
        { "id": "views",      "name": "Vyer",       "layer": 2, "allowed_deps": ["controls", "viewmodels"] }
      ],
      "blocks": [
        { "id": "controls",   "zone": "controls",   "status": "active", "summary": "Kontroller", "paths": ["src/Controls/*.cs"] },
        { "id": "viewmodels", "zone": "viewmodels", "status": "active", "summary": "ViewModels", "paths": ["src/ViewModels/*.cs"] },
        { "id": "views",      "zone": "views",      "status": "active", "summary": "Vyer",       "paths": ["src/Views/*.cs", "src/Views/*.axaml"] }
      ]
    }"#;
    let spec = ArchSpec::from_json_str(raw).unwrap();

    let files = vec![
        // 9-fils partial class för StudioWorkspaceViewModel
        cs_file(
            "src/ViewModels/StudioWorkspaceViewModel.cs",
            "namespace Demo.ViewModels;\npublic partial class StudioWorkspaceViewModel { public StudioWorkspaceViewModel() {} }\n",
        ),
        cs_file(
            "src/ViewModels/StudioWorkspaceViewModel.Commands.cs",
            "namespace Demo.ViewModels;\npublic class CommandTag {}\npublic partial class StudioWorkspaceViewModel { public SelectionState? Sel { get; set; } }\n",
        ),
        cs_file(
            "src/ViewModels/StudioWorkspaceViewModel.Tools.cs",
            "namespace Demo.ViewModels;\npublic partial class StudioWorkspaceViewModel { public CommandTag ActiveTool() => new(); }\n",
        ),
        cs_file(
            "src/ViewModels/StudioWorkspaceViewModel.Selection.cs",
            "namespace Demo.ViewModels;\npublic class SelectionState {}\npublic partial class StudioWorkspaceViewModel { public CommandTag? LastCmd { get; set; } }\n",
        ),
        cs_file(
            "src/ViewModels/StudioWorkspaceViewModel.Undo.cs",
            "namespace Demo.ViewModels;\npublic partial class StudioWorkspaceViewModel { public void Undo() {} }\n",
        ),
        cs_file(
            "src/ViewModels/StudioWorkspaceViewModel.Layers.cs",
            "namespace Demo.ViewModels;\npublic partial class StudioWorkspaceViewModel { public void SyncLayers() {} }\n",
        ),
        cs_file(
            "src/ViewModels/StudioWorkspaceViewModel.Export.cs",
            "namespace Demo.ViewModels;\npublic partial class StudioWorkspaceViewModel { public void Export() {} }\n",
        ),
        cs_file(
            "src/ViewModels/StudioWorkspaceViewModel.Validation.cs",
            "namespace Demo.ViewModels;\npublic partial class StudioWorkspaceViewModel { public bool IsValid => true; }\n",
        ),
        cs_file(
            "src/ViewModels/StudioWorkspaceViewModel.Status.cs",
            "namespace Demo.ViewModels;\npublic partial class StudioWorkspaceViewModel { public string StatusText => \"OK\"; }\n",
        ),
        // 4-fils partial class för PlanCanvasControl med .axaml.cs som huvudfil
        cs_file(
            "src/Controls/PlanCanvasControl.axaml.cs",
            "namespace Demo.Controls;\npublic partial class PlanCanvasControl { public PlanCanvasControl() {} }\n",
        ),
        cs_file(
            "src/Controls/PlanCanvasControl.HitTest.cs",
            "namespace Demo.Controls;\npublic partial class PlanCanvasControl { public bool Hit() => true; }\n",
        ),
        cs_file(
            "src/Controls/PlanCanvasControl.Input.cs",
            "namespace Demo.Controls;\npublic partial class PlanCanvasControl { public void OnClick() {} }\n",
        ),
        cs_file(
            "src/Controls/PlanCanvasControl.Render.cs",
            "namespace Demo.Controls;\npublic partial class PlanCanvasControl { public void Render() {} }\n",
        ),
        // Externa anropare i views
        cs_file(
            "src/Views/DockHost.cs",
            "using Demo.Controls;\nusing Demo.ViewModels;\nnamespace Demo.Views;\npublic class DockHost { public void Init() { _ = new StudioWorkspaceViewModel(); _ = new PlanCanvasControl(); } }\n",
        ),
        cs_file(
            "src/Views/MainWindow.axaml.cs",
            "namespace Demo.Views;\npublic partial class MainWindow {}\n",
        ),
        axaml_file(
            "src/Views/MainWindow.axaml",
            r#"<Window xmlns="https://github.com/avaloniaui"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        xmlns:vm="using:Demo.ViewModels"
        xmlns:ctrl="clr-namespace:Demo.Controls;assembly=Demo"
        x:Class="Demo.Views.MainWindow"
        x:DataType="vm:StudioWorkspaceViewModel">
  <ctrl:PlanCanvasControl />
</Window>"#,
        ),
    ];

    let analysis = evaluate_architecture(&spec, &files, true).unwrap();
    assert_eq!(analysis.report.red_count, 0, "Fynd: {:?}", analysis.report.findings);
    assert_eq!(analysis.report.yellow_count, 0, "Fynd: {:?}", analysis.report.findings);
    assert!(analysis.cycles.is_empty(), "Falska partial-cirklar: {:?}", analysis.cycles);

    // Extern anropare till PlanCanvasControl måste välja .axaml.cs framför .HitTest.cs/.Input.cs
    assert!(
        analysis.file_edges.iter().any(|e| {
            e.from == "src/Views/DockHost.cs" && e.to == "src/Controls/PlanCanvasControl.axaml.cs"
        }),
        "Kanter från DockHost: {:?}",
        analysis.file_edges
    );
    assert!(!analysis.file_edges.iter().any(|e| {
        e.from == "src/Views/DockHost.cs" && e.to == "src/Controls/PlanCanvasControl.HitTest.cs"
    }));

    // impact på en partial-delfil måste hitta externa anropare utan att spamma de 8 partial-syskonen
    let impact = compute_impact(&analysis, "src/ViewModels/StudioWorkspaceViewModel.Tools.cs", None).unwrap();
    assert!(
        impact.affected_files.contains(&"src/Views/DockHost.cs".to_string()),
        "Impact ska hitta DockHost.cs: {:?}",
        impact
    );
    assert!(
        impact.affected_files.contains(&"src/Views/MainWindow.axaml".to_string()),
        "Impact ska hitta MainWindow.axaml: {:?}",
        impact
    );
    assert!(
        !impact
            .affected_files
            .iter()
            .any(|p| p.starts_with("src/ViewModels/StudioWorkspaceViewModel")),
        "Impact får inte spamma syskon-partial-filer: {:?}",
        impact.affected_files
    );
}

#[test]
fn axaml_scanner_resolves_controls_datatypes_forbids_violations_and_works_with_init() {
    let raw = r#"{
      "schema_version": 1,
      "meta": { "project": "AvaloniaApp", "languages": ["csharp"], "roots": ["src"] },
      "rules": {
        "max_file_lines": 600,
        "allow_cycles": false,
        "unmapped_file_mode": "warn_quarantine",
        "forbid_tag_deps": [
          { "from_tag": "ui_view", "to_tags": ["infra_secret"], "reason": "Vyer får ej binda direkt till infra." }
        ]
      },
      "zones": [
        { "id": "controls",   "name": "Kontroller", "layer": 0, "allowed_deps": [] },
        { "id": "viewmodels", "name": "ViewModels", "layer": 1, "allowed_deps": ["controls"] },
        { "id": "infra",      "name": "Infra",      "layer": 1, "allowed_deps": [] },
        { "id": "views",      "name": "Vyer",       "layer": 2, "allowed_deps": ["controls", "viewmodels"] }
      ],
      "blocks": [
        { "id": "controls",   "zone": "controls",   "status": "active", "summary": "Kontroller", "paths": ["src/Controls/*.cs"] },
        { "id": "viewmodels", "zone": "viewmodels", "status": "active", "summary": "ViewModels", "paths": ["src/ViewModels/*.cs"] },
        { "id": "infra",      "zone": "infra",      "status": "active", "tags": ["infra_secret"], "summary": "Infra", "paths": ["src/Infra/*.cs"] },
        { "id": "views",      "zone": "views",      "status": "active", "tags": ["ui_view"], "summary": "Vyer", "paths": ["src/Views/*.cs", "src/Views/*.axaml"] }
      ]
    }"#;
    let spec = ArchSpec::from_json_str(raw).unwrap();

    let files = vec![
        cs_file("src/Controls/PlanCanvasControl.axaml.cs", "namespace Demo.Controls;\npublic partial class PlanCanvasControl {}\n"),
        cs_file("src/Controls/GridOverlay.cs", "namespace Demo.Controls;\npublic class GridOverlay {}\n"),
        cs_file("src/Controls/FakeControl.cs", "namespace Demo.Controls;\npublic class FakeControl {}\n"),
        cs_file("src/ViewModels/StudioWorkspaceViewModel.cs", "namespace Demo.ViewModels;\npublic class StudioWorkspaceViewModel {}\n"),
        cs_file("src/ViewModels/LayerItemViewModel.cs", "namespace Demo.ViewModels;\npublic class LayerItemViewModel {}\n"),
        cs_file("src/Infra/SecretRepo.cs", "namespace Demo.Infra;\npublic class SecretRepo {}\n"),
        cs_file("src/Views/MainWindow.axaml.cs", "namespace Demo.Views;\npublic partial class MainWindow {}\n"),
        axaml_file(
            "src/Views/MainWindow.axaml",
            r#"<Window xmlns="https://github.com/avaloniaui"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        x:Class="Demo.Views.MainWindow"
        x:DataType="vm:StudioWorkspaceViewModel"
        xmlns:vm="using:Demo.ViewModels"
        xmlns:ctrl="clr-namespace:Demo.Controls;assembly=Demo">
  <!-- <ctrl:FakeControl /> -->
  <ctrl:PlanCanvasControl Tag="{x:Type ctrl:GridOverlay}">
    <ctrl:PlanCanvasControl.Styles />
  </ctrl:PlanCanvasControl>
  <ItemsControl>
    <ItemsControl.ItemTemplate>
      <DataTemplate x:DataType="vm:LayerItemViewModel" />
    </ItemsControl.ItemTemplate>
  </ItemsControl>
</Window>"#,
        ),
    ];

    let clean = evaluate_architecture(&spec, &files, true).unwrap();
    assert_eq!(clean.report.red_count, 0, "Fynd: {:?}", clean.report.findings);
    assert!(clean.cycles.is_empty());

    for expected_to in [
        "src/Views/MainWindow.axaml.cs",
        "src/ViewModels/StudioWorkspaceViewModel.cs",
        "src/Controls/PlanCanvasControl.axaml.cs",
        "src/ViewModels/LayerItemViewModel.cs",
        "src/Controls/GridOverlay.cs",
    ] {
        assert!(
            clean.file_edges.iter().any(|e| e.from == "src/Views/MainWindow.axaml" && e.to == expected_to),
            "Saknar förväntad .axaml-kant till {expected_to}: {:?}",
            clean.file_edges
        );
    }
    assert!(!clean.file_edges.iter().any(|e| {
        e.from == "src/Views/MainWindow.axaml" && e.to == "src/Controls/FakeControl.cs"
    }));

    let impact_ctrl = compute_impact(&clean, "src/Controls/PlanCanvasControl.axaml.cs", None).unwrap();
    assert!(impact_ctrl.affected_files.contains(&"src/Views/MainWindow.axaml".to_string()));
    let impact_vm = compute_impact(&clean, "src/ViewModels/StudioWorkspaceViewModel.cs", None).unwrap();
    assert!(impact_vm.affected_files.contains(&"src/Views/MainWindow.axaml".to_string()));

    // Fälla: förbjuden bindning i .axaml till infra-zon
    let mut bad_files = files;
    bad_files[7] = axaml_file(
        "src/Views/MainWindow.axaml",
        r#"<Window xmlns="https://github.com/avaloniaui"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        xmlns:inf="using:Demo.Infra"
        x:Class="Demo.Views.MainWindow"
        x:DataType="inf:SecretRepo" />"#,
    );
    let bad = evaluate_architecture(&spec, &bad_files, false).unwrap();
    assert!(
        bad.report.findings.iter().any(|f| f.severity == Severity::Red && (f.rule == "zone_dep" || f.rule == "forbid_tag_dep")),
        "Förbjuden .axaml-bindning måste ge rött brott: {:?}",
        bad.report.findings
    );

    // Init-test på Avalonia-projekt på disk
    let init_dir = TempDirGuard::new("nordarch_avalonia_init");
    let ir = init_dir.path();
    write_utf8(&ir.join("src/App.Controls/App.Controls.csproj"), "<Project Sdk=\"Microsoft.NET.Sdk\" />\n");
    write_utf8(&ir.join("src/App.Controls/MapView.axaml.cs"), "namespace App.Controls;\npublic partial class MapView {}\n");
    write_utf8(&ir.join("src/App.Views/App.Views.csproj"), "<Project Sdk=\"Microsoft.NET.Sdk\" />\n");
    write_utf8(&ir.join("src/App.Views/MainWindow.axaml.cs"), "namespace App.Views;\npublic partial class MainWindow {}\n");
    write_utf8(
        &ir.join("src/App.Views/MainWindow.axaml"),
        "<Window xmlns=\"https://github.com/avaloniaui\" xmlns:x=\"http://schemas.microsoft.com/winfx/2006/xaml\" xmlns:c=\"using:App.Controls\" x:Class=\"App.Views.MainWindow\"><c:MapView /></Window>\n",
    );

    let discovery = discover_init_inputs(ir, Some("AvaloniaInit")).unwrap();
    let init_spec = generate_initial_arch(&discovery, false);
    assert_eq!(init_spec.meta.languages, vec!["csharp".to_string()]);
    let views_block = init_spec.blocks.iter().find(|b| b.id == "app_views").unwrap();
    assert!(views_block.paths.iter().any(|p| p.ends_with(".axaml")), "paths: {:?}", views_block.paths);
    assert!(
        views_block.facade.as_deref().is_none_or(|f| !f.ends_with(".axaml")),
        "Fasad ska inte vara .axaml när .cs finns: {:?}",
        views_block.facade
    );
    let init_snap = load_or_scan_project(ir, &init_spec, None).unwrap();
    let init_eval = evaluate_architecture(&init_spec, &init_snap.files, true).unwrap();
    assert_eq!(init_eval.report.red_count, 0, "Init-fynd: {:?}", init_eval.report.findings);
    assert_eq!(init_eval.report.yellow_count, 0, "Init-fynd: {:?}", init_eval.report.findings);
}
