"""win_anpassung.py: the Windows parts of the check client `pruefclient_win.py` (contracts `dienst` section 21d and `bruecke` section 17).
Copied into the package by `paket.py`; it runs only under Windows. Standard library only.

- `UnixSocket`: an AF_UNIX stream over ctypes (CPython under Windows has no `socket.AF_UNIX`, measured 25.11.2026 with CPython 3.15),
  with the methods the check client needs (`connect`, `bind` for the entries of the folders before the start); `fileno()` is the SOCKET that `select` takes under Windows.
- `chmod`: the mode becomes an access list: 0700/0600 (owner only) = a protected list for the own user only (folders also SYSTEM),
  a mode with a write bit for group or others (`& 022`) = the same list plus `Users:(M)` (writable for others, `DI1a`), any other mode
  = the same list plus `Users:(RX)` (open to others).
- `modus`: reads the list back and names the Unix mode it matches ("0700", "0600" or "offen").
- `lebt`: whether a process still runs (`OpenProcess` and `GetExitCodeProcess`); `os.kill(pid, 0)` ends the process under Windows.
- `netz_sockets`: the TCP and UDP endpoints of a process from `netstat -ano` (netstat does not show AF_UNIX).
- `unix_pfad`: `C:\\a\\b` -> `/a/b` (the start file wants paths with `/` at the start; Windows reads them on the drive of the working folder).
- `eigenes_konto`, `eigenes_wer`, `wer_ersetzen`: the own account from the own token (`OpenProcessToken`, `GetTokenInformation(TokenUser)`,
  `ConvertSidToStringSidW`, `LookupAccountSidW`), formed as the service forms it (`DOMAIN\\name` and the SID text); the placeholders `@sid`,
  `@konto` and `@system` of the answer `wer` (contract `dienst`, DI-L11 point 4). `uid` is never a placeholder: Windows has none.
- `lokal_verbinden`, `lokal_belegen`, `lokal_freigeben`, `lokal_entfernt`: the local way (DI-L11) is the named pipe `\\\\.\\pipe\\<kanal>` under
  Windows, not the socket `<ordner>/<kanal>.sock`. `lokal_verbinden` opens the pipe and returns the near end of a loopback socket pair
  whose far end a thread joins to the pipe (`pumpe`), so the check client reads, writes and selects as on a socket.
- `systemroot_setzen`, `erwartung_systemroot` (contract `dienst`, section 21g): the check client puts `SystemRoot` of the system into `lauf.env` and
  `kind.env`; the child reports it, so the expectation in Windows form names it too (the line `ENV=` gets the entry, `ANZAHL=` grows by one).
- `start_fuer_windows`: `lauf.stelle` of a case is written in the Unix form (`ordner`, `erwartet.uid`); under Windows the service reads
  only `{"erwartet": {"sid": <SID of a virtual service account>}}` (contract `stelle`, section 16.11), so the copy gets the SID of
  `NT SERVICE\\wb-stelle` (`dienst_sid`, the rule of `RtlCreateServiceSid`, the same value as `peerkanal::Sid::dienst`).
- `start_fuer_windows`, `lauf.gespraeche` (contract `dienst`, addendum 10.12.2026 point 3 and 7): under Windows the service takes only
  the folder of the conversations at its place F1 (`<LocalAppData>\\agent-workbench\\gespraeche`) and only when `lauf.json` names the
  same place. The copy moves the prepared folder `<base>/gespraeche` to F1 (`gespraeche_nach_f1`), leaves a junction in its place (the
  check client keeps reading and writing `<base>/gespraeche`), and adds `lauf.laufkonfig` (a test aid of the test mode) with a
  `lauf.json` in the base folder. F1 exists once per account: a lock file keeps parallel lanes apart until the check client ends.
  Only in an account without the product: the check client removes F1 only with its own mark next to it, and stops when
  `agent-workbench` holds anything of the product.
"""
import ctypes
import ctypes.wintypes as wt
import hashlib
import json
import os
import re
import select
import socket as _socket
import struct
import subprocess
import threading
import time

