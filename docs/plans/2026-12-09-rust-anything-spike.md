# S3: rust-anything dice spike

Date 2026-12-10. Tool: installed `rust-anything` as is (not upgraded). Work copy: `~/.cache/nethacked-spikes/ra/`
(`nh/` = copy of NetHack-5.0.0; `wrap/` = minimal tree with the crate at `wrap/rust/wrap-rs/`).

## Result

- Cases recorded: 1439 (0 threw). `diff`: **1439/1439 match** (w_rn2 154, w_rnd 154, w_rnl 224, w_d 223, w_rne 222, w_rnz 222, w_seq 222, sgn 17, sys_random_seed 1).
- `gate`: all checks pass except `size`: 200 lines of Rust against 36 lines of C (5.6x). The ratio is taken against the
  wrapper (`wrap.c`), not against the 492 lines of `rnd.c` + `isaac64.c` it stands in for, so it measures the wrong thing here.
- Port: `src/port.rs`, 233 lines (after `cargo fmt`): ISAAC64 (init, reseed, update, mix, next_u64), `rn2`, `rnd`, `rnl`, `d`, `rne`, `rnz`,
  each taking luck and level as arguments. `#![forbid(unsafe_code)]` in the port; the 19 `unsafe` hits are the generated `lib.rs` FFI.

## The wrapper (needed)

- `analyze nh --lang c` gives unit id `src/rnd.c` (wave 2, caution, deps `hack.c`, `isaac64.c`). `bridge nh src/rnd.c` works.
- `record` on that crate fails: it compiles every C file in the repo ("original sources") and dies on `win/win32`, `sys/msdos`
  (no `windows.h`, no Lua). Bridging `rnd.c` in the full tree is not possible.
- So: `wrap/` holds copies of `include/`, `rnd.c`, `isaac64.c` and `src/wrap.c` (45 lines). It defines `struct you u`, `panic`,
  `has_strong_rngseed`, `sys_random_seed`, `sgn` (hacklib, verbatim) and entry points `w_rn2(seed,x)`, `w_rnd`, `w_rnl(seed,luck,x)`,
  `w_d`, `w_rne(seed,level,x)`, `w_rnz(seed,level,i)`, `w_seq(seed,k,x)` (k-th draw of the stream). Each entry reseeds ISAAC64, so a case is stateless.
- Wrapper guards out-of-domain input (x<=0, n<0 or n>1000) and returns 0. Without them the generated inputs (`d(2147483647, ..)`,
  `rn2(0)`) made `record` run for minutes and crash the driver. The released C build has no such guard either.
- `Luck` is `(schar)` in `struct you`: `rnl` receives luck truncated to 8 bits. The first diff caught this (29 mismatches); fixed in the port.
- Stub `~/.cache/nethacked-spikes/stubs/nhlua.h` already existed. `CFLAGS=-I<wrap>/include -I<stubs> -isysroot $(xcrun --show-sdk-path)`.

## What the tool could not do

- Build a unit inside the whole tree (above). One unit per minimal tree is the workable shape for C.
- Generate sensible inputs for C: it fuzzes int extremes, so every function needs a domain-guarding wrapper.
- Carry state: no way to record a stream of calls on one live RNG; stream coverage comes only from `w_seq`/`w_d`.
- Install as generated: `Cargo.toml` pins `rust-version = "1.97"`, installed rustc is 1.88; I lowered it to 1.88 in the scratch crate.
- Size gate compares with the wrapper, not the ported C. `analyze` on the full tree reports 304 parse errors (win/outdated trees).
- Does not port `panic` (variadic) or anything touching `struct monst`; irrelevant for dice.

## Adoption

The core draws from ChaCha (`rand_chacha`) today. Taking C's ISAAC64 stream moves every golden fingerprint, so it is a milestone-level
change, not a slice side effect. The port itself is done and verified against C on 1439 cases; what remains is wiring it into the core
(RNG trait, seed mapping, `u.uluck`/`u.ulevel` plumbing), regenerating goldens, and replay tests against recorded C streams.
Price: about 2 agent-slices (Sonnet): one to adopt `port.rs` into `nethacked-core` behind the current RNG interface with its tests,
one to switch the default and regenerate goldens in the one slice the workflow allows.
Recommendation: keep `port.rs` as a test oracle for the dice now; switch the core to ISAAC64 only in the milestone that is allowed to regenerate goldens.
