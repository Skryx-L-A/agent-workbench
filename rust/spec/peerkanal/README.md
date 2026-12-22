# Vertrag peerkanal: lokaler Kanal mit Prüfung der Gegenseite (Fassung 1)

**Fassung 2** (Gruppen und Cgroup der Gegenseite unter Linux, 23.11.2026) steht getrennt in `fassung-2/README.md`.
Diese Datei beschreibt Fassung 1; ihre Fälle und ihr Schema bleiben unverändert.

**Nachtrag 25.11.2026 (Projektentscheid, 25.11.2026): sechs Entscheide.** Eigene SID (`eigene_sid`), Lesefrist, Client ohne
Hallo (`verbinden_ohne_hallo`, `Sid::dienst`), Ereignis vor dem Trennen (`bei_abweisung`), Ende vor vier Byte des Hallos
und Flush vor dem Trennen. Jeder Entscheid steht an seiner Stelle im Text und trägt die Kennzeichnung „Projektentscheid,
25.11.2026“. Wo sich ein Satz ändert, stehen „alt:“ und „neu:“. Die Bibliothek tut alle sechs; der
sechste (Flush) ist am 25.11.2026 gebaut und gemergt und trägt keinen OPEN-Vermerk mehr. 17 neue Fälle gehören dazu (Abschnitt Fälle und Prüfer);
kein bestehender Fall und keine bestehende Erwartung ändert sich.

Stand 20.11.2026. Auftrag: Projektentscheid, 20.11.2026, Nachtrag 1
des Projekts, Nachtrag 2 (Fragen der Such-Pipe unter Windows) und Nachtrag 3 (Bedarf
des Halters, `rust/spec/halter/` Abschnitt 2.1 vom 20.11.2026). Der Vertrag steht vor dem Code. Der Bau folgt als Crate
`rust/crates/peerkanal`. Verdeckte Fälle und Mutanten folgen mit dem Bau.

Anforderungen: A115 (Peer an der Named Pipe über die SID, Server am Besitzer der Instanz), A121 (Modellweg prüft Prozess,
AppContainer-SID und Job), A120 (kein ungeschützter TCP-Dienst), A03 (Einschluss). Grundsatz 8: Die Bibliothek misst und
prüft nur gegen die Liste des Aufrufers; jede weitere Entscheidung trifft der Aufrufer.

## Zweck und Grenze

Eine Bibliothek statt drei Umsetzungen. Ein Server bietet einen lokalen Kanal an. Je Verbindung misst die Bibliothek die
Kennung der Gegenseite und lässt nur Kennungen aus der Liste des Aufrufers durch. Der Client prüft umgekehrt den Server
gegen eine erwartete Kennung, bevor er ein Nutzbyte sendet. Dieselbe Rust-Schnittstelle gilt unter Windows, Linux und macOS.

- **Windows:** Named Pipe `\\.\pipe\<name>`.
- **Linux und macOS:** Unix-Socket (Stream) `<ordner>/<name>.sock`.
- **Keine Bindung an die Sitzung unter Windows.** Die Paar-Erlaubnis bindet an Person und Projekt, nicht an die Sitzung.
  Wer die Sitzung braucht (Such-Pipe), fragt zusätzlich den Plattformdienst `peer` (pid zu Sitzung) mit pid und Startzeit
  aus der Prozessbindung (Abschnitt Peer). `peerkanal` allein bindet unter Windows nie an die Sitzung.
- **Nicht in diesem Vertrag:** TCP. Den Loopback-Peer des Modellwegs (`GetExtendedTcpTable`, A121) misst der Modellweg
  selbst; die Prozessmessung dieser Bibliothek kann er dafür später mitnutzen (Offen 3). Kein Rahmenformat: Nach dem
  Handschlag ist die Verbindung ein Bytestrom, die Zeilen legt der Aufrufer fest (Stelle 13.3, Such-Socket). Die Bibliothek
  startet keine Prozesse und keine Dienste.

**Unix: keine Trennung durch die uid.** Unter bwrap haben Agent und Weiterreicher dieselbe uid; `SO_PEERCRED` trennt sie
nicht (Nachtrag 1, Punkt 4). Die Bibliothek sagt das nicht zu. Wer unter Unix welche Art ist, folgt aus dem Socket selbst:
Nur der richtige Prozess erreicht ihn, weil der Ordner 0700 außerhalb des Einschlusses liegt und der Starter höchstens
diesen einen Socket in den Einschluss bindet. Die uid-Liste schützt nur gegen andere Kennungen (etwa einen Einschluss mit
eigener Kennung bei Modus 0666). Die pidfd liefert die Bibliothek mit; eine Prüfung über Cgroup oder pidfd macht der
Aufrufer (Stelle: Hub gegen Agent).

## Begriffe

- **Kanalname:** Kennung der Form `^[a-z0-9][a-z0-9._-]{0,63}$`, wie in den Verträgen 1 bis 5.
- **SID:** Konten- oder Dienst-SID als Text: `S-1-5-21-a-b-c-rid` (lokal oder Domäne), `S-1-12-1-a-b-c-d` (Entra ID),
  `S-1-5-80-a-b-c-d-e` (virtuelles Dienstkonto `NT SERVICE\…`), `S-1-5-18` (SYSTEM). Gruppen-SIDs sind keine Kennung.
- **Package-SID:** AppContainer-SID `S-1-15-2-` mit genau sieben Unterautoritäten. `S-1-15-2-1` (ALL APPLICATION PACKAGES)
  und `S-1-15-2-2` passen nicht.
- **Erlaubnis:** Windows `{sid, appcontainer_sid}`, das Paar gilt nur genau so: `appcontainer_sid: null` erlaubt nur
  Prozesse außerhalb eines Containers. So gibt der Aufrufer die erwartete Package-SID an. Die Package-SID gilt je Person
  und Projekt, nicht je Sitzung; zwei Läufe im selben Projekt teilen sie (Windows-Einschluss, Frage 11 gemessen). Ein
  Token mit Restricting SIDs passt auf keine Erlaubnis.
  Unix `{uid, gid?}`; ist `gid` angegeben, muss die primäre gid gleich sein.
- **Peer:** das Ergebnis der Messung (Abschnitt Peer).
- **Hallo:** die 4 Byte `pk1` und LF. Der Client sendet sie nach seiner Prüfung des Servers, der Server antwortet mit
  denselben 4 Byte, wenn er annimmt. Sonst schließt er ohne Antwort. Das Hallo ist kein Nutzbyte.
  Nachtrag (Projektentscheid, 25.11.2026): alt: „Der Client sendet sie nach seiner Prüfung des Servers.“ neu: Der Client
  sendet sie nach seiner Prüfung des Servers, außer er verbindet über `verbinden_ohne_hallo` (Abschnitt Client verbinden).
- **Dienst-SID:** die SID des virtuellen Dienstkontos `NT SERVICE\<name>`, mit `Sid::dienst("<name>")` berechnet (Abschnitt
  Auskunft ohne Verbindung).

## Schnittstelle (Rust, Skizze)

```rust
pub struct ServerVorgabe {
    pub name: Kanalname,                 // Kennungsform
    pub erlaubt: Vec<Erlaubnis>,         // 1..=64, ohne Doppel, alle von der Art des Systems
    pub instanzen: u8,                   // 1..=64 gleichzeitige Verbindungen
    pub hallo_frist: Duration,           // 1 ms ..= 60 s, Vorgabe 2 s
    pub prozess_pflicht: bool,           // Vorgabe false
    pub job: Option<JobBezug>,           // nur Windows, optional: Handle des Jobs des Laufs; ohne Job ist im_job null
    pub unix: Option<UnixOrt>,           // Pflicht unter Unix, unter Windows verboten
}
pub struct UnixOrt { pub ordner: PathBuf, pub modus: SocketModus }   // 0600 | 0660 | 0666
pub enum Erlaubnis { Windows { sid: Sid, appcontainer_sid: Option<Sid> }, Unix { uid: u32, gid: Option<u32> } }

impl Server {
    pub fn anlegen(v: ServerVorgabe) -> Result<Server, Fehler>;
    pub fn annehmen(&self) -> Result<Annahme, Fehler>;      // blockiert; aus bis zu `instanzen` Threads zugleich
}
pub enum Annahme { Vorlaeufig(Vorlaeufig), Abgewiesen(Ereignis) }
impl Vorlaeufig {                                           // Haken des Aufrufers, noch kein Byte zurück
    pub fn peer(&self) -> &Peer;
    pub fn prozess(&self) -> Option<&Prozessbindung>;
    pub fn bestaetigen(self) -> Result<Verbindung, Fehler>; // erst jetzt sendet der Server das Hallo
    pub fn ablehnen(self, grund: Aufrufergrund) -> Ereignis; // schließt ohne Antwort
}
pub struct Aufrufergrund(Kennung);                          // wird im Ereignis zu "aufrufer:<kennung>"

pub struct ClientVorgabe { pub name: Kanalname, pub erwartet: Kennung, pub frist: Duration, pub unix_ordner: Option<PathBuf> }
pub fn verbinden(v: &ClientVorgabe) -> Result<Verbindung, Fehler>;

impl Verbindung { pub fn peer(&self) -> &Peer; pub fn prozess(&self) -> Option<&Prozessbindung>; }  // dazu Read und Write
pub struct Prozessbindung { pub pid: u32, pub startzeit: Option<u64> }  // privat dazu: Handle, pidfd oder Audit-Token
#[cfg(target_os = "linux")] impl Verbindung { pub fn pidfd(&self) -> BorrowedFd<'_>; }
pub struct Fehler { pub code: Code, pub os_fehler: Option<i32> }

// Nachtrag 25.11.2026 (Projektentscheid, 25.11.2026), Einzelheiten in den genannten Abschnitten:
impl Server { pub fn bei_abweisung(&mut self, haken: impl Fn(&Ereignis) + Send + Sync + 'static); }  // Annehmen und Messen
impl Verbindung { pub fn lesefrist(&mut self, frist: Option<Duration>); }                          // Lesen nach dem Handschlag
impl Verbindung { pub fn token_pruefen(&mut self) -> Result<(), Fehler>; }                         // macOS: Token seit accept gleich
#[cfg(unix)] pub fn geerbte_sockets_pruefen() -> Result<(), Fehler>;                                // Startprüfung eines Rollenprogramms
pub fn verbinden_ohne_hallo(v: &ClientVorgabe) -> Result<Verbindung, Fehler>;                      // Client verbinden
pub fn eigene_sid() -> Result<Sid, Fehler>;                                                        // Auskunft ohne Verbindung
impl Sid { pub fn dienst(name: &str) -> Result<Sid, Fehler>; }                                     // Auskunft ohne Verbindung
```

- Die Schnittstelle ist ohne `unsafe` nutzbar; der Aufrufer darf `#![forbid(unsafe_code)]` setzen. Die Bibliothek kapselt
  Win32 über `windows-sys` und die Unix-Aufrufe über `libc`. Beide stehen unter `MIT OR Apache-2.0` (gelesen am 20.11. aus
  `Cargo.toml` von `windows-sys` 0.61.2 und `libc` 0.2.191 im lokalen Cargo-Speicher). Alle Win32-Funktionen dieses
  Vertrags gibt es in `windows-sys` 0.61.2 (gesucht: `CreateNamedPipeW`, `GetNamedPipeClientProcessId`,
  `ImpersonateNamedPipeClient`, `OpenThreadToken`, `GetTokenInformation` mit `TokenAppContainerSid`, `RevertToSelf`,
  `GetSecurityInfo`, `ConvertStringSecurityDescriptorToSecurityDescriptorW`, `GetProcessTimes`, `IsProcessInJob`,
  `PIPE_REJECT_REMOTE_CLIENTS`, `FILE_FLAG_FIRST_PIPE_INSTANCE`). In `libc` 0.2.191 stehen `SO_PEERPIDFD`,
  `LOCAL_PEERPID` und `LOCAL_PEERTOKEN`.
- Die Ausnahme E1 (`unsafe` nur im Teil `sys` für Windows, `src/sys/windows.rs`) gilt auch für macOS: `unsafe` steht dort nur in
  `src/sys/macos.rs`, mit `#[allow(unsafe_code)]` nur an diesem Modul, einem SAFETY-Kommentar an jedem `unsafe`, geprüften Längen
  und Rückgaben (jeder Fehler ist eine Ablehnung) und der Quelle jeder `extern`-Deklaration (Header im SDK mit Fassung)
  (Entscheid des Orchestrators, 16.12.2026).
- Die Bibliothek schreibt kein Protokoll und keine Datei außer dem Socket. Sie liest keine Umgebungsvariable. Sie beendet
  den Prozess nie, mit einer Ausnahme: Scheitert `RevertToSelf`, bricht sie ab (`abort`), weil der Thread sonst mit der
  Kennung des Clients weiterliefe.
- Exitcodes gibt es nicht; es ist eine Bibliothek. Ein Programm, das sie nutzt, bildet `pk.name_belegt` und
  `pk.ordner_rechte` auf Exit 74 ab wie der Such-Socket (Vorschlag).

Die Vorgaben und den Peer als JSON beschreibt `peerkanal.schema.json` (`$defs/server_vorgabe`, `client_vorgabe`, `peer`,
`ereignis`). So sehen die Fälle sie, und so darf ein Aufrufer sie in seine Einstellungen oder sein Protokoll übernehmen.

## Server anlegen

Prüfreihenfolge. Die erste Verletzung beendet `anlegen`; was am Namen oder Pfad liegt, bleibt unverändert.

1. `pk.vorgabe_ungueltig`: Vorgabe nicht in der Form des Schemas, oder eine Erlaubnis passt nicht zum System (SID unter
   Unix, uid unter Windows), `unix` fehlt unter Unix oder steht unter Windows, `job` unter Unix.
