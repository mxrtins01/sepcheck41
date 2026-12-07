use std::fs;
use std::process::Command;

#[test]
fn cli_sac_subcommand_json_and_markdown() {
    let bin = env!("CARGO_BIN_EXE_sepcheck41");

    let out = Command::new(bin)
        .args(["sac", "--format", "json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["target_name"], "StellarAssetContract-v2");
    assert_eq!(json["checks"].as_array().unwrap().len(), 16);

    let md = Command::new(bin)
        .args(["sac", "--format", "markdown"])
        .output()
        .unwrap();
    assert!(md.status.success());
    let text = String::from_utf8(md.stdout).unwrap();
    assert!(text.contains("# SEP-41 Host Conformance Report: StellarAssetContract-v2"));
    assert!(text.contains("**Status:** PASS"));
}

#[test]
fn cli_compare_proves_reference_pass_and_defective_fail() {
    let bin = env!("CARGO_BIN_EXE_sepcheck41");
    let out = Command::new(bin).args(["compare"]).output().unwrap();
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["falsifiable_divergence_proven"], true);
}

#[test]
fn cli_parity_reports_sac_divergences() {
    let bin = env!("CARGO_BIN_EXE_sepcheck41");
    let out = Command::new(bin)
        .args(["parity", "--format", "markdown"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("# SAC vs Custom SEP-41 Dual-Execution Parity Matrix"));
    assert!(text.contains("**Verdict:** PASS"));
    assert!(text.contains("deauthorized_trustline_transfer"));
    assert!(text.contains("issuer_clawback"));

    // Negative test: --defective MUST exit 1 due to unexpected allowance-expiry divergence
    let def_out = Command::new(bin)
        .args(["parity", "--defective", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(def_out.status.code(), Some(1));
    let def_json: serde_json::Value = serde_json::from_slice(&def_out.stdout).unwrap();
    assert_eq!(def_json["custom_target"], "DefectiveSep41Token");
    let entries = def_json["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 4);
    let failure: Vec<_> = entries
        .iter()
        .filter(|e| e["status"] == "UNEXPECTED_DIVERGENCE")
        .collect();
    let [entry] = failure.as_slice() else {
        panic!("{failure:?}")
    };
    assert_eq!(entry["scenario"], "allowance_expiry_enforcement");
    assert_eq!(entry["sac_outcome"], "SUCCEEDED");
    let observed = &entry["custom_outcome"]["EXPIRED_ALLOWANCE_SPENT"];
    assert_eq!(
        observed["spend_ledger"].as_u64().unwrap(),
        observed["expiration_ledger"].as_u64().unwrap() + 1
    );
    assert_eq!(observed["reported_allowance"], 90);
    assert_eq!(observed["amount"], 10);
    assert_eq!(
        observed["sender_before"].as_i64().unwrap() - observed["sender_after"].as_i64().unwrap(),
        10
    );
    assert_eq!(
        observed["recipient_after"].as_i64().unwrap()
            - observed["recipient_before"].as_i64().unwrap(),
        10
    );
}

#[test]
fn cli_auth_and_flagship_verify_subcommands() {
    let bin = env!("CARGO_BIN_EXE_sepcheck41");

    let auth_out = Command::new(bin)
        .args(["auth", "--format", "json"])
        .output()
        .unwrap();
    assert!(
        auth_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&auth_out.stderr)
    );
    let auth_json: serde_json::Value = serde_json::from_slice(&auth_out.stdout).unwrap();
    assert_eq!(auth_json["auth_enforcement_proven"], true);

    let verify_out = Command::new(bin)
        .args(["verify", "--format", "json"])
        .output()
        .unwrap();
    assert!(
        verify_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&verify_out.stderr)
    );
    let verify_json: serde_json::Value = serde_json::from_slice(&verify_out.stdout).unwrap();
    assert_eq!(verify_json["overall_passed"], true);
    assert_eq!(verify_json["summary"]["controls_passed"], true);
    assert_eq!(verify_json["summary"]["isolated_defects_caught"], true);
    assert_eq!(
        verify_json["summary"]["authorization_enforcement_verified"],
        true
    );
    assert_eq!(verify_json["summary"]["sac_parity_verified"], true);
}

#[test]
fn cli_wasm_loader_rejects_malformed_and_incomplete_wasm() {
    let bin = env!("CARGO_BIN_EXE_sepcheck41");
    let dir = tempfile::tempdir().unwrap();
    let tmp = dir.path().join("sepcheck41_cli_e2e_invalid.wasm");
    fs::write(&tmp, b"not-a-wasm-module").unwrap();

    let out = Command::new(bin)
        .args(["wasm", tmp.to_str().unwrap(), "--format", "json"])
        .output()
        .unwrap();

    assert_eq!(out.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["valid_wasm_header"], false);
    assert_eq!(json["host_registered"], false);
    assert!(json["wasm_validation_error"].is_string());
    assert_eq!(json["missing_sep41_exports"].as_array().unwrap().len(), 10);
}

#[test]
fn cli_sarif_and_out_file_export() {
    let bin = env!("CARGO_BIN_EXE_sepcheck41");
    let dir = tempfile::tempdir().unwrap();
    let out_file = dir.path().join("sepcheck41_compare_sarif.json");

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
    assert_eq!(sarif["version"], "2.1.0");
    assert!(
        !sarif["runs"][0]["results"].as_array().unwrap().is_empty(),
        "defective token SARIF should contain at least 1 failing result"
    );
}

fn push_leb_u32(buf: &mut Vec<u8>, mut val: u32) {
    loop {
        let mut byte = (val & 0x7f) as u8;
        val >>= 7;
        if val != 0 {
            byte |= 0x80;
        }
        buf.push(byte);
        if val == 0 {
            break;
        }
    }
}

fn build_sep41_export_wasm() -> Vec<u8> {
    let mut wasm = vec![0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];

    // Custom section: contractspecv0
    let mut custom = Vec::new();
    let cname = b"contractspecv0";
    push_leb_u32(&mut custom, cname.len() as u32);
    custom.extend_from_slice(cname);
    custom.extend_from_slice(&[0u8; 4]);
    wasm.push(0x00);
    push_leb_u32(&mut wasm, custom.len() as u32);
    wasm.extend_from_slice(&custom);

    // One empty function with a valid type and body.
    wasm.extend_from_slice(&[1, 4, 1, 0x60, 0, 0, 3, 2, 1, 0]);

    // Export section (id=7) with all 10 SEP-41 functions
    let exports = [
        "allowance",
        "approve",
        "balance",
        "transfer",
        "transfer_from",
        "burn",
        "burn_from",
        "decimals",
        "name",
        "symbol",
    ];
    let mut exp_sec = Vec::new();
    push_leb_u32(&mut exp_sec, exports.len() as u32);
    for name in exports {
        push_leb_u32(&mut exp_sec, name.len() as u32);
        exp_sec.extend_from_slice(name.as_bytes());
        exp_sec.push(0x00); // func export
        push_leb_u32(&mut exp_sec, 0);
    }
    wasm.push(0x07);
    push_leb_u32(&mut wasm, exp_sec.len() as u32);
    wasm.extend_from_slice(&exp_sec);
    wasm.extend_from_slice(&[10, 4, 1, 2, 0, 0x0b]);
    wasm
}

#[test]
fn cli_wasm_parses_all_ten_sep41_exports_and_handles_cli_errors() {
    let bin = env!("CARGO_BIN_EXE_sepcheck41");
    let dir = tempfile::tempdir().unwrap();
    let wasm_path = dir.path().join("sepcheck41_all_exports_e2e.wasm");
    fs::write(&wasm_path, build_sep41_export_wasm()).unwrap();

    let out = Command::new(bin)
        .args(["wasm", wasm_path.to_str().unwrap(), "--format", "json"])
        .output()
        .unwrap();

    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(json["valid_wasm_header"], true);
    assert_eq!(json["has_contract_spec"], true);
    assert!(json["wasm_validation_error"].is_null());
    assert_eq!(json["contract_spec_parsed"], false);
    assert_eq!(json["exported_functions"].as_array().unwrap().len(), 10);
    assert_eq!(json["missing_sep41_exports"].as_array().unwrap().len(), 0);
    assert_eq!(json["live_read_probes_passed"], 0);
    assert_eq!(json["live_read_probes_total"], 5);

    // Invalid format returns exit code 2
    let bad_fmt = Command::new(bin)
        .args(["sac", "--format", "xml"])
        .output()
        .unwrap();
    assert_eq!(bad_fmt.status.code(), Some(2));
}

#[test]
fn cli_reports_io_errors_with_exit_two() {
    let bin = env!("CARGO_BIN_EXE_sepcheck41");
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("absent.wasm");
    let output = Command::new(bin).arg("wasm").arg(missing).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("failed to read wasm"));

    let output = Command::new(bin)
        .args(["parity", "--defective", "--out"])
        .arg(dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("failed to write report"));
}
