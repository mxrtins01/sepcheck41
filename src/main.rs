use sepcheck41::{inspect_external_wasm_file, SacParityRunner, SorobanHostRunner};
use std::env;
use std::path::Path;
use std::process::ExitCode;

fn print_usage() {
    eprintln!(
        "Usage: sepcheck41 <command> [options]

Commands:
  sac [--format json|markdown]            Run live SEP-41 host conformance suite against a real SAC v2
  compare [--format json|markdown]        Compare conforming reference token vs defective token in Soroban host
  parity [--format json|markdown]         Run SAC vs custom SEP-41 parity matrix (auth revocation, clawback)
  wasm <file.wasm> [--format json|markdown] Inspect an external .wasm binary for SEP-41 exports & host registration
"
    );
}

fn parse_format(args: &[String]) -> Result<&str, String> {
    let mut format = "json";
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--format" => {
                if i + 1 >= args.len() {
                    return Err("--format requires a value (json or markdown)".to_string());
                }
                format = args[i + 1].as_str();
                i += 2;
            }
            other => return Err(format!("unexpected option: {other}")),
        }
    }
    if format != "json" && format != "markdown" {
        return Err(format!(
            "unsupported format '{format}' (expected json or markdown)"
        ));
    }
    Ok(format)
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        print_usage();
        return ExitCode::SUCCESS;
    }

    match args[0].as_str() {
        "sac" => {
            let format = match parse_format(&args[1..]) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            };
            let report = SorobanHostRunner::run_against_real_sac();
            if format == "markdown" {
                println!("{}", report.to_markdown());
            } else {
                println!("{}", report.to_json().unwrap_or_default());
            }
            if report.all_passed() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        "compare" => {
            let format = match parse_format(&args[1..]) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            };
            let (ref_report, def_report) =
                SorobanHostRunner::run_comparative_reference_vs_defective();
            if format == "markdown" {
                println!("{}\n---\n\n{}", ref_report.to_markdown(), def_report.to_markdown());
            } else {
                let combined = serde_json::json!({
                    "reference": ref_report,
                    "defective": def_report,
                    "falsifiable_divergence_proven": ref_report.all_passed() && !def_report.all_passed()
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&combined).unwrap_or_default()
                );
            }
            if ref_report.all_passed() && !def_report.all_passed() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        "parity" => {
            let format = match parse_format(&args[1..]) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            };
            let matrix = SacParityRunner::run_real_sac_parity_matrix();
            if format == "markdown" {
                println!("{}", matrix.to_markdown());
            } else {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&matrix).unwrap_or_default()
                );
            }
            ExitCode::SUCCESS
        }
        "wasm" => {
            if args.len() < 2 {
                eprintln!("error: wasm subcommand requires <file.wasm>");
                return ExitCode::from(2);
            }
            let wasm_path = Path::new(&args[1]);
            let format = match parse_format(&args[2..]) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            };
            match inspect_external_wasm_file(wasm_path) {
                Ok(report) => {
                    if format == "markdown" {
                        println!("{}", report.to_markdown());
                    } else {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&report).unwrap_or_default()
                        );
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