2. `pk.ordner_rechte` (Unix): Der Ordner fehlt, ist kein Ordner, ist ein Link (`lstat`), gehört nicht der eigenen
   effektiven uid oder hat nicht genau den Modus 0700. Die Bibliothek legt den Ordner nie an und ändert seine Rechte nie.
3. `pk.pfad_zu_lang` (Unix): `<ordner>/<name>.sock` hat mindestens so viele Byte wie `sun_path` fasst (macOS 104,
   Linux 108; das NUL zählt mit). Also höchstens 103 bzw. 107 Byte.
4. `pk.name_belegt`: Windows: `CreateNamedPipeW` mit `FILE_FLAG_FIRST_PIPE_INSTANCE` scheitert mit Fehler 5 oder 231.
   Unix: Am Pfad liegt irgendetwas, auch ein verwaister Socket, eine Datei oder ein Link. Kein Rückfall: kein Löschen,
   kein zweiter Name, keine Instanz ohne das Flag. Einen verwaisten Socket räumt der Aufrufer, der ihn kennt.
5. `pk.anlegen_fehlgeschlagen`: jeder andere Fehler des Systems, mit `os_fehler`.

**Windows.** `CreateNamedPipeW` mit `PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED`,
`PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_REJECT_REMOTE_CLIENTS`, `nMaxInstances = instanzen`, und dieser
Sicherheitsbeschreibung:

- Besitzer: die eigene Token-User-SID des Servers.
- DACL geschützt (`D:P`, keine Vererbung). Eine ACE `0x0012019F` für die eigene SID (Lesen, Schreiben und
  `FILE_CREATE_PIPE_INSTANCE` 0x4). Für jede andere erlaubte SID und für jede Package-SID aus der Liste eine ACE
  `0x0012019B` (dasselbe ohne 0x4). Für einen AppContainer gilt die Schnittmenge aus der ACE seiner Person und der ACE
  seiner Package-SID, also höchstens `0x0012019B`, auch wenn die Person die eigene SID des Servers ist (Such-Pipe).
- Trägt die Liste eine Package-SID, bekommt die Instanz das Label `S:(ML;;NW;;;LW)`. Ohne Package-SID setzt die Bibliothek
  kein Label. Nachtrag 24.11.2026 (gemessen in der Windows-VM, Server unter einem Admin- und unter einem Standardkonto):
  Ein AppContainer schreibt auch an einer Instanz ohne dieses Label. alt: „ohne dieses Label verweigert das vorgegebene
  Label Medium ihm das Schreiben (hergeleitet)“. Das Label bleibt Vorgabe, weil es nichts öffnet, was die DACL nicht schon
  erlaubt; ein Einheitstest prüft, dass die Bibliothek es setzt.
- Die ganze Beschreibung als SDDL, Beispiel Such-Pipe: `O:<eigene>D:P(A;;0x12019F;;;<eigene>)(A;;0x12019B;;;<package>)S:(ML;;NW;;;LW)`.
- Nie eine ACE für `S-1-1-0` (Everyone), `S-1-5-11` (Authenticated Users), `S-1-5-32-545` (Users), `S-1-5-32-544`,
  `S-1-5-4` (Interactive), `S-1-5-2` (Network), `S-1-5-7` (Anonymous), `S-1-15-2-1`, `S-1-15-2-2`.
- **Der Name bleibt belegt.** Bevor eine verbundene Instanz an den Aufrufer geht, legt die Bibliothek die nächste
  wartende Instanz an, solange `instanzen` es zulässt. Ist die Grenze erreicht, bleibt die verbundene Instanz der Halter des
  Namens. Weitere Instanzen darf nur die eigene SID anlegen (die DACL gibt anderen kein `FILE_CREATE_PIPE_INSTANCE`).
- **Flush vor dem Trennen** (Projektentscheid, 25.11.2026; gebaut am 25.11.2026, Windows). Vor jedem `DisconnectNamedPipe` ruft die
  Bibliothek `FlushFileBuffers` auf dem Handle der Instanz auf, mit einer Frist. Die Frist ist die `hallo_frist` der
  Server-Vorgabe (Vorgabe 2000 ms; sie entspricht der üblichen `frist` des Clients von 2000 ms in den Fällen). Läuft die
  Frist ab, trennt die Bibliothek trotzdem. Wie sie die Frist umsetzt, bleibt ihr überlassen; der Aufrufer wartet höchstens
  diese Frist. Das gilt für jedes Trennen einer Instanz: Fallenlassen der `Verbindung`, Ablehnung nach Schritt 3 bis 6 und
  `ablehnen`. Grund: `DisconnectNamedPipe` verwirft Bytes, die der Client noch nicht gelesen hat. Ein Server, der direkt nach
  `bestaetigen()` die `Verbindung` fallen lässt, nähme dem Client sonst das Hallo `pk1` weg; `FlushFileBuffers` kehrt erst
  zurück, wenn der Client alles gelesen hat. Bei einer Ablehnung liegt kein Byte für den Client bereit, der Flush kehrt sofort
  zurück. Unter Unix gibt es keinen Flush (hergeleitet: `close` liefert bereits gesendete Bytes noch aus). Fall und Gegenprobe:
  `d-flush-vor-trennen-windows` (der Server lässt sofort fallen, der Client bekommt `pk1`; Teil 1 mit einem rohen Client, der
  erst 300 ms nach dem Hallo liest, ist ohne den Flush rot) und `d-flush-frist-windows` (der Client liest nie, der Server
  trennt nach der Frist). Gemessen auf einer Windows-VM am 25.11.2026: `d-flush-vor-trennen-windows` Teil 1 100 von 100 Läufen
  grün, Teil 2 100 von 100, `peer.pid` null in 0 Läufen; `d-flush-frist-windows` trennt nach 2006 ms. Mit dem Mutanten ohne
  Leeren sind Teil 1 (0 von 100) und `d-flush-frist-windows` (0 ms) rot; mit dem Mutanten ohne Frist trennt er nach 3999 ms und ist rot.

**Zugriffsmaske des Clients.** Der Client öffnet mit `GENERIC_READ | FILE_WRITE_DATA`, nie mit `GENERIC_WRITE`.
Grund: Er fordert nur die Rechte an, die er braucht; `GENERIC_WRITE` enthält `FILE_APPEND_DATA` (0x4, an der Pipe
`FILE_CREATE_PIPE_INSTANCE`), das die DACL anderen als dem Server nicht gibt. Nachtrag 24.11.2026 (gemessen in der
Windows-VM, Server unter einem Admin- und unter einem Standardkonto): Ein Client mit `GENERIC_READ | GENERIC_WRITE` öffnet
die Instanz trotzdem ohne Fehler. alt: „der Aufruf scheiterte dann mit Fehler 5“. Die Sperre gegen fremde Instanzen liegt
beim Anlegen (`CreateNamedPipeW`, S3), nicht beim Öffnen; warum das Öffnen 0x4 nicht prüft, ist nicht untersucht. Fassung 1
kennt nur den Bytemodus. Braucht ein Aufrufer später
den Nachrichtenmodus (`SetNamedPipeHandleState`), kommt `FILE_WRITE_ATTRIBUTES` dazu (in `0x0012019B` enthalten;
hergeleitet, in der VM zu messen).

**Unix.** `socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC)`, `bind`, dann `chmod` auf den Modus der Vorgabe, erst danach
`listen`. Zwischen `bind` und `chmod` erreicht den Socket niemand sonst, denn der Ordner ist 0700. Modus 0600 bei gleicher
Kennung von Server und Client; 0660 nur mit gid in der Erlaubnis; 0666 nur, wenn der Einschluss dem Client eine eigene
Kennung gibt und nur der Socket gebunden ist (wie Such-Socket, Drehbuch E3). Unter Linux setzt die Bibliothek
`SO_PASSCRED` nicht und braucht es nicht. Beim Ende des Servers (`Drop`) löscht sie den Socket, wenn Inode und Gerät noch
die eigenen sind.

## Annehmen und Messen

Je Verbindung in dieser Reihenfolge. Jede Ablehnung schließt die Verbindung und gibt `Annahme::Abgewiesen(Ereignis)`
zurück. Die Bibliothek liest bis dahin genau die 4 Byte des Hallos und sendet nichts. Jede Stufe hat feste Gründe für
das Feld `grund` des Ereignisses, in der genannten Reihenfolge. Von außen sieht der Client nur: Verbindung ohne Antwort
geschlossen (`pk.abgewiesen`).

1. **Verbindungszeitpunkt** festhalten. Windows: Rückkehr von `ConnectNamedPipe`. Unix: Rückkehr von `accept`.
2. **Prozess binden**, sofort. Windows: `GetNamedPipeClientProcessId`, dann `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)`
   und `GetProcessTimes`. Linux: `SO_PEERCRED` (pid, uid, gid) und `SO_PEERPIDFD`; Startzeit aus `/proc/<pid>/stat`
   Feld 22, gelesen, während die pidfd gehalten wird. macOS: `LOCAL_PEERCRED` (uid, primäre gid), `LOCAL_PEERPID`,
   `LOCAL_PEERTOKEN` (Audit-Token mit pidversion), Startzeit über `proc_pidinfo`. Im selben Schritt das Programm:
   Windows `QueryFullProcessImageNameW` am Handle; Linux `readlink /proc/<pid>/exe`, danach prüft die Bibliothek an der
   pidfd, dass der Prozess noch lebt; macOS `proc_pidpath` und die Code-Signatur über das Audit-Token
   (`SecCodeCopyGuestWithAttributes` mit `kSecGuestAttributeAudit`, dann Kennung, Team-ID und `SecCodeCheckValidity`)
   sowie das Sandbox-Kennzeichen (`sandbox_check_by_audit_token`). Was sich nicht messen lässt, ist `null`. `null` heißt nie
   Durchlass: Jede Entscheidung über eine Rolle läuft über `rolle::pruefen` mit `Rollenmessung::aus_peer`, das jeden fehlenden
   Wert ablehnt; belegt mit `rolle-unmessbar` und dem Test `ein_peer_ohne_messung_kommt_nie_durch` (Entscheid des
   Orchestrators, 16.12.2026).
3. **`pk.hallo_ungueltig`:** Binnen `hallo_frist` kommen nicht genau die 4 Byte des Hallos. Unter Windows muss der
   Server vor dem Impersonieren lesen (sonst Fehler 1368, gemessen 18.11.); darum steht das Hallo vor der Messung der
   Kennung. Das Ereignis trägt unter Windows `peer: null`, unter Unix den Peer aus Schritt 2. Die empfangenen Bytes stehen
   nie im Ereignis. Gründe: `pk.hallo_fehlt` (Frist oder Ende der Verbindung vor vier passenden Byte), `pk.hallo_falsch`.
   Nachtrag (Projektentscheid, 25.11.2026): alt: `pk.hallo_fehlt` galt für die Frist; was bei einem Ende der Verbindung
   vor vier Byte gilt, stand nicht im Vertrag. neu: Sind die empfangenen Bytes kein Anfang von `pk1` LF, gilt
   `pk.hallo_falsch`, sobald sie da sind (auch bei weniger als vier Byte und auch, wenn die Verbindung danach endet). Endet
   die Verbindung oder die Frist, bevor vier passende Byte da sind, gilt `pk.hallo_fehlt`. Beispiele: leer, `p`, `pk` und
   `pk1` mit Ende oder Frist gelten als `pk.hallo_fehlt`; `x`, `pq`, `pk1` mit einem anderen vierten Byte als LF (etwa
   CR) und `GET /` gelten als `pk.hallo_falsch`. Fälle: `n-hallo-ende-nach-pk`, `n-hallo-ende-ohne-byte`,
   `n-hallo-falscher-anfang`; `n-hallo-fehlt` und `n-hallo-falsch` bleiben unverändert.
4. **`pk.peer_unmessbar`:** Die Kennung lässt sich nicht messen. Windows: `ImpersonateNamedPipeClient`, `OpenThreadToken`,
   `GetTokenInformation` mit `TokenUser` und `TokenAppContainerSid`, danach sofort `RevertToSelf`. Unix: `SO_PEERCRED`
   bzw. `LOCAL_PEERCRED` scheitert. Ebenso, wenn `prozess_pflicht` gilt und Schritt 2 scheiterte, oder wenn `job` gesetzt
   ist und `IsProcessInJob` nicht antwortet. Gründe: `pk.messung_gescheitert`, `pk.prozess_nicht_offen`, `pk.job_unbekannt`.
5. **`pk.prozess_gewechselt`:** Der gebundene Prozess ist nicht der, der verbunden hat. Linux: Die pidfd meldet einen
   beendeten Prozess, oder `/proc/<pid>` gehört nicht mehr zu ihr. macOS: Die pidversion aus dem Audit-Token passt zu
   keinem lebenden Prozess dieser pid. Windows: Die Startzeit des geöffneten Prozesses liegt nach dem
   Verbindungszeitpunkt, oder der Prozess ist schon beendet (`GetExitCodeProcess` nicht `STILL_ACTIVE`). Konnte Schritt 2
   den Prozess nicht öffnen und gilt `prozess_pflicht` nicht, entfällt diese Prüfung, und `startzeit` ist `null`.
   Gründe: `pk.prozess_beendet`, `pk.startzeit_weicht_ab`, `pk.pidversion_weicht_ab`.
6. **`pk.kennung_nicht_erlaubt`:** Die gemessene Kennung steht nicht in `erlaubt`. Windows: zuerst `pk.eingeschraenkt`
   (das Token trägt Restricting SIDs, `IsTokenRestricted`), dann `pk.sid_nicht_erlaubt` (keine Erlaubnis mit dieser SID),
   dann `pk.appcontainer_falsch` (keine Erlaubnis mit diesem Paar aus `sid` und `appcontainer_sid`); ein Prozess im
   Container gilt nie als die Person ohne Container. Unix: `pk.uid_nicht_erlaubt`, dann `pk.gid_falsch`.
