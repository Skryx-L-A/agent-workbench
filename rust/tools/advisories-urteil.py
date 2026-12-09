#!/usr/bin/env python3
"""Reads the JSON output of `cargo deny --format json check advisories` and sorts the findings for the gate `advisories`.

    python3 -I -B advisories-urteil.py <mode> <file with the output of cargo-deny (stderr)> <exit code of cargo-deny>

The mode is given by the caller (gates.sh): `streng` for the delivery build and the export, `bericht` for the merge. Any other
mode is not understood (exit 2, fail closed).
In the mode `streng` a vulnerability (code `vulnerability`) and an unsound advisory (code `unsound`) block (decision of the
orchestrator, 08.12.2026; alt: only a vulnerability blocked, unsound was a report in every mode). In the mode `bericht` only a
vulnerability blocks; the caller turns that into a yellow report. Every other finding (`unmaintained`, `notice`, `yanked`, and
`unsound` in the mode `bericht`) is a report: cargo-deny 0.21 has no level "warn" for unmaintained and unsound (only a scope), so
deny.toml cannot say "report, but do not block"; this reader makes the difference.

stdout: one line per finding, `advisories: <class> <id> <package> <version>: <title>`, one line per other warning, in the mode
`bericht` one line `advisories: note: ...` when an unsound advisory is listed (it blocks in the mode `streng`), and a last
line `advisories: summary: <n> blocking, <n> report, <n> other warning(s) (mode <mode>)`; the first number counts every blocking
finding of the mode (in the mode `streng` the unsound advisories too; alt: `<n> vulnerability`).
Exit codes: 0 no blocking finding; 3 at least one blocking finding; 2 the mode is unknown, or the output cannot be read as the
result of the check (fail closed: a line that is not JSON, an error that is no advisory finding, an exit code of cargo-deny that
does not fit the findings, a missing file). The caller must treat 2 as red in every mode.
Standard library only; Python 3.9 and later.
"""

import json
import sys

# What blocks, per mode; every code of KNOWN that does not block in the mode is a report.
BLOCKS = {"streng": ("vulnerability", "unsound"), "bericht": ("vulnerability",)}
KNOWN = ("vulnerability", "unmaintained", "unsound", "notice", "yanked")


def fehler(text):
    print("advisories: output of cargo-deny not understood: " + text)
    return 2


def version_of(fields):
    """The version of the package named by the first graph of the diagnostic, or an empty text."""
    for graph in fields.get("graphs") or []:
        krate = graph.get("Krate") if isinstance(graph, dict) else None
        if isinstance(krate, dict) and isinstance(krate.get("version"), str):
            return krate["version"]
        if isinstance(graph, dict) and isinstance(graph.get("version"), str):
            return graph["version"]
    return ""


def main(argv):
    if len(argv) != 4:
        return fehler("usage: advisories-urteil.py <streng|bericht> <file> <exit code of cargo-deny>")
    if argv[1] not in BLOCKS:
        return fehler("unknown mode '%s' (streng or bericht)" % argv[1])
    blocks = BLOCKS[argv[1]]
    try:
        deny_exit = int(argv[3])
    except ValueError:
        return fehler("the exit code '%s' is not a number" % argv[3])
    try:
        with open(argv[2], encoding="utf-8") as datei:
            zeilen = datei.read().splitlines()
    except (OSError, UnicodeDecodeError) as exc:
        return fehler("cannot read %s: %s" % (argv[2], exc))

    sperren = []
    reports = []
    warnings = []
    errors_not_findings = []
    errors = 0
    for nr, zeile in enumerate(zeilen, 1):
        if not zeile.strip():
            continue
        try:
            eintrag = json.loads(zeile)
        except ValueError:
            return fehler("line %d is not JSON" % nr)
        if not isinstance(eintrag, dict) or not isinstance(eintrag.get("type"), str):
            return fehler("line %d has no type" % nr)
        if eintrag["type"] != "diagnostic":
            continue
        fields = eintrag.get("fields")
        if not isinstance(fields, dict):
            return fehler("line %d has no fields" % nr)
        severity = fields.get("severity")
        code = fields.get("code")
        advisory = fields.get("advisory") if isinstance(fields.get("advisory"), dict) else {}
        ident = advisory.get("id") if isinstance(advisory.get("id"), str) else "-"
        paket = advisory.get("package") if isinstance(advisory.get("package"), str) else "-"
        titel = advisory.get("title") if isinstance(advisory.get("title"), str) else str(fields.get("message", ""))
        if severity in ("error", "bug"):
            errors += 1
        zeile_aus = "%s %s %s %s: %s" % (code, ident, paket, version_of(fields) or "-", titel)
        if code in blocks and severity == "error":
            sperren.append(zeile_aus)
        elif code in blocks:
            # A blocking finding that is not an error would be an ignored one (a note): cargo-deny lets it pass on purpose.
            reports.append("ignored " + zeile_aus)
        elif code in KNOWN:
            reports.append(zeile_aus)
        elif severity == "error" or severity == "bug":
            errors_not_findings.append("%s: %s" % (code, fields.get("message", "")))
        elif severity == "warning":
            warnings.append("%s: %s" % (code, fields.get("message", "")))
        # Notes and help lines (ignored advisories, unused ignore entries at note level) carry no verdict.

    if errors_not_findings:
        for text in errors_not_findings[:10]:
            print("advisories: error that is no advisory finding: " + text)
        return fehler("%d error(s) of another kind, the check did not run through" % len(errors_not_findings))
    # cargo-deny exits 1 when any diagnostic is an error, else 0; the two must agree with what was read.
    if deny_exit not in (0, 1):
        return fehler("exit %d is neither 0 nor 1" % deny_exit)
    if deny_exit == 0 and errors:
        return fehler("exit 0 although %d error(s) are in the output" % errors)
    if deny_exit == 1 and not errors:
        return fehler("exit 1 without one error in the output")

    for text in sperren:
        print("advisories: " + text)
    for text in reports:
        print("advisories: " + text)
    for text in warnings:
        print("advisories: warning " + text)
    if argv[1] == "bericht":
        unsound = [t for t in reports if t.startswith("unsound ")]
        if unsound:
            print(
                "advisories: note: %d unsound advisory(ies) listed here block the delivery build and the export (mode streng)"
                % len(unsound)
            )
    print(
        "advisories: summary: %d blocking, %d report, %d other warning(s) (mode %s)"
        % (len(sperren), len(reports), len(warnings), argv[1])
    )
    return 3 if sperren else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
