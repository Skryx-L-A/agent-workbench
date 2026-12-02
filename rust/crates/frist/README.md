# frist

A socket with a time limit that a signal never ends early. The crate is a leaf of the workspace: no dependency, no thread,
no `unsafe`. Every crate that reads or writes a socket with a time limit takes it with one path dependency
(`frist = { path = "../frist" }`); no package enters the graph.

## Contract

**Rule (decision of the orchestrator, 29.11.2026): every reader and writer of a socket with a time limit goes through `frist`.**
A time limit is `set_read_timeout`, `set_write_timeout`, `SO_RCVTIMEO` or `SO_SNDTIMEO` with a value, on a TCP or Unix
socket, directly or through a wrapper of the crate. A new place of this kind uses `frist::Strom`; it does not write its own
loop around `ErrorKind::Interrupted`.

Why: a socket with a time limit gives `EINTR` on a signal even under `SA_RESTART` (signal(7)). Under Linux it is enough that
another thread of the same process starts a child with `posix_spawn` (`std::process::Command`) and the child ends; the
reader then sees `ErrorKind::Interrupted` although no handler is set. Without a time limit the kernel restarts the call.
Measured under Linux: about 1500 `EINTR` in 10 s on 4 readers while 8 threads start children; 0 with `fork`, with `SIGCHLD`
on `SIG_IGN`, with `SIGCHLD` blocked in the readers and without a time limit. Measured on macOS: 0 `EINTR` on the bare socket
in 3 runs with about 31 000 children; the adapter holds the rule there all the same. That macOS run is no model: it started
about 31 000 children within seconds on a shared machine and is, derived, the cause of fork failures of other processes on
that machine on 29.11.2026. A test with children runs only under Linux, with at most 4 children at a time, one after the
other under `testhilfe::sperre` (see below); macOS gets its own bounded form later, measured on a quiet machine.
A reader that counts `Interrupted` as the end, a fault or a reason gives a wrong answer.

### What `Strom` guarantees

1. `Strom::neu(socket, ende)` holds one end in time for all reads and writes; `Strom::mit_frist(socket, frist)` sets it
   `frist` from now, `ende_setzen` moves it (for example once per message of a long connection).
2. Before each `read`, `write` and `flush` the time left until the end is set as the limit of that side of the socket
   (`Sockel::frist_setzen`). The limit is never zero.
3. A call that gives `ErrorKind::Interrupted` is tried again with the new rest, while time is left.
4. When the time is up before a try, the call ends with `ErrorKind::TimedOut` and the socket is not called.
5. Every other result comes back at once and unchanged. The end of the limit inside the socket is such a result:
   `WouldBlock` under Unix, `TimedOut` under Windows. A fault of `frist_setzen` comes back without the call, with one
   exception: `EINVAL` of the system (macOS refuses `SO_RCVTIMEO` on a Unix socket whose other side has closed; measured,
   while a TCP socket and a datagram socket take the limit then). The call is made all the same and returns at once
   (`Ok(0)`, the end), so no crate needs a wrapper of its own for it (decision of the orchestrator, 29.11.2026). An error a
   wrapper builds itself has no number of the system and still comes back without the call. alt: "A fault of
   `frist_setzen` comes back without the call."
6. TLS goes on top of `Strom`, never below it: then the handshake and the TLS stream never see `EINTR` either.

### Interface

- `trait Sockel: Read + Write { fn frist_setzen(&self, lesen: bool, d: Duration) -> io::Result<()>; }` with impls for
  `TcpStream`, `&TcpStream`, `UnixStream` and `&UnixStream` (Unix) and for `&mut S` of every `S: Sockel`. A wrapper of a
  crate around its socket and a stand-in of a test implement it themselves.
- `Strom<S>`: `neu`, `mit_frist`, `ende`, `ende_setzen`, `innen`, `innen_mut`, `zerlegen`; `Read` and `Write` for `S: Sockel`.
  A read or write on `innen()` bypasses the adapter.
- `Datagramm<'a>(&'a UnixDatagram)` (Unix): a datagram socket as a `Sockel`; a read is one `recv`, a write one `send` on a
  connected socket, flushing does nothing. A crate takes it instead of its own wrapper.
