use serde::{Deserialize, Serialize};
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::Client as TokenClient,
    Address, Env,
};
use std::fs;
use std::path::Path;

const SEP41_REQUIRED_EXPORTS: &[&str] = &[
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WasmInspectionReport {
    pub path: String,
    pub byte_size: usize,
    pub valid_wasm_header: bool,
    pub has_contract_spec: bool,
    pub exported_functions: Vec<String>,
    pub missing_sep41_exports: Vec<String>,
    pub host_registered: bool,
    pub host_registration_error: Option<String>,
    pub live_decimals_probe: Option<u32>,
    pub live_read_probes_passed: usize,
    pub live_read_probes_total: usize,
}

impl WasmInspectionReport {
    /// Strict interface-probe gate: requires valid WASM header, `contractspecv0` custom section,
    /// successful Soroban host registration, all 10 SEP-41 exports, AND 5/5 live Soroban host
    /// read probes (`decimals`, `name`, `symbol`, `balance`, `allowance`).
    /// Note: passing this gate does NOT prove full stateful SEP-41 behavioral conformance.
    pub fn passed_interface_check(&self) -> bool {
        self.valid_wasm_header
            && self.has_contract_spec
            && self.host_registered
            && self.missing_sep41_exports.is_empty()
            && self.live_read_probes_total > 0
            && self.live_read_probes_passed == self.live_read_probes_total
    }

    pub fn to_markdown(&self) -> String {
        let status = if self.passed_interface_check() {
            "PASS"
        } else {
            "FAIL"
        };
        format!(
            "# SEP-41 External WASM Inspection: {}\n\n- **Status:** {}\n- **Size:** {} bytes\n- **Valid WASM Header:** {}\n- **Has `contractspecv0`:** {}\n- **Registered in Soroban Host:** {}\n- **Live Read Probes Passed:** {}/{}\n- **Exported Functions:** {}\n- **Missing SEP-41 Exports:** {}\n",
            self.path,
            status,
            self.byte_size,
            self.valid_wasm_header,
            self.has_contract_spec,
            self.host_registered,
            self.live_read_probes_passed,
            self.live_read_probes_total,
            if self.exported_functions.is_empty() {
                "none".to_string()
            } else {
                self.exported_functions.join(", ")
            },
            if self.missing_sep41_exports.is_empty() {
                "none".to_string()
            } else {
                self.missing_sep41_exports.join(", ")
            }
        )
    }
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

fn parse_wasm_sections(bytes: &[u8]) -> (bool, bool, Vec<String>) {
    if bytes.len() < 8 || &bytes[0..4] != b"\0asm" || bytes[4..8] != [1, 0, 0, 0] {
        return (false, false, Vec::new());
    }
    let mut pos = 8;
    let mut has_contract_spec = false;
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
            // Custom section: name length + UTF-8 name
            if let Some(name_len) = read_leb128_u32(bytes, &mut cursor) {
                let name_end = cursor.saturating_add(name_len as usize);
                if name_end <= section_end {
                    if let Ok(name) = std::str::from_utf8(&bytes[cursor..name_end]) {
                        if name == "contractspecv0" {
                            has_contract_spec = true;
                        }
                    }
                }
            }
        } else if section_id == 7 {
            // Export section: count + entries(name, kind, index)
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

    (true, has_contract_spec, exports)
}

/// Inspect an external `.wasm` binary from disk: validate WASM header/sections,
/// check SEP-41 exported functions, and attempt live registration inside `soroban_sdk::Env`.
pub fn inspect_external_wasm_file(path: &Path) -> Result<WasmInspectionReport, String> {
    let wasm_bytes = fs::read(path)
        .map_err(|e| format!("failed to read wasm file {}: {}", path.display(), e))?;
    Ok(inspect_external_wasm_bytes(
        &path.display().to_string(),
        &wasm_bytes,
    ))
}

pub fn inspect_external_wasm_bytes(label: &str, wasm_bytes: &[u8]) -> WasmInspectionReport {
    let (valid_wasm_header, has_contract_spec, exported_functions) =
        parse_wasm_sections(wasm_bytes);

    let missing_sep41_exports: Vec<String> = SEP41_REQUIRED_EXPORTS
        .iter()
        .filter(|req| !exported_functions.iter().any(|e| e == **req))
        .map(|s| s.to_string())
        .collect();

    if !valid_wasm_header {
        return WasmInspectionReport {
            path: label.to_string(),
            byte_size: wasm_bytes.len(),
            valid_wasm_header: false,
            has_contract_spec: false,
            exported_functions,
            missing_sep41_exports,
            host_registered: false,
            host_registration_error: Some("invalid WebAssembly magic/version header".to_string()),
            live_decimals_probe: None,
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

        let decimals = client.try_decimals().ok().and_then(|res| res.ok());
        let mut passed = 0usize;
        if decimals.is_some() {
            passed += 1;
        }
        if client.try_name().ok().and_then(|r| r.ok()).is_some() {
            passed += 1;
        }
        if client.try_symbol().ok().and_then(|r| r.ok()).is_some() {
            passed += 1;
        }
        if client.try_balance(&probe_a).ok().and_then(|r| r.ok()).is_some() {
            passed += 1;
        }
        if client
            .try_allowance(&probe_a, &probe_b)
            .ok()
            .and_then(|r| r.ok())
            .is_some()
        {
            passed += 1;
        }
        (decimals, passed)
    });

    match reg_result {
        Ok((decimals, live_read_probes_passed)) => WasmInspectionReport {
            path: label.to_string(),
            byte_size: wasm_bytes.len(),
            valid_wasm_header: true,
            has_contract_spec,
            exported_functions,
            missing_sep41_exports,
            host_registered: true,
            host_registration_error: None,
            live_decimals_probe: decimals,
            live_read_probes_passed,
            live_read_probes_total: 5,
        },
        Err(_) => WasmInspectionReport {
            path: label.to_string(),
            byte_size: wasm_bytes.len(),
            valid_wasm_header: true,
            has_contract_spec,
            exported_functions,
            missing_sep41_exports,
            host_registered: false,
            host_registration_error: Some(
                "Soroban host rejected WASM registration (missing env metadata or invalid module)"
                    .to_string(),
            ),
            live_decimals_probe: None,
            live_read_probes_passed: 0,
            live_read_probes_total: 5,
        },
    }
}
