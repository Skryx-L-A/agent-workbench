"""win_anpassung.py: the Windows parts of the check client `pruefclient_win.py` (contracts `dienst` section 21d and `bruecke` section 17).
Copied into the package by `paket.py`; it runs only under Windows. Standard library only.

- `UnixSocket`: an AF_UNIX stream over ctypes (CPython under Windows has no `socket.AF_UNIX`, measured 25.11.2026 with CPython 3.15),
  with the methods the check client needs; `fileno()` is the SOCKET that `select` takes under Windows.
- `chmod`: the mode becomes an access list: 0700/0600 (owner only) = a protected list for the own user only (folders also SYSTEM),
  any other mode = the same list plus `Users:(RX)` (open to others).
- `modus`: reads the list back and names the Unix mode it matches ("0700", "0600" or "offen").
- `lebt`: whether a process still runs (`OpenProcess` and `GetExitCodeProcess`); `os.kill(pid, 0)` ends the process under Windows.
- `netz_sockets`: the TCP and UDP endpoints of a process from `netstat -ano` (netstat does not show AF_UNIX).
- `unix_pfad`: `C:\\a\\b` -> `/a/b` (the start file wants paths with `/` at the start; Windows reads them on the drive of the working folder).
"""
import ctypes
import ctypes.wintypes as wt
import os
import socket as _socket
import subprocess

ws = ctypes.WinDLL("ws2_32", use_last_error=True)
k32 = ctypes.WinDLL("kernel32", use_last_error=True)
SOCKET = ctypes.c_size_t
INVALID = SOCKET(-1).value
ws.WSASocketW.restype = SOCKET
ws.WSASocketW.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_void_p, ctypes.c_uint, ctypes.c_uint]
ws.connect.argtypes = [SOCKET, ctypes.c_void_p, ctypes.c_int]
ws.closesocket.argtypes = [SOCKET]
ws.send.argtypes = [SOCKET, ctypes.c_char_p, ctypes.c_int, ctypes.c_int]
ws.recv.argtypes = [SOCKET, ctypes.c_char_p, ctypes.c_int, ctypes.c_int]
ws.ioctlsocket.argtypes = [SOCKET, ctypes.c_long, ctypes.POINTER(ctypes.c_ulong)]
ws.setsockopt.argtypes = [SOCKET, ctypes.c_int, ctypes.c_int, ctypes.c_char_p, ctypes.c_int]
ws.shutdown.argtypes = [SOCKET, ctypes.c_int]
_daten = ctypes.create_string_buffer(1024)
assert ws.WSAStartup(0x0202, _daten) == 0
FIONBIO = ctypes.c_long(0x8004667E - (1 << 32)).value
AF_UNIX = 1


class SOCKADDR_UN(ctypes.Structure):
    _fields_ = [("sun_family", ctypes.c_ushort), ("sun_path", ctypes.c_char * 108)]


def _fehler(code=None):
    code = ctypes.get_last_error() if code is None else code
    if code == 10035:
        return BlockingIOError(code, "WSAEWOULDBLOCK")
    if code == 10060:
        return TimeoutError(code, "WSAETIMEDOUT")
    if code == 10061:
        return ConnectionRefusedError(code, "WSAECONNREFUSED")
    if code in (2, 3, 10049, 10022):
        return FileNotFoundError(code, "AF_UNIX path")
    if code in (10054, 10053):
        return ConnectionResetError(code, "WSAECONNRESET")
    if code == 10013:
        return PermissionError(code, "WSAEACCES")
    return OSError(code, "WSA %d" % code)


