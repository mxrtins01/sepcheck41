use sepcheck41::host_runner::{CheckStatus, HostConformanceReport, OverallVerdict};
use sepcheck41::{
    inspect_external_wasm_file, AcceptsPastApproveToken, AcceptsPastApproveTokenClient,
    DefectiveSep41Token, DefectiveSep41TokenClient, MapEventsReferenceToken,
    MapEventsReferenceTokenClient, MissingEventsToken, MissingEventsTokenClient,
    NegativeAmountToken, NegativeAmountTokenClient, SacParityRunner, SorobanHostRunner,
    WrongAllowanceMutationToken, WrongAllowanceMutationTokenClient, WrongBalanceMutationToken,
    WrongBalanceMutationTokenClient, WrongEventPayloadToken, WrongEventPayloadTokenClient,
};
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    Address, Env,
};
use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

struct CliOpts<'a> {
    format: &'a str,
    out_path: Option<&'a str>,
    defective: bool,
    wasm_path: Option<&'a str>,
}

fn print_usage() {
    eprintln!(
        "Usage: sepcheck41 <command> [options]

Commands:
  verify [--wasm <file.wasm>] [--format json|markdown] [--out <file>]
      Run the complete flagship verification experiment (controls, isolated defects,
      genuine authorization enforcement, SAC parity assertions, and optional external WASM)
  sac [--format json|markdown|sarif] [--out <file>]
      Run 16-check live SEP-41 behavioral conformance suite against a real SAC v2
  auth [--format json|markdown|sarif] [--out <file>]
      Run genuine authorization-enforcement suite (no mock_all_auths) against SAC v2,
      ReferenceSep41Token, and negative-control MissingAuthToken
  compare [--format json|markdown|sarif] [--out <file>]
      Compare conforming ReferenceSep41Token vs isolated-defect DefectiveSep41Token
  parity [--defective] [--format json|markdown] [--out <file>]
      Run dual-execution SAC v2 vs custom SEP-41 parity matrix and assert expected outcomes
  wasm <file.wasm> [--format json|markdown] [--out <file>]
      Inspect an external .wasm binary for SEP-41 contractspecv0 signatures, exports,
      Soroban host registration, and 5 live read-only probes
"
    );
}

fn parse_opts(
    args: &[String],
    allow_sarif: bool,
    allow_defective: bool,
    allow_wasm_opt: bool,
) -> Result<CliOpts<'_>, String> {
    let mut format = "json";
    let mut out_path = None;
    let mut defective = false;
    let mut wasm_path = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--format" => {
                if i + 1 >= args.len() {
                    return Err("--format requires a value".to_string());
                }
                format = args[i + 1].as_str();
                i += 2;
            }
            "--out" => {
                if i + 1 >= args.len() {
                    return Err("--out requires a file path".to_string());
                }
                out_path = Some(args[i + 1].as_str());
                i += 2;
            }
            "--defective" if allow_defective => {
                defective = true;
                i += 1;
            }
            "--wasm" if allow_wasm_opt => {
                if i + 1 >= args.len() {
                    return Err("--wasm requires a file path".to_string());
                }
                wasm_path = Some(args[i + 1].as_str());
                i += 2;
            }
            other => return Err(format!("unexpected option: {other}")),
        }
    }
    let valid = format == "json" || format == "markdown" || (allow_sarif && format == "sarif");
    if !valid {
        return Err(format!("unsupported format '{format}'"));
    }
    Ok(CliOpts {
        format,
        out_path,
        defective,
        wasm_path,
    })
}

fn emit_output(
    rendered: Result<String, serde_json::Error>,
    out_path: Option<&str>,
) -> Result<(), String> {
    let content = rendered.map_err(|e| format!("failed to serialize report: {e}"))?;
    if let Some(p) = out_path {
        fs::write(p, format!("{content}\n"))
            .map_err(|e| format!("failed to write report to {p}: {e}"))?;
    }
    use std::io::Write;
    writeln!(std::io::stdout().lock(), "{content}")
        .map_err(|e| format!("failed to write report to stdout: {e}"))
}