7. **Haken des Aufrufers (Nachtrag 5).** `annehmen` gibt `Annahme::Vorlaeufig` zurück, noch ohne ein Byte an den Client.
   Der Aufrufer prüft über `peer()` und `prozess()`, etwa die Sitzung beim Plattformdienst `peer`. Während des Hakens
   hält die Bibliothek die Prozessbindung (Handle, pidfd, Audit-Token). `bestaetigen()` sendet das Hallo zurück und
   übergibt die `Verbindung`. `ablehnen(grund)` schließt ohne Antwort und gibt das Ereignis mit Code
   `pk.aufrufer_abgewiesen` und Grund `aufrufer:<kennung>` zurück (Kennungsform, etwa `aufrufer:sitzung-fremd`). So geht
   er unverändert in `kanal.abgewiesen` (Vertrag 5). Wird `Vorlaeufig` ohne Entscheidung fallen gelassen, schließt die
   Bibliothek ebenfalls ohne Antwort. Es gibt dann kein Ereignis, weil niemand es annimmt. Dauert der Haken länger als
   die `frist` des Clients, meldet der Client `pk.abgewiesen`. Grund für den Haken: Ohne ihn sähe ein Lauf einer
   anderen Sitzung im selben Projekt erst das Hallo und dann das Ende. Er erführe so, dass er bis zur Listenprüfung
   gekommen ist. Jeder Aufrufer geht durch den Haken. Wer nichts weiter prüft, ruft sofort `bestaetigen()`.

Danach ergibt ein Fehler beim Lesen oder Schreiben `pk.io` mit `os_fehler`.

**Reihenfolge von Ereignis und Ende (Projektentscheid, 25.11.2026).** `Server::bei_abweisung(haken)` setzt einen Haken für
Ereignisse; ein späterer Aufruf ersetzt ihn. Bei jeder Ablehnung (Schritt 3 bis 6 und `Vorlaeufig::ablehnen`) baut die
Bibliothek zuerst das Ereignis, ruft den Haken mit ihm, trennt danach die Verbindung (unter Windows mit dem Flush des
Abschnitts Windows) und gibt erst dann dasselbe Ereignis zurück (`Annahme::Abgewiesen` bzw. Rückgabe von `ablehnen`).
alt: „Jede Ablehnung schließt die Verbindung und gibt `Annahme::Abgewiesen(Ereignis)` zurück“, die Reihenfolge von Ende
und Rückgabe stand nicht fest. neu: Ereignis, dann Ende, dann Rückgabe. Grund: Wer seine Protokollzeile im Haken schreibt,
hat sie, bevor der Client das Ende sieht. Der Haken läuft auf dem Faden von `annehmen` bzw. `ablehnen` und soll bald
zurückkehren; solange er läuft, ist die Verbindung noch nicht getrennt. Ohne Haken bleibt es bei der Rückgabe. Wird
`Vorlaeufig` ohne Entscheidung fallen gelassen, gibt es kein Ereignis und keinen Aufruf des Hakens (Schritt 7). Fälle:
`n-ereignis-vor-dem-trennen` (Ablehnung der Bibliothek) und `n-ereignis-vor-dem-trennen-aufrufer` (`ablehnen`).

**Lesefrist (Projektentscheid, 25.11.2026).** `Verbindung::lesefrist(&mut self, Option<Duration>)` begrenzt jedes folgende
Lesen auf der Verbindung, auf der Server- wie auf der Clientseite und auf allen Systemen gleich. Läuft die Frist ab, ohne
dass ein Byte kam, endet das Lesen mit einem `io::Error` der Art `io::ErrorKind::TimedOut`; die Verbindung bleibt offen,
ein späteres Lesen darf weitergehen. `None` liest ohne Frist und ist der Startwert. Die Frist gilt für jedes Lesen einzeln,
nicht für alle zusammen, und gilt bis zum nächsten Aufruf von `lesefrist`. Das Ende der Gegenseite bleibt ein Lesen mit
0 Byte, nicht `TimedOut`. Schreiben begrenzt sie nicht. Alle anderen Fehler beim Lesen bleiben `pk.io` mit `os_fehler`. Fall:
`d-lesefrist`.

**Was der Server nicht sieht.** Lehnt schon das System ab (DACL, `PIPE_REJECT_REMOTE_CLIENTS`, Ordner 0700), kommt keine
Verbindung an, und es gibt kein Ereignis. Die Liste bleibt trotzdem Pflicht: Sie trennt, was die DACL nicht trennt (das
Paar mit Package-SID; Unix bei 0666).

**Messung durch einen Dienst unter `NT SERVICE`.** Ein solcher Dienst darf den Prozess der Person nicht öffnen (gemessen
18.11., win-bfe Teil c). Dann ist `startzeit` `null` und `im_job` `null`. Die Kennung kommt dennoch sicher aus dem
impersonierten Token (100 von 100, gemessen 18.11.). Wer Startzeit oder Job braucht, setzt `prozess_pflicht` und läuft so,
dass er den Prozess öffnen darf (Nachtrag 29.11.2026: Den Griff des Jobs eines Laufs hält unter Windows nur der
Plattformdienst, `rust/spec/windows-einschluss/` und Vertrag `dienst` 21a; der Modellweg fragt ihn mit `peer`,
`rust/spec/modellweg/` 17a.3; alt: Modellweg: der Dienst, der den Job hält). Der Server braucht
`SeImpersonatePrivilege` nicht für diese Messung: Er impersoniert erst nach dem ersten Lesen, und der Client gibt nur die Stufe
Identifikation (`SECURITY_IDENTIFICATION`); diese Stufe gibt Windows auch ohne das Recht. Gemessen am 03.12.2026 in der Windows-VM:
`wb-halter` als Dienst mit nur `SeChangeNotifyPrivilege` beantwortete 100 von 100 Verbindungen mit Peer-Messung (Halter-Vertrag
`rust/spec/halter/`, Abschnitt 2.2a, „Dienstlauf“, und OPEN 48). Das gilt nur für die Stufe Identifikation nach dem ersten Lesen,
wie der Halter sie nutzt; ein Server, der mehr als Identifikation braucht oder vor dem Lesen impersoniert, ist nicht gemessen.
alt: „Der Server braucht `SeImpersonatePrivilege`; virtuelle Dienstkonten haben es.“

## Peer

| Feld | Windows | Linux | macOS |
|---|---|---|---|
| `system` | `windows` | `linux` | `macos` |
| `sid` | Text, `TokenUser` des impersonierten Tokens | `null` | `null` |
| `appcontainer_sid` | Text aus `TokenAppContainerSid`, `null` außerhalb eines Containers | `null` | `null` |
| `uid`, `gid` | `null` | aus `SO_PEERCRED` | aus `LOCAL_PEERCRED` (gid = erste Gruppe) |
| `pid` | `GetNamedPipeClientProcessId` | `SO_PEERCRED` | `LOCAL_PEERPID` |
| `startzeit` | u64, `FILETIME` der Erzeugung, oder `null` | u64, Feld 22 von `/proc/<pid>/stat` (Takte seit Systemstart) | u64, Mikrosekunden seit 1970 aus `proc_pidinfo`; gibt `PROC_PIDTBSDINFO` keinen Wert (anderes Konto), `p_uniqueid` aus `PROC_PIDUNIQIDENTIFIERINFO` (Entscheid des Orchestrators, 16.12.2026; alt: „oder `null`“); sonst `null` |
| `im_job` | bool, `IsProcessInJob` gegen `job`; `null` ohne `job` oder ohne Prozess | `null` | `null` |
| `programm` | Bildpfad aus `QueryFullProcessImageNameW`, oder `null` | `/proc/<pid>/exe`, oder `null` | `proc_pidpath`, oder `null` |
| `signatur` | `null` | `null` | `{kennung, team_id, gueltig}` aus dem Audit-Token, oder `null` ohne Signatur |
| `eingeschraenkt` | bool: Token mit Restricting SIDs | `null` | `null` |
| `sandbox` | `null` | `null` | bool: Prozess unter Sandbox (Seatbelt) |

**Was in die Bibliothek gehört (Nachtrag 3).** Programm, Signatur, Restricting SIDs und Sandbox-Kennzeichen sind
Messungen am gebundenen Prozess oder am Token. Sie gehören darum in den Peer-Wert; nur die Bibliothek hält Handle,
pidfd und Audit-Token zum richtigen Zeitpunkt. Die Entscheidung bleibt beim Aufrufer (Grundsatz 8): Die Bibliothek weist
von sich aus nur Restricting SIDs ab (`pk.eingeschraenkt`), weil dieselbe SID sonst als die Person durchginge. Ein Sandbox-Kennzeichen weist sie
nicht ab; Such-Socket und Stelle erwarten den Agenten unter Seatbelt als Client. Rolle aus Programm oder Signatur, und
„Agent immer abweisen“, entscheidet der Halter.

**Grenzen der Programmmessung (hergeleitet).** Ein Dienst unter `NT SERVICE` öffnet den Prozess der Person nicht (gemessen
18.11.); dann ist `programm` `null`. Unter Linux ist `/proc/<pid>/exe` eines Prozesses mit `PR_SET_DUMPABLE 0` oder einer
fremden uid nur für root lesbar; dann ist `programm` `null` (Fall `n-programm-linux`).

**Rolle des Halters aus der gid (Nachtrag 25.11.2026, Projektentscheid, 25.11.2026).** Unter Linux trägt der Unix-Peer schon in
Fassung 1 `gid` aus `SO_PEERCRED`; das ist die **effektive** gid zum Zeitpunkt des `connect` (unix(7); Fassung 2, Annahme P2-1). Der
Halter nimmt die Rolle eines Peers unter Linux aus dieser effektiven gid (Halter-Vertrag 2.3 und 2.3a: die gid einer Rollengruppe aus
`halter.json`), nicht mehr aus `programm`. alt: „Rolle aus Programm oder Signatur […] entscheidet der Halter“ galt unter Linux für
`programm`. Grund: Ein Rollenprogramm mit `PR_SET_DUMPABLE 0` (der Modellweg) zeigt kein `programm`; die gid bleibt. Die Bibliothek
ändert dafür nichts; `programm` bleibt ein Messwert des Peers.

`startzeit` ist nur auf derselben Maschine im selben Systemlauf vergleichbar; der Aufrufer vergleicht nur auf Gleichheit.
Die PID allein ist kein Identitätsbeweis; sie gilt nur zusammen mit dem sofort gebundenen Prozess und der Startzeit
(Nachtrag 1, Punkt 2). Eine Session-ID gibt es nicht (Nachtrag 1, Punkt 3).

**Ereignis:** `{"ereignis": "abgewiesen", "kanal": <name>, "code": <Code aus Schritt 3 bis 7>, "grund": <fester Grund dieses Codes>, "peer": <Peer oder null>}`.
Die Gründe tragen die Vorsilbe `pk.` und gehen unverändert in die Zeilenart `kanal.abgewiesen` aus Vertrag 5 (Stand vom
20.11.2026). Es gibt eine Liste für alle Nutzer, mit `code` als Gruppe:

| Code | Gründe in Prüfreihenfolge |
|---|---|
| `pk.hallo_ungueltig` | `pk.hallo_fehlt`, `pk.hallo_falsch` |
| `pk.peer_unmessbar` | `pk.messung_gescheitert`, `pk.prozess_nicht_offen`, `pk.job_unbekannt` |
| `pk.prozess_gewechselt` | `pk.prozess_beendet`, `pk.startzeit_weicht_ab`, `pk.pidversion_weicht_ab` |
| `pk.kennung_nicht_erlaubt` | `pk.eingeschraenkt`, `pk.sid_nicht_erlaubt`, `pk.appcontainer_falsch`, `pk.uid_nicht_erlaubt`, `pk.gid_falsch` |
| `pk.aufrufer_abgewiesen` | `aufrufer:<kennung>`, vom Aufrufer gewählt (Schritt 7) |

**Prozessbindung für Dritte.** `Verbindung::prozess()` gibt die Bindung heraus: `pid`, `startzeit` und den gehaltenen
Bezug (Windows das Prozess-Handle, Linux die pidfd, macOS das Audit-Token). Die Bibliothek hält den Bezug, solange die
Verbindung lebt. Fragt der Aufrufer einen anderen Dienst nach dieser pid (Such-Pipe: Plattformdienst `peer`, pid zu
Sitzung), gibt er **pid und startzeit** mit; der Dienst öffnet den Prozess selbst und antwortet nur, wenn dessen Startzeit
gleich ist. Grund: Ein Handle oder eine pidfd lässt sich nicht ohne zusätzliche Rechte in einen anderen Prozess reichen
(`DuplicateHandle` braucht ein Handle auf den Zielprozess, unter Linux ginge `SCM_RIGHTS` nur über einen Unix-Socket).
Die Startzeit ist ein Wert, den der Dienst selbst nachprüft. Solange die Verbindung lebt, hält die Bibliothek unter Windows
das Handle offen; eine pid mit offenem Handle vergibt Windows nicht neu (hergeleitet aus der Win32-Doku, nicht gemessen).
So ist zwischen Messung und Frage keine Wiederverwendung möglich, und eine spätere wird an der Startzeit erkannt. Ist
`startzeit` `null` (Prozess nicht öffenbar), taugt die pid nicht für eine solche Frage; der Aufrufer setzt dann
`prozess_pflicht`.
Der Aufrufer schreibt es in sein Protokoll. Die Bibliothek gibt jede Ablehnung als Ereignis zurück, die nach dem System
ankam; keine bleibt still.

## Client verbinden (Gegenrichtung)

Prüfreihenfolge:

