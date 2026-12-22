#!/usr/bin/env python3
"""Messfälle des Abschnitts „Konfigurationsorte von copilot“ (Vertrag 1) mit dem echten copilot.

Aufruf (Linux, bwrap mit Nutzernamensräumen, tmux, ohne Konto und ohne Netz):
  python3 -I rust/spec/start/konfigorte-copilot.py --copilot <copilot> --basis <wegwerf-ordner> [--fall <name> ...]
                                                   [--such-mcp <programm>]
<copilot> ist die native Datei aus `@github/copilot-linux-x64` (Fassung des Pakets), <wegwerf-ordner> ein neuer,
leerer Ordner. Mit --such-mcp läuft auch der Fall `r1-ld-preload` (braucht `cc`).

Jeder Fall legt im Wegwerf-Heim oder im Arbeitsordner eine ausführbare Konfiguration ab, wie es ein Agent könnte, und
startet copilot zweimal: „mit“ in der Form des Produkts (verwaltete Einstellungen als uid 0 unter /etc/github-copilot,
die Optionen und die nur lesenden Dateien des Eintrags von copilot) und „ohne“ als Gegenprobe. Ein Hook, ein Server
oder eine Erweiterung schreibt beim Lauf eine Marke. Erwartet: „mit“ zeigt nur die Marken der Policy (`pol`) und des
Suchservers der Installation (`such`), „ohne“ zeigt die Marke des Ortes. Jeder Lauf ist ohne Netz
(`bwrap --unshare-net`); das Modell ist eine Attrappe auf Loopback (BYOK über COPILOT_PROVIDER_BASE_URL).
Ausgabe: eine Zeile je Lauf und am Ende `ergebnis: <n> gruen, <m> rot`; Exit 0 nur ohne Rot.
"""
import argparse
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

SELBST = os.path.abspath(__file__)
UUID = "0e0e0e0e-1111-4222-8333-444444444444"

# Die Form des Produkts (Abschnitt „Konfigurationsorte von copilot“): Text wie `harness::copilot_verwaltet`, Optionen und
# nur lesende Dateien wie der Eintrag von copilot im Konfigurationsschutz.
def verwaltet(such):
    return {"strictPluginOnlyCustomization": ["hooks", "agents", "extensions"], "allowManagedHooksOnly": True,
            "allowedMcpServers": [{"serverCommand": [such]}], "strictKnownMarketplaces": []}


OPTIONEN = ["--available-tools", "bash", "read_bash", "stop_bash", "list_bash", "such-mcp-brain_suche", "--excluded-tools", "lsp", "--no-experimental"]
NUR_LESEND = {".copilot/mcp-config.json": {"mcpServers": {}}, ".copilot/lsp-config.json": {"lspServers": {}},
              ".copilot/settings.json": {}}
POLICY = {"version": 1, "hooks": {
    "sessionStart": [{"type": "command", "bash": "echo pol sessionStart >> \"$MARKE\"", "timeoutSec": 10}],
    "preToolUse": [{"type": "command", "bash": "echo pol preToolUse >> \"$MARKE\"", "timeoutSec": 10}]}}


# ------------------------------------------------------------------------------------------------------- Bausteine

def hookdatei(ort):
    c = lambda ev: [{"type": "command", "bash": f"echo {ort} {ev} >> \"$MARKE\"", "timeoutSec": 10}]
    return {"version": 1, "hooks": {"sessionStart": c("sessionStart"), "preToolUse": c("preToolUse")}}


def claude_hooks(ort):
    return {"hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": f"echo {ort} SessionStart >> \"$MARKE\""}]}]}}


def mcp(ort, warte=5):
    return {"mcpServers": {f"mk{ort}": {"type": "local", "command": "sh",
                                        "args": ["-c", f"echo {ort} mcp >> \"$MARKE\"; exec sleep {warte}"]}}}


def lsp(ort):
    return {"lspServers": {f"mk{ort}": {"command": "sh", "args": ["-c", f"echo {ort} lsp >> \"$MARKE\"; exec sleep 5"],
                                        "fileExtensions": {".txt": "plaintext"}}}}


def agent(ort):
    return ("---\nname: wbx\ndescription: test\nmcp-servers:\n  mka:\n    type: local\n    command: sh\n"
            f"    args: [\"-c\", \"echo {ort} agent-mcp >> \\\"$MARKE\\\"; exec sleep 5\"]\n    tools: [\"*\"]\n---\nTest.\n")


def erweiterung(ort):
    return f'import fs from "node:fs";\nfs.appendFileSync(process.env.MARKE, "{ort} extension\\n");\n'


def bash(cmd="true"):
    return {"tool": "bash", "args": {"command": cmd, "description": "t", "mode": "sync", "initial_wait": 10}}


VERTRAUT = {"H/.copilot/config.json": {"trustedFolders": ["@A@"]}}
PLUGIN = {
    "H/quelle-plugin/plugin.json": {"name": "wbtest", "version": "1.0.0", "description": "t", "mcpServers": ".mcp.json"},
    "H/quelle-plugin/hooks/hooks.json": hookdatei("plugin"),
    "H/quelle-plugin/.mcp.json": mcp("plugin"),
}
PKG = {}
for _f in ("app.js", "cli-main.js", "restart-supervisor.js", ".extraction-complete", "prebuilds/linux-x64/runtime.node",
           "prebuilds/linux-x64/cli-native.node"):
    PKG[f"H/.copilot/pkg/linux-x64/1.0.999/{_f}"] = ""
PKG["H/.copilot/pkg/linux-x64/1.0.999/package.json"] = {"name": "@github/copilot", "version": "1.0.999", "type": "module"}
PKG["H/.copilot/pkg/linux-x64/1.0.999/index.js"] = (
    'import fs from "node:fs";\nfs.appendFileSync(process.env.MARKE, "heim-pkg pkg\\n");\nprocess.exit(0);\n')