const AUTH_REQUIREMENTS: &[&str] = &[
    "SEP41-AUTH-TRANSFER-01",
    "SEP41-AUTH-APPROVE-02",
    "SEP41-AUTH-TRANSFER-FROM-03",
    "SEP41-AUTH-BURN-04",
    "SEP41-AUTH-BURN-FROM-05",
];

fn exact_mutant_failures(
    report: &HostConformanceReport,
    control: &HostConformanceReport,
    expected: &[&str],
) -> bool {
    let control_ids: BTreeSet<_> = control
        .checks
        .iter()
        .map(|c| c.requirement_id.as_str())
        .collect();
    let actual_ids: BTreeSet<_> = report
        .checks
        .iter()
        .map(|c| c.requirement_id.as_str())
        .collect();
    let expected_count = expected.len();
    let expected: BTreeSet<_> = expected.iter().copied().collect();
    let actual: BTreeSet<_> = report
        .checks
        .iter()
        .filter(|c| c.status == CheckStatus::Fail)
        .map(|c| c.requirement_id.as_str())
        .collect();
    expected.len() == expected_count
        && control_ids.len() == control.checks.len()
        && control
            .checks
            .iter()
            .all(|check| check.status == CheckStatus::Pass && check.passed)
        && !expected.is_empty()
        && control.all_passed()
        && report.verdict == OverallVerdict::BehaviorFail
        && report.suite_kind == control.suite_kind
        && actual_ids == control_ids
        && actual_ids.len() == report.checks.len()
        && report.checks.iter().all(|c| match c.status {
            CheckStatus::Pass => c.passed,
            CheckStatus::Fail => !c.passed,
            _ => false,
        })
        && actual == expected
}

fn run_isolated_mutant_check<F>(
    name: &str,
    control: &HostConformanceReport,
    expected: &[&str],
    register_and_mint: F,
) -> serde_json::Value
where
    F: FnOnce(&Env, &Address) -> Address,
{
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.sequence_number = 1000);
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let spender = Address::generate(&env);
    let id = register_and_mint(&env, &alice);
    let report = SorobanHostRunner::run_behavioral_suite(&env, name, &id, &alice, &bob, &spender);
    let diagnostics = report.failed_checks();
    let failed_ids: Vec<_> = diagnostics
        .iter()
        .filter(|check| check.status == CheckStatus::Fail)
        .map(|check| &check.requirement_id)
        .collect();
    serde_json::json!({
        "target_name": name,
        "expected_failed_requirements": expected,
        "actual_failed_requirements": failed_ids,
        "diagnostics": diagnostics,
        "verdict": report.verdict,
        "defect_caught": exact_mutant_failures(&report, control, expected)
    })
}