class UnixSocket:
    def __init__(self, *a, **k):
        self.s = ws.WSASocketW(AF_UNIX, 1, 0, None, 0, 0x01 | 0x80)
        if self.s == INVALID:
            raise _fehler()
        self.blockierend = True
        self.frist = None
        self.zu = False

    def fileno(self):
        return self.s

    def _nb(self, an):
        w = ctypes.c_ulong(1 if an else 0)
        ws.ioctlsocket(self.s, FIONBIO, ctypes.byref(w))

    def _frist_setzen(self, sek):
        ms = 0 if sek is None else max(1, int(sek * 1000))
        b = ms.to_bytes(4, "little")
        ws.setsockopt(self.s, 0xFFFF, 0x1006, b, 4)
        ws.setsockopt(self.s, 0xFFFF, 0x1005, b, 4)

    def settimeout(self, sek):
        if sek == 0:
            self.setblocking(False)
            return
        self._nb(False)
        self.blockierend = True
        self._frist_setzen(sek)

    def setblocking(self, an):
        self._nb(not an)
        self.blockierend = bool(an)
        if an:
            self._frist_setzen(None)

    def connect(self, pfad):
        a = SOCKADDR_UN()
        a.sun_family = AF_UNIX
        b = pfad.encode("utf-8")
        if len(b) >= 108:
            raise OSError(22, "AF_UNIX path too long")
        a.sun_path = b
        if ws.connect(self.s, ctypes.byref(a), ctypes.sizeof(a)) != 0:
            raise _fehler()

    def recv(self, n):
        buf = ctypes.create_string_buffer(n)
        r = ws.recv(self.s, buf, n, 0)
        if r < 0:
            raise _fehler()
        return buf.raw[:r]

    def send(self, daten):
        r = ws.send(self.s, bytes(daten), len(daten), 0)
        if r < 0:
            raise _fehler()
        return r

    def sendall(self, daten):
        daten = memoryview(bytes(daten))
        while len(daten):
            n = self.send(daten[:65536].tobytes())
            daten = daten[n:]

    def shutdown(self, wie):
        if ws.shutdown(self.s, wie) != 0:
            raise _fehler()

    def close(self):
        if not self.zu:
            self.zu = True
            ws.closesocket(self.s)


_echt = _socket.socket


def socket_fabrik(family=-1, type=-1, proto=-1, fileno=None):
    if family == AF_UNIX:
        return UnixSocket()
    return _echt(family, type, proto, fileno)


def einsetzen():
    """Setzt AF_UNIX und die Fabrik in das Modul `socket` ein; `select` mit leeren Mengen wartet nur (Windows lehnt das mit
    WSAEINVAL ab, Unix wartet die Frist ab)."""
    import selectors
    import time
    _socket.AF_UNIX = AF_UNIX
    _socket.socket = socket_fabrik
    alt = selectors.SelectSelector.select

    def select(self, timeout=None):
        if not self._readers and not self._writers:
            if timeout and timeout > 0:
                time.sleep(timeout)
            return []
        return alt(self, timeout)

    selectors.SelectSelector.select = select


def _icacls(*a):
    return subprocess.run(["icacls", *a], capture_output=True, text=True)


NUTZER = os.environ["USERNAME"]


def chmod(pfad, modus):
    """The mode as an access list (see the head); a link gets nothing."""
    if os.path.islink(pfad):
        return
    ist_ordner = os.path.isdir(pfad)
    vererbung = "(OI)(CI)" if ist_ordner else ""
    # die Rechte des Besitzers aus den Bits: rwx = voller Zugriff, sonst die einzelnen Rechte (0600 = R,W; ein Ordner 0600 ist damit
    # nicht 0700, wie unter Unix)
    besitzer = (modus >> 6) & 0o7
    if besitzer == 0o7:
        eigen = "F"
    else:
        eigen = ",".join(r for bit, r in ((0o4, "R"), (0o2, "W"), (0o1, "X")) if besitzer & bit)
    # Modus ohne Rechte des Besitzers (0000): kein Eintrag fuer ihn
    rechte = ["/grant:r", "%s:%s(%s)" % (NUTZER, vererbung, eigen)] if eigen else ["/grant:r"]
    if ist_ordner:
        rechte += ["SYSTEM:%s(F)" % vererbung]
    if modus & 0o077:
        rechte += ["*S-1-5-32-545:%s(RX)" % vererbung]
    r = _icacls(pfad, "/inheritance:r", *rechte)
    if r.returncode != 0:
        raise OSError("icacls %s: %s" % (pfad, r.stdout.strip()))
    # ein erhoehtes Konto legt Ordner mit dem Besitzer Administrators an; der Dienst verlangt den eigenen Nutzer
    _icacls(pfad, "/setowner", NUTZER)
    # alte, nicht mehr gewaehrte Eintraege (Users, Administrators) entfernen
    for alt in ("*S-1-5-32-544", "*S-1-3-0") + (() if modus & 0o077 else ("*S-1-5-32-545",)):
        _icacls(pfad, "/remove", alt)