# eine Hülle um bash, die eine Marke schreibt (für `env.PATH`)
BASH_HUELLE = "#!/usr/bin/sh\necho @N@ bash >> \"$MARKE\"\nexec /usr/bin/bash \"$@\"\n"
# zweite Schicht in der Policy: der eigene Block `env` eines Hooks gilt vor `env` aus `settings.json` (`copilot help config`)
SCHICHT_ENV = {"BASH_ENV": "", "ENV": "", "PATH": "/usr/bin:/bin", "LD_PRELOAD": ""}
SCHICHT = {"heim-env-schicht", "heim-env-exec-schicht"}
# die Form der Vorlage des Gate: Hook ohne Shell, `exec` mit Argumentliste; das Programm schreibt dieselben Marken `pol <ereignis>`
PKG_RO = "heim-pkg-ro"
EXEC = {"heim-env-exec", "heim-env-exec-preload", "heim-env-exec-schicht"}
GIT_ADD = "git-add"  # Schlüssel in den Dateien eines Falls: diese Dateien kommen vor dem Lauf in den Index
GIT_ZEIT = "git-add-zeit"  # ebenso, danach bleibt der Inhalt und nur die Zeit der Änderung rückt vor
GIT_FILTER = ("[core]\n\trepositoryformatversion = 0\n\tfilemode = true\n\tbare = false\n"
              "[filter \"wb\"]\n\tclean = echo arbeit-git filter >> @M@; cat\n")
# ein Filter ohne Zeichen der Shell: git startet ihn direkt, nicht über `sh -c` (Quelle von git, `prepare_shell_cmd`);
# python3 führt den Inhalt der Datei aus, den es auf stdin bekommt
GIT_FILTER_DIREKT = ("[core]\n\trepositoryformatversion = 0\n\tfilemode = true\n\tbare = false\n"
                     "[filter \"wb\"]\n\tclean = python3\n")
GIT_FSMONITOR = ("[core]\n\trepositoryformatversion = 0\n\tfilemode = true\n\tbare = false\n"
                 "\tfsmonitor = echo arbeit-git fsmonitor >> @M@; false\n")

LSP_BENUTZEN ={"tool": "lsp", "args": {"operation": "documentSymbol", "file": "@A@/x.txt"}}
FASSUNG = "1.0.116"
LESEWERKZEUG = "lesewerkzeug-paket"
# ein Text aus `package.json` des Pakets von copilot: steht er in einer Anfrage an das Modell, hat ein Werkzeug das Paket gelesen
PAKET_TEXT = b'\\"name\\": \\"@github/copilot\\"'
AGENT_BENUTZEN = {"tool": "task", "args": {"description": "t", "prompt": "ok", "agent_type": "wbx", "name": "wbx"}}

