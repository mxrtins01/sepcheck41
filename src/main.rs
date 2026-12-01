use sepcheck41::{inspect_external_wasm_file, SacParityRunner, SorobanHostRunner};
use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

struct CliOpts<'a> {
    format: &'a str,
    out_path: Option<&'a str>,
}

fn print_usage() {
    eprintln!(
        "Usage: sepcheck41 <command> [options]

Commands:
  sac [--format json|markdown|sarif] [--out <file>]            Run live SEP-41 host conformance suite against a real SAC v2
  compare [--format json|markdown|sarif] [--out <file>]        Compare conforming reference token vs defective token in Soroban host
  parity [--format json|markdown] [--out <file>]               Run SAC vs custom SEP-41 parity matrix (auth revocation, clawback)
  wasm <file.wasm> [--format json|markdown] [--out <file>]     Inspect an external .wasm binary for SEP-41 exports & host registration
"
    );
}

fn parse_opts(args: &[String], allow_sarif: bool) -> Result<CliOpts<'_>, String> {
    let mut format = "json";
    let mut out_path = None;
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
            other => return Err(format!("unexpected option: {other}")),
        }
    }
    let valid = format == "json" || format == "markdown" || (allow_sarif && format == "sarif");
    if !valid {
        return Err(format!("unsupported format '{format}'"));
    }
    Ok(CliOpts { format, out_path })
}

fn emit_output(content: &str, out_path: Option<&str>) -> Result<(), String> {
    if let Some(p) = out_path {
        fs::write(p, format!("{content}\n"))
            .map_err(|e| format!("failed to write report to {p}: {e}"))?;
    }
    println!("{content}");
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        print_usage();
        return ExitCode::SUCCESS;
    }

    match args[0].as_str() {
        "sac" => {
            let opts = match parse_opts(&args[1..], true) {
                Ok(o) => o,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            };
            let report = SorobanHostRunner::run_against_real_sac();
            let rendered = match opts.format {
                "markdown" => report.to_markdown(),
                "sarif" => report.to_sarif().unwrap_or_default(),
                _ => report.to_json().unwrap_or_default(),
            };
            if let Err(e) = emit_output(&rendered, opts.out_path) {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
            if report.all_passed() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        "compare" => {
            let opts = match parse_opts(&args[1..], true) {
                Ok(o) => o,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            };
            let (ref_report, def_report) =
                SorobanHostRunner::run_comparative_reference_vs_defective();
            let rendered = match opts.format {
                "markdown" => {
                    format!("{}\n---\n\n{}", ref_report.to_markdown(), def_report.to_markdown())
                }
                "sarif" => def_report.to_sarif().unwrap_or_default(),
                _ => {
                    let combined = serde_json::json!({
                        "reference": ref_report,
                        "defective": def_report,
                        "falsifiable_divergence_proven": ref_report.all_passed() && !def_report.all_passed()
                    });
                    serde_json::to_string_pretty(&combined).unwrap_or_default()
                }
            };
            if let Err(e) = emit_output(&rendered, opts.out_path) {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
            if ref_report.all_passed() && !def_report.all_passed() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        "parity" => {
            let opts = match parse_opts(&args[1..], false) {
                Ok(o) => o,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            };
            let matrix = SacParityRunner::run_real_sac_parity_matrix();
            let rendered = if opts.format == "markdown" {
                matrix.to_markdown()
            } else {
                serde_json::to_string_pretty(&matrix).unwrap_or_default()
            };
            if let Err(e) = emit_output(&rendered, opts.out_path) {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
            ExitCode::SUCCESS
        }
        "wasm" => {
            if args.len() < 2 {
                eprintln!("error: wasm subcommand requires <file.wasm>");
                return ExitCode::from(2);
            }
            let wasm_path = Path::new(&args[1]);
            let opts = match parse_opts(&args[2..], false) {
                Ok(o) => o,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            };
            match inspect_external_wasm_file(wasm_path) {
                Ok(report) => {
                    let rendered = if opts.format == "markdown" {
                        report.to_markdown()
                    } else {
                        serde_json::to_string_pretty(&report).unwrap_or_default()
                    };
                    if let Err(e) = emit_output(&rendered, opts.out_path) {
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