ws = ctypes.WinDLL("ws2_32", use_last_error=True)
k32 = ctypes.WinDLL("kernel32", use_last_error=True)
SOCKET = ctypes.c_size_t
INVALID = SOCKET(-1).value
ws.WSASocketW.restype = SOCKET
ws.WSASocketW.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_void_p, ctypes.c_uint, ctypes.c_uint]
ws.connect.argtypes = [SOCKET, ctypes.c_void_p, ctypes.c_int]
ws.bind.argtypes = [SOCKET, ctypes.c_void_p, ctypes.c_int]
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
    if code == 10048:
        return OSError(code, "WSAEADDRINUSE")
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

    @staticmethod
    def _adresse(pfad):
        a = SOCKADDR_UN()
        a.sun_family = AF_UNIX
        b = pfad.encode("utf-8")
        if len(b) >= 108:
            raise OSError(22, "AF_UNIX path too long")
        a.sun_path = b
        return a

    def connect(self, pfad):
        a = self._adresse(pfad)
        if ws.connect(self.s, ctypes.byref(a), ctypes.sizeof(a)) != 0:
            raise _fehler()

    def bind(self, pfad):
        """Binds the socket to the entry `pfad` (the file stays after `close`, as under Unix; the check client binds and closes to leave
        a socket that nobody listens on)."""
        a = self._adresse(pfad)
        if ws.bind(self.s, ctypes.byref(a), ctypes.sizeof(a)) != 0:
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
    # ein Schreibbit fuer Gruppe oder andere (& 022) gibt den anderen Aendern (DI1a: 0664 und 0770 sind unsicher), sonst nur Lesen
    if modus & 0o022:
        rechte += ["*S-1-5-32-545:%s(M)" % vererbung]
    elif modus & 0o077:
        rechte += ["*S-1-5-32-545:%s(RX)" % vererbung]
    r = _icacls(pfad, "/inheritance:r", *rechte)
    if r.returncode != 0:
        # icacls names the reason on stderr and only the count on stdout: the message holds the exit code and both streams
        raise OSError("icacls %s: Exitcode %d, stdout %r, stderr %r" % (pfad, r.returncode, r.stdout.strip(), r.stderr.strip()))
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


# ---------- the own account from the own token (DI-L11 point 4): the service reports `wer` from the token of its peer
adv = ctypes.WinDLL("advapi32", use_last_error=True)
TOKEN_QUERY = 0x0008
TOKEN_USER = 1
KONTO_LAENGE = 512
adv.OpenProcessToken.argtypes = [ctypes.c_void_p, wt.DWORD, ctypes.POINTER(ctypes.c_void_p)]
adv.GetTokenInformation.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_void_p, wt.DWORD, ctypes.POINTER(wt.DWORD)]
adv.ConvertSidToStringSidW.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_void_p)]
adv.LookupAccountSidW.argtypes = [wt.LPCWSTR, ctypes.c_void_p, wt.LPWSTR, ctypes.POINTER(wt.DWORD), wt.LPWSTR, ctypes.POINTER(wt.DWORD),
                                  ctypes.POINTER(ctypes.c_int)]
k32.GetCurrentProcess.restype = ctypes.c_void_p
k32.LocalFree.argtypes = [ctypes.c_void_p]

_KONTO = None


