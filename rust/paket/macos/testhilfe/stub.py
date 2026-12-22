#!/usr/bin/env python3
"""Stand-ins for dscl, dseditgroup, chown, launchctl, stat, pgrep and pkgutil in the tests of the scripts of the macOS package.

The tests put a folder with one wrapper per tool in front of PATH; each wrapper calls this file with the tool name. The state is one JSON
file (`WB_STUB_STATE`): users, groups, the receipt of the package, the uid of the console, a flag for a running process and a log of every
call that changes something. Nothing here touches the real directory service, launchd or the installer database.
"""
import json
import os
import subprocess
import sys

ZUSTAND = os.environ["WB_STUB_STATE"]


def laden():
    with open(ZUSTAND, encoding="utf-8") as f:
        return json.load(f)


def speichern(z):
    with open(ZUSTAND, "w", encoding="utf-8") as f:
        json.dump(z, f)


def logge(z, *teile):
    z["log"].append(" ".join(str(t) for t in teile))


def record(z, pfad):
    art, _, name = pfad.strip("/").partition("/")
    return {"Users": z["users"], "Groups": z["groups"]}.get(art), name


def wert_text(wert):
    return " ".join(wert) if isinstance(wert, list) else str(wert)


def dscl(z, a):
    if a[:1] == ["."]:
        a = a[1:]
    op, rest = a[0], a[1:]
    if op == "-read":
        sammlung, name = record(z, rest[0])
        if sammlung is None or name not in sammlung:
            print("<dscl_cmd> DS Error: -14136 (eDSRecordNotFound)", file=sys.stderr)
            return 56
        for attr in rest[1:]:
            if attr == "RecordName":
                print(f"RecordName: {name}")
            elif attr in sammlung[name] and wert_text(sammlung[name][attr]) != "":
                print(f"{attr}: {wert_text(sammlung[name][attr])}")
            else:
                print(f"No such key: {attr}")
        return 0
    if op == "-list":
        sammlung, _ = record(z, rest[0] + "/x")
        for name, d in sammlung.items():
            if rest[1] in d:
                print(f"{name:<30}{d[rest[1]]}")
        return 0
    if op == "-create":
        sammlung, name = record(z, rest[0])
        sammlung.setdefault(name, {})
        if len(rest) > 1:
            sammlung[name][rest[1]] = rest[2] if len(rest) > 2 else ""
        logge(z, "dscl", *a)
        return 0
    if op == "-delete":
        sammlung, name = record(z, rest[0])
        if name not in sammlung:
            return 56
        del sammlung[name]
        logge(z, "dscl", *a)
        return 0
    logge(z, "dscl", *a)
    return 1  # -passwd and everything else: never expected, the test fails on the log line


def dseditgroup(z, a):
    # dseditgroup -o edit -a <name> -t user <group>
    logge(z, "dseditgroup", *a)
    gruppe = a[-1]
    name = a[a.index("-a") + 1]
    if gruppe not in z["groups"]:
        return 64
    mitglieder = z["groups"][gruppe].setdefault("GroupMembership", [])
    if name not in mitglieder:
        mitglieder.append(name)
    return 0


def main():
    werkzeug, a = sys.argv[1], sys.argv[2:]
    z = laden()
    rc = 0
    if werkzeug == "dscl":
        rc = dscl(z, a)
    elif werkzeug == "dseditgroup":
        rc = dseditgroup(z, a)
    elif werkzeug == "chown":
        logge(z, "chown", *a)
    elif werkzeug == "launchctl":
        logge(z, "launchctl", *a)
    elif werkzeug == "logger":
        logge(z, "logger", *a)
    elif werkzeug == "stat":
        if a[:3] == ["-f", "%u", "/dev/console"]:
            print(z["konsole"])
        else:
            r = subprocess.run(["/usr/bin/stat", *a])
            rc = r.returncode
    elif werkzeug == "pgrep":
        rc = 0 if z["prozess"] else 1
    elif werkzeug == "pkgutil":
        if a[:1] == ["--files"]:
            if z["beleg"]:
                print("\n".join(z["dateien"]))
            else:
                rc = 1
        elif a[:1] == ["--forget"]:
            z["beleg"] = False
            logge(z, "pkgutil", *a)
        else:
            rc = 1
    else:
        rc = 127
    speichern(z)
    return rc


if __name__ == "__main__":
    sys.exit(main())