1. `pk.vorgabe_ungueltig`: Form des Schemas, `erwartet` passt nicht zum System, `unix_ordner` fehlt unter Unix.
2. `pk.nicht_erreichbar`: Kein Server unter dem Namen, oder alle Instanzen belegt bis zum Ende von `frist`. Windows:
   Fehler 2, oder 231 nach `WaitNamedPipeW` bis `frist`. Unix: `ENOENT`, `ECONNREFUSED`, oder `EAGAIN` bis `frist`.
3. `pk.zugriff_verweigert`: Das System lehnt ab (Windows Fehler 5 an der DACL oder ein entfernter Client; Unix `EACCES`).
4. `pk.server_unmessbar`: Die Kennung des Servers lässt sich nicht lesen.
5. `pk.falscher_server`: Windows: Der **Besitzer der Pipe-Instanz** (`GetSecurityInfo` auf den eigenen Handle,
   `OWNER_SECURITY_INFORMATION`) ist nicht die erwartete SID. Nicht über `GetNamedPipeServerProcessId` und
   `OpenProcess`; das scheitert für die Person gegen einen Dienst unter `NT SERVICE` mit Fehler 5 (gemessen 18.11.,
   A115). Unix: uid des Servers aus `SO_PEERCRED`/`LOCAL_PEERCRED` ist nicht die erwartete. In beiden Fällen sendet der
   Client kein Byte, auch kein Hallo.
6. `pk.abgewiesen`: Der Server schließt nach dem Hallo ohne Antwort, oder seine Antwort kommt nicht binnen `frist`.

Windows öffnet mit `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION`: Der Server darf die Kennung des Clients lesen, aber
nicht in dessen Namen handeln. Der Peer am Client trägt die Besitzer-SID als `sid`, `pid` aus
`GetNamedPipeServerProcessId`, `startzeit` und `programm` `null`. Die Bibliothek liest `pid` direkt nach der
Besitzerprüfung, vor dem ersten Byte. Grund: Ein Server darf die Verbindung direkt nach seiner Antwort fallen lassen
(Entscheid 6); läse der Client die `pid` erst nach dem Hallo, hätte der Server die Instanz unter Umständen schon verlassen,
und `pid` wäre `null` (gemessen: 1 von 100 Läufen in `d-flush-vor-trennen-windows`, vor der Korrektur).
Unter Unix misst der Client den Server wie Schritt 2
(uid, pid, Startzeit, Programm, unter macOS die Signatur). Weitere Prüfungen (Programm, Signatur) macht der Aufrufer nach
`verbinden` und vor dem ersten Nutzbyte.

**Grenze:** Läuft der Server unter der SID der Person, beweist der Besitzer nur „ein Prozess der Person“. Echte Trennung
gibt es nur gegen einen Server unter eigenem Konto (Dienst, Halter, Stelle). Ob ein Prozess im AppContainer der Person eine
Pipe mit diesem Namen anlegen kann, ist nicht gemessen (Offen 2).

**Client ohne Hallo (Projektentscheid, 25.11.2026).** `verbinden_ohne_hallo(&ClientVorgabe)` ist der Weg für einen Server,
der kein `pk1` spricht (etwa die Steuer-Pipe eines Dienstes). Er prüft den Besitzer der Instanz genau wie `verbinden`: die
Schritte 1 bis 5 sind dieselben, die Codes sind dieselben, und vor der Prüfung geht kein Byte hinaus (0 Byte). Danach sendet
er kein `pk1` und wartet auf keine Antwort: Schritt 6 entfällt, `pk.abgewiesen` kommt nicht vor, und die `Verbindung` ist ein
Bytestrom, dessen erstes Byte das des Aufrufers ist. Die Codes in dieser Reihenfolge: `pk.vorgabe_ungueltig`,
`pk.nicht_erreichbar`, `pk.zugriff_verweigert`, `pk.server_unmessbar`, `pk.falscher_server`. `frist` begrenzt nur das Warten
auf eine freie Instanz (Schritt 2). Grenzen: (1) Es gibt keinen Weg ohne erwarteten Besitzer; `ClientVorgabe.erwartet` bleibt
Pflicht. Der Besitzer ist die einzige Prüfung der Gegenseite, und die Bibliothek prüft den Client nicht, denn auf der anderen
Seite steht kein `Server` dieser Bibliothek. (2) Gegen einen `Server` dieser Bibliothek ist der Weg falsch: Dessen erstes
gelesenes Byte wäre das des Aufrufers, also meist `pk.hallo_falsch` (ohne Byte: `pk.hallo_fehlt`). (3) Für einen Dienst unter `NT SERVICE` ist die erwartete SID
`Sid::dienst("<name>")` (Abschnitt Auskunft ohne Verbindung). Fälle: `c-ohne-hallo-windows` und `c-ohne-hallo-unix` (der
Besitzer stimmt: `ok`, 0 Byte vor der Prüfung, kein `pk1`), dazu je als Gegenprobe `c-ohne-hallo-falscher-besitzer-windows`
und `c-ohne-hallo-falscher-besitzer-unix` (`pk.falscher_server`, 0 Byte beim Hörer). Unter Unix prüft der Weg die uid des
Servers wie `verbinden` (hergeleitet aus „genau wie `verbinden`“; die Unix-Seite der Bibliothek gibt es noch nicht).

## Auskunft ohne Verbindung (Nachtrag 25.11.2026)

Zwei Aufrufe messen nur und schaffen weder eine Verbindung noch eine Erlaubnis. Sie sind reine Auskunft; welche Kennung der
Aufrufer in eine Liste schreibt oder als Besitzer erwartet, entscheidet er (Grundsatz 8).

- **Eigene SID (Projektentscheid, 25.11.2026).** `pub fn eigene_sid() -> Result<Sid, Fehler>` gibt die `TokenUser`-SID des
  Tokens des eigenen Prozesses. Ein Aufrufer darf sie als erwarteten Besitzer eines Servers benennen, den dasselbe Konto
  betreibt. Windows: `pk.io` mit `os_fehler`, wenn der Systemaufruf scheitert; `pk.io` ohne `os_fehler`, wenn die SID nicht
  die Form `Sid` hat (etwa `LOCAL SERVICE`, `S-1-5-19`). Linux und macOS: `pk.nicht_unterstuetzt`, ohne `os_fehler` und ohne
  Systemaufruf. Fälle: `k-eigene-sid-windows`, `k-eigene-sid-andere-form-windows`, `k-eigene-sid-unix`.
- **Eigene uid (Entscheid des Orchestrators, 16.12.2026).** Unter Unix gibt `pub fn eigene_uid() -> Result<u32, Fehler>` die
  effektive uid des eigenen Prozesses (`geteuid` über `rustix`, derselbe Weg wie die Prüfung des Ordners), als Gegenstück zu
  `eigene_sid`; unter Windows gibt es die Funktion nicht, und sie erlaubt nichts.
- **Dienst-SID (Projektentscheid, 25.11.2026).** `Sid::dienst("<name>") -> Result<Sid, Fehler>` gibt die SID des
  virtuellen Dienstkontos `NT SERVICE\<name>`: `S-1-5-80-` und fünf Zahlen. Sie entstehen aus SHA-1 über den Namen in
  Großbuchstaben als UTF-16LE; die 20 Byte gelten als fünf 32-Bit-Zahlen, je vier Byte little-endian. Der Name hat die
  Kennungsform, sonst `pk.vorgabe_ungueltig` ohne `os_fehler`. Der Wert ist reine Rechnung ohne Systemaufruf, also auf jedem
  System gleich; unter Windows ist er gleich der Ausgabe von `sc.exe showsid <name>`. Fälle: `k-dienst-sid`,
  `k-dienst-sid-form`.

Codes der Seite `auskunft` (Projektentscheid, 25.11.2026): `pk.vorgabe_ungueltig`, `pk.nicht_unterstuetzt`, `pk.io`.
`pk.nicht_unterstuetzt` ist **neu**: Der Aufruf hat auf diesem System keine Bedeutung. Der Code gehört zu keiner anderen
Seite und zu keinem Ereignis; das Schema führt ihn nicht gesondert, weil `erwartet.code` nur die Form `pk.<name>` verlangt.

## Sicherheitszusagen (prüfbar)

| Nr. | Zusage | Fälle |
|---|---|---|
| S1 | Belegter Name oder Pfad: `pk.name_belegt`, kein Rückfall, Bestand unverändert | `a-vorbeleger-*`, `a-zweimal-anlegen` |
| S2 | DACL nur eigene SID plus erlaubte SIDs und Package-SIDs, geschützt, keine Gruppen; Besitzer die eigene SID | `a-dacl-windows`, `v-sid-*`, `v-alle-pakete` |
| S3 | Zwischen zwei Verbindungen kann kein anderer Prozess den Namen übernehmen | `a-name-bleibt-belegt-windows` |
| S4 | Entfernte Clients werden abgewiesen | `n-remote-windows` |
| S5 | Das Paar (SID, Package-SID) gilt genau; Container und Job werden gemeldet | `n-container-*`, `n-anderer-container-windows`, `n-job-falsch-windows` |
| S6 | Fremde Kennung, die das System durchlässt: Ereignis, keine Verbindung | `n-fremd-unix`, `n-gid-falsch-unix`, `n-container-ohne-eintrag-windows` |
| S7 | Wiederverwendete PID oder toter Client: `pk.prozess_gewechselt` | `n-pid-wiederverwendung-*`, `n-client-tot-mac`, `n-exec-vor-hallo-mac`, `n-anderer-sender-mac` |
| S8 | Socket-Ordner nicht genau 0700 der eigenen Kennung, Link oder fehlend: `pk.ordner_rechte` | `a-ordner-*` |
| S9 | Socket hat vor `listen` den Modus der Vorgabe | `a-modus-unix` |
| S10 | Falscher Server: `pk.falscher_server`, 0 Byte gesendet | `c-falscher-server-*`, `c-ordner-fremd-unix` |
| S11 | Kein Nutzbyte vor beiden Prüfungen; das Hallo steht nie im Ereignis | `d-daten-erst-nach-pruefung`, `n-hallo-*` |
| S12 | Die Prüfung des Servers braucht kein Recht am Prozess des Dienstes | `c-dienst-am-besitzer-windows` |
| S13 | Ein Token mit Restricting SIDs wird abgewiesen (Grund `pk.eingeschraenkt`) | `n-eingeschraenkt-windows` |
| S14 | Der Client fordert nie `FILE_CREATE_PIPE_INSTANCE` an; die Instanz trägt bei Package-SID das Label LW | `c-zugriffsmaske-windows` (Verbindung); Maske und Label prüft ein Einheitstest der Bibliothek, weil das System beide nicht erzwingt (Nachtrag 24.11.2026) |
| S15 | Lehnt der Haken ab, bekommt der Client kein Byte zurück, auch kein Hallo; die Prozessbindung gilt während des Hakens | `n-haken-lehnt-ab`, `n-haken-bindung-windows` |
| S16 | Auch ohne Hallo prüft der Client den Besitzer der Instanz vor jedem Byte; ein falscher Besitzer ergibt `pk.falscher_server` und 0 Byte (Nachtrag 25.11.2026) | `c-ohne-hallo-*` |
| S17 | Das Ereignis liegt beim Aufrufer, bevor die Verbindung getrennt wird; der Client sieht das Ende erst danach (Nachtrag 25.11.2026) | `n-ereignis-vor-dem-trennen*` |
| S18 | Unter Windows geht ein bestätigtes Hallo nicht durch das Trennen verloren, und das Trennen wartet höchstens die Frist (Nachtrag 25.11.2026; gebaut am 25.11.2026) | `d-flush-vor-trennen-windows`, `d-flush-frist-windows` |

## Fälle und Prüfer

| Datei | Zweck |
|---|---|
| `peerkanal.schema.json` | Form der Vorgaben, des Peers, des Ereignisses und der Fälle (JSON Schema 2020-12) |
| `faelle/<name>.json` | `beschreibung`, `art` (`vorgabe` oder `aussentest`), `ort`, `konten`, `server`, `client`, `aufbau`, `handlung`; optional `roh` (`warte_ms`, `anzahl`, je ganze Zahl ab 1; nur bei `d-flush-vor-trennen-windows`, der rohe Client für Teil 1) |
| `erwartet/<name>.json` | `seite` (`vorgabe`, `anlegen`, `annehmen`, `verbinden`, `auskunft`), `ergebnis`, `code`, `ereignisse`, `peer`, `gemessen` |
| `bau-faelle.py` | erzeugt beide Ordner |
| `pruefen.py` | Paarung, JSON, Schema, Codes je Seite, Beispielkennungen |

- 78 Fälle: 18 `v-*` prüfen Vorgaben und sind schon mit dem Schema prüfbar. 60 Außentests: `a-*` Anlegen, `n-*`
  Annehmen, `c-*` Gegenrichtung, `d-*` Datenfluss, `k-*` Auskunft ohne Verbindung. Je Ort: 39 Windows, 34 Linux, 34 macOS
  (`pruefen.py` zählt die Außentests je Ort). Davon sind 17 neu (Nachtrag 25.11.2026): `k-eigene-sid-windows`,
  `k-eigene-sid-andere-form-windows`, `k-eigene-sid-unix`, `k-dienst-sid`, `k-dienst-sid-form`, `c-ohne-hallo-windows`,
  `c-ohne-hallo-unix`, `c-ohne-hallo-falscher-besitzer-windows`, `c-ohne-hallo-falscher-besitzer-unix`,
  `n-hallo-ende-nach-pk`, `n-hallo-ende-ohne-byte`, `n-hallo-falscher-anfang`, `n-ereignis-vor-dem-trennen`,
  `n-ereignis-vor-dem-trennen-aufrufer`, `d-lesefrist`, `d-flush-vor-trennen-windows`, `d-flush-frist-windows`. Die Seite
  `auskunft` der Erwartung ist neu (Aufruf ohne Verbindung); die 61 früheren Fälle und Erwartungen sind unverändert.
