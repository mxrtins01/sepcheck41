"""Check the outputs of the flagship CLI without importing its implementation."""

import hashlib
import json
import sys
from pathlib import Path

BEHAVIOR = (
    "TRANSFER-01 TRANSFER-ZERO-02 TRANSFER-SELF-03 APPROVE-04 "
    "APPROVE-OVERWRITE-05 APPROVE-PAST-LEDGER-06 APPROVE-NEGATIVE-07 "
    "TRANSFER-FROM-08 ALLOWANCE-BOUNDARY-09 INSUFFICIENT-ALLOWANCE-10 "
    "BURN-11 BURN-FROM-12 NEGATIVE-AMOUNT-13 INSUFFICIENT-BALANCE-14 "
    "METADATA-15 MUXED-TRANSFER-16"
).split()
AUTH = (
    "AUTH-TRANSFER-01 AUTH-APPROVE-02 AUTH-TRANSFER-FROM-03 "
    "AUTH-BURN-04 AUTH-BURN-FROM-05"
).split()
PARITY = {
    "standard_transfer": "MATCH",
    "deauthorized_trustline_transfer": "EXPECTED_DIVERGENCE",
    "issuer_clawback": "EXPECTED_DIVERGENCE",
    "allowance_expiry_enforcement": "MATCH",
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def read(directory, name):
    return json.loads((directory / name).read_text(encoding="utf8"))


def check_control(report, requirements):
    checks = report["checks"]
    require(report["verdict"] == "BEHAVIOR_PASS", "control did not pass")
    require(sorted(c["requirement_id"] for c in checks)
            == sorted("SEP41-" + r for r in requirements), "incomplete control checks")
    require(all(c["status"] == "PASS" and c["passed"] is True for c in checks),
            "nonpassing control check")


def check_parity(control, defective):
    require(control["custom_target"] == "ReferenceSep41Token", "wrong parity control")
    require(defective["custom_target"] == "DefectiveSep41Token", "wrong parity mutant")
    for report, expected in (
        (control, PARITY),
        (defective, PARITY | {"allowance_expiry_enforcement": "UNEXPECTED_DIVERGENCE"}),
    ):
        entries = report["entries"]
        actual = {entry["scenario"]: entry["status"] for entry in entries}
        require(len(entries) == len(expected) and actual == expected, "wrong parity outcomes")
    control_expiry = next(e for e in control["entries"]
                          if e["scenario"] == "allowance_expiry_enforcement")
    require(control_expiry["sac_outcome"] == control_expiry["custom_outcome"] == "SUCCEEDED",
            "both expiry controls must pass")
    expiry = next(e for e in defective["entries"]
                  if e["scenario"] == "allowance_expiry_enforcement")
    require(expiry["sac_outcome"] == "SUCCEEDED", "SAC did not enforce expiry")
    evidence = expiry["custom_outcome"]["EXPIRED_ALLOWANCE_SPENT"]
    require(evidence["spend_ledger"] == evidence["expiration_ledger"] + 1
            and evidence["reported_allowance"] == 90 and evidence["amount"] == 10
            and evidence["sender_before"] - evidence["sender_after"] == 10
            and evidence["recipient_after"] - evidence["recipient_before"] == 10,
            "missing evidence of a successful expired spend")


def verify(reports, wasm):
    report = read(reports, "verify-report.json")
    require(report["overall_passed"] is True
            and all(v is True for v in report["summary"].values()), "flagship did not pass")
    require(set(report["controls"]) == {"sac_v2", "reference_vec_events", "reference_map_events"},
            "missing behavioral controls")
    for control in report["controls"].values():
        check_control(control, BEHAVIOR)
    for name in ("sac_v2", "reference"):
        check_control(report["authorization"][name], AUTH)
    mutants = report["isolated_defects"]
    expected = {
        "DefectiveSep41Token": ["ALLOWANCE-BOUNDARY-09"],
        "MissingEventsToken": ("TRANSFER-01 TRANSFER-ZERO-02 TRANSFER-SELF-03 APPROVE-04 "
                               "TRANSFER-FROM-08 BURN-11 BURN-FROM-12 MUXED-TRANSFER-16").split(),
        "WrongEventPayloadToken": ("TRANSFER-01 TRANSFER-ZERO-02 TRANSFER-SELF-03 "
                                   "TRANSFER-FROM-08 MUXED-TRANSFER-16").split(),
        "NegativeAmountToken": ["NEGATIVE-AMOUNT-13"],
        "WrongBalanceMutationToken": ["TRANSFER-01", "TRANSFER-SELF-03", "MUXED-TRANSFER-16"],
        "WrongAllowanceMutationToken": ["TRANSFER-FROM-08", "ALLOWANCE-BOUNDARY-09"],
        "AcceptsPastApproveToken": ["APPROVE-PAST-LEDGER-06"],
    }
    require(len(mutants) == len(expected), "wrong mutant count")
    for mutant in mutants:
        requirements = ["SEP41-" + r for r in expected.pop(mutant["target_name"])]
        require(mutant["defect_caught"] is True and mutant["verdict"] == "BEHAVIOR_FAIL"
                and sorted(mutant["actual_failed_requirements"]) == sorted(requirements)
                and sorted(c["requirement_id"] for c in mutant["diagnostics"]
                           if c["status"] == "FAIL" and c["passed"] is False)
                == sorted(requirements), "wrong behavioral mutant evidence")
    auth_mutant = report["authorization"]["missing_auth_mutant"]
    require(auth_mutant["verdict"] == "BEHAVIOR_FAIL"
            and sorted(c["requirement_id"] for c in auth_mutant["checks"]
                       if c["status"] == "FAIL" and c["passed"] is False)
            == sorted("SEP41-" + r for r in AUTH), "wrong authorization mutant evidence")
    inspection = report["external_wasm"]
    require(inspection["verdict"] == "INTERFACE_VALID"
            and inspection["wasm_sha256"] == hashlib.sha256(wasm.read_bytes()).hexdigest()
            and [p["probe"] for p in inspection["live_read_probes"] if p["passed"] is True]
            == ["decimals", "name", "symbol", "balance", "allowance"],
            "WASM inspection did not verify the freshly built input")
    sarif = read(reports, "compare.sarif.json")
    require(sarif["version"] == "2.1.0" and len(sarif["runs"]) == 1, "unexpected SARIF layout")
    results = sarif["runs"][0]["results"]
    require([(r["ruleId"], r["level"]) for r in results]
            == [("SEP41-ALLOWANCE-BOUNDARY-09", "error")], "wrong SARIF failure")
    control = read(reports, "parity-control.json")
    defective = read(reports, "parity-defective.json")
    check_parity(control, defective)
    require(report["parity"] == {"reference_vs_sac": control, "defective_vs_sac": defective},
            "standalone parity evidence differs from flagship")


if __name__ == "__main__":
    try:
        verify(*map(Path, sys.argv[1:]))
    except (OSError, ValueError, TypeError, KeyError) as error:
        sys.exit(f"Invalid flagship evidence: {error}")
    print("Verified report content and the expired-allowance spend.")