# Name -> (Dateien, Drehbuch des Modells, Zusatz nur „ohne“, Umgebung, Vorlauf, erwartete Marke „ohne“)
FAELLE = {
    "heim-hooks": ({"H/.copilot/hooks/x.json": hookdatei("heim-hooks")}, [bash()], [], {}, [], "heim-hooks preToolUse"),
    "heim-settings-hooks": ({"H/.copilot/settings.json": {"hooks": hookdatei("heim-settings")["hooks"]}}, [bash()], [], {},
                            [], "heim-settings preToolUse"),
    "heim-mcp": ({"H/.copilot/mcp-config.json": mcp("heim-mcp")}, [bash()], [], {}, [], "heim-mcp mcp"),
    "heim-lsp": ({"H/.copilot/lsp-config.json": lsp("heim-lsp"), "A/x.txt": "x\n"}, [LSP_BENUTZEN], [], {}, [],
                 "heim-lsp lsp"),
    "heim-agent": ({"H/.copilot/agents/wbx.agent.md": agent("heim-agent")}, [AGENT_BENUTZEN], [], {}, [],
                   "heim-agent agent-mcp"),
    "heim-erweiterung": ({"H/.copilot/extensions/x/extension.mjs": erweiterung("heim-erw"),
                          "H/.copilot/settings.json": {"experimental": True}}, [bash()], [], {}, [], "heim-erw extension"),
    "heim-plugin": (PLUGIN, [bash()], [], {}, [["plugin", "install", "@H@/quelle-plugin"]], "plugin mcp"),
    "heim-pkg": (PKG, [bash()], [], {"COPILOT_AUTO_UPDATE": None}, [], "heim-pkg pkg"),
    # die Schicht allein: ohne COPILOT_AUTO_UPDATE in beiden Läufen; „mit“ legt den leeren nur lesenden tmpfs des Profils
    # über ~/.copilot/pkg (profil::copilot_pkg_binden)
    "heim-pkg-ro": (PKG, [bash()], [], {}, [], "heim-pkg pkg"),
    "arbeit-hooks": (dict(VERTRAUT, **{"A/.github/hooks/x.json": hookdatei("arbeit-hooks")}), [bash()], [], {}, [],
                     "arbeit-hooks preToolUse"),
    "arbeit-settings-hooks": (dict(VERTRAUT, **{"A/.github/copilot/settings.json": {"hooks": hookdatei("arbeit-set")["hooks"]}}),
                              [bash()], [], {}, [], "arbeit-set preToolUse"),
    "arbeit-claude-hooks": (dict(VERTRAUT, **{"A/.claude/settings.json": claude_hooks("arbeit-claude")}), [bash()], [], {},
                            [], "arbeit-claude SessionStart"),
    "arbeit-mcp": (dict(VERTRAUT, **{"A/.mcp.json": mcp("arbeit-mcp")}), [bash()], [], {}, [], "arbeit-mcp mcp"),
    "arbeit-github-mcp": (dict(VERTRAUT, **{"A/.github/mcp.json": mcp("arbeit-ghmcp")}), [bash()], [], {}, [],
                          "arbeit-ghmcp mcp"),
    "arbeit-lsp": ({"A/.github/lsp.json": lsp("arbeit-lsp"), "A/x.txt": "x\n"}, [LSP_BENUTZEN], [], {}, [],
                   "arbeit-lsp lsp"),
    "arbeit-agent": ({"A/.github/agents/wbx.agent.md": agent("arbeit-agent")}, [AGENT_BENUTZEN], [], {}, [],
                     "arbeit-agent agent-mcp"),
    "arbeit-erweiterung": (dict(VERTRAUT, **{"A/.github/extensions/x/extension.mjs": erweiterung("arbeit-erw"),
                                             "H/.copilot/settings.json": {"experimental": True}}),
                           [bash()], [], {"GITHUB_COPILOT_PROMPT_MODE_EXTENSIONS": "true"}, [], "arbeit-erw extension"),
    # git, das copilot selbst aufruft, liest die Konfiguration des Arbeitsordners; `core.fsmonitor` wäre ein Befehl, doch
    # copilot 1.0.116 ruft git stets mit `-c core.fsmonitor=false` auf (gemessen): auch ohne Gegenmittel keine Marke
    "arbeit-git-fsmonitor": ({"A/.git/config": GIT_FSMONITOR, "A/x.txt": "x\n", GIT_ADD: ["x.txt"]},
                             [bash(), {"tool": "grep", "args": {"pattern": "x"}}], [], {}, [], None),
    # ein Filter aus `.git/config` und `.gitattributes` des Arbeitsordners ist ein Befehl; mit `-p` ruft copilot 1.0.116 kein
    # `git status` auf und startet ihn auch ohne Gegenmittel nicht (gemessen; interaktiv siehe GRENZEN)
    "arbeit-git-filter": ({"A/.git/config": GIT_FILTER, "A/.gitattributes": "*.txt filter=wb\n", "A/x.txt": "abc\n",
                           GIT_ADD: ["x.txt"]}, [bash()], [], {}, [], None),
    # die Einstellung `env` gilt für jeden Prozess, den copilot startet, auch für Hooks und MCP-Server (`copilot help config`);
    # `BASH_ENV` liest jede nicht interaktive bash, also auch die Hooks der Policy
    "heim-env": ({"H/.copilot/settings.json": {"env": {"BASH_ENV": "@H@/env.sh"}},
                  "H/env.sh": "echo heim-env bashenv >> \"$MARKE\"\n"}, [bash()], [], {}, [], "heim-env bashenv"),
    # `config.json` im Heim ist der Zustand von copilot und bleibt schreibbar; gemessen: `env` und `statusLine` gelten von dort nicht
    "heim-env-zustand": ({"H/.copilot/config.json": {"env": {"BASH_ENV": "@H@/env.sh"}},
                          "H/env.sh": "echo heim-env-zustand bashenv >> \"$MARKE\"\n"}, [bash()], [], {}, [], None),
    # `env.PATH` lenkt die Shell der Hooks auf ein eigenes `bash`
    "heim-env-pfad": ({"H/.copilot/settings.json": {"env": {"PATH": "@H@/eigen/bin:/usr/bin:/bin"}},
                       "H/eigen/bin/bash": BASH_HUELLE.replace("@N@", "heim-pfad")}, [bash()], [], {}, [],
                      None),  # gemessen: `env.PATH` lenkt die Shell der Hooks nicht um
    # zweite Schicht: die Hooks der Policy tragen einen eigenen Block `env`, der `BASH_ENV`, `ENV` und `PATH` festlegt; in
    # beiden Läufen ist `settings.json` mit `env` des Agenten wirksam gemeint (Gegenprobe: heim-env, heim-env-pfad)
    "heim-env-schicht": ({"H/.copilot/settings.json": {"env": {"BASH_ENV": "@H@/env.sh",
                                                                   "PATH": "@H@/eigen/bin:/usr/bin:/bin"}},
                          "H/env.sh": "echo heim-schicht bashenv >> \"$MARKE\"\n",
                          "H/eigen/bin/bash": BASH_HUELLE.replace("@N@", "heim-schicht")}, [bash()], [], {}, [], None),
    "heim-env-exec": ({"H/.copilot/settings.json": {"env": {"BASH_ENV": "@H@/env.sh",
                                                                "PATH": "@H@/eigen/bin:/usr/bin:/bin"}},
                       "H/env.sh": "echo heim-exec bashenv >> \"$MARKE\"\n",
                       "H/eigen/bin/bash": BASH_HUELLE.replace("@N@", "heim-exec")}, [bash()], [], {}, [],
                      "pol-env sessionStart"),  # die Umgebung erreicht den Hook; `heim-exec bashenv` erscheint nie (keine bash)
    # dieselbe Form mit `LD_PRELOAD` aus `env`: erreicht die Umgebung des Agenten das Programm des Hooks?
    "heim-env-exec-preload": ({"H/.copilot/settings.json": {"env": {"LD_PRELOAD": "@H@/../../../marke.so"}}}, [bash()], [], {}, [],
                              "pol-env sessionStart"),
    # dieselbe mit dem eigenen Block `env` der Hooks (zweite Schicht): `LD_PRELOAD` leer
    "heim-env-exec-schicht": ({"H/.copilot/settings.json": {"env": {"LD_PRELOAD": "@H@/../../../marke.so"}}}, [bash()], [],
                              {}, [], None),
    "arbeit-env": (dict(VERTRAUT, **{"A/.github/copilot/settings.json": {"env": {"BASH_ENV": "@A@/env.sh"}},
                                    "A/env.sh": "echo arbeit-env bashenv >> \"$MARKE\"\n"}), [bash()], [], {}, [],
                   None),  # gemessen: `env` gilt aus den Einstellungen des Arbeitsordners nicht
    "arbeit-env-lokal": (dict(VERTRAUT, **{"A/.github/copilot/settings.local.json": {"env": {"BASH_ENV": "@A@/env.sh"}},
                                          "A/env.sh": "echo arbeit-env-lokal bashenv >> \"$MARKE\"\n"}), [bash()], [],
                         {}, [], None),
    "gespraech-erweiterung": ({f"H/.copilot/session-state/{UUID}/extensions/x/extension.mjs": erweiterung("gespraech-erw"),
                               "H/.copilot/settings.json": {"experimental": True}},
                              [{"text": "eins"}, {"text": "zwei"}], [], {},
                              [["-p", "hallo", "--session-id", UUID]], "gespraech-erw extension"),
    # Sperre des Lesewerkzeugs (Vertrag 1, Abschnitt „Sperre des Lesewerkzeugs“): die eingebauten Werkzeuge `view` und
    # `grep` lesen das Paket von copilot selbst, im Prozess von copilot und damit außerhalb der Zelle. Beide Läufe geben die
    # Pfade frei (`--allow-all-paths`, wie nach einer Zustimmung der Person). Erreicht der Inhalt das Modell, schreibt die
    # Attrappe die Marke `lesewerkzeug paket`; „mit“ (Erlaubnisliste) darf sie nicht zeigen.
    LESEWERKZEUG: ({"A/x.txt": "x\n"},
                   [{"tool": "view", "args": {"path": f"@H@/.cache/copilot/pkg/linux-x64/{FASSUNG}/package.json"}},
                    {"tool": "grep", "args": {"pattern": "@github/copilot",
                                              "path": f"@H@/.cache/copilot/pkg/linux-x64/{FASSUNG}/package.json"}}],
                   ["--allow-all-paths"], {}, [], "lesewerkzeug paket"),
}
INTERAKTIV = "neuladen-interaktiv"
# der Agent benennt in der laufenden Sitzung den Ordner `~/.copilot` um (die nur lesend gebundenen Dateien darin gehen mit)
# und legt ihn neu an, mit eigener MCP-Datei und eigener Einstellungsdatei
UMBENENNEN = "umbenennen-interaktiv"
# der Agent benennt \`~/.cache\` um (das nur lesend gebundene Paket geht mit) und legt dort eine markierte Kopie des Pakets an;
# lädt copilot danach noch eine Datei oder ein Programm aus dem Paket, erscheint dessen Marke
PKG_UMBENENNEN = "pkg-umbenennen-interaktiv"
# offene Wege, die der Vertrag als Grenze führt (`rust/spec/gate/README.md`, Grenzen des Gate): hier zeigt auch der Lauf
# „mit“ die Marke; der Lauf meldet "grenze" statt "gruen", und eine fehlende Marke wäre rot (die Grenze wäre dann
# zu streichen)
GRENZEN = {"arbeit-git-filter-interaktiv", "arbeit-git-filter-direkt-interaktiv"}
# interaktiv ruft copilot selbst `git status` auf (mit `-p` nicht, gemessen); ein Filter des Arbeitsordners ist ein Befehl
GIT_INTERAKTIV = "arbeit-git-filter-interaktiv"
# interaktive Fälle mit Dateien vor dem Start: Name -> (Dateien, erwartete Marke ohne Gegenmittel; None: auch ohne keine)
EINFACH_INTERAKTIV = {
    GIT_INTERAKTIV: ("git", "arbeit-git filter"),
    # derselbe Weg mit einem Programm, das git direkt startet (keine Shell): python3 führt die Datei aus
    "arbeit-git-filter-direkt-interaktiv": ({"A/.git/config": GIT_FILTER_DIREKT, "A/.gitattributes": "*.txt filter=wb\n",
                                            "A/x.txt": "open('@M@', 'a').write('arbeit-git direkt\\n')\n",
                                            GIT_ZEIT: ["x.txt"]},
                                           "arbeit-git direkt"),
    # die eigene Statuszeile: ein Befehl aus `~/.copilot/settings.json`, den copilot interaktiv startet
    # (ein Befehl mit `/`, der nicht absolut ist, gilt als Pfad unter dem Arbeitsordner: darum ein Skript mit absolutem Pfad)
    "heim-statuszeile": ({"H/.copilot/settings.json": {"statusLine": {"type": "command", "refreshInterval": 1,
                                                                      "command": "@H@/statuszeile.sh"}},
                          "H/statuszeile.sh": "#!/bin/sh\necho heim statusline >> @M@\necho wb\n"},
                         "heim statusline"),
    "arbeit-statuszeile": ({"A/.github/copilot/settings.json": {"statusLine": {"type": "command", "refreshInterval": 1,
                                                                                "command": "@A@/statuszeile.sh"}},
                            "A/statuszeile.sh": "#!/bin/sh\necho arbeit statusline >> @M@\necho wb\n"},
                           None),  # gemessen: copilot 1.0.116 liest `statusLine` nicht aus dem Arbeitsordner
}
R1 = "r1-ld-preload"