- `ort: windows` läuft in einer Windows-11-VM (eigener Schnappschuss, höchstens 30 min je Block, kein Token in die VM).
  `linux` läuft auf einem Linux-Prüfrechner, `mac` an einem Mac. Suiten mit Socket legen den Testordner unter
  `$HOME/.cache` (104-Byte-Grenze) und laufen mit und ohne macOS-TMPDIR.
- Alle SIDs, uids und gids sind Beispielwerte (zehnstellige Zahlen ab 10000). Der Außenläufer ersetzt sie über `konten`
  durch die Werte der Testmaschine. `pid` und `startzeit` stehen als `=client`, `=server` oder `=neuer_prozess`: der Wert,
  den der Läufer an dieser Seite misst. `system: =system` heißt das System des Laufs.
- `pruefen.py`: `<python mit jsonschema> -I rust/spec/peerkanal/pruefen.py`. Er prüft auch Fassung 2 (`fassung-2/`).
  Ohne jsonschema Exit 2 (alt: Exit 1); mit `--ohne-schema` prüft er bewusst ohne Schema und meldet es.
- **Gemessen am 20.11.:** `pruefen.py` grün (61 Fälle, 0 Fehler). Gegenproben siehe Messbericht: eine
  Vorgabe mit Everyone als gültig erwartet, eine echte SID in einem Fall und ein fehlendes Gegenstück machen ihn rot.
  **Gemessen am 25.11.2026 (nach dem Nachtrag):** `pruefen.py` rc 0 mit 78 Fällen und 0 Fehlern in Fassung 1 (Fassung 2: 17
  Fälle, 0 Fehler); `bau-faelle.py` ein zweites Mal ausgeführt ändert keine Datei. Die neuen Außentests sind wie die alten
  erst mit dem Bau prüfbar; was die Bibliothek heute von ihnen erfüllt, ist damit nicht gesagt.
- **Gemessen am 20.11. (Grundlage der Unix-Seite):** An einem `socketpair` liefern am Mac `LOCAL_PEERPID`,
  `LOCAL_PEERCRED` und `LOCAL_PEERTOKEN` (mit pidversion) pid und uid des eigenen Prozesses; unter Linux (Linux-Baurechner, Kernel 7.2)
  liefern `SO_PEERCRED` pid, uid und gid, und `SO_PEERPIDFD` gibt eine pidfd. Die Windows-Seite stützt sich auf die Probe
  vom 18.11. (Probenplan der Windows-Plattform, Frage 1 und 10, A115).

## Gegenproben für den Bau (Mutanten)

Jede dieser Änderungen muss mindestens einen Fall rot machen: ohne `FILE_FLAG_FIRST_PIPE_INSTANCE` (`a-vorbeleger-windows`);
DACL mit `S-1-5-32-545` (`a-dacl-windows`); Vergleich nur der SID ohne Package-SID (`n-container-ohne-eintrag-windows`);
Client ohne Besitzerprüfung (`c-falscher-server-windows`); Prüfung über `GetNamedPipeServerProcessId` und `OpenProcess`
(`c-dienst-am-besitzer-windows`); Startzeit nicht verglichen (`n-pid-wiederverwendung-*`); `chmod` nach `listen` oder
Ordner nicht geprüft (`a-modus-unix`, `a-ordner-*`); Löschen eines vorhandenen Sockets (`a-vorbeleger-unix`); Hallo vor der
Serverprüfung gesendet (`c-falscher-server-*`); verbundene Instanz übergeben, bevor die nächste wartet
(`a-name-bleibt-belegt-windows`); Client mit `GENERIC_WRITE` oder Instanz ohne Label LW (Einheitstest der Bibliothek;
der Außenfall `c-zugriffsmaske-windows` sieht beide nicht, gemessen 24.11.2026);
Restricting SIDs nicht geprüft (`n-eingeschraenkt-windows`); Hallo vor dem Haken gesendet (`n-haken-lehnt-ab`).
Nachtrag 25.11.2026: `verbinden_ohne_hallo` ohne Besitzerprüfung oder mit einem Byte vor der Prüfung
(`c-ohne-hallo-falscher-besitzer-*`); `verbinden_ohne_hallo`, das trotzdem `pk1` sendet (`c-ohne-hallo-windows`,
`c-ohne-hallo-unix`); Trennen vor dem Haken (`n-ereignis-vor-dem-trennen*`); Ende nach `pk` als `pk.hallo_falsch` oder ein
falscher Anfang als `pk.hallo_fehlt` (`n-hallo-ende-nach-pk`, `n-hallo-falscher-anfang`); eine Lesefrist, die nur das erste
Lesen begrenzt (`d-lesefrist`); `Sid::dienst` mit einem anderen Wert als `sc.exe showsid` (`k-dienst-sid`); `eigene_sid` mit
einer anderen SID als `TokenUser` (`k-eigene-sid-windows`); Trennen ohne `FlushFileBuffers` oder ohne Frist
(`d-flush-vor-trennen-windows`, `d-flush-frist-windows`).

## Nutzer und ihre Felder

| Nutzer | Seite | Braucht | Erlaubnis und Erwartung |
|---|---|---|---|
| Such-Pipe (Nachtrag zu Vertrag 4, `rust/spec/such-socket/windows/`) | Server | `sid`, `appcontainer_sid`, `pid`, `startzeit` mit `prozess_pflicht`; kein Job (`im_job` null); Unix nichts außer dem Socket | Windows: `{sid: Person, appcontainer_sid: Package-SID des Projekts}`; die Sitzung bindet erst der Plattformdienst `peer` mit pid und Startzeit im Haken (Schritt 7; Grenze oben), DACL wie im SDDL-Beispiel; Unix 0600 wie heute. `such-mcp` als Client erwartet die SID der Person (Grenze siehe oben). Sichtbar nach außen: `pk.abgewiesen`, Verbindung ohne Antwort geschlossen |
| Entscheidungsstelle (`rust/spec/stelle/` 13.2) | Server, eine Pipe bzw. ein Socket je Art | `sid`, `appcontainer_sid`; Linux `pidfd` für die Cgroup-Prüfung Hub gegen Agent | je Art eine eigene Vorgabe mit der SID dieser Art; ein `Abgewiesen` reicht die Hülle als Art `unbekannt` an den Kern, damit `stelle.aufrufer_nicht_erlaubt` im Protokoll steht |
| Weiterreicher des Modellwegs (`rust/spec/modellweg/`) | Server | `appcontainer_sid`, `pid`, `startzeit` mit `prozess_pflicht`; kein Job (`im_job` null), den Lauf nennt der Plattformdienst über `peer` (Nachtrag 29.11.2026; alt: `im_job`; `prozess_pflicht` und `job`) | erlaubt `{sid: Person, appcontainer_sid: Container des Laufs}`; den Lauf-Schein prüft der Modellweg selbst (A121) |
| Halter (Abschnitt 2.1) | Server unter `NT SERVICE\<halter>` bzw. unter der Person (Linux, macOS); Hub, Brücke und Oberfläche als Clients | `sid`/`uid`, unter Linux `gid` als Quelle der Rolle (Nachtrag 25.11.2026; alt: `programm`), Prozessbindung, `programm` (nur Messwert), `signatur`, `appcontainer_sid`, `eingeschraenkt`, `sandbox` | Clients erwarten die Dienst-SID des Halters am Besitzer der Instanz (OPEN 10 des Halters damit aufgelöst); unter Unix prüft der Client nach `verbinden` uid und Programm bzw. Signatur des Halters |

## Offen

1. Die Felder sind mit Vertrag 4, Stelle, Modellweg und dem Halter-Vertrag noch nicht abgestimmt; das macht das Projekt.
   Stelle (Abschnitt 13) und Modellweg (Nachtrag 1) übernehmen die Felder.
2. Nicht gemessen: ob ein Prozess im AppContainer eine Pipe unter einem globalen Namen anlegen und so einen Dienst
   vorbelegen kann; die erzwungene PID-Wiederverwendung unter Windows und macOS; die interaktive Sitzung (`WinSta0`).
3. Die TCP-Peer-Funktion für den Modellweg kommt später in `peerkanal` (Projektentscheid, 20.11.2026), nicht in Fassung 1:
   `GetExtendedTcpTable` (Besitzer-PID der Loopback-Verbindung), sofort `OpenProcess`, zweite Tabellenlesung (die
   Verbindung gehört noch derselben PID), `STILL_ACTIVE`, Startzeit, `TokenAppContainerSid`, `IsProcessInJob`; Ablehnung
   ohne Antwort binnen 500 ms.
4. Asynchrone Schnittstelle (etwa tokio) folgt bei Bedarf; Fassung 1 ist blockierend.
5. Halter unter Windows: Als `NT SERVICE` öffnet er den Prozess der Person nicht; `programm` und `startzeit` sind dann
   `null`, und die Rolle aus dem Bildpfad ist nicht messbar. Ausweg ist eine ACE für das Dienstkonto am Prozess (wie
   `SICHTBAR` in der Probe win-bfe) oder eine Rolle aus der SID. Das entscheidet der Halter-Vertrag.
6. Halter unter Linux: Er setzt `PR_SET_DUMPABLE 0`; dann liest der Client `/proc/<pid>/exe` des Halters nicht, und die
   Prüfung „uid und Programm“ aus Halter 2.1 hat nur die uid. Das ist mit dem Halter-Vertrag abzugleichen.
7. `sandbox_check_by_audit_token` steht nicht im öffentlichen SDK von macOS (hergeleitet); ob es dauerhaft verfügbar ist,
   ist zu prüfen. Fällt es weg, ist `sandbox` `null`.
   Nachtrag 04.12.2026: auf macOS 27.2.1 gemessen verfügbar (Abschnitt „Nachtrag 04.12.2026: macOS-Seite“, Punkt 7).
8. Startet ein Aufrufer Dienste in Session 0, brauchen Fensterstation und Desktop `READ_CONTROL` für den Client (sonst
   `0xC0000142`, gemessen 18.11.). Das gehört zum Starter, nicht zu dieser Bibliothek.
9. (erledigt, 25.11.2026) Flush vor dem Trennen ist gebaut. Die Pflicht steht im Abschnitt Windows; die Bibliothek ruft vor
   `DisconnectNamedPipe` `FlushFileBuffers` auf. `d-flush-vor-trennen-windows` und `d-flush-frist-windows` sind erfüllt
   (Messung im Abschnitt Windows). Der Entscheid nennt die „Hallo-Frist des Clients“ als Frist; der
   Server kennt die `frist` des Clients nicht. Der Vertrag setzt darum die `hallo_frist` der Server-Vorgabe (Vorgabe 2000 ms) ein.
   Soll eine andere Frist gelten, ist dieser Satz zu ändern.
10. Die Fälle `c-ohne-hallo-unix` und `c-ohne-hallo-falscher-besitzer-unix` beschreiben die Unix-Seite von `verbinden_ohne_hallo`
    (uid des Servers wie bei `verbinden`). Die Bibliothek baut die Unix-Seite noch nicht; der Entscheid nennt Unix nicht
    ausdrücklich.
    Nachtrag 27.11.2026: Die erste Stufe der Unix-Seite ist gebaut (Abschnitt „Nachtrag 27.11.2026: Unix-Seite“).
11. **OPEN (Entscheid des Orchestrators, 16.12.2026): Elternordner des Socket-Ordners.** `Server::anlegen` prüft den Ordner
    des Sockets (Besitzer, Gruppe, Modus), nicht die Ordner darüber. Ist einer davon für ein fremdes Konto schreibbar, kann es
    den Ordner zwischen Prüfung und `bind` austauschen (hergeleitet, Review vom 16.12.2026, H6). Offen ist, ob `peerkanal`
    jeden Elternordner wie `rolle::ordner_weg_root` prüft (Besitzer root oder die eigene uid, nicht schreibbar für Gruppe und
    andere) oder ob das die Einrichtung zusagt.
12. **OPEN (Entscheid des Orchestrators, 16.12.2026): Weg 3 vor macOS im Team.** Das Token einer Unix-Verbindung nennt nur
    den letzten Sender (Abschnitt „Stand des Baus: macOS, zweite Stufe (16.12.2026)“, Punkt 7). Bevor macOS im Team läuft, ist zu entscheiden, ob die
    Rollenwege über XPC laufen oder ob jede Anfrage mit einem Schlüssel gebunden wird, den nur ein Programm mit der erwarteten
    Codesignatur hält. Beides ist nicht gebaut.

## Nachtrag 27.11.2026: Unix-Seite (Linux und macOS), erste Stufe

Grundlage: die Abschnitte „Server anlegen“, „Annehmen und Messen“, „Peer“ und „Client verbinden“, je mit ihren Sätzen zu Unix
(Projektentscheid, 27.11.2026). Gebaut ist die kleinste Unix-Seite; die Schnittstelle ist dieselbe wie unter Windows. Ein Ziel
ohne Unix- und ohne Windows-Seite lehnt weiter jeden Aufruf ab (`pk.anlegen_fehlgeschlagen`, `pk.nicht_erreichbar`).

1. **Server anlegen.** Nach Stufe 1 (Vorgabe) die Stufen 2 bis 4 wie oben: `pk.ordner_rechte` (Ordner fehlt, ist kein Ordner,
   ist ein Link, gehört nicht der effektiven uid oder hat nicht genau 0700), `pk.pfad_zu_lang` (der Pfad hat mindestens so
   viele Byte, wie `sun_path` fasst), `pk.name_belegt` (am Pfad liegt irgendetwas, auch ein verwaister Socket; nichts wird
   gelöscht). Dann `socket` (unter Linux mit `SOCK_CLOEXEC`, unter macOS danach `FD_CLOEXEC`), `bind`, `chmod` auf den Modus
   der Vorgabe, erst danach `listen`. `Drop` löscht den Socket nur, wenn Gerät und Inode noch die eigenen sind.