def eigenes_konto():
    """(name, sid) of the own token, formed as the service forms them (`konto_name` in `rust/crates/dienst/src/sys/windows.rs`): the SID in
    the text form `S-1-5-...` and the name `DOMAIN\\name` from `LookupAccountSidW` (`name` alone when the domain is empty). The environment
    (`USERDOMAIN`, `USERNAME`) is no source: in an ssh session `USERDOMAIN` is `WORKGROUP`, the service names the computer. Fails with
    `OSError` (the check client ends with exit 3), never with a guess. Read once."""
    global _KONTO
    if _KONTO is not None:
        return _KONTO
    token = ctypes.c_void_p(0)
    if not adv.OpenProcessToken(k32.GetCurrentProcess(), TOKEN_QUERY, ctypes.byref(token)):
        raise OSError(ctypes.get_last_error(), "OpenProcessToken")
    try:
        # TOKEN_USER is a pointer to the SID, the attributes and the SID itself, together at most 16 + 68 bytes
        puffer = ctypes.create_string_buffer(1024)
        laenge = wt.DWORD(0)
        if not adv.GetTokenInformation(token, TOKEN_USER, puffer, len(puffer), ctypes.byref(laenge)):
            raise OSError(ctypes.get_last_error(), "GetTokenInformation(TokenUser)")
    finally:
        k32.CloseHandle(token)
    sid = ctypes.c_void_p.from_buffer(puffer).value
    if not sid:
        raise OSError(0, "TokenUser without a SID")
    text = ctypes.c_void_p(0)
    if not adv.ConvertSidToStringSidW(sid, ctypes.byref(text)) or not text.value:
        raise OSError(ctypes.get_last_error(), "ConvertSidToStringSidW")
    try:
        sid_text = ctypes.wstring_at(text.value)
    finally:
        k32.LocalFree(text.value)
    name, domaene = ctypes.create_unicode_buffer(KONTO_LAENGE), ctypes.create_unicode_buffer(KONTO_LAENGE)
    n_laenge, d_laenge, art = wt.DWORD(KONTO_LAENGE), wt.DWORD(KONTO_LAENGE), ctypes.c_int(0)
    if not adv.LookupAccountSidW(None, sid, name, ctypes.byref(n_laenge), domaene, ctypes.byref(d_laenge), ctypes.byref(art)):
        raise OSError(ctypes.get_last_error(), "LookupAccountSidW")
    if not name.value:
        raise OSError(0, "LookupAccountSidW: no name")
    _KONTO = ((domaene.value + "\\" + name.value) if domaene.value else name.value, sid_text)
    return _KONTO


def eigenes_wer():
    """What the check client compares with the answer `wer` of the service: `sid`, `name` and `system` of the own token. No `uid`: Windows has
    none, the service reports `uid: null` and the expectation of the Windows copy says `null` too (`werform.py`)."""
    name, sid = eigenes_konto()
    return {"sid": sid, "name": name, "system": "windows"}


def wer_ersetzen(w, eigen):
    """The answer `wer` of a viewer in the form of the expectations: a value equal to the own one becomes its placeholder (`@sid`, `@konto`,
    `@system`), any other value stays and so makes the case red. `uid` has no placeholder: it must be `null` as the service reports."""
    for k, platz in (("sid", "@sid"), ("name", "@konto"), ("system", "@system")):
        if k in eigen and w.get(k) == eigen[k]:
            w[k] = platz


