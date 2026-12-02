use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::Client as TokenClient,
    xdr::{Limited, Limits, ReadXdr, ScSpecEntry, ScSpecFunctionV0, ScSpecTypeDef},
    Address, Env,
};
use std::fs;
use std::io::Cursor;
use std::path::Path;

const SEP41_REQUIRED_FUNCTIONS: &[(&str, usize)] = &[
    ("allowance", 2),
    ("approve", 4),
    ("balance", 1),
    ("transfer", 3),
    ("transfer_from", 4),
    ("burn", 2),
    ("burn_from", 3),
    ("decimals", 0),
    ("name", 0),
    ("symbol", 0),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WasmVerificationVerdict {
    /// Valid WASM, `contractspecv0` parsed with valid SEP-41 function signatures/arities,
    /// all 10 required exports present, registered in Soroban host, and 5/5 read probes passed.
    /// Does NOT imply full stateful behavioral conformance.
    InterfaceValid,
    /// Invalid WASM header, missing `contractspecv0`, missing required SEP-41 exports,
    /// or incompatible `contractspecv0` function signatures/arities.
    InterfaceInvalid,
    /// Valid interface metadata and host registration succeeded, but one or more live
    /// read probes failed (e.g. contract requires initialization/constructor setup).
    PartialVerification,
    /// Valid WASM/exports, but host registration could not be completed without constructor args.
    Inconclusive,
    /// Soroban host rejected module registration or panicked unexpectedly.
    ExecutionError,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedSpecFunction {
    pub name: String,
    pub input_count: usize,
    pub input_types: Vec<String>,
    pub output_types: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveReadProbeResult {
    pub probe: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WasmInspectionReport {
    pub path: String,
    pub byte_size: usize,
    pub wasm_sha256: String,
    pub verdict: WasmVerificationVerdict,
    pub scope_note: String,
    pub valid_wasm_header: bool,
    pub has_contract_spec: bool,
    pub contract_spec_parsed: bool,
    pub spec_functions: Vec<ParsedSpecFunction>,
    pub spec_signature_errors: Vec<String>,
    pub exported_functions: Vec<String>,
    pub missing_sep41_exports: Vec<String>,
    pub host_registered: bool,
    pub host_registration_error: Option<String>,
    pub live_decimals_probe: Option<u32>,
    pub live_read_probes: Vec<LiveReadProbeResult>,
    pub live_read_probes_passed: usize,
    pub live_read_probes_total: usize,
}

impl WasmInspectionReport {
    /// Strict interface-probe gate: returns true ONLY when verdict is `InterfaceValid`
    /// (valid WASM header, valid `contractspecv0` signatures, all 10 SEP-41 exports,
    /// Soroban host registration, AND 5/5 live read probes).
    /// Passing this gate does NOT prove full stateful SEP-41 behavioral conformance.
    pub fn passed_interface_check(&self) -> bool {
        self.verdict == WasmVerificationVerdict::InterfaceValid
    }

    pub fn to_markdown(&self) -> String {
        format!(
            "# SEP-41 External WASM Inspection: {}\n\n- **Verdict:** `{:?}`\n- **SHA-256:** `{}`\n- **Size:** {} bytes\n- **Valid WASM Header:** {}\n- **Has `contractspecv0`:** {} (parsed: {})\n- **Registered in Soroban Host:** {}\n- **Live Read Probes Passed:** {}/{}\n- **Missing SEP-41 Exports:** {}\n- **Spec Signature Errors:** {}\n- **Scope Note:** {}\n",
            self.path,
            self.verdict,
            self.wasm_sha256,
            self.byte_size,
            self.valid_wasm_header,
            self.has_contract_spec,
            self.contract_spec_parsed,
            self.host_registered,
            self.live_read_probes_passed,
            self.live_read_probes_total,
            if self.missing_sep41_exports.is_empty() {
                "none".to_string()
            } else {
                self.missing_sep41_exports.join(", ")
            },
            if self.spec_signature_errors.is_empty() {
                "none".to_string()
            } else {
                self.spec_signature_errors.join("; ")
            },
            self.scope_note
        )
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

fn read_leb128_u32(bytes: &[u8], pos: &mut usize) -> Option<u32> {
    let mut result: u32 = 0;
    let mut shift = 0;
    while *pos < bytes.len() && shift < 35 {
        let byte = bytes[*pos];
        *pos += 1;
        result |= ((byte & 0x7f) as u32) << shift;
        if (byte & 0x80) == 0 {
            return Some(result);
        }
        shift += 7;
    }
    None
}

fn parse_wasm_sections(bytes: &[u8]) -> (bool, Option<Vec<u8>>, Vec<String>) {
    if bytes.len() < 8 || &bytes[0..4] != b"\0asm" || bytes[4..8] != [1, 0, 0, 0] {
        return (false, None, Vec::new());
    }
    let mut pos = 8;
    let mut spec_payload: Option<Vec<u8>> = None;
    let mut exports = Vec::new();

    while pos < bytes.len() {
        let section_id = bytes[pos];
        pos += 1;
        let Some(section_len) = read_leb128_u32(bytes, &mut pos) else {
            break;
        };
        let section_end = pos.saturating_add(section_len as usize);
        if section_end > bytes.len() {
            break;
        }
        let mut cursor = pos;
        if section_id == 0 {
            if let Some(name_len) = read_leb128_u32(bytes, &mut cursor) {
                let name_end = cursor.saturating_add(name_len as usize);
                if name_end <= section_end {
                    if let Ok(name) = std::str::from_utf8(&bytes[cursor..name_end]) {
                        if name == "contractspecv0" {
                            spec_payload = Some(bytes[name_end..section_end].to_vec());
                        }
                    }
                }
            }
        } else if section_id == 7 {
            if let Some(count) = read_leb128_u32(bytes, &mut cursor) {
                for _ in 0..count {
                    let Some(name_len) = read_leb128_u32(bytes, &mut cursor) else {
                        break;
                    };
                    let name_end = cursor.saturating_add(name_len as usize);
                    if name_end >= section_end {
                        break;
                    }
                    let name = std::str::from_utf8(&bytes[cursor..name_end])
                        .unwrap_or("")
                        .to_string();
                    cursor = name_end;
                    if cursor >= section_end {
                        break;
                    }
                    let kind = bytes[cursor];
                    cursor += 1;
                    let _ = read_leb128_u32(bytes, &mut cursor);
                    if kind == 0 && !name.is_empty() {
                        exports.push(name);
                    }
                }
            }
        }
        pos = section_end;
    }

    (true, spec_payload, exports)
}

fn type_label(t: &ScSpecTypeDef) -> String {
    format!("{t:?}")
}

fn parse_contractspec_v0(payload: &[u8]) -> Result<Vec<ScSpecFunctionV0>, String> {
    let mut cursor = Cursor::new(payload);
    let mut funcs = Vec::new();
    while (cursor.position() as usize) < payload.len() {
        let mut limited = Limited::new(&mut cursor, Limits::none());
        let entry = ScSpecEntry::read_xdr(&mut limited)
            .map_err(|e| format!("failed to decode contractspecv0 XDR: {e}"))?;
        if let ScSpecEntry::FunctionV0(f) = entry {
            funcs.push(f);
        }
    }
    Ok(funcs)
}

#[allow(clippy::collapsible_match)]
fn validate_sep41_spec_signatures(funcs: &[ScSpecFunctionV0]) -> Vec<String> {
    let mut errors = Vec::new();
    for &(req_name, expected_arity) in SEP41_REQUIRED_FUNCTIONS {
        let Some(f) = funcs
            .iter()
            .find(|f| f.name.to_utf8_string_lossy() == req_name)
        else {
            errors.push(format!("missing '{req_name}' in contractspecv0"));
            continue;
        };
        let inputs = f.inputs.as_slice();
        if inputs.len() != expected_arity {
            errors.push(format!(
                "'{req_name}' has {} inputs in contractspecv0, expected {expected_arity}",
                inputs.len()
            ));
            continue;
        }
        let outputs = f.outputs.as_slice();
        match req_name {
            "allowance" => {
                if !matches!(inputs[0].type_, ScSpecTypeDef::Address)
                    || !matches!(inputs[1].type_, ScSpecTypeDef::Address)
                    || !matches!(outputs.first(), Some(ScSpecTypeDef::I128))
                {
                    errors.push("allowance signature must be (Address, Address) -> i128".into());
                }
            }
            "approve" => {
                if !matches!(inputs[0].type_, ScSpecTypeDef::Address)
                    || !matches!(inputs[1].type_, ScSpecTypeDef::Address)
                    || !matches!(inputs[2].type_, ScSpecTypeDef::I128)
                    || !matches!(inputs[3].type_, ScSpecTypeDef::U32)
                {
                    errors.push(
                        "approve signature must be (Address, Address, i128, u32) -> ()".into(),
                    );
                }
            }
            "balance" => {
                if !matches!(inputs[0].type_, ScSpecTypeDef::Address)
                    || !matches!(outputs.first(), Some(ScSpecTypeDef::I128))
                {
                    errors.push("balance signature must be (Address) -> i128".into());
                }
            }
            "transfer" => {
                // SEP-41 v0.4.0+ allows MuxedAddress (or Address for legacy compatibility)
                let to_ok = matches!(
                    inputs[1].type_,
                    ScSpecTypeDef::MuxedAddress | ScSpecTypeDef::Address
                );
                if !matches!(inputs[0].type_, ScSpecTypeDef::Address)
                    || !to_ok
                    || !matches!(inputs[2].type_, ScSpecTypeDef::I128)
                {
                    errors.push(
                        "transfer signature must be (Address, MuxedAddress|Address, i128) -> ()"
                            .into(),
                    );
                }
            }
            "transfer_from" => {
                if !matches!(inputs[0].type_, ScSpecTypeDef::Address)
                    || !matches!(inputs[1].type_, ScSpecTypeDef::Address)
                    || !matches!(inputs[2].type_, ScSpecTypeDef::Address)
                    || !matches!(inputs[3].type_, ScSpecTypeDef::I128)
                {
                    errors.push(
                        "transfer_from signature must be (Address, Address, Address, i128) -> ()"
                            .into(),
                    );
                }
            }
            "burn" => {
                if !matches!(inputs[0].type_, ScSpecTypeDef::Address)
                    || !matches!(inputs[1].type_, ScSpecTypeDef::I128)
                {
                    errors.push("burn signature must be (Address, i128) -> ()".into());
                }
            }
            "burn_from" => {
                if !matches!(inputs[0].type_, ScSpecTypeDef::Address)
                    || !matches!(inputs[1].type_, ScSpecTypeDef::Address)
                    || !matches!(inputs[2].type_, ScSpecTypeDef::I128)
                {
                    errors
                        .push("burn_from signature must be (Address, Address, i128) -> ()".into());
                }
            }
            "decimals" => {
                if !matches!(outputs.first(), Some(ScSpecTypeDef::U32)) {
                    errors.push("decimals signature must be () -> u32".into());
                }
            }
            "name" | "symbol" => {
                if !matches!(outputs.first(), Some(ScSpecTypeDef::String)) {
                    errors.push(format!("{req_name} signature must be () -> String"));
                }
            }
            _ => {}
        }
    }
    errors
}

/// Classify an external WASM inspection result into an explicit, honest verdict category.
#[allow(clippy::too_many_arguments)]
pub fn classify_wasm_verdict(
    valid_wasm_header: bool,
    has_contract_spec: bool,
    contract_spec_parsed: bool,
    missing_sep41_exports: &[String],
    spec_signature_errors: &[String],
    host_registered: bool,
    has_constructor: bool,
    live_read_probes_passed: usize,
    live_read_probes_total: usize,
) -> WasmVerificationVerdict {
    if !valid_wasm_header
        || !has_contract_spec
        || !contract_spec_parsed
        || !missing_sep41_exports.is_empty()
        || !spec_signature_errors.is_empty()
    {
        return WasmVerificationVerdict::InterfaceInvalid;
    }
    if !host_registered {
        return if has_constructor {
            WasmVerificationVerdict::Inconclusive
        } else {
            WasmVerificationVerdict::ExecutionError
        };
    }
    if live_read_probes_total > 0 && live_read_probes_passed == live_read_probes_total {
        WasmVerificationVerdict::InterfaceValid
    } else {
        WasmVerificationVerdict::PartialVerification
    }
}

/// Inspect an external `.wasm` binary from disk: validate WASM header/sections,
/// decode `contractspecv0` XDR signatures, check SEP-41 exported functions,
/// register inside `soroban_sdk::Env`, and run 5 live read-only probes.
pub fn inspect_external_wasm_file(path: &Path) -> Result<WasmInspectionReport, String> {
    let wasm_bytes = fs::read(path)
        .map_err(|e| format!("failed to read wasm file {}: {}", path.display(), e))?;
    Ok(inspect_external_wasm_bytes(
        &path.display().to_string(),
        &wasm_bytes,
    ))
}

pub fn inspect_external_wasm_bytes(label: &str, wasm_bytes: &[u8]) -> WasmInspectionReport {
    let wasm_sha256 = sha256_hex(wasm_bytes);
    let scope_note = "External WASM inspection verifies WASM validity, contractspecv0 SEP-41 signatures, required exports, Soroban host registration, and 5 read-only probes (decimals, name, symbol, balance, allowance). It does NOT verify stateful mutation conformance for arbitrary uninitialized WASMs.".to_string();

    let (valid_wasm_header, spec_payload, exported_functions) = parse_wasm_sections(wasm_bytes);
    let has_contract_spec = spec_payload.is_some();

    let missing_sep41_exports: Vec<String> = SEP41_REQUIRED_FUNCTIONS
        .iter()
        .map(|(name, _)| *name)
        .filter(|req| !exported_functions.iter().any(|e| e == req))
        .map(|s| s.to_string())
        .collect();

    if !valid_wasm_header {
        return WasmInspectionReport {
            path: label.to_string(),
            byte_size: wasm_bytes.len(),
            wasm_sha256,
            verdict: WasmVerificationVerdict::InterfaceInvalid,
            scope_note,
            valid_wasm_header: false,
            has_contract_spec: false,
            contract_spec_parsed: false,
            spec_functions: Vec::new(),
            spec_signature_errors: vec!["invalid WebAssembly magic/version header".to_string()],
            exported_functions,
            missing_sep41_exports,
            host_registered: false,
            host_registration_error: Some("invalid WebAssembly magic/version header".to_string()),
            live_decimals_probe: None,
            live_read_probes: Vec::new(),
            live_read_probes_passed: 0,
            live_read_probes_total: 5,
        };
    }

    let (contract_spec_parsed, spec_functions, spec_signature_errors, has_constructor) =
        match spec_payload {
            Some(ref payload) => match parse_contractspec_v0(payload) {
                Ok(funcs) => {
                    let has_ctor = funcs.iter().any(|f| {
                        f.name.to_utf8_string_lossy() == "__constructor" && !f.inputs.is_empty()
                    });
                    let sig_errors = validate_sep41_spec_signatures(&funcs);
                    let parsed = funcs
                        .iter()
                        .map(|f| ParsedSpecFunction {
                            name: f.name.to_utf8_string_lossy(),
                            input_count: f.inputs.len(),
                            input_types: f.inputs.iter().map(|i| type_label(&i.type_)).collect(),
                            output_types: f.outputs.iter().map(type_label).collect(),
                        })
                        .collect();
                    (true, parsed, sig_errors, has_ctor)
                }
                Err(e) => (false, Vec::new(), vec![e], false),
            },
            None => (
                false,
                Vec::new(),
                vec!["missing contractspecv0 custom section".to_string()],
                false,
            ),
        };

    if has_constructor {
        let verdict = classify_wasm_verdict(
            true,
            has_contract_spec,
            contract_spec_parsed,
            &missing_sep41_exports,
            &spec_signature_errors,
            false,
            true,
            0,
            5,
        );
        return WasmInspectionReport {
            path: label.to_string(),
            byte_size: wasm_bytes.len(),
            wasm_sha256,
            verdict,
            scope_note,
            valid_wasm_header: true,
            has_contract_spec,
            contract_spec_parsed,
            spec_functions,
            spec_signature_errors,
            exported_functions,
            missing_sep41_exports,
            host_registered: false,
            host_registration_error: Some(
                "contract declares a non-empty __constructor requiring deployment arguments"
                    .to_string(),
            ),
            live_decimals_probe: None,
            live_read_probes: Vec::new(),
            live_read_probes_passed: 0,
            live_read_probes_total: 5,
        };
    }

    let reg_result = std::panic::catch_unwind(|| {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|l| l.sequence_number = 1000);
        let contract_id: Address = env.register(wasm_bytes, ());
        let client = TokenClient::new(&env, &contract_id);
        let probe_a = Address::generate(&env);
        let probe_b = Address::generate(&env);

        let mut probes = Vec::with_capacity(5);
        let decimals = client.try_decimals().ok().and_then(|res| res.ok());
        probes.push(LiveReadProbeResult {
            probe: "decimals".to_string(),
            passed: decimals.is_some(),
            detail: match decimals {
                Some(d) => format!("returned {d}"),
                None => "call failed or contract uninitialized".to_string(),
            },
        });

        let name_ok = client.try_name().ok().and_then(|r| r.ok()).is_some();
        probes.push(LiveReadProbeResult {
            probe: "name".to_string(),
            passed: name_ok,
            detail: if name_ok {
                "returned String".to_string()
            } else {
                "call failed or contract uninitialized".to_string()
            },
        });

        let sym_ok = client.try_symbol().ok().and_then(|r| r.ok()).is_some();
        probes.push(LiveReadProbeResult {
            probe: "symbol".to_string(),
            passed: sym_ok,
            detail: if sym_ok {
                "returned String".to_string()
            } else {
                "call failed or contract uninitialized".to_string()
            },
        });

        let bal_res = client.try_balance(&probe_a).ok().and_then(|r| r.ok());
        probes.push(LiveReadProbeResult {
            probe: "balance".to_string(),
            passed: bal_res.is_some(),
            detail: match bal_res {
                Some(b) => format!("returned {b}"),
                None => "call failed".to_string(),
            },
        });

        let allow_res = client
            .try_allowance(&probe_a, &probe_b)
            .ok()
            .and_then(|r| r.ok());
        probes.push(LiveReadProbeResult {
            probe: "allowance".to_string(),
            passed: allow_res.is_some(),
            detail: match allow_res {
                Some(a) => format!("returned {a}"),
                None => "call failed".to_string(),
            },
        });

        let passed = probes.iter().filter(|p| p.passed).count();
        (decimals, probes, passed)
    });

    match reg_result {
        Ok((decimals, live_read_probes, live_read_probes_passed)) => {
            let verdict = classify_wasm_verdict(
                true,
                has_contract_spec,
                contract_spec_parsed,
                &missing_sep41_exports,
                &spec_signature_errors,
                true,
                has_constructor,
                live_read_probes_passed,
                5,
            );
            WasmInspectionReport {
                path: label.to_string(),
                byte_size: wasm_bytes.len(),
                wasm_sha256,
                verdict,
                scope_note,
                valid_wasm_header: true,
                has_contract_spec,
                contract_spec_parsed,
                spec_functions,
                spec_signature_errors,
                exported_functions,
                missing_sep41_exports,
                host_registered: true,
                host_registration_error: None,
                live_decimals_probe: decimals,
                live_read_probes,
                live_read_probes_passed,
                live_read_probes_total: 5,
            }
        }
        Err(_) => {
            let verdict = classify_wasm_verdict(
                true,
                has_contract_spec,
                contract_spec_parsed,
                &missing_sep41_exports,
                &spec_signature_errors,
                false,
                has_constructor,
                0,
                5,
            );
            let err_msg = if has_constructor {
                "contract declares a non-empty __constructor requiring deployment arguments"
            } else {
                "Soroban host rejected WASM registration (missing env metadata or invalid module)"
            };
            WasmInspectionReport {
                path: label.to_string(),
                byte_size: wasm_bytes.len(),
                wasm_sha256,
                verdict,
                scope_note,
                valid_wasm_header: true,
                has_contract_spec,
                contract_spec_parsed,
                spec_functions,
                spec_signature_errors,
                exported_functions,
                missing_sep41_exports,
                host_registered: false,
                host_registration_error: Some(err_msg.to_string()),
                live_decimals_probe: None,
                live_read_probes: Vec::new(),
                live_read_probes_passed: 0,
                live_read_probes_total: 5,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_verdict_categories_honestly() {
        assert_eq!(
            classify_wasm_verdict(true, true, true, &[], &[], true, false, 5, 5),
            WasmVerificationVerdict::InterfaceValid
        );
        assert_eq!(
            classify_wasm_verdict(true, true, true, &[], &[], true, false, 3, 5),
            WasmVerificationVerdict::PartialVerification
        );
        assert_eq!(
            classify_wasm_verdict(true, true, true, &[], &[], false, true, 0, 5),
            WasmVerificationVerdict::Inconclusive
        );
        assert_eq!(
            classify_wasm_verdict(true, true, true, &[], &[], false, false, 0, 5),
            WasmVerificationVerdict::ExecutionError
        );
        assert_eq!(
            classify_wasm_verdict(
                true,
                true,
                true,
                &[],
                &["balance signature mismatch".into()],
                true,
                false,
                5,
                5
            ),
            WasmVerificationVerdict::InterfaceInvalid
        );
    }
}
