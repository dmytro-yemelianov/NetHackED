# c2rust spike (S2)

Work dir: ~/.cache/nethacked-spikes/c2rust/ (output `out/`).

Installed: c2rust 0.22.1 (needs LLVM <= 21; LLVM 23 fails in AstExporter.cpp:
`getTypeForDecl` is deleted). `brew install llvm@21` (21.1.8) used with
LLVM_CONFIG_PATH=/opt/homebrew/opt/llvm@21/bin/llvm-config. Side effect: c2rust
auto-installed rustup toolchain nightly-2023-04-15 (its rustfmt pin; also the
only one that checks the output). No other installs.

| file | transpiled | lines | `unsafe` | cargo check |
|---|---|---|---|---|
| rnd.c | yes | 1204 | 24 | ok |
| hacklib.c | yes | 1493 | 55 | ok on nightly-2023-04-15; on current nightly 1 error (`::core::ffi::VaListImpl` in nh_snprintf, removed upstream) |
| zap.c | yes | 15218 | 166 | ok (2023 nightly) |
| uhitm.c | yes | 21328 | 160 | ok (2023 nightly) |

(`unsafe` counts the keyword, mostly `unsafe extern "C" fn`.) Checked as one crate with a
hand-written Cargo.toml (libc, c2rust-bitfields); Cargo.lock had to be deleted for the 2023 cargo.

## How things come out

- `u`, `gy` (`gy.youmonst`), `mons` are `extern "C" { static mut u: you; ... }`
  declared in each file. They are defined nowhere in the output: they need the
  untranspiled C files (decl.c, mondata, etc.) or a whole-tree transpile.
  `levl` was not referenced by these four files as a global of its own.
- `struct monst *` is `*mut monst`; structs are `#[repr(C)]` with the full field
  list (bitfields via c2rust_bitfields). Field access is `(*mdef).data`.
- Every cross-file call (`pline`, `Monnam`, `xkilled`) is an extern fn decl.
  Variadics (`pline`, `You`) are declared as `...`; only definitions of
  variadics (hacklib nh_snprintf) need nightly `c_variadic`.
- Macros expand in place: `Blind` is a 4-line `u.uprops[BLINDED]` test at every use.

## mhitm_ad_fire (uhitm.rs:8068-8262, 195 lines; C: uhitm.c:2521, 103 lines), verbatim

```
    let mut pd: *mut permonst = (*mdef).data;
    let orig_dmg: ::core::ffi::c_int = (*mhm).damage;
    if magr == &raw mut gy.youmonst {
        if mhitm_mgc_atk_negated(magr, mdef, TRUE) != 0 {
            (*mhm).damage = 0 as ::core::ffi::c_int;
            return;
        }
        if !((u.uprops[BLINDED as ::core::ffi::c_int as usize].intrinsic != 0
            || u.uprops[BLINDED as ::core::ffi::c_int as usize].extrinsic != 0)
            && u.uprops[BLINDED as ::core::ffi::c_int as usize].blocked == 0)
        {
```

## Whole-tree transpilation would need

- Generated headers from makedefs (pm.h, onames.h, date.h, verinfo.h) and a real
  configured build to get a true compile_commands.json (bear/compiledb).
- Real Lua headers (vendored in lib/lua) instead of the stub.
- About 130 files in src/, an estimated several hundred thousand lines of Rust;
  four files went through cleanly, which is a good sign, not a proof.

## Rust-only oracle?

Partly. Output is raw-pointer `#[repr(C)]` Rust: C behaviour in Rust syntax, not a
model. Blockers: the 2023 nightly pin and variadic code; globals defined across the
whole tree, so partial output cannot link without real C objects; Lua and window
stubs; unreadable output, so it is an oracle only, not port source. Its one gain over
compiling the C: one cargo toolchain and in-process calls for per-function fuzzing.

## Price and recommendation

About 6 to 9 agent-slices: 2 for a configured build and compile database, 2 to 3 for
whole-tree transpile and link fixes, 2 for an in-process harness, 1 for the CI nightly pin.

Recommendation: do not adopt c2rust as the oracle in M1; keep C compiled as the
oracle, and use c2rust only to read raw struct layouts or as a one-off
cross-check, since it works per file but yields no readable port source.