# ---------- the local way: the named pipe `\\.\pipe\<kanal>` (DI-L11)
PIPE = "\\\\.\\pipe\\"
GENERIC_READ_WRITE = 0xC0000000
OPEN_EXISTING = 3
PIPE_ACCESS_DUPLEX = 3
FILE_FLAG_FIRST_PIPE_INSTANCE = 0x00080000
ERROR_PIPE_BUSY = 231
INVALID_HANDLE = ctypes.c_void_p(-1).value
k32.CreateFileW.restype = ctypes.c_void_p
k32.CreateFileW.argtypes = [wt.LPCWSTR, wt.DWORD, wt.DWORD, ctypes.c_void_p, wt.DWORD, wt.DWORD, ctypes.c_void_p]
k32.CreateNamedPipeW.restype = ctypes.c_void_p
k32.CreateNamedPipeW.argtypes = [wt.LPCWSTR, wt.DWORD, wt.DWORD, wt.DWORD, wt.DWORD, wt.DWORD, wt.DWORD, ctypes.c_void_p]
k32.PeekNamedPipe.argtypes = [ctypes.c_void_p, ctypes.c_void_p, wt.DWORD, ctypes.c_void_p, ctypes.POINTER(wt.DWORD), ctypes.c_void_p]
k32.ReadFile.argtypes = [ctypes.c_void_p, ctypes.c_void_p, wt.DWORD, ctypes.POINTER(wt.DWORD), ctypes.c_void_p]
k32.WriteFile.argtypes = [ctypes.c_void_p, ctypes.c_char_p, wt.DWORD, ctypes.POINTER(wt.DWORD), ctypes.c_void_p]
k32.CloseHandle.argtypes = [ctypes.c_void_p]
k32.WaitNamedPipeW.argtypes = [wt.LPCWSTR, wt.DWORD]

# the pipes this run holds before the start of the service (`lokal_belegen`): channel name -> handle
_BELEGT = {}


class PipeEA:
    """One end of a pipe over its handle. Reading never waits (`PeekNamedPipe` first), so a write is never held up by a read on the
    same synchronous handle."""

    def __init__(self, h):
        self.h = h

    def verfuegbar(self):
        """The number of bytes that can be read now; -1 when the other end is gone."""
        n = wt.DWORD(0)
        if not k32.PeekNamedPipe(self.h, None, 0, None, ctypes.byref(n), None):
            return -1
        return n.value

    def lesen(self, hoechstens):
        puffer = ctypes.create_string_buffer(hoechstens)
        n = wt.DWORD(0)
        if not k32.ReadFile(self.h, puffer, hoechstens, ctypes.byref(n), None):
            return b""
        return puffer.raw[:n.value]

    def schreiben(self, daten):
        while daten:
            n = wt.DWORD(0)
            if not k32.WriteFile(self.h, daten, len(daten), ctypes.byref(n), None):
                raise OSError(ctypes.get_last_error(), "WriteFile")
            daten = daten[n.value:]

    def schliessen(self):
        k32.CloseHandle(self.h)


def pumpe(ea, sock):
    """Joins the pipe `ea` and the socket `sock` until one side ends, then closes both. Whatever comes from the pipe goes to the
    socket and the other way; the check client sees the far end of a socket pair, so a close or a `shutdown` of its end ends the
    pipe too (a pipe has no half close)."""
    try:
        while True:
            tat = False
            n = ea.verfuegbar()
            if n < 0:
                break
            if n:
                daten = ea.lesen(min(n, 65536))
                if not daten:
                    break
                sock.sendall(daten)
                tat = True
            bereit, _, _ = select.select([sock], [], [], 0 if tat else 0.002)
            if bereit:
                daten = sock.recv(65536)
                if not daten:
                    break
                ea.schreiben(daten)
    except OSError:
        pass
    finally:
        ea.schliessen()
        sock.close()


def lokal_name(kanal):
    """The name of the pipe for the channel `kanal` of a case: its first character and the process id in base 36. A pipe name holds for
    the whole machine, the socket `<ordner>/<kanal>.sock` only for the folder of the case, so two lanes would take the same pipe from
    each other. One check client is one process and runs one case. The name is no longer than `fenster`, so the length of the path that
    the service checks does not grow."""
    n, text = os.getpid(), ""
    while n:
        n, rest = divmod(n, 36)
        text = "0123456789abcdefghijklmnopqrstuvwxyz"[rest] + text
    return kanal[:1] + text