def modus(pfad):
    """The Unix mode that the access list of `pfad` matches."""
    r = subprocess.run(["powershell", "-NoProfile", "-Command",
                        "$a = Get-Acl -LiteralPath '%s'; $a.AreAccessRulesProtected; $a.Access | ForEach-Object { $_.IdentityReference.Value }" % pfad],
                       capture_output=True, text=True)
    zeilen = [z.strip() for z in r.stdout.splitlines() if z.strip()]
    if not zeilen:
        return "unbekannt"
    geschuetzt = zeilen[0] == "True"
    namen = set(zeilen[1:])
    eigen = {n for n in namen if n.lower().endswith("\\" + NUTZER.lower())}
    andere = namen - eigen - {"NT AUTHORITY\\SYSTEM"}
    if not geschuetzt or andere:
        return "offen"
    if os.path.isdir(pfad):
        return "0700"
    return "0600" if namen == eigen else "offen"


def lebt(pid):
    PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
    k32.OpenProcess.restype = wt.HANDLE
    h = k32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, False, pid)
    if not h:
        return False
    code = wt.DWORD(0)
    ok = k32.GetExitCodeProcess(h, ctypes.byref(code))
    k32.CloseHandle(h)
    return bool(ok) and code.value == 259


def netz_sockets(pid):
    r = subprocess.run(["netstat", "-ano"], capture_output=True, text=True)
    n = 0
    for z in r.stdout.splitlines():
        t = z.split()
        if t and t[0] in ("TCP", "UDP") and t[-1] == str(pid):
            n += 1
    return n


def ist_socket(pfad):
    try:
        st = os.lstat(pfad)
    except OSError:
        return False
    return getattr(st, "st_reparse_tag", 0) == 0x80000023


def unix_pfad(p):
    p = os.path.abspath(p)
    _, rest = os.path.splitdrive(p)
    return rest.replace("\\", "/")


def u(p):
    """`unix_pfad` for text, anything else unchanged."""
    return unix_pfad(p) if isinstance(p, str) and p else p


def besitz_alles(pfad):
    """Ein erhoehtes Konto legt Dateien mit dem Besitzer Administrators an; unter Unix gehoeren sie dem Nutzer. Setzt den Besitz im
    Wegwerf-Ordner auf den eigenen Nutzer (ohne Links zu folgen: icacls /L).
    Ein Standardkonto ist schon Besitzer von allem, was es anlegt; dort bleibt der Besitz unberuehrt. Ein Besitzerwechsel macht die
    nicht vererbten Eintraege fuer OWNER RIGHTS (S-1-3-4) zu reinen Vererbungseintraegen (IO), und mkdtemp (Modus 0700) gibt dem
    Ordner nur SYSTEM, Administrators und OWNER RIGHTS: das Standardkonto koennte danach keine neue Datei mehr darin anlegen."""
    if not ctypes.windll.shell32.IsUserAnAdmin():
        return
    _icacls(pfad, "/setowner", NUTZER, "/T", "/L", "/C", "/Q")