2. **Annehmen und Messen.** Direkt nach `accept` misst der Kernel die Gegenseite: unter Linux `SO_PEERCRED` (uid, gid, pid),
   unter macOS `LOCAL_PEERCRED` (uid, erste Gruppe als gid) und `LOCAL_PEERPID` (pid). Dann das Hallo binnen `hallo_frist`
   (`pk.hallo_fehlt`, `pk.hallo_falsch` wie oben), dann:
   - **Keine uid, kein Kanal (fail closed).** Scheitert die Messung, fehlt ein Wert oder hat das System keinen Weg, gilt
     `pk.peer_unmessbar` mit `pk.messung_gescheitert`. Es gibt keinen Weg, der eine Verbindung ohne gemessene uid übergibt.
   - `prozess_pflicht` ohne pid: `pk.peer_unmessbar` mit `pk.prozess_nicht_offen`.
   - Stufe 6: `pk.uid_nicht_erlaubt` (keine Erlaubnis mit dieser uid), `pk.gid_falsch` (jede Erlaubnis mit der uid nennt eine
     andere gid).
   - Stufe 7, der Haken des Aufrufers, wie oben; jede Ablehnung ruft zuerst den Haken und schließt dann.
3. **Peer.** `system` (`linux` oder `macos`), `uid`, `gid`, `pid`; unter Linux dazu `startzeit` (Feld 22 von `/proc/<pid>/stat`)
   und `programm` (`/proc/<pid>/exe`), wo lesbar, sonst `null`. Unter macOS sind `startzeit`, `programm`, `signatur` und
   `sandbox` in dieser Stufe `null`.
4. **Client verbinden.** `connect` an `<unix_ordner>/<name>.sock` (`EACCES` ergibt `pk.zugriff_verweigert`, jeder andere Fehler `pk.nicht_erreichbar`; ein blockierender `connect` liefert kein `EAGAIN`, es gibt darum kein Warten bis `frist`); dann misst
   der Client den Server am verbundenen Socket wie Punkt 2. Ohne uid gilt `pk.server_unmessbar`, mit einer anderen als
   `erwartet` `pk.falscher_server`; in beiden Fällen geht kein Byte an den Server. Erst dann das Hallo (`verbinden`) oder kein
   Hallo (`verbinden_ohne_hallo`). Antwortet der Server nicht binnen `frist` mit dem Hallo, gilt `pk.abgewiesen`.
5. **Lesefrist** wie im Abschnitt „Lesefrist“: Läuft sie ab, endet das Lesen mit `TimedOut` (das System meldet `EAGAIN`; die
   Bibliothek gibt es als `TimedOut` weiter); jeder andere Fehler beim Lesen und Schreiben ist `pk.io` mit `os_fehler`. Eine Frist
   von 0 ist die kürzeste Frist, die das System nimmt, nie „ohne Frist“.
6. **Ohne `unsafe`, außer der zweiten Stufe unter macOS.** Die Aufrufe gehen über `rustix` 1.1.6 und unter macOS über `nix` 0.28
   (Merkmal `socket`); beide stehen schon in `Cargo.lock`. Die Messung der zweiten Stufe unter macOS steht in `src/sys/macos.rs`
   über `libc` 0.2.191 (schon in `Cargo.lock`), Security und libsandbox (Ausnahme E1 für macOS, Entscheid des Orchestrators,
   16.12.2026). Es gibt kein neues Paket. alt: „**Ohne `unsafe`.** Die Aufrufe gehen über `rustix` 1.1.6 und unter macOS über
   `nix` 0.28 (Merkmal `socket`); beide stehen schon in `Cargo.lock`. Es gibt kein neues Paket.“
7. **Nicht in dieser Stufe (offen):** ein `connect`, der unter Linux bei vollem Rückstau des Servers länger als `frist` wartet; die pidfd (`SO_PEERPIDFD`) und damit `pk.prozess_gewechselt` unter Linux, das
   Audit-Token mit pidversion, die Code-Signatur und das Sandbox-Kennzeichen unter macOS. Bis dahin bindet die Bibliothek unter
   Unix keinen Prozess über die pid hinaus; `Prozessbindung` trägt nur pid und Startzeit. Ein Aufrufer, der die Sitzung über
   die pid erfragt, muss das wissen.
8. **Prüfung.** Einheitstests in `rust/crates/peerkanal/src/unix.rs` decken die Fälle der Orte `linux` und `mac` ab, die mit
   einem Konto herstellbar sind: gültige Verbindung in beiden Richtungen (`v-gueltig-unix`, `n-erlaubt-unix`), fremde uid und
   falsche gid über die Erlaubnis (`n-fremd-unix`, `n-gid-falsch-unix`), falscher Server mit und ohne Hallo
   (`c-falscher-server-unix`, `c-ohne-hallo-falscher-besitzer-unix`), Vorbeleger als Datei, Link und Socket
   (`a-vorbeleger-unix`, `a-vorbeleger-datei-unix`), Ordnerrechte, Pfadgrenze (`a-pfad-grenze-linux`), Modus 0600
   (`a-modus-unix`), Hallo, Haken, Lesefrist und die Messung ohne uid. Eine fremde Kennung als echtes zweites Konto ist mit
   einem Konto nicht herstellbar; sie steht in den Tests als Erlaubnis einer anderen uid.

## Nachtrag 04.12.2026: macOS-Seite, zweite Stufe (Vorschlag, nicht gebaut)

Grundlage: Fassung 2 des Einschluss-Vertrags macOS (`rust/spec/macos-einschluss/fassung-2/README.md`, Abschnitte 4 und 5,
Messlauf 4 vom 04.12.2026 auf macOS 27.2.1 ohne root). Dieser Nachtrag füllt die Felder, die Punkt 3 des Nachtrags vom
27.11.2026 unter macOS auf `null` setzt, und schließt die macOS-Teile von Punkt 7 dort. Er ändert keinen Fall dieses
Vertrags. Die Fälle der Rollenprüfung stehen in `rust/spec/macos-einschluss/fassung-2/faelle/` (`rolle-*`, `entscheid-*`).
Gemessen heißt hier: in Messlauf 4 mit eigenen Sonden in C, nicht mit dieser Bibliothek.

1. **Bindung an das Audit-Token.** Direkt nach `accept` liest die Bibliothek unter macOS zu `LOCAL_PEERCRED` und
   `LOCAL_PEERPID` auch `LOCAL_PEERTOKEN` (`audit_token_t`). Das Token ist der gehaltene Bezug der `Prozessbindung` unter
   macOS, wie im Abschnitt „Peer“ schon genannt. Gemessen (U1): Alle drei Werte sind für einen Client der eigenen uid ohne
   root lesbar, 0,0029 s für die ganze Messung. Endet der Client vor der Messung, liefert `LOCAL_PEERCRED` noch die uid,
   `LOCAL_PEERPID` und `LOCAL_PEERTOKEN` scheitern (U4). Dann gilt wie bisher `pk.peer_unmessbar` mit
   `pk.messung_gescheitert`, mit `prozess_pflicht` `pk.prozess_nicht_offen`. Keine Verbindung geht ohne Token weiter, wenn
   der Aufrufer `prozess_pflicht` setzt.
2. **pidversion.** Die Bibliothek vergleicht `audit_token_to_pidversion` mit `p_idversion` aus `proc_pidinfo` mit der Flavor
   `PROC_PIDUNIQIDENTIFIERINFO` (17). Gemessen (U1): Beide Werte sind gleich. Weichen sie ab, gilt `pk.prozess_gewechselt`
   mit `pk.pidversion_weicht_ab`; besteht die pid nicht mehr, `pk.prozess_beendet`. Beide Gründe stehen schon in der Liste;
   es kommt kein neuer dazu. Die Flavor steht nicht im öffentlichen SDK (Einschluss-Vertrag macOS, Fassung 2, OPEN F2-6).
3. **`startzeit`.** Mikrosekunden seit 1970 aus `pbi_start_tvsec` und `pbi_start_tvusec` von `PROC_PIDTBSDINFO` (öffentlich,
   gemessen lesbar in U1). Die Form des Felds bleibt.
4. **`programm`.** Aus `proc_pidpath_audittoken` mit dem Token, nicht aus `proc_pidpath` mit der pid. Gemessen (U1): lesbar.
   Hergeleitet aus der Schnittstelle: Der Aufruf scheitert, wenn die pidversion nicht mehr passt; dann ist `programm` `null`.
   alt (Abschnitt „Peer“, Spalte macOS): „`proc_pidpath`, oder `null`“.
5. **`signatur`.** Aus `SecCodeCopyGuestWithAttributes` mit `kSecGuestAttributeAudit` (das Token) und
   `SecCodeCopySigningInformation` mit `kSecCSDynamicInformation`. `kennung` ist der Identifier, `team_id` die Team-ID oder
   `null`, `gueltig` ist das Kennzeichen `CS_VALID` (`0x1`) im dynamischen Status. Gemessen (U1, U3): Ein ad-hoc signiertes
   Programm hat Kennung und cdhash, aber keine Team-ID und kein Zertifikat. Unter arm64 trägt jedes laufende Programm
   mindestens die Signatur des Linkers (U1: statisch `0x20002`); `signatur` `null` heißt darum „nicht messbar“, nicht
   „unsigniert“.
   **Vorschlag für die Form (Annahme, nicht im Schema):** `signatur` bekommt drei Felder dazu, `cdhash` (40 kleine
   Hex-Zeichen), `runtime` (bool, `CS_RUNTIME` `0x10000`) und `debugbar` (bool, `CS_GET_TASK_ALLOW` `0x4`). Grund: Das Paket
   bleibt unsigniert (A146). Die Rollenprüfung nach Option A des Einschluss-Vertrags (Fassung 2, Abschnitt 5.3) braucht genau
   diese Werte; die Team-ID trägt dort nichts. Ohne `runtime` lädt ein Prozess der Person fremden Code in das echte Programm,
   und cdhash und Status bleiben gleich (gemessen I1); mit `runtime` nicht (I2). alt (Abschnitt „Peer“):
   „`{kennung, team_id, gueltig}` aus dem Audit-Token, oder `null` ohne Signatur“. Die Änderung von
   `peerkanal.schema.json` und der Fälle gehört zum Bau dieses Nachtrags (Offen, Punkt 11).
6. **`sandbox`.** Aus `sandbox_check_by_audit_token` mit dem Token. Das Kennzeichen „läuft unter Seatbelt“ fragt die
   Bibliothek ohne Operation und ohne Filter. Gemessen ist nur die Form mit Operation `file-write-data` und Pfad (U2, U6, U7:
   innen `kennung` 0, `gegen` 1; außen beide 0); die Form ohne Operation ist hergeleitet. Das Merkmal eines Laufs (Fassung 2,
   Abschnitt 4.1) fragt nicht die Bibliothek, sondern der Aufrufer mit dem Token aus `Verbindung::prozess()`. Grund: Pfade
   von `kennung` und `gegen` kennt nur der Aufrufer (Grundsatz 8).
7. **Offen, Punkt 7.** Gemessen ist: `sandbox_check_by_audit_token` ist auf macOS 27.2.1 für einen Prozess ohne root
   verfügbar und trennt innen und außen (U2, U6, U7). Offen bleibt, ob die Funktion dauerhaft verfügbar ist; sie steht weiter
   nicht im öffentlichen SDK. Fällt sie weg, ist `sandbox` `null`, und die sechste Kanarie des Einschlusses schließt jeden
   Lauf (Fassung 2, Abschnitt 7).
8. **TCP unter macOS (zu Offen, Punkt 3).** Für den Eingang des Modellwegs gibt es kein Token. Die Form unter macOS:
   `proc_listpids` über die Prozesse der eigenen uid, `PROC_PIDLISTFDS` und `PROC_PIDFDSOCKETINFO`, genau ein Treffer mit
   lokaler und entfernter Adresse der Verbindung; `p_uniqueid` vor und nach der Frage nach dem Merkmal gleich; Ablehnung
   ohne Antwort binnen 500 ms. Gemessen (T1 bis T4): genau ein Treffer, 0,0026 bis 0,0030 s; endet der Client vorher,
   0 Treffer. Root braucht das nicht für die eigene uid. Ob diese Zuordnung in `peerkanal` kommt oder im Modellweg bleibt,
   entscheidet der Bau; der Ablauf steht im Einschluss-Vertrag (Fassung 2, Abschnitt 4.3).
9. **Client prüft Server.** Wie im Nachtrag vom 27.11.2026, Punkt 4: uid des Servers aus `LOCAL_PEERCRED` gegen
   `erwartet`. Verlangt der Aufrufer eine Rolle (der Modellweg gegenüber dem Halter), prüft er danach `signatur` und
   `programm` nach Abschnitt 5.3 des Einschluss-Vertrags. Diese Bibliothek entscheidet das nicht (Grundsatz 8).
10. **Was dieser Nachtrag nicht ändert.** Fassung 1 der Unix-Seite, die Liste der Codes und Gründe, die Fälle und das Schema.
    Ein Aufrufer, der die zweite Stufe braucht, wartet auf ihren Bau.
11. **Offen (neu).** (a) Schema und Fälle für `cdhash`, `runtime` und `debugbar` (Punkt 5). (b) Fälle für
    `pk.pidversion_weicht_ab` unter macOS; die erzwungene Wiederverwendung einer pid ist ohne root nicht herstellbar (Offen,
    Punkt 2); herstellbar ist der Fall „Client endet vor der Messung“ (U4). (c) Ob ein Prozess unter einem anderen Konto
    (`_wbhalter`) `SecCodeCopyGuestWithAttributes` mit dem Token eines Prozesses der Person rufen darf. Messvorschlag in der VM
    mit einem zweiten Konto (Einschluss-Vertrag macOS, Fassung 2, OPEN F2-11).