def lokal_setzen(start):
    """`lokal.kanal` of the start file gets the name of `lokal_name`. A name that the service must refuse stays as the case writes it:
    one outside the form of a channel, and the one whose socket is the socket of the service (`dil11_lokal_gleich`)."""
    lokal = start.get("lokal") if isinstance(start, dict) else None
    kanal = lokal.get("kanal") if isinstance(lokal, dict) else None
    if not isinstance(kanal, str) or not re.fullmatch(r"[a-z0-9][a-z0-9._-]{0,63}", kanal):
        return start
    dienst = start.get("socket")
    if isinstance(dienst, dict) and dienst.get("name") == kanal + ".sock":
        return start
    return dict(start, lokal=dict(lokal, kanal=lokal_name(kanal)))


def lokal_verbinden(kanal):
    """Opens the pipe `\\\\.\\pipe\\<lokal_name(kanal)>` and returns the near end of a socket pair that the pipe is joined to. Raises
    `FileNotFoundError` when there is no such pipe and `ConnectionRefusedError` when every instance is taken: the check client
    tries again until its deadline, as it does for the socket."""
    pfad = PIPE + lokal_name(kanal)
    h = k32.CreateFileW(pfad, GENERIC_READ_WRITE, 0, None, OPEN_EXISTING, 0, None)
    if h is None or h == INVALID_HANDLE:
        code = ctypes.get_last_error()
        if code in (2, 3):
            raise FileNotFoundError(code, "no pipe " + pfad)
        if code == ERROR_PIPE_BUSY:
            raise ConnectionRefusedError(code, "ERROR_PIPE_BUSY " + pfad)
        raise OSError(code, "CreateFileW " + pfad)
    nah, fern = _socket.socketpair()
    threading.Thread(target=pumpe, args=(PipeEA(h), fern), daemon=True).start()
    return nah


def lokal_belegen(lokal, unter):
    """The case `dil11_lokal_belegt` lays an entry `<kanal>.sock` in the folder of the sockets before the start. Under Windows that
    does not hold the pipe, so the run holds the pipe itself: the first instance of the same name, so that the service cannot make
    its own. A case without `lokal` or without that entry holds nothing."""
    kanal = lokal.get("kanal") if isinstance(lokal, dict) else None
    if not isinstance(kanal, str) or kanal + ".sock" not in unter:
        return
    h = k32.CreateNamedPipeW(PIPE + lokal_name(kanal), PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE, 0, 1, 4096, 4096, 0, None)
    if h is None or h == INVALID_HANDLE:
        raise OSError(ctypes.get_last_error(), "CreateNamedPipeW " + PIPE + lokal_name(kanal))
    _BELEGT[kanal] = h


def lokal_freigeben():
    """Closes the pipes that `lokal_belegen` holds (after the case, once the end of the run has been measured)."""
    for h in _BELEGT.values():
        k32.CloseHandle(h)
    _BELEGT.clear()


def _pipe_da(pfad):
    if k32.WaitNamedPipeW(pfad, 1):
        return True
    return ctypes.get_last_error() != 2     # ERROR_FILE_NOT_FOUND: no pipe of this name; a busy one times out (121)


def lokal_entfernt(kanal):
    """Whether the pipe of the local way is gone (the counterpart of the missing file `<kanal>.sock`). The pipe that this run holds
    itself stays; for any other the check waits a little, because the last handle may still be closing."""
    if kanal in _BELEGT:
        return False
    pfad = PIPE + lokal_name(kanal)
    ende = time.monotonic() + 3
    while time.monotonic() < ende:
        if not _pipe_da(pfad):
            return True
        time.sleep(0.05)
    return False


# ---------- `lauf.stelle` in the form of Windows (contract `stelle` section 16.11)
def dienst_sid(name):
    """The SID of the virtual service account `NT SERVICE\\<name>`: `S-1-5-80-` and the SHA-1 of the name in capitals as UTF-16LE, read as
    five 32-bit numbers in little-endian order (`RtlCreateServiceSid`; the same value as `peerkanal::Sid::dienst`)."""
    h = hashlib.sha1(name.upper().encode("utf-16-le")).digest()
    return "S-1-5-80-" + "-".join(str(n) for n in struct.unpack("<5I", h))


