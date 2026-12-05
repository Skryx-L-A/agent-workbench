# portanspruch

Test help for every crate of the workspace: the claim on a port number of the loopback. No product code; a crate takes it
only as a dev-dependency (`portanspruch = { path = "../portanspruch" }`), so it never enters a package. No
`unsafe`; under Unix `rustix` (with `net`) for `closed_port`.

The test programs of the workspace run side by side. A test that binds port 0, gives the port back and then uses the
number (as a closed port, or for a program that binds it itself) can lose it: the system may give the same number to the
stand-in of another test program in that moment. Measured on the Linux build host (05.12.2026): the stand-in of
`rangkern/tests/embed.rs` counted six calls with questions that only `rangkern/tests/rueckfall.rs` asks; rueckfall had
taken its closed port from a `bind` of port 0 that it gave back at once.

- `bind_free(ip)`: a listener on a port the system picks, with the claim on its number. A number that another program has
  claimed is skipped.
- `closed_port()`: a port of 127.0.0.1 on which nothing listens, for a test that expects a refused connect. Under Unix a
  bound socket that does not listen holds it, so no program at all can listen there, also one without a claim (measured
  on the Linux build host, 05.12.2026: a closed port that only its claim protected went to the stand-in of a program
  without a claim). Under Windows only the claim holds it.
- `free_port()`: a port number on 127.0.0.1 that nobody listens on, with its claim, for a program the test starts and
  that binds the port itself. The caller holds the claim as long as it uses the number.
- `claim(port)`, `Claim`, `claims_root()`, `release_all()`.

A claim is a folder `rangkern-embed-ports/<port>` in the temporary folder of the run, made with one atomic call. The name
is the one of the first claims in `rangkern/tests/embed.rs`, so that test programs of an older state and of this one see
each other's claims. A program marks its claims alive every five seconds; a claim nobody marked for 90 seconds was left by
a program that was killed and is taken over. A claim protects only against programs that use it too.