- `verbinden(&[SocketAddr], ende) -> io::Result<Strom<TcpStream>>`: the first address that takes the connection before the
  end. The addresses are tried in their order (as resolved); each try gets at most the rest divided by the number of
  addresses left, so the last one gets the whole rest, and a try that fails before its share gives the rest on (the share
  is computed anew before each try). The end stays the hard limit: no try reaches past it. `TimedOut` without a try when the
  time is up, the error of the last try when none connected, `InvalidInput` for an empty list. `TcpStream::connect_timeout`
  tries its wait again after `EINTR` itself. Why: under Windows `localhost` resolves to `::1` first and a refused try is
  repeated there for about 2 s; with the whole rest on the first try, a server only on `127.0.0.1` was not reached through
  `localhost` within 2 s (decision of the orchestrator, 02.12.2026). alt: "the first address that takes the connection
  before the end, each try with the rest as its limit."
- `rest(ende) -> Option<Duration>`: the time left, `None` when it is up.

`accept` is not covered: std sets no time limit on a listener, and without one the kernel restarts the call.

## Tests

- Unit tests (`src/lib.rs`) with a stand-in socket: `EINTR` before a read, a write and a flush; lasting `EINTR` ends with
  `TimedOut` at the limit and not before; another fault comes back at once; the limits land on the right side of real TCP
  and Unix sockets and their references; `verbinden`: the share of each try, a server only on `127.0.0.1` reached through
  `localhost` (and through `::1` given first) within 2 s, an address of TEST-NET-1 (`192.0.2.0/24`, nothing answers) that
  leaves time to the next, and only such addresses ending within the limit. One test is for the Windows VM only
  (`#[ignore]`, run with `--ignored`): it prints a line `GEMESSEN` per try through `localhost`.
- `tests/kinder.rs`, its own test program, Linux only. Readers on TCP and Unix sockets wait for one byte per round, through
  `Strom` and on the bare socket. The counter probe stops the process after each round and lets it go on
  (`testhilfe::anhalten_und_fortsetzen`, one child at a time): each reader through `Strom` gets every byte with no error,
  and the test is red when the bare readers see no `EINTR`. The case of the finding runs the same readers next to a bounded
  source of children (`testhilfe::Kinderquelle`, 4 threads, at most 2000 children each); with at most 4 children at the same
  time the bare readers saw no `EINTR` in 10 runs (measured), so that test requires only the adapter side to be clean. A
  third test checks the bounds of the source, its lock and that it leaves no thread behind.

## Test help (feature `testhilfe`)

For reproductions in the tests of other crates: `frist = { path = "../frist", features = ["testhilfe"] }` under
`[dev-dependencies]`. The feature is off in every delivered build, so the adapter stays without a thread; this crate takes
itself as a dev-dependency with the feature, so a plain `cargo test -p frist` builds it.

- `Kinderquelle::starten(faeden, je)`: at most `HOECHSTENS` (4) threads, each starts `/usr/bin/true` at most `je` times and
  waits for each child before the next. The source never has more than 4 children at the same time and leaves none behind.
  `beenden()` (or the drop, also when a test panics) stops the threads, waits for them and returns the number of children.
- `sperre()`: one lock per test program. A source holds it from its start to its end, so the tests with children of one test
  program run one after the other, whatever `--test-threads` says. A test with children of its own takes it the same way.
- `anhalten_und_fortsetzen(&sperre)`: stops the own process for about 50 ms and lets it go on (`SIGSTOP`, `SIGCONT`) through
  one child `/bin/sh`. Under Linux every blocked read or write on a socket with a time limit then ends with `EINTR`
  (signal(7)): the deterministic counter probe, with one child instead of a source.
- `spitze()`: the most children that ran at the same time so far; `laufend()`: the threads of sources that have not ended.

Why a feature and not `cfg(test)`: `cfg(test)` holds only while this crate builds its own unit tests, so no other crate
could use the help. A feature that only dev-dependencies switch on keeps it out of the delivered build. A test with children
runs only under Linux (`cfg(target_os = "linux")`): the effect is measured there, and no such test runs on the Mac.