STELLE_SID = dienst_sid("wb-stelle")


# ---------- `lauf.gespraeche` at its place F1 (contract `dienst`, addendum 10.12.2026 point 3 and 7)
GS_WARTEN = 600          # seconds a lane waits for the lock of F1 (the slowest case with conversations lasts well below)
_GS_SPERRE = None        # the open lock file; it stays open until the check client ends (one process per case)
# what the check client itself keeps in `<LocalAppData>\\agent-workbench`: F1, its lock and its mark. Anything else there belongs to an
# installed product; then the check client stops (it runs only in an account without the product: real conversations stay untouched)
GS_SPERRE = "gespraeche.sperre"
GS_MARKE = "gespraeche.wb-pruefclient"
GS_EIGEN = {"gespraeche", GS_SPERRE, GS_MARKE}
FOLDERID_PROFILE = "{5E6C858F-0E22-4760-9AFE-EA3317B67173}"


class GUID(ctypes.Structure):
    _fields_ = [("d1", wt.DWORD), ("d2", wt.WORD), ("d3", wt.WORD), ("d4", ctypes.c_ubyte * 8)]


def profilordner():
    """The profile folder of the own account from `SHGetKnownFolderPath(FOLDERID_Profile)`, as `winsys::profilordner` takes it; never
    from the environment (`USERPROFILE` may differ, and F1 of the check client would then not be the place of the service)."""
    shell32 = ctypes.WinDLL("shell32", use_last_error=True)
    ole32 = ctypes.WinDLL("ole32", use_last_error=True)
    g = GUID()
    if ole32.CLSIDFromString(ctypes.c_wchar_p(FOLDERID_PROFILE), ctypes.byref(g)) != 0:
        raise OSError(0, "CLSIDFromString(FOLDERID_Profile)")
    text = ctypes.c_void_p(0)
    hr = shell32.SHGetKnownFolderPath(ctypes.byref(g), 0, None, ctypes.byref(text))
    try:
        if hr != 0 or not text.value:
            raise OSError(hr, "SHGetKnownFolderPath(FOLDERID_Profile)")
        return ctypes.wstring_at(text.value)
    finally:
        if text.value:
            ole32.CoTaskMemFree(text)


def lokale_appdaten():
    """`<profile>\\AppData\\Local`, formed as the service forms it (`winsys::lokale_appdaten`): the profile folder of the own account."""
    return os.path.join(profilordner(), "AppData", "Local")


def _gs_fremd(ebene):
    """The entries of `ebene` that are not the check client's own; empty when the folder is absent."""
    try:
        return sorted(set(os.listdir(ebene)) - GS_EIGEN)
    except FileNotFoundError:
        return []


def _gs_sperren(ebene):
    """Takes the lock of F1 (`<ebene>\\gespraeche.sperre`, a byte lock with `msvcrt.locking`); waits at most `GS_WARTEN` seconds."""
    global _GS_SPERRE
    import msvcrt
    if _GS_SPERRE is not None:
        return
    h = open(os.path.join(ebene, GS_SPERRE), "a+b")
    ende = time.monotonic() + GS_WARTEN
    while True:
        try:
            h.seek(0)
            msvcrt.locking(h.fileno(), msvcrt.LK_NBLCK, 1)
            _GS_SPERRE = h
            return
        except OSError:
            if time.monotonic() >= ende:
                h.close()
                raise OSError("F1 der Gespraeche: Sperre nach %d s nicht frei" % GS_WARTEN)
            time.sleep(0.5)