## Nachtrag 16.12.2026: macOS, Ordner mit Gruppe und Rolle aus der cdhash-Liste (Vorschlag, nicht gebaut)

Entscheide des Orchestrators, 16.12.2026: E2 (Rolle nach Option A des Einschluss-Vertrags macOS, Fassung 2, Abschnitt 5.3) und E5
(Gruppe am Socket-Ordner unter macOS über diesen Nachtrag). Er ändert keinen Fall und kein Schema; die Fälle folgen mit dem Bau.

1. **`ordner_gruppe` unter macOS erlaubt.** Fassung 2 (`fassung-2/README.md`) lässt `ordner_gruppe` nur unter Linux zu und erklärt
   es unter macOS für `pk.vorgabe_ungueltig`. Neu gilt unter macOS:
   - Stufe 1 Anlegen: `ordner_gruppe` ist gültig. Die Erlaubnis `{uid, gruppe}` bleibt unter macOS `pk.vorgabe_ungueltig` (Fall
     `a-gruppe-unter-mac` bleibt gültig): Die Gruppe öffnet nur den Weg zum `connect`, sie gibt keine Rolle.
   - Stufe 2 Anlegen (`pk.ordner_rechte`): Der Ordner hat genau 0750, gehört der effektiven uid und hat die Gruppe `ordner_gruppe`.
     Ein setgid-Bit (2750) ist unter macOS ein Verstoß, damit es genau eine Form gibt. Nach `bind` und `chmod` ist der Socket genau
     0660 mit der Gruppe `ordner_gruppe`; sonst löscht die Bibliothek den eigenen neuen Socket über Gerät und Inode und meldet
     `pk.ordner_rechte`.
   - Gemessen (Fassung 2, „macOS und die Form 2750“, 04.12.2026, macOS 27.2.1, APFS): Ein neuer Socket bekommt die Gruppe des Ordners
     mit und ohne setgid-Bit. Für 0750 reicht darum der Ordner allein. Nicht gemessen: ein Volume, das nicht APFS ist.
   - Nutzer: der Halter unter `_wbhalter` mit der Gruppe `_wbnutzer` (Halter-Teil macOS, Abschnitt 4). Grund: Fassung 2 schloss die
     Form aus, die der Halter-Teil verlangt; das war ein Widerspruch.
2. **Rolle aus der cdhash-Liste (E2).** Das Feld `signatur` braucht unter macOS die drei Felder aus dem Nachtrag 04.12.2026, Punkt 5
   (`cdhash`, `runtime`, `debugbar`). Sie sind damit nicht mehr nur Vorschlag, sondern die Form für den Bau; Schema und Fälle folgen
   mit ihm (Punkt 11 (a) dort). Die Bibliothek entscheidet die Rolle weiter nicht (Grundsatz 8); der Aufrufer prüft im Haken nach
   Abschnitt 5.3 des Einschluss-Vertrags.
3. **Entschieden (Entscheid des Orchestrators, 16.12.2026, Punkt PK der Liste E4).** Der Text dieses Nachtrags gilt als Form für den
   Bau: `ordner_gruppe` unter macOS mit Ordner genau 0750 und Socket genau 0660, und die Felder `cdhash`, `runtime` und `debugbar` der
   Signatur. Die Marke OPEN entfällt. alt: „**Offen.** Geltende Fassung (E4) ist der Text dieses Nachtrags. Marke: OPEN, bis Bau und
   Fälle stehen.“ Weiter gilt: Die Prüfung aus `_wbhalter` am Audit-Token eines Prozesses der Person (Punkt 11 (c) dort) braucht
   Prüfgerät: einen frischen Klon einer macOS-VM, Gast 26.x, mit root und zwei Konten. Was gebaut ist, steht im Abschnitt „Stand des
   Baus“.

## Stand des Baus: macOS, zweite Stufe (16.12.2026)

Grundlage: Nachträge 04.12.2026 und 16.12.2026 oben; Rollenprüfung nach Option A (Einschluss-Vertrag macOS, Fassung 2, Abschnitt
5.3; Entscheid des Orchestrators, 16.12.2026, E2). Kein Lauf dieses Stands ist gemessen; die Befehle stehen am Ende.

1. **Gebaut (`rust/crates/peerkanal`):**
   - `src/rolle.rs`, öffentlich als `peerkanal::rolle`: der reine Kern der Rollenprüfung (`pruefen`) in der Reihenfolge von
     Abschnitt 5.3 mit den Gründen `rolle.unmessbar` bis `rolle.cdhash_fremd`. Jeder fehlende Messwert ist eine Ablehnung: ohne
     Status oder cdhash `rolle.unmessbar`, ohne Sandbox-Kennzeichen `rolle.sandbox`, ohne Programmpfad oder Ordnerprüfung
     `rolle.ort_fremd`. Ein cdhash, der nicht aus 40 kleinen Hex-Zeichen besteht, gilt als nicht gemessen. Der Programmpfad liegt
     nur dann unter dem Programmordner, wenn kein Teil leer, `.` oder `..` ist. Dazu `ordner_weg_root` (Unix, ohne `unsafe`):
     jeder Ordner von `/` bis zum Ordner des Programms ist per `lstat` ein Ordner, gehört root und ist für Gruppe und andere nicht
     schreibbar. Die Bibliothek ruft den Kern nicht selbst (Grundsatz 8); der Aufrufer ruft ihn im Haken.
   - `src/unix.rs`: die Ordnung der zweiten Stufe als reiner Kern (`stufe2_bewerten`): nach der uid und vor der Liste; Token
     gescheitert, pid des Tokens ungleich `LOCAL_PEERPID` oder pidversion des Prozesses nicht lesbar ergibt `pk.messung_gescheitert`
     (mit `prozess_pflicht` `pk.prozess_nicht_offen`); kein Prozess mit der pid `pk.prozess_beendet`; eine andere pidversion
     `pk.pidversion_weicht_ab`. Erst danach füllt die Stufe `startzeit`, `programm`, `signatur` und `sandbox` des Peers.
   - `ordner_gruppe` (Punkt 1 oben) als Feld von `ServerVorgabe` (`src/vorgabe.rs`, in JSON `unix.ordner_gruppe`); nur Unix und nur
     mit Modus 0660, sonst `pk.vorgabe_ungueltig`; unter macOS sind `everyone` (12) und `staff` (20) ausgeschlossen, weil sie
     jedes lokale Konto enthalten (Entscheid des Orchestrators, 16.12.2026), ebenfalls `pk.vorgabe_ungueltig`. Ebenso
     `localaccounts` (61): Die Gruppe enthält jedes Konto der lokalen Verzeichnisdatenbank, auch Systemkonten wie `_www`
     (gemessen am 17.12.2026 mit `dsmemberutil checkmembership`; Entscheid des Orchestrators, 17.12.2026). `Server::anlegen` prüft den Ordner der eigenen effektiven uid mit der Gruppe:
     unter macOS genau 0750 (ein setgid-Bit ist ein Verstoß), unter Linux genau 2710 (Fassung 2, Nachtrag 17.12.2026; alt:
     „unter Linux genau 2750“). Nach `chmod` und vor `listen` ist
     der Socket genau 0660 mit uid und Gruppe, sonst `pk.ordner_rechte`.
   - Löschen nur des eigenen Sockets: Direkt nach `bind` liest `lstat` Gerät und Inode des neuen Sockets. Bei jedem späteren
     Fehler von `Server::anlegen` geht die Datei am Pfad nur, solange Gerät und Inode noch gleich sind; ohne diese Werte wird nichts
     gelöscht. alt (bis 16.12.2026): Der Fehlerweg nach `bind` löschte den Pfad ohne Prüfung.
2. **Gebaut: die Messung am Audit-Token (`src/sys/macos.rs`, Entscheid des Orchestrators, 16.12.2026).** `stufe2_messen` liest unter
   macOS für jede Verbindung `LOCAL_PEERTOKEN`, pid und pidversion des Tokens (`libbsm`), `p_idversion` des Prozesses
   (`PROC_PIDUNIQIDENTIFIERINFO`), dann `startzeit` (`PROC_PIDTBSDINFO`), `programm` (`proc_pidpath_audittoken`), `signatur`
   (`SecCodeCopyGuestWithAttributes` mit `kSecGuestAttributeAudit`, `SecCodeCopySigningInformation` mit Signatur- und dynamischer
   Information: Kennung, Team-ID, `CS_VALID`, cdhash, `CS_RUNTIME`, `CS_GET_TASK_ALLOW`) und `sandbox`
   (`sandbox_check_by_audit_token` ohne Operation), zuletzt `p_idversion` noch einmal. Ändert sich `p_idversion` dazwischen, ist sie
   nicht gemessen, und die Ordnung lehnt ab. Ohne Token gilt `pk.messung_gescheitert` (mit `prozess_pflicht`
   `pk.prozess_nicht_offen`); unter macOS geht keine Verbindung ohne Messung durch. Linux hat keine zweite Stufe; dort gilt die erste
   unverändert. `programm`, `signatur` und `sandbox` sind `null`, wenn ihr Aufruf scheitert (Punkte 4 bis 6 des Nachtrags 04.12.2026).
   Die Signatur ist gegen den laufenden Code geprüft (Entscheid des Orchestrators, 16.12.2026): `SecCodeCheckValidity` ohne
   Requirement vor dem Lesen der Signatur, danach noch einmal mit der Requirement `cdhash H"<cdhash>"` auf den gelesenen cdhash;
   scheitert eine Prüfung, ist `signatur` `null`. `rolle::ordner_weg_root` prüft dazu die Programmdatei selbst: reguläre Datei,
   kein Link, Besitzer uid 0, `mode & 022 == 0`. alt: Die Signatur kam ohne `SecCodeCheckValidity` aus
   `SecCodeCopySigningInformation`, und `ordner_weg_root` prüfte nur die Ordner.
   Nachtrag 21.12.2026: Die Programmdatei darf unter den Bedingungen des Abschnitts „Nachtrag 21.12.2026: Programmdatei als
   Link“ ein Link sein. alt: „reguläre Datei, kein Link“.
   Quellen der Deklarationen: SDK `MacOSX27.2.sdk` der Command Line Tools, Fassung 27.2 (`<sys/un.h>`, `<sys/proc_info.h>`,
   `<libproc.h>`, `<bsm/libbsm.h>`, `<mach/message.h>`, `CoreFoundation` und `Security/SecCode.h`); die Flavor 17 und
   `sandbox_check_by_audit_token` stehen in keinem Header des SDK. alt: „Nicht gebaut, weil kein sicherer Aufruf da ist. […] Die
   Messung (`stufe2_messen`) antwortet darum auf jedem System ‚nicht gebaut‘; dann gilt die erste Stufe unverändert […].“
3. **Form im Rust-Wert.** `Signatur` in `src/fehler.rs` trägt `cdhash`, `runtime` und `debugbar` wie das Schema (Punkt 4).
   `debugbar` ist wahr bei `CS_GET_TASK_ALLOW` (`0x4`) oder `CS_DEBUGGED` (`0x10000000`), und `rolle::pruefen` lehnt beide mit
   `rolle.debugbar` ab (Entscheid des Orchestrators, 16.12.2026). alt: nur `CS_GET_TASK_ALLOW`.
   alt: „`Signatur` in `src/fehler.rs` hat die Felder `cdhash`, `runtime` und `debugbar` noch nicht […].“
4. **Schema.** `peerkanal.schema.json` und `fassung-2/peerkanal-2.schema.json`: Das Objekt `signatur` verlangt dazu `cdhash` (40 kleine
   Hex-Zeichen), `runtime` und `debugbar` (bool). Kein Fall trägt ein Objekt `signatur`; alle nennen `=client`, `=server` oder `null`.
5. **Fälle (Offen, Punkt 11 des Nachtrags 04.12.2026).** Fassung 1 bekommt vier Außentests am Mac: `n-signatur-runtime-mac`,
   `n-signatur-linker-mac` und `n-signatur-debugbar-mac` (je ein Konto) und `n-pid-wiederverwendung-mac` (braucht Prüfgerät: root
   für die erzwungene Wiederverwendung einer pid). Herstellbar mit einem Konto bleibt `n-client-tot-mac`. Damit hat Fassung 1
   86 Fälle (alt: 84, davor 82, davor 78), 68 Außentests (alt: 66, davor 64), davon 42 macOS (alt: 40, davor 38, davor 34);
   dazu gekommen sind `n-exec-vor-hallo-mac` und `n-anderer-sender-mac` (Punkt 7) und `s-geerbter-socket-unix` und
   `s-ohne-geerbten-socket-unix` (Punkt 8, Linux und macOS). Fassung 2 bekommt sechs Fälle für `ordner_gruppe` unter macOS:
   `v2-gueltig-ordner-gruppe-mac`, `a-ordner-gruppe-mac`, `a-ordner-gruppe-setgid-mac`, `a-ordner-gruppe-falsch-mac` (je ein Konto),
   `a-socket-gruppe-fremd-mac` (braucht Prüfgerät: root ändert die Gruppe zwischen Prüfung und `bind`) und
   `n-ordner-gruppe-halter-mac` (braucht Prüfgerät: zwei Konten; misst zugleich Punkt 11 (c), OPEN F2-11). „Braucht Prüfgerät“ steht
   im Feld `aufbau` des Falls. Die Fälle sind von Hand geschrieben, in der Form, die `bau-faelle.py` und `fassung-2/bau-faelle.py`
   erzeugen; beide Generatoren tragen dieselben Fälle.