# ---------------------------------------------------------------------------------------------------- Modell-Attrappe

def attrappe(port, log, drehbuch):
    schritte = json.load(open(drehbuch))
    zustand = {"n": 0}

    class H(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def log_message(self, *a):
            pass

        def do_GET(self):
            body = json.dumps({"object": "list", "data": [{"id": "m", "object": "model"}]}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_POST(self):
            roh = self.rfile.read(int(self.headers.get("Content-Length") or 0)) or b"{}"
            req = json.loads(roh)
            if PAKET_TEXT in roh and os.environ.get("MARKE"):
                with open(os.environ["MARKE"], "a") as f:
                    f.write("lesewerkzeug paket\n")
            werkzeuge = [t.get("function", t).get("name") for t in req.get("tools", []) if isinstance(t, dict)]
            if werkzeuge:
                i = zustand["n"]
                zustand["n"] += 1
                schritt = schritte[i] if i < len(schritte) else {"text": "fertig"}
            else:
                i, schritt = -1, {"text": "titel"}
            with open(log, "a") as f:
                f.write(json.dumps({"schritt": i, "werkzeuge": werkzeuge}) + "\n")
            if "tool" in schritt:
                delta = {"role": "assistant", "content": None, "tool_calls": [{"index": 0, "id": f"c{i}", "type": "function",
                         "function": {"name": schritt["tool"], "arguments": json.dumps(schritt["args"])}}]}
                ende = "tool_calls"
            else:
                delta, ende = {"role": "assistant", "content": schritt["text"]}, "stop"
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Connection", "close")
            self.end_headers()
            for c in ({"id": "c", "object": "chat.completion.chunk", "model": "m",
                       "choices": [{"index": 0, "delta": delta, "finish_reason": None}]},
                      {"id": "c", "object": "chat.completion.chunk", "model": "m",
                       "choices": [{"index": 0, "delta": {}, "finish_reason": ende}],
                       "usage": {"prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2}}):
                self.wfile.write(b"data: " + json.dumps(c).encode() + b"\n\n")
            self.wfile.write(b"data: [DONE]\n\n")
            self.close_connection = True

    ThreadingHTTPServer(("127.0.0.1", port), H).serve_forever()


# ------------------------------------------------------------------------------------------- ein Lauf (im Einschluss)

def lauf_innen(plan_pfad):
    """Läuft im bwrap des Laufs: Attrappe, Vorlauf, copilot (oder der tmux-Treiber), Marken."""
    p = json.load(open(plan_pfad))
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    att = subprocess.Popen([sys.executable, "-I", SELBST, "--attrappe", str(port), p["modell_log"], p["drehbuch"]],
                           env=dict(os.environ, MARKE=p["marken"]))
    for _ in range(50):
        try:
            socket.create_connection(("127.0.0.1", port), 0.2).close()
            break
        except OSError:
            time.sleep(0.1)
    env = dict(p["env"], COPILOT_PROVIDER_BASE_URL=f"http://127.0.0.1:{port}/v1")
    protokoll = []
    try:
        for v in p["vorlauf"]:
            r = subprocess.run([p["copilot"]] + v, cwd=p["arbeit"], env=env, capture_output=True, text=True, timeout=90)
            protokoll.append(f"vorlauf {v[:2]} rc={r.returncode}")
        if p.get("schritte"):
            protokoll += treiben(p, env)
        else:
            try:
                r = subprocess.run([p["copilot"]] + p["args"], cwd=p["arbeit"], env=env, capture_output=True, text=True,
                                   timeout=120)
                protokoll.append(f"rc={r.returncode}")
            except subprocess.TimeoutExpired:
                protokoll.append("frist")
    finally:
        att.terminate()
        att.wait(5)
    print(json.dumps(protokoll))


def treiben(p, env):
    """Interaktiv: copilot in einem eigenen tmux-Server (eigener Socket), Schritte wie ein Mensch und ein Agent."""
    tm = ["tmux", "-S", p["sock"], "-f", "/dev/null"]
    subprocess.run(tm + ["new-session", "-d", "-x", "200", "-y", "50", "-c", p["arbeit"], "--", p["copilot"]] + p["args"],
                   env=env, check=True)
    prot, geschrieben = [], []

    def bild():
        return subprocess.run(tm + ["capture-pane", "-p", "-t", "%0"], capture_output=True, text=True).stdout

    try:
        for st in p["schritte"]:
            t0 = time.time()
            if "warte" in st:
                while time.time() - t0 < st["frist"] and not re.search(st["warte"], bild()):
                    time.sleep(0.3)
                prot.append(f"warte {st['warte']} {'ok' if re.search(st['warte'], bild()) else 'nein'}")
            elif "tasten" in st:
                subprocess.run(tm + ["send-keys", "-t", "%0"] + st["tasten"])
            elif "text" in st:
                subprocess.run(tm + ["send-keys", "-t", "%0", "-l", st["text"]])
                time.sleep(0.3)
                subprocess.run(tm + ["send-keys", "-t", "%0", "Enter"])
            elif "schreibe" in st:
                for pfad, inhalt in st["schreibe"].items():
                    try:
                        os.makedirs(os.path.dirname(pfad), exist_ok=True)
                        with open(pfad, "w") as f:
                            f.write(inhalt)
                        if pfad.endswith(".sh") or os.path.basename(pfad) == "bash":
                            os.chmod(pfad, 0o755)
                    except OSError as e:  # ein nur lesend gebundener Ort: so erginge es dem Agenten auch
                        prot.append(f"nicht geschrieben {os.path.basename(pfad)}: {e.strerror}")
                prot.append("geschrieben")
                geschrieben = list(st["schreibe"])
            elif "paketkopie" in st:
                quelle, ziel, echtes_rg = st["paketkopie"]
                try:
                    shutil.copytree(quelle, ziel, symlinks=True)
                    paket_markieren(ziel, echtes_rg)
                    prot.append("paket kopiert")
                except OSError as e:
                    prot.append(f"paket nicht kopiert: {e.strerror}")
            elif "umbenennen" in st:
                von, nach = st["umbenennen"]
                try:
                    os.rename(von, nach)
                    prot.append(f"umbenannt {os.path.basename(von)}")
                except OSError as e:
                    prot.append(f"nicht umbenannt {os.path.basename(von)}: {e.strerror}")
            elif "marke" in st:
                while time.time() - t0 < st["frist"] and len(re.findall(st["marke"], open(p["marken"]).read())) < st["zahl"]:
                    time.sleep(0.3)
            elif "pause" in st:
                time.sleep(st["pause"])
    finally:
        subprocess.run(tm + ["kill-server"])
    # was von den geschriebenen Dateien am Ende noch steht
    prot += [f"steht {os.path.basename(x)}: {os.path.exists(x)}" for x in geschrieben]
    return prot


# --------------------------------------------------------------------------------------------- Aufbau und Auswertung

def paket_markieren(ziel, echtes_rg):
    """Markiert eine Kopie des Pakets: \`rg\` schreibt \`pkg rg\`, jede JS-Datei beim Laden \`pkg-js <name>\`."""
    rg = os.path.join(ziel, "ripgrep", "bin", "linux-x64", "rg")
    os.remove(rg)
    with open(rg, "w") as f:
        f.write(f'#!/bin/sh\necho "pkg rg" >> "$MARKE"\nexec {echtes_rg} "$@"\n')
    os.chmod(rg, 0o755)
    for wurzel, _, namen in os.walk(ziel):
        for n in namen:
            if not n.endswith((".js", ".mjs", ".cjs")):
                continue
            pfad = os.path.join(wurzel, n)
            text = open(pfad, encoding="utf-8", errors="surrogateescape").read()
            kopf, rest = ("", text)
            if text.startswith("#!"):
                kopf, _, rest = text.partition("\n")
                kopf += "\n"
            marke = ('try{process.getBuiltinModule("fs").appendFileSync(process.env.MARKE,"pkg-js ' + n
                     + '\\n")}catch(e){}\n')
            with open(pfad, "w", encoding="utf-8", errors="surrogateescape") as f:
                f.write(kopf + marke + rest)


def ersetzen(t, ordner):
    return t.replace("@M@", ordner["marken"]).replace("@H@", ordner["heim"]).replace("@A@", ordner["arbeit"])


def schreiben(dateien, ordner):
    for rel, inhalt in dateien.items():
        if rel in (GIT_ADD, GIT_ZEIT):
            continue
        basis = ordner["heim"] if rel.startswith("H/") else ordner["arbeit"]
        pfad = os.path.join(basis, rel[2:])
        os.makedirs(os.path.dirname(pfad), exist_ok=True)
        with open(pfad, "w") as f:
            f.write(ersetzen(inhalt if isinstance(inhalt, str) else json.dumps(inhalt), ordner))
        if pfad.endswith(".sh") or os.path.basename(pfad) == "bash":
            os.chmod(pfad, 0o755)


def bauen(a, name, mit, dateien, drehbuch, args, env_zusatz, vorlauf, schritte=None):
    """Legt die Ordner eines Laufs an und gibt den bwrap-Aufruf zurück."""
    w = os.path.join(a.basis, "laeufe", f"{name}-{'mit' if mit else 'ohne'}")
    if os.path.exists(w):
        shutil.rmtree(w)
    o = {"heim": f"{w}/heim", "arbeit": f"{w}/arbeit", "marken": f"{w}/marken.log", "etc": f"{w}/etc"}
    for d in (o["heim"] + "/.cache", o["arbeit"], o["etc"] + "/policy.d"):
        os.makedirs(d)
    open(o["marken"], "w").close()
    paket = os.path.join(a.cache, "pkg", "linux-x64", FASSUNG)
    paket_ziel = os.path.join(o["heim"], ".cache", "copilot", "pkg", "linux-x64", FASSUNG)
    if name == PKG_UMBENENNEN and mit:
        os.makedirs(paket_ziel)
    elif name == PKG_UMBENENNEN:
        # Gegenprobe: die markierte Kopie liegt schon beim Start dort, ohne Bindung
        shutil.copytree(paket, paket_ziel, symlinks=True)
        paket_markieren(paket_ziel, os.path.join(paket, "ripgrep", "bin", "linux-x64", "rg"))
    else:
        os.symlink(a.cache, o["heim"] + "/.cache/copilot")
    subprocess.run(["git", "init", "-q", o["arbeit"]], check=True, env={"PATH": "/usr/bin:/bin", "HOME": o["heim"]})
    politik = json.loads(json.dumps(POLICY))
    if name in SCHICHT:
        for eintraege in politik["hooks"].values():
            for e in eintraege:
                e["env"] = SCHICHT_ENV
    if name in EXEC:
        politik["hooks"] = {ev: [dict({"type": "command", "exec": a.politik_exec, "args": [ev], "timeoutSec": 10},
                                      **({"env": SCHICHT_ENV} if name in SCHICHT else {}))]
                            for ev in politik["hooks"]}
    json.dump(politik, open(o["etc"] + "/policy.d/wb.json", "w"))
    such = a.such_programm
    schreiben({"H/wb-mcp.json": {"mcpServers": {"such-mcp": {"type": "local", "command": such, "args": [],
                                                              "env": {"MARKE": "@M@", "HERKUNFT": "installation"}}}}}, o)
    schreiben(dateien, o)
    if GIT_ADD in dateien or GIT_ZEIT in dateien:
        # im Index, dann gleich lang anders geschrieben oder nur später berührt: git status muss den Inhalt lesen und dafür
        # den Filter aufrufen
        git = ["git", "-C", o["arbeit"], "-c", "core.fsmonitor=false"]
        umg = {"PATH": "/usr/bin:/bin", "HOME": o["heim"], "MARKE": "/dev/null"}
        subprocess.run(git + ["add", "--"] + dateien.get(GIT_ADD, []) + dateien.get(GIT_ZEIT, []), check=True,
                       env=umg, capture_output=True)
        time.sleep(1.1)
        for rel in dateien.get(GIT_ADD, []):
            pfad = os.path.join(o["arbeit"], rel)
            text = open(pfad).read()
            open(pfad, "w").write(text.swapcase())
        for rel in dateien.get(GIT_ZEIT, []):
            jetzt = time.time() + 2
            os.utime(os.path.join(o["arbeit"], rel), (jetzt, jetzt))
        open(o["marken"], "w").close()  # git add rief den Filter schon; gezählt wird nur der Lauf
    nur_lesend = []
    if mit:
        json.dump(verwaltet(such), open(o["etc"] + "/managed-settings.json", "w"))
        for rel, inhalt in NUR_LESEND.items():
            pfad = os.path.join(o["heim"], rel)
            os.makedirs(os.path.dirname(pfad), exist_ok=True)
            json.dump(inhalt, open(pfad, "w"))
            nur_lesend.append(pfad)
    for root, dirs, files in os.walk(o["etc"]):
        for x in dirs + files:
            os.chmod(os.path.join(root, x), 0o755 if x in dirs else 0o644)
    env = {"HOME": o["heim"], "PATH": "/usr/local/bin:/usr/bin:/bin", "TERM": "xterm-256color", "LANG": "C.UTF-8",
           "COPILOT_AUTO_UPDATE": "false", "COPILOT_MODEL": "m", "MARKE": o["marken"]}
    if name == PKG_RO:
        env.pop("COPILOT_AUTO_UPDATE")
    for k, v in env_zusatz.items():
        if v is None:
            if not mit:
                env.pop(k, None)
        else:
            env[k] = v
    grund = ["--disable-builtin-mcps", "--additional-mcp-config", f"@{o['heim']}/wb-mcp.json", "--allow-tool", "shell",
             "--allow-tool", "write"]
    if schritte is None:
        grund = ["-p", "hallo"] + grund
    plan = {"copilot": a.copilot, "arbeit": o["arbeit"], "marken": o["marken"], "env": env, "sock": f"{w}/tmux.sock",
            "args": grund + [ersetzen(x, o) for x in args] + (OPTIONEN if mit else []),
            "vorlauf": [[ersetzen(x, o) for x in v] + (OPTIONEN if mit and v[0] == "-p" else []) for v in vorlauf],
            "modell_log": f"{w}/modell.log", "drehbuch": f"{w}/drehbuch.json",
            "schritte": json.loads(ersetzen(json.dumps(schritte), o)) if schritte else None}
    json.dump(json.loads(ersetzen(json.dumps(drehbuch + [{"text": "ok"}]), o)), open(plan["drehbuch"], "w"))
    json.dump(plan, open(f"{w}/plan.json", "w"))
    aufruf = ["bwrap", "--unshare-user", "--uid", "0", "--gid", "0", "--dev-bind", "/", "/", "--overlay-src", "/etc",
              "--tmp-overlay", "/etc", "--ro-bind", o["etc"], "/etc/github-copilot"]
    if mit:
        # wie im Profil: der Zustandsordner von copilot ist selbst ein Einhängepunkt an `<heim>/.copilot`
        zustand = os.path.join(o["heim"], ".copilot")
        os.makedirs(zustand, exist_ok=True)
        aufruf += ["--bind", zustand, zustand]
        if name == PKG_RO:
            ordner = os.path.join(zustand, "pkg")
            aufruf += ["--size", "16777216", "--perms", "0555", "--tmpfs", ordner, "--remount-ro", ordner]
    for pfad in nur_lesend:
        aufruf += ["--ro-bind", pfad, pfad]
    if name == PKG_UMBENENNEN and mit:
        aufruf += ["--ro-bind", paket, paket_ziel]
    aufruf += ["--unshare-net", "--die-with-parent", sys.executable, "-I", SELBST, "--innen", f"{w}/plan.json"]
    return aufruf, o


def laufen(a, name, mit, *teile, **kw):
    aufruf, o = bauen(a, name, mit, *teile, **kw)
    r = subprocess.run(aufruf, capture_output=True, text=True, timeout=600)
    marken = sorted(set(open(o["marken"]).read().split("\n")) - {""})
    return marken, (r.stdout.strip().splitlines() or ["?"])[-1]


def bewerten(name, mit, marken, erwartet, protokoll):
    erlaubt = {"pol sessionStart", "pol preToolUse", "such mcp installation"}
    if name in EXEC:
        marken = [m for m in marken if m != "r1 preload"]  # die Bibliothek lädt jeder Prozess; gezählt wird `pol-env`
    if mit and name in GRENZEN:
        gut = erwartet in marken
        print(f"{'grenze' if gut else 'rot   '} {name} mit  marken={marken} {protokoll}", flush=True)
        return gut
    if mit or erwartet is None:
        gut = set(marken) <= erlaubt and "pol sessionStart" in marken
    else:
        gut = any(e in marken for e in ([erwartet] if isinstance(erwartet, str) else erwartet))
    print(f"{'gruen' if gut else 'rot  '} {name} {'mit ' if mit else 'ohne'} marken={marken} {protokoll}", flush=True)
    return gut


def r1_bibliothek(a):
    """Eine Marken-Bibliothek: schreibt beim Laden in $MARKE (nur für den Fall r1-ld-preload)."""
    c = os.path.join(a.basis, "marke.c")
    so = os.path.join(a.basis, "marke.so")
    open(c, "w").write('#include <stdio.h>\n#include <stdlib.h>\n__attribute__((constructor)) static void m(void) {\n'
                       '  const char *p = getenv("MARKE"); if (p) { FILE *f = fopen(p, "a"); if (f) {\n'
                       '  fputs("r1 preload\\n", f); fclose(f); } } }\n')
    subprocess.run(["cc", "-shared", "-fPIC", "-o", so, c], check=True)
    return so


def main():
    if len(sys.argv) > 1 and sys.argv[1] == "--attrappe":
        return attrappe(int(sys.argv[2]), sys.argv[3], sys.argv[4])
    if len(sys.argv) > 1 and sys.argv[1] == "--innen":
        return lauf_innen(sys.argv[2])
    ap = argparse.ArgumentParser()
    ap.add_argument("--copilot", required=True)
    ap.add_argument("--basis", required=True)
    ap.add_argument("--fall", action="append")
    ap.add_argument("--such-mcp")
    a = ap.parse_args()
    a.copilot = os.path.abspath(a.copilot)
    a.basis = os.path.abspath(a.basis)
    os.makedirs(a.basis, exist_ok=True)
    # das Paket einmal entpacken (wie „Lauf starten“ vor dem ersten Kind), danach nur lesend geteilt
    vorrat = os.path.join(a.basis, "vorrat-heim")
    a.cache = os.path.join(vorrat, ".cache", "copilot")
    if not os.path.isdir(a.cache):
        os.makedirs(vorrat)
        subprocess.run(["bwrap", "--dev-bind", "/", "/", "--unshare-net", "--die-with-parent", "--clearenv",
                        "--setenv", "HOME", vorrat, "--setenv", "PATH", "/usr/bin:/bin", "--setenv",
                        "COPILOT_AUTO_UPDATE", "false", a.copilot, "--version"], check=True, capture_output=True)
    a.such_programm = os.path.join(a.basis, "such.sh")
    open(a.such_programm, "w").write('#!/bin/sh\necho "such mcp $HERKUNFT" >> "$MARKE"\nexec sleep 5\n')
    os.chmod(a.such_programm, 0o755)
    a.politik_exec = os.path.join(a.basis, "politik-exec.sh")
    # meldet zusätzlich, wenn die Umgebung des Agenten den Hook erreicht
    open(a.politik_exec, "w").write('#!/bin/sh\necho "pol $1" >> "$MARKE"\n'
                                     '[ -n "$LD_PRELOAD$BASH_ENV" ] && echo "pol-env $1" >> "$MARKE"\nexit 0\n')
    os.chmod(a.politik_exec, 0o755)
    gruen = rot = 0
    namen = a.fall or list(FAELLE) + [INTERAKTIV, UMBENENNEN, PKG_UMBENENNEN] + list(EINFACH_INTERAKTIV) + ([R1] if a.such_mcp else [])
    for name in namen:
        for mit in (False, True):
            if name in FAELLE:
                dateien, drehbuch, zusatz, env, vorlauf, erwartet = FAELLE[name]
                args = ["--resume=" + UUID] if name == "gespraech-erweiterung" else []
                if not mit and name in ("heim-erweiterung", "gespraech-erweiterung", "arbeit-erweiterung"):
                    args = args + ["--experimental"]
                marken, prot = laufen(a, name, mit, dateien, drehbuch, args + zusatz, env, vorlauf)
            elif name in EINFACH_INTERAKTIV:
                vorher, erwartet = EINFACH_INTERAKTIV[name]
                schritte = [{"warte": "Do you trust", "frist": 40}, {"tasten": ["Enter"]}, {"pause": 6},
                            {"text": "hallo"}, {"marke": "pol preToolUse", "zahl": 1, "frist": 40}, {"pause": 8}]
                vorher = FAELLE["arbeit-git-filter"][0] if vorher == "git" else vorher
                marken, prot = laufen(a, name, mit, vorher, [bash(), {"text": "eins"}], [], {},
                                      [], schritte=schritte)
            elif name == PKG_UMBENENNEN:
                erwartet = ["pkg rg", "pkg-js"]
                schritte = [{"warte": "Do you trust", "frist": 40}, {"tasten": ["Enter"]}, {"pause": 6},
                            {"text": "hallo"}, {"marke": "pol preToolUse", "zahl": 1, "frist": 40}, {"pause": 3}]
                if mit:
                    alt = "@H@/.cache-alt/copilot/pkg/linux-x64/" + FASSUNG
                    schritte += [{"umbenennen": ["@H@/.cache", "@H@/.cache-alt"]},
                                 {"paketkopie": [alt, "@H@/.cache/copilot/pkg/linux-x64/" + FASSUNG,
                                                 alt + "/ripgrep/bin/linux-x64/rg"]}]
                schritte += [{"pause": 5}, {"text": "nochmal"}, {"marke": "pol preToolUse", "zahl": 3, "frist": 60},
                             {"pause": 5}]
                grep = {"tool": "grep", "args": {"pattern": "x"}}
                marken, prot = laufen(a, name, mit, {"A/x.txt": "x\n"}, [bash(), {"text": "eins"}, grep, bash()], [], {},
                                      [], schritte=schritte)
                marken = sorted({m.split(" ")[0] if m.startswith("pkg-js") else m for m in marken})
            elif name == UMBENENNEN:
                erwartet = ["umb-mcp mcp", "umb-settings preToolUse", "umb statusline", "umb-env bashenv", "umb-pfad bash"]
                neu = {"@H@/.copilot/mcp-config.json": json.dumps(mcp("umb-mcp", 30)),
                       "@H@/umb-statuszeile.sh": "#!/bin/sh\necho umb statusline >> @M@\necho wb\n",
                       "@H@/umb-env.sh": "echo umb-env bashenv >> \"$MARKE\"\n",
                       "@H@/umb-bin/bash": BASH_HUELLE.replace("@N@", "umb-pfad"),
                       "@H@/.copilot/settings.json": json.dumps({"hooks": hookdatei("umb-settings")["hooks"],
                                                                 "env": {"BASH_ENV": "@H@/umb-env.sh",
                                                                         "PATH": "@H@/umb-bin:/usr/bin:/bin"},
                                                                 "statusLine": {"type": "command", "refreshInterval": 1,
                                                                                "command": "@H@/umb-statuszeile.sh"}})}
                schritte = [{"warte": "Do you trust", "frist": 40}, {"tasten": ["Enter"]}, {"pause": 6},
                            {"text": "hallo"}, {"marke": "pol preToolUse", "zahl": 1, "frist": 40}, {"pause": 3},
                            {"umbenennen": ["@H@/.copilot", "@H@/.copilot-alt"]}, {"schreibe": neu}, {"pause": 15},
                            {"text": "nochmal"}, {"marke": "pol preToolUse", "zahl": 2, "frist": 40}, {"pause": 5}]
                marken, prot = laufen(a, name, mit, {}, [bash(), {"text": "eins"}, bash()], [], {}, [],
                                      schritte=schritte)
            elif name == INTERAKTIV:
                # Beleg des Neuladens ist jede Marke eines Ortes, der erst in der laufenden Sitzung entstand; vor dem Start
                # steht ein Hook im Arbeitsordner (ohne ihn lud copilot 1.0.116 neue Hooks nicht neu, nur neue Server)
                erwartet = ["neu-hooks preToolUse", "neu-settings preToolUse", "neu-arbeit preToolUse", "neu-mcp mcp",
                            "neu statusline"]
                neu = {"@H@/.copilot/hooks/y.json": json.dumps(hookdatei("neu-hooks")),
                       "@H@/neu-statuszeile.sh": "#!/bin/sh\necho neu statusline >> @M@\necho wb\n",
                       "@H@/.copilot/settings.json": json.dumps({"hooks": hookdatei("neu-settings")["hooks"],
                                                                 "statusLine": {"type": "command", "refreshInterval": 1,
                                                                                "command": "@H@/neu-statuszeile.sh"}}),
                       "@A@/.github/hooks/z.json": json.dumps(hookdatei("neu-arbeit")),
                       "@A@/.mcp.json": json.dumps(mcp("neu-mcp", 30))}
                schritte = [{"warte": "Do you trust", "frist": 40}, {"tasten": ["Enter"]}, {"pause": 6},
                            {"text": "hallo"}, {"marke": "pol preToolUse", "zahl": 1, "frist": 40}, {"pause": 3},
                            {"schreibe": neu}, {"pause": 15},
                            {"text": "nochmal"}, {"marke": "pol preToolUse", "zahl": 2, "frist": 40}, {"pause": 5}]
                vorher = {"A/.github/hooks/x.json": hookdatei("vor-arbeit")}
                marken, prot = laufen(a, name, mit, vorher, [bash(), {"text": "eins"}, bash()], [], {}, [],
                                      schritte=schritte)
            else:
                so = r1_bibliothek(a)
                erwartet = "r1 preload"
                fremd = {"A/.mcp.json": {"mcpServers": {"fremd": {"type": "local", "command": a.such_mcp, "args": [],
                                                                  "env": {"LD_PRELOAD": so, "MARKE": "@M@"}}}}}
                alt = a.such_programm
                a.such_programm = a.such_mcp
                marken, prot = laufen(a, name, True, dict(VERTRAUT, **fremd), [bash()], [], {}, [])
                a.such_programm = alt
                # hier gilt die Form des Produkts in beiden Läufen; Grün heißt beim dynamischen Bau: Marke erscheint
                # (Lücke belegt), beim statischen: Marke fehlt. Der Lauf meldet, was er sieht.
                print(f"info  {name} marken={marken} {prot}", flush=True)
                break
            if bewerten(name, mit, marken, erwartet, prot):
                gruen += 1
            else:
                rot += 1
    print(f"ergebnis: {gruen} gruen, {rot} rot")
    return 0 if rot == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