def _gs_weg(pfad, marke):
    """Removes what a former case of the check client left at F1, and only that: F1 goes only while its mark `marke` lies next to it
    (the check client sets the mark before it moves a folder to F1). An F1 without the mark is not the check client's: it stops with
    "F1 gehoert nicht dem Pruefclient" and touches nothing. A link or junction goes as itself (its target stays), a folder with all below."""
    import shutil
    if not os.path.lexists(pfad):
        if os.path.lexists(marke):
            os.unlink(marke)
        return
    if not os.path.isfile(marke):
        raise OSError("F1 der Gespraeche gehoert nicht dem Pruefclient (keine Marke %s): nichts entfernt" % marke)
    st = os.lstat(pfad)
    if os.path.islink(pfad) or getattr(st, "st_reparse_tag", 0):
        try:
            os.unlink(pfad)
        except OSError:
            os.rmdir(pfad)
    elif os.path.isdir(pfad):
        _icacls(pfad, "/grant", "%s:(OI)(CI)(F)" % NUTZER, "/T", "/L", "/C", "/Q")
        shutil.rmtree(pfad)
    else:
        os.unlink(pfad)
    if os.path.lexists(pfad):
        raise OSError("F1 der Gespraeche: der Rest %s bleibt" % pfad)
    os.unlink(marke)


def gespraeche_nach_f1(wert):
    """Moves the folder of the conversations that `lauf.gespraeche` names (`wert`, the Unix form of `<base>/gespraeche`) to F1 and returns
    `(F1 in the form of the start file, lauf.laufkonfig in the form of the start file)`. The folder keeps its access list (the mode of the
    case, `chmod`); the owner becomes the own account, and the mode 0700 becomes the protected list of the own SID alone, full
    (0x1F01FF, inherited by (OI)(CI)), as `winsys::eigen_anlegen` makes it for `lauf`. `<base>/gespraeche` becomes a junction to F1.
    `lauf.json` in the base folder names F1. Without a prepared folder nothing moves; F1 is then absent, as it is before the first
    conversation. Only in an account without the product: `agent-workbench` with any entry besides F1, the lock and the mark stops the
    case before anything is touched."""
    quelle = os.path.abspath(wert)
    ebene = os.path.join(lokale_appdaten(), "agent-workbench")
    f1 = os.path.join(ebene, "gespraeche")
    marke = os.path.join(ebene, GS_MARKE)
    fremd = _gs_fremd(ebene)
    if fremd:
        raise OSError("%s gehoert einem installierten Produkt (%s): der Pruefclient laeuft nur in einem Konto ohne Produkt"
                      % (ebene, ", ".join(fremd)))
    os.makedirs(ebene, exist_ok=True)
    _gs_sperren(ebene)
    _gs_weg(f1, marke)
    if os.path.isdir(quelle) and not os.path.islink(quelle):
        nur_eigen = modus(quelle) == "0700"
        with open(marke, "w", encoding="utf-8") as h:
            h.write("F1 der Gespraeche gehoert dem Pruefclient\n")
        os.rename(quelle, f1)
        _, sid = eigenes_konto()
        for a in (["/setowner", "*" + sid],) + ((["/inheritance:r", "/grant:r", "*%s:(OI)(CI)(F)" % sid], ["/remove:g", "*S-1-5-18"])
                                                 if nur_eigen else ()):
            r = _icacls(f1, *a)
            if r.returncode != 0:
                raise OSError("icacls %s: Exitcode %d, stdout %r, stderr %r" % (f1, r.returncode, r.stdout.strip(), r.stderr.strip()))
        r = subprocess.run(["cmd", "/c", "mklink", "/J", quelle, f1], capture_output=True, text=True)
        if r.returncode != 0 or not os.path.isdir(quelle):
            raise OSError("mklink /J %s: Exitcode %d, stderr %r" % (quelle, r.returncode, r.stderr.strip()))
    konfig = os.path.join(os.path.dirname(quelle), "lauf.json")
    with open(konfig, "w", encoding="utf-8") as h:
        json.dump({"gespraeche": f1}, h)
    return unix_pfad(f1), unix_pfad(konfig)


