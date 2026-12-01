use std::fs;
use std::process::Command;

#[test]
fn cli_sac_subcommand_json_and_markdown() {
    let bin = env!("CARGO_BIN_EXE_sepcheck41");

    let out = Command::new(bin).args(["sac", "--format", "json"]).output().unwrap();
    assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["target_name"], "StellarAssetContract-v2");
    assert!(json["checks"].as_array().unwrap().len() >= 6);

    let md = Command::new(bin).args(["sac", "--format", "markdown"]).output().unwrap();
    assert!(md.status.success());
    let text = String::from_utf8(md.stdout).unwrap();
    assert!(text.contains("# SEP-41 Host Conformance Report: StellarAssetContract-v2"));
    assert!(text.contains("**Status:** PASS"));
}

#[test]
fn cli_compare_proves_reference_pass_and_defective_fail() {
    let bin = env!("CARGO_BIN_EXE_sepcheck41");
    let out = Command::new(bin).args(["compare"]).output().unwrap();
    assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["falsifiable_divergence_proven"], true);
}

#[test]
fn cli_parity_reports_sac_divergences() {
    let bin = env!("CARGO_BIN_EXE_sepcheck41");
    let out = Command::new(bin).args(["parity", "--format", "markdown"]).output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("# SAC vs Custom SEP-41 Parity Matrix"));
    assert!(text.contains("deauthorized_trustline_transfer"));
    assert!(text.contains("issuer_clawback"));
}

#[test]
fn cli_wasm_loader_rejects_malformed_and_incomplete_wasm() {
    let bin = env!("CARGO_BIN_EXE_sepcheck41");
    let tmp = std::env::temp_dir().join("sepcheck41_cli_e2e_invalid.wasm");
    fs::write(&tmp, b"not-a-wasm-module").unwrap();

    let out = Command::new(bin)
        .args(["wasm", tmp.to_str().unwrap(), "--format", "json"])
        .output()
        .unwrap();
    let _ = fs::remove_file(&tmp);

    assert_eq!(out.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["valid_wasm_header"], false);
    assert_eq!(json["host_registered"], false);
    assert_eq!(json["missing_sep41_exports"].as_array().unwrap().len(), 10);
}

#[test]
fn cli_sarif_and_out_file_export() {
    let bin = env!("CARGO_BIN_EXE_sepcheck41");
    let out_file = std::env::temp_dir().join("sepcheck41_compare_sarif.json");
    let _ = fs::remove_file(&out_file);

    let out = Command::new(bin)
        .args([
            "compare",
            "--format",
            "sarif",
            "--out",
            out_file.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let sarif: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&out_file).unwrap()).unwrap();
    let _ = fs::remove_file(&out_file);
    assert_eq!(sarif["version"], "2.1.0");
    assert!(
        !sarif["runs"][0]["results"].as_array().unwrap().is_empty(),
        "defective token SARIF should contain at least 1 failing result"
    );
}