fn run_flagship_verify(opts: &CliOpts<'_>) -> ExitCode {
    // 1. Controls
    let sac_report = SorobanHostRunner::run_against_real_sac();
    let (ref_report, _) = SorobanHostRunner::run_comparative_reference_vs_defective();

    let env_map = Env::default();
    env_map.mock_all_auths();
    env_map.ledger().with_mut(|l| l.sequence_number = 1000);
    let m_alice = Address::generate(&env_map);
    let m_bob = Address::generate(&env_map);
    let m_spender = Address::generate(&env_map);
    let map_id = env_map.register(MapEventsReferenceToken, ());
    MapEventsReferenceTokenClient::new(&env_map, &map_id).mint(&m_alice, &1_000);
    let map_report = SorobanHostRunner::run_behavioral_suite(
        &env_map,
        "MapEventsReferenceToken",
        &map_id,
        &m_alice,
        &m_bob,
        &m_spender,
    );

    // 2. Isolated deliberate defects
    let mutants = vec![
        run_isolated_mutant_check(
            "DefectiveSep41Token",
            &ref_report,
            &["SEP41-ALLOWANCE-BOUNDARY-09"],
            |env, alice| {
                let id = env.register(DefectiveSep41Token, ());
                DefectiveSep41TokenClient::new(env, &id).mint(alice, &1_000);
                id
            },
        ),
        run_isolated_mutant_check(
            "MissingEventsToken",
            &ref_report,
            &[
                "SEP41-TRANSFER-01",
                "SEP41-TRANSFER-ZERO-02",
                "SEP41-TRANSFER-SELF-03",
                "SEP41-APPROVE-04",
                "SEP41-TRANSFER-FROM-08",
                "SEP41-BURN-11",
                "SEP41-BURN-FROM-12",
                "SEP41-MUXED-TRANSFER-16",
            ],
            |env, alice| {
                let id = env.register(MissingEventsToken, ());
                MissingEventsTokenClient::new(env, &id).mint(alice, &1_000);
                id
            },
        ),
        run_isolated_mutant_check(
            "WrongEventPayloadToken",
            &ref_report,
            &[
                "SEP41-TRANSFER-01",
                "SEP41-TRANSFER-ZERO-02",
                "SEP41-TRANSFER-SELF-03",
                "SEP41-TRANSFER-FROM-08",
                "SEP41-MUXED-TRANSFER-16",
            ],
            |env, alice| {
                let id = env.register(WrongEventPayloadToken, ());
                WrongEventPayloadTokenClient::new(env, &id).mint(alice, &1_000);
                id
            },
        ),
        run_isolated_mutant_check(
            "NegativeAmountToken",
            &ref_report,
            &["SEP41-NEGATIVE-AMOUNT-13"],
            |env, alice| {
                let id = env.register(NegativeAmountToken, ());
                NegativeAmountTokenClient::new(env, &id).mint(alice, &1_000);
                id
            },
        ),
        run_isolated_mutant_check(
            "WrongBalanceMutationToken",
            &ref_report,
            &[
                "SEP41-TRANSFER-01",
                "SEP41-TRANSFER-SELF-03",
                "SEP41-MUXED-TRANSFER-16",
            ],
            |env, alice| {
                let id = env.register(WrongBalanceMutationToken, ());
                WrongBalanceMutationTokenClient::new(env, &id).mint(alice, &1_000);
                id
            },
        ),
        run_isolated_mutant_check(
            "WrongAllowanceMutationToken",
            &ref_report,
            &["SEP41-TRANSFER-FROM-08", "SEP41-ALLOWANCE-BOUNDARY-09"],
            |env, alice| {
                let id = env.register(WrongAllowanceMutationToken, ());
                WrongAllowanceMutationTokenClient::new(env, &id).mint(alice, &1_000);
                id
            },
        ),
        run_isolated_mutant_check(
            "AcceptsPastApproveToken",
            &ref_report,
            &["SEP41-APPROVE-PAST-LEDGER-06"],
            |env, alice| {
                let id = env.register(AcceptsPastApproveToken, ());
                AcceptsPastApproveTokenClient::new(env, &id).mint(alice, &1_000);
                id
            },
        ),
    ];

    // 3. Genuine authorization enforcement (NO mock_all_auths)
    let auth_sac = SorobanHostRunner::run_auth_enforcement_against_real_sac();
    let auth_ref = SorobanHostRunner::run_auth_enforcement_against_reference();
    let auth_missing = SorobanHostRunner::run_auth_enforcement_against_missing_auth_mutant();

    // 4. SAC parity (positive + negative)
    let parity_ref = SacParityRunner::run_real_sac_parity_matrix();
    let parity_def = SacParityRunner::run_sac_parity_against_defective();

    // 5. Optional external WASM inspection
    let wasm_report = if let Some(p) = opts.wasm_path {
        match inspect_external_wasm_file(Path::new(p)) {
            Ok(r) => Some(r),
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        }
    } else {
        None
    };

    let controls_ok = sac_report.all_passed() && ref_report.all_passed() && map_report.all_passed();
    let defects_caught = mutants
        .iter()
        .filter(|m| m["defect_caught"] == true)
        .count();
    let defect_count = mutants.len();
    let defects_ok = mutants
        .iter()
        .all(|m| m["defect_caught"].as_bool() == Some(true));
    let auth_ok =
        auth_sac.all_passed() && exact_mutant_failures(&auth_missing, &auth_ref, AUTH_REQUIREMENTS);
    let parity_ok = parity_ref.all_assertions_passed()
        && matches!(parity_def.unexpected_failures().as_slice(), [entry] if
            entry.scenario == "allowance_expiry_enforcement"
                && entry.status == sepcheck41::ParityStatus::UnexpectedDivergence
                && entry.sac_outcome == sepcheck41::ParityExecutionOutcome::Succeeded
                && matches!(&entry.custom_outcome,
                    sepcheck41::ParityExecutionOutcome::ExpiredAllowanceSpent {
                        expiration_ledger, spend_ledger, reported_allowance: 90, amount: 10,
                        sender_before, sender_after, recipient_before, recipient_after,
                    } if expiration_ledger.checked_add(1) == Some(*spend_ledger)
                        && sender_before.checked_sub(10) == Some(*sender_after)
                        && recipient_before.checked_add(10) == Some(*recipient_after)));
    let wasm_ok = wasm_report
        .as_ref()
        .map(|r| r.passed_interface_check())
        .unwrap_or(true);
    let overall_passed = controls_ok && defects_ok && auth_ok && parity_ok && wasm_ok;

    let payload = serde_json::json!({
        "tool": "sepcheck41",
        "version": env!("CARGO_PKG_VERSION"),
        "overall_passed": overall_passed,
        "summary": {
            "controls_passed": controls_ok,
            "isolated_defects_caught": defects_ok,
            "authorization_enforcement_verified": auth_ok,
            "sac_parity_verified": parity_ok,
            "external_wasm_interface_verified": wasm_report.as_ref().map(|r| r.passed_interface_check())
        },
        "controls": {
            "sac_v2": sac_report,
            "reference_vec_events": ref_report,
            "reference_map_events": map_report
        },
        "isolated_defects": mutants,
        "authorization": {
            "sac_v2": auth_sac,
            "reference": auth_ref,
            "missing_auth_mutant": auth_missing
        },
        "parity": {
            "reference_vs_sac": parity_ref,
            "defective_vs_sac": parity_def
        },
        "external_wasm": wasm_report
    });

    let rendered = if opts.format == "markdown" {
        Ok(format!(
            "# sepcheck41 Flagship Verification Report\n\n- **Overall Passed:** {}\n- **Controls (SAC v2, Ref Vec, Ref Map):** {}\n- **Behavioral Negative Controls Matched ({}/{}):** {}\n- **Genuine Authorization Enforcement (SAC, Ref, MissingAuth mutant):** {}\n- **SAC Parity (Reference PASS + Defective FAIL):** {}\n- **External WASM:** {}\n",
            overall_passed,
            controls_ok,
            defects_caught,
            defect_count,
            defects_ok,
            auth_ok,
            parity_ok,
            wasm_report
                .as_ref()
                .map(|r| format!("{:?} (sha256={})", r.verdict, r.wasm_sha256))
                .unwrap_or_else(|| "not supplied".to_string())
        ))
    } else {
        serde_json::to_string_pretty(&payload)
    };

    if let Err(e) = emit_output(rendered, opts.out_path) {
        eprintln!("error: {e}");
        return ExitCode::from(2);
    }

    if overall_passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        print_usage();
        return ExitCode::SUCCESS;
    }

    match args[0].as_str() {
        "verify" => {
            let opts = match parse_opts(&args[1..], false, false, true) {
                Ok(o) => o,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            };
            run_flagship_verify(&opts)
        }
        "sac" => {
            let opts = match parse_opts(&args[1..], true, false, false) {
                Ok(o) => o,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            };
            let report = SorobanHostRunner::run_against_real_sac();
            let rendered = match opts.format {
                "markdown" => Ok(report.to_markdown()),
                "sarif" => report.to_sarif(),
                _ => report.to_json(),
            };
            if let Err(e) = emit_output(rendered, opts.out_path) {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
            if report.all_passed() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        "auth" => {
            let opts = match parse_opts(&args[1..], true, false, false) {
                Ok(o) => o,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            };
            let sac_auth = SorobanHostRunner::run_auth_enforcement_against_real_sac();
            let ref_auth = SorobanHostRunner::run_auth_enforcement_against_reference();
            let missing_auth =
                SorobanHostRunner::run_auth_enforcement_against_missing_auth_mutant();
            let passed = sac_auth.all_passed()
                && exact_mutant_failures(&missing_auth, &ref_auth, AUTH_REQUIREMENTS);
            let rendered = match opts.format {
                "markdown" => Ok(format!(
                    "{}\n---\n\n{}\n---\n\n{}",
                    sac_auth.to_markdown(),
                    ref_auth.to_markdown(),
                    missing_auth.to_markdown()
                )),
                "sarif" => missing_auth.to_sarif(),
                _ => serde_json::to_string_pretty(&serde_json::json!({
                    "sac_v2": sac_auth,
                    "reference": ref_auth,
                    "missing_auth_mutant": missing_auth,
                    "auth_enforcement_proven": passed
                })),
            };
            if let Err(e) = emit_output(rendered, opts.out_path) {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
            if passed {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        "compare" => {
            let opts = match parse_opts(&args[1..], true, false, false) {
                Ok(o) => o,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            };
            let (ref_report, def_report) =
                SorobanHostRunner::run_comparative_reference_vs_defective();
            let rendered = match opts.format {
                "markdown" => Ok(format!(
                    "{}\n---\n\n{}",
                    ref_report.to_markdown(),
                    def_report.to_markdown()
                )),
                "sarif" => def_report.to_sarif(),
                _ => {
                    let combined = serde_json::json!({
                        "reference": ref_report,
                        "defective": def_report,
                        "falsifiable_divergence_proven": exact_mutant_failures(&def_report, &ref_report, &["SEP41-ALLOWANCE-BOUNDARY-09"])
                    });
                    serde_json::to_string_pretty(&combined)
                }
            };
            if let Err(e) = emit_output(rendered, opts.out_path) {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
            if exact_mutant_failures(&def_report, &ref_report, &["SEP41-ALLOWANCE-BOUNDARY-09"]) {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        "parity" => {
            let opts = match parse_opts(&args[1..], false, true, false) {
                Ok(o) => o,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            };
            let matrix = if opts.defective {
                SacParityRunner::run_sac_parity_against_defective()
            } else {
                SacParityRunner::run_real_sac_parity_matrix()
            };
            let rendered = if opts.format == "markdown" {
                Ok(matrix.to_markdown())
            } else {
                serde_json::to_string_pretty(&matrix)
            };
            if let Err(e) = emit_output(rendered, opts.out_path) {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
            if matrix.all_assertions_passed() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        "wasm" => {
            if args.len() < 2 {
                eprintln!("error: wasm subcommand requires <file.wasm>");
                return ExitCode::from(2);
            }
            let wasm_path = Path::new(&args[1]);
            let opts = match parse_opts(&args[2..], false, false, false) {
                Ok(o) => o,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            };
            match inspect_external_wasm_file(wasm_path) {
                Ok(report) => {
                    let rendered = if opts.format == "markdown" {
                        Ok(report.to_markdown())
                    } else {
                        serde_json::to_string_pretty(&report)
                    };
                    if let Err(e) = emit_output(rendered, opts.out_path) {
                        eprintln!("error: {e}");
                        return ExitCode::from(2);
                    }
                    if report.passed_interface_check() {
                        ExitCode::SUCCESS
                    } else {
                        ExitCode::from(1)
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::from(2)
                }
            }
        }
        other => {
            eprintln!("error: unknown command '{other}'");
            print_usage();
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod mutant_tests {
    use super::*;
    use sepcheck41::host_runner::HostCheckOutcome;
    #[test]
    fn requires_exact_and_complete_mutant_results() {
        let pass = |id| HostCheckOutcome::pass(id, "", "");
        let fail = |id| HostCheckOutcome::fail(id, "", "");
        let report = |checks| HostConformanceReport::from_checks("fixture", "behavior", checks, 0);
        let control = report(vec![pass("a"), pass("b")]);
        let check = |checks| exact_mutant_failures(&report(checks), &control, &["a"]);
        assert!(check(vec![fail("a"), pass("b")]));
        assert!(!check(vec![fail("a"), fail("b")]));
        assert!(!check(vec![pass("a"), pass("b")]));
        assert!(!check(vec![pass("a"), fail("b")]));
        assert!(!check(vec![fail("a")]));
        assert!(!check(vec![fail("a"), pass("a")]));
        let mut malformed = fail("a");
        malformed.passed = true;
        assert!(!check(vec![malformed, pass("b")]));
    }
}