def systemroot_setzen(start, wert=None):
    """Contract `dienst` section 21g: under Windows `lauf.env` and `kind.env` name the Windows folder of the system as `SystemRoot`.
    Every `env` that is an object gets `SystemRoot` from the own environment (`wert` for the self test); a name that is `SystemRoot`
    in another case goes first, so the file has exactly one. A value of the case is overwritten (decision of 12.12.2026); the red
    cases stand in the Rust tests of the service. Returns `start`."""
    for teil in ("lauf", "kind"):
        t = start.get(teil) if isinstance(start, dict) else None
        env = t.get("env") if isinstance(t, dict) else None
        if isinstance(env, dict):
            for name in [n for n in env if n.lower() == "systemroot"]:
                del env[name]
            env["SystemRoot"] = os.environ["SystemRoot"] if wert is None else wert
    return start


def erwartung_systemroot(erw, wert=None):
    """Contract `dienst` section 21g: the child reports the environment that `kind.env` gave it, and under Windows that holds `SystemRoot`
    (`systemroot_setzen`). The expectations in the repo are the Unix form and do not know it. This is the expectation in Windows form: in
    every line `ENV={...}` of the screen of a case the entry `"SystemRoot": <value>` joins the object (JSON as the child writes it: compact,
    keys sorted), and every line `ANZAHL=<n>` of the child that counts its variables becomes `ANZAHL=<n + 1>`. The value is the one of
    the system, from the same source as `systemroot_setzen` (`wert` for the self test). The check stays as strict as for any other entry:
    a different value or a missing entry makes the case red. An `ENV` line that holds `SystemRoot` already is an error (a second
    mapping would write the entry twice). Returns a new object; `erw` stays as it is."""
    wert = os.environ["SystemRoot"] if wert is None else wert
    if isinstance(erw, dict):
        return {k: erwartung_systemroot(v, wert) for k, v in erw.items()}
    if isinstance(erw, list):
        return [erwartung_systemroot(v, wert) for v in erw]
    if not isinstance(erw, str):
        return erw
    if erw.startswith("ENV={"):
        env = json.loads(erw[len("ENV="):])
        if any(n.lower() == "systemroot" for n in env):
            raise ValueError("die Erwartung nennt SystemRoot schon: %r" % (erw,))
        env["SystemRoot"] = wert
        return "ENV=" + json.dumps(env, ensure_ascii=False, separators=(",", ":"), sort_keys=True)
    m = re.fullmatch(r"ANZAHL=(\d+)", erw)
    if m:
        return "ANZAHL=%d" % (int(m.group(1)) + 1)
    return erw


def start_fuer_windows(start):
    """The start file of a case in the Windows form. `lauf.stelle`: the Unix form (`ordner` and `erwartet.uid`) becomes
    `{"erwartet": {"sid": STELLE_SID}}`, a `nachweis` stays. Any other form of `lauf.stelle` stays as the case wrote it, so a case that
    wants an invalid key is still invalid. A text `lauf.gespraeche` without `lauf.laufkonfig` goes to F1 (`gespraeche_nach_f1`).
    `SystemRoot` in `lauf.env` and `kind.env` from the system (`systemroot_setzen`). Returns `start`."""
    systemroot_setzen(start)
    lauf = start.get("lauf") if isinstance(start, dict) else None
    gs = lauf.get("gespraeche") if isinstance(lauf, dict) else None
    if isinstance(gs, str) and gs.startswith("/") and "laufkonfig" not in lauf:
        lauf["gespraeche"], lauf["laufkonfig"] = gespraeche_nach_f1(gs)
    st = lauf.get("stelle") if isinstance(lauf, dict) else None
    if isinstance(st, dict) and isinstance(st.get("erwartet"), dict) and set(st["erwartet"]) == {"uid"} and "ordner" in st:
        neu = {"erwartet": {"sid": STELLE_SID}}
        if "nachweis" in st:
            neu["nachweis"] = st["nachweis"]
        lauf["stelle"] = neu
    return start
