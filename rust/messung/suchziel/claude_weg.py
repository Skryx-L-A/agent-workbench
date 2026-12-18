#!/usr/bin/env python3
"""Transport der Route für den Läufer (`laeufer.rs`, Option `--befehl`): eine Anfrage des Modellwegs an `claude -p`.

    claude_weg.py --modell <modell>

Liest die Anfrage `{"messages": [{"role": "system", ...}, {"role": "user", ...}]}` von stdin und schreibt die Antwort in der Form
`{"choices": [{"message": {"role": "assistant", "content": <text>}}]}` nach stdout. Der Aufruf ist der magere `claude -p` der
bisherigen Messung: ohne Einstellungen, Hooks, Werkzeuge und MCP, ohne Sitzungsablage, ohne Denken und ohne Prompt-Cache, in
einem leeren Arbeitsordner. Ein Schlüssel der API aus der Umgebung geht nicht an das Kind.

Umgebung: `CLAUDE_WEG_BIN` ersetzt `claude` (etwa durch eine Messhilfe, die Zeit und Kosten mitschreibt). Exit 0 mit Antwort,
sonst 1 ohne Ausgabe; der Läufer wertet das als Fehler der Route und behält die Reihenfolge der Mischung.
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile

SCHLUESSEL = ("ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN")


def teile(anfrage):
    """System- und Nutzertext der Anfrage; ein Fehler bei jeder anderen Form."""
    nachrichten = anfrage["messages"]
    system = [n["content"] for n in nachrichten if n.get("role") == "system"]
    nutzer = [n["content"] for n in nachrichten if n.get("role") == "user"]
    if len(system) != 1 or len(nutzer) != 1 or len(nachrichten) != 2:
        raise ValueError("Anfrage hat nicht genau eine System- und eine Nutzernachricht")
    if not all(isinstance(t, str) for t in system + nutzer):
        raise ValueError("Inhalt ist kein Text")
    return system[0], nutzer[0]


def antwort(text):
    return {"choices": [{"message": {"role": "assistant", "content": text}}]}


def main(argv=None):
    p = argparse.ArgumentParser()
    p.add_argument("--modell", required=True)
    a = p.parse_args(argv)
    try:
        system, nutzer = teile(json.load(sys.stdin))
    except (ValueError, KeyError, TypeError):
        return 1
    exe = os.environ.get("CLAUDE_WEG_BIN", "").strip() or shutil.which("claude")
    if not exe:
        return 1
    env = {k: v for k, v in os.environ.items() if k not in SCHLUESSEL}
    env["MAX_THINKING_TOKENS"] = "0"
    env["DISABLE_PROMPT_CACHING"] = "1"
    cmd = [exe, "-p", "--model", a.modell, "--setting-sources", "", "--settings", '{"disableAllHooks":true}',
           "--tools", "", "--strict-mcp-config", "--no-session-persistence", "--system-prompt", system,
           "--output-format", "json"]
    with tempfile.TemporaryDirectory(prefix="claude-weg-") as leer:
        proc = subprocess.run(cmd, input=nutzer, capture_output=True, text=True, env=env, cwd=leer, check=False)
    try:
        data = json.loads(proc.stdout)
    except ValueError:
        return 1
    if proc.returncode != 0 or not isinstance(data, dict) or data.get("is_error"):
        return 1
    sys.stdout.write(json.dumps(antwort(str(data.get("result") or ""))))
    return 0


if __name__ == "__main__":
    sys.exit(main())