6. **Einheitstests.** `src/rolle.rs` (Kern, fehlende Werte, Pfadgrenze, Ordner von root), `tests/rolle.rs` (die 13 Fälle `rolle-*` aus
   `rust/spec/macos-einschluss/fassung-2/` gegen den Kern), `src/unix.rs` (Ordnung der zweiten Stufe, Stufe vor der Liste, Formen von
   Ordner und Socket mit Gruppe; Ordner mit der eigenen Gruppe im Modus des Systems, 0700, Modus des anderen Systems und fremde
   Gruppe, kein Socket bleibt zurück, Client verbindet; nur der eigene Socket wird gelöscht; nur macOS: echte Verbindungen mit und
   ohne `prozess_pflicht`, ein beendeter Client wird abgewiesen), `src/sys/macos.rs` (Token des eigenen Prozesses, pidversion,
   Startzeit, Programm, Signatur, Sandbox; andere pidversion ohne Programm; ohne Verbindung kein Token).
7. **Token an der Verbindung (Entscheid des Orchestrators, 16.12.2026, M1, S1, S2 des Reviews).** Gemessen vom Orchestrator
   auf macOS 27.2.1 (Sonde mit fork und exec, ein Konto): `LOCAL_PEERTOKEN` und `LOCAL_PEERPID` folgen dem letzten Sender; ein
   `exec` behält die pid und ändert die pidversion. Darum gilt: Die Bibliothek misst das Token beim `accept` und hält pid und
   pidversion fest. Die effektive uid des Tokens (`audit_token_to_euid`) ist gleich der uid aus `LOCAL_PEERCRED`, sonst
   `pk.messung_gescheitert` (mit `prozess_pflicht` `pk.prozess_nicht_offen`). Nach dem Hallo, vor und nach jedem Lesen und in
   `Verbindung::token_pruefen` müssen pid und pidversion gleich sein; jeder Wechsel ist `pk.prozess_gewechselt` mit
   `pk.pidversion_weicht_ab` (beim Hallo ein abgewiesenes Ereignis, danach ein Fehler beim Lesen), und die Verbindung ist danach
   getrennt; ein Weiterlaufen ohne Rolle gibt es nicht. Ohne Token gilt `pk.messung_gescheitert`. Ein Aufrufer ruft
   `token_pruefen` direkt vor jeder Anfrage mit Rollenrecht. Fälle: `n-exec-vor-hallo-mac`, `n-anderer-sender-mac`,
   `n-pid-wiederverwendung-mac` (neu gefasst). Restlücke (hergeleitet): Schreiben zwei Prozesse kurz nacheinander, bevor der
   Dienst liest, zeigt das Token nur den letzten. Ob es eine Bindung je Rahmen braucht, prüft ein Nachreview; sie ist nicht
   gebaut. alt (Nachtrag 04.12.2026, Punkte 1 und 2): Der Vergleich von `audit_token_to_pidversion` mit `p_idversion` schützt
   die Verbindung. Er schützt nur das Fenster zwischen den Aufrufen einer Messung.
8. **Kein Rollenprogramm erbt einen Socket (Entscheid des Orchestrators, 16.12.2026, M1 Punkt 2).** Pflicht: Jedes
   Rollenprogramm öffnet seine Verbindung selbst mit `verbinden` und erbt nie einen Socket. `verbinden` nimmt nie einen
   Deskriptor, den es nicht selbst geöffnet hat; die Bibliothek hat keinen Aufruf, der einen fremden Deskriptor annimmt.
   Unter Unix ruft ein Rollenprogramm als Erstes `geerbte_sockets_pruefen()`. Die Funktion geht alle offenen Deskriptoren ab
   3 durch (`/dev/fd` unter macOS, `/proc/self/fd` unter Linux). macOS misst die Art mit `fstat` (`S_IFSOCK`) und die Familie
   mit `getsockname`; Linux liest `socket:[<inode>]` am Verweis und sucht den Inode in `/proc/self/net/unix`, ohne `unsafe`.
   Ist ein Socket der Familie `AF_UNIX` offen, gibt sie `pk.geerbter_socket`. Scheitert die Liste oder eine Messung, gibt
   sie `pk.io`; auf einem anderen Unix `pk.nicht_unterstuetzt`. Bei jedem Fehler benutzt das Programm den Socket nicht,
   verbindet sich nicht und endet mit dem Code (fail closed). Die Codes gehören zur neuen Seite `start` der Fälle (Schema
   und `pruefen.py`). Fälle: `s-geerbter-socket-unix`, `s-ohne-geerbten-socket-unix`.

   Die Prüfung ruft jedes Rollenprogramm als erste Anweisung von `main` unter `cfg(target_os = "macos")`, nicht `verbinden`: Bis zum ersten
   `verbinden` könnte ein geerbter Socket schon benutzt sein (Entscheid des Orchestrators, 16.12.2026). Rollenprogramme sind die
   Programme, denen die Prüfung nach `rust/spec/macos-einschluss/fassung-2/README.md`, Abschnitt 5.3, eine Rolle gibt. Die
   Rollennamen stehen in Abschnitt 5.4 dort (Zeilen 396 bis 397); `src/rolle.rs` selbst führt keine Namen, die Liste der cdhashes je
   Rolle schreibt der Installer. Stand 16.12.2026:

   | Rolle | Programm | `main` | Seite | Aufruf |
   |---|---|---|---|---|
   | `modellweg` | `modellweg` | `rust/crates/modellweg/src/start.rs:741`, in `haupt` direkt nach `let erste = os::eltern();` (Zeile 736) | Client des Halters | gebaut: Code `mw.geerbter_socket` (Exit 78) mit zweiter Zeile `mw.geerbter_socket_grund`, Fall `rust/crates/modellweg/tests/geerbt.rs` mit Gegenprobe |

   Abweichung bei `modellweg`, mit Grund: Die Prüfung steht nicht als erste Anweisung von `main`, sondern direkt nach der ersten
   Ablesung des Elternprozesses. Unter macOS gibt es kein Todessignal; der Vergleich einer zweiten Ablesung mit dieser ersten ist
   dort der einzige Schutz gegen einen Wechsel des Elternprozesses, und die Prüfung davor verlängerte das Fenster dieser Ablesung
   (hergeleitet). `main` öffnet bis dahin nichts, es liest nur argv (`main.rs:13`). alt (Zeile der Tabelle): „`rust/crates/modellweg/src/main.rs:7` … baut der
   Inhaber von `modellweg`“.
   | `halter` | `werkbank-halter` | `rust/crates/halter/src/main.rs:22` | Server; der Teil für macOS ist noch nicht gebaut (`main.rs:33`) | kommt mit dem Teil für macOS, vom Inhaber des Halters |

   Kein weiteres Programm hat eine Rolle nach 5.3. Dienst und Stelle prüfen einander nach der uid und nach 5.3 nur, wenn der
   Vertrag ihrer Seite das verlangt (5.4, Zeile 398). Kommt ein solches Programm oder eine neue Rolle dazu, wächst diese Tabelle,
   und das Programm ruft die Prüfung ebenso. Kein Rollenprogramm nimmt heute einen Socket über Socket-Aktivierung an
   (`LISTEN_FDS`, `launch_activate_socket`: kein Treffer unter `rust/crates`, gesucht am 16.12.2026); käme eine dazu, widerspräche
   sie dieser Pflicht.

   Unter Linux ruft vorerst kein Programm die Prüfung (Entscheid des Orchestrators, 16.12.2026). Grund: Die Prüfung der Rolle mit
   cdhash gilt für macOS; unter Linux läuft `modellweg` im Einschluss, den `werkbank-lauf` startet, und der Team-Test unter Linux
   darf an einem dort geerbten Deskriptor nicht brechen. Die Funktion selbst bleibt unter `cfg(unix)`. Hergeleitet aus dem Code:
   `werkbank-lauf` startet `modellweg` mit stdin null, stdout als Rohr und stderr null (`rust/crates/lauf/src/kind.rs:177-179`), die
   Meldeverbindung trägt beim Start close-on-exec (`rust/crates/lauf/src/meldung.rs:6-7`), die Deskriptoren 3 bis 5 sind Rohre des
   Starters. OPEN: Welche Deskriptoren `werkbank-lauf` und `bwrap` an `modellweg` übergeben, wird im Lauf gemessen; danach wird
   entschieden, ob der Aufruf auch unter Linux kommt. alt: „als erste Anweisung von `main` unter `cfg(unix)`“ und „Hergeleitet, im
   Lauf zu prüfen: Unter Linux läuft `modellweg` im Einschluss … zeigt, ob das geschieht.“
9. **Fälle von `dienst` und `stelle` mit `prozess_pflicht` (hergeleitet, nicht gemessen).** Unter macOS müssen ihre Clients der
   eigenen uid die Messung passieren. Das zeigen nach dem Lauf: `rust/crates/dienst/tests/` (`dienst.rs`, `aufsicht.rs`,
   `beenden.rs`, `beobachtung.rs`, `entwurf.rs`, `anfordern.rs`, `frist.rs`, `stelle.rs`) und `rust/crates/stelle/src/huelle/tests.rs`,
   dazu `macos_die_zweite_stufe_misst_jede_verbindung` in `src/unix.rs`.

Die Tests `die_form_mit_gruppe_legt_den_socket_0660_mit_der_gruppe_an`, `die_form_mit_gruppe_weist_jede_andere_form_ab` und `messung_setgid_gibt_dem_socket_die_gruppe_des_ordners` brauchen eine zweite Gruppe des Prozesses; ohne sie scheitern sie, weil der Fall ungeprüft bleibt. Als root etwa mit `setpriv --reuid 0 --regid 0 --groups 0,1 cargo test -p peerkanal`.

```sh
cargo fmt --all --check
cargo clippy -p peerkanal --all-targets -- -D warnings
cargo clippy -p peerkanal --all-targets --all-features -- -D warnings
cargo clippy -p peerkanal --all-targets --target aarch64-apple-darwin -- -D warnings   # am Mac
cargo check -p peerkanal --target x86_64-pc-windows-gnu
cargo check -p peerkanal --target x86_64-pc-windows-msvc
cargo test -p peerkanal
python3 -I -B rust/spec/peerkanal/bau-faelle.py && python3 -I -B rust/spec/peerkanal/fassung-2/bau-faelle.py
git status --short rust/spec/peerkanal   # erwartet: keine Änderung
<python mit jsonschema> -I rust/spec/peerkanal/pruefen.py
```

## Nachtrag 21.12.2026: Programmdatei als Link

Anlass: Unter Ubuntu 26.04 ist `/usr/bin/env` ein Link auf `../lib/cargo/bin/coreutils/env`. Der Einheitstest
`der_weg_zum_programm_gehoert_root` scheiterte dort, weil `rolle::ordner_weg_root` keinen Link zuließ. Die Prüfung wird nicht
gelockert (Entscheid des Orchestrators, 21.12.2026). Ein Link als Programmdatei gilt nur, wenn alle drei Bedingungen gelten:

1. Der Link selbst gehört root. Sein Ordner und jeder Ordner darüber ist per `lstat` ein Ordner, gehört root und ist weder für
   Gruppe noch für andere schreibbar.
2. Jedes Glied des aufgelösten Wegs gehört root, und kein Glied ist für Gruppe oder andere schreibbar.
3. Das Ziel ist eine reguläre Datei, gehört root und ist weder für Gruppe noch für andere schreibbar.

Jede Unsicherheit ist eine Ablehnung: ein Fehler beim Lesen, ein verschwundenes Glied, ein Rennen, ein Ziel, das ein Ordner ist,
ein Ziel mit `/` am Ende oder mehr als 16 Link-Stufen.

Gebaut in `src/rolle.rs`: `link_ziel_root` löst den Weg Glied für Glied selbst auf. Jeder betretene Ordner und die Datei am Ende
gehören root und sind nicht schreibbar für Gruppe und andere. Jeder weitere Link einer Kette gehört root und liegt in einem schon
gemessenen Ordner; das ist strenger als Bedingung 1, die nur den ersten Link nennt. Danach muss `canonicalize` dieselbe Datei
nennen, und `ordner_weg_root` misst diese Datei und ihre Ordner noch einmal per `lstat`. Weicht das ab, lehnt die Prüfung ab.

Stabilität zwischen Prüfen und Benutzen (hergeleitet, nicht gemessen): Jeder Ordner und jeder Link auf dem Weg gehört root und
ist für Gruppe und andere nicht schreibbar. Kein anderes Konto kann darum nach der Messung ein Glied austauschen; das kann nur
root. Eine Messung über das geöffnete Ziel per Deskriptor ist dafür nicht nötig. Die Grenze bleibt die der bisherigen Prüfung:
Die Modusbits zeigen keine ACL. Eine ACL, die einem fremden Konto Schreibrecht auf einen Ordner von root gibt, sieht die Prüfung
nicht (OPEN, gilt schon vor diesem Nachtrag).

Prüffälle (Einheitstests in `src/rolle.rs`):
- Ohne root: ein Link auf eine geschlossene Datei, eine Kette bis 16 Stufen, eine Stufe mehr wird abgelehnt. Abgelehnt werden
  Ziel, Ordner, Link oder weiterer Link einer Kette ohne den erlaubten Besitzer, Ziel oder Ordner schreibbar für Gruppe oder
  andere, ein Link auf einen Ordner, durch eine Datei, ins Leere, in eine Schleife und mit `/` am Ende. Diese Fälle vertrauen der
  eigenen uid anstelle von root und schließen das geprüfte Glied über seinen Inode aus. Dazu: ein eigener Link besteht die volle
  Prüfung nie, und mindestens ein Link von root in `/usr/bin` oder `/usr/sbin` besteht sie.
- Mit root (`#[ignore]`, `der_besitzer_root_mit_root_gemessen`): Ziel, Ordner und Link gehören nacheinander uid 65534; jeder Fall
  wird mit der echten Regel `uid == 0` abgelehnt.
- `der_weg_zum_programm_gehoert_root` bleibt unverändert und soll unter Ubuntu 26.04 und macOS bestehen.
