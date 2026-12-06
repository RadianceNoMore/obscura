# Disposable bridge + snapshot feasibility probe (design-only artifact)

Authorised as ONE bounded probe. It answers a single embedding question and nothing else:
with the documented precondition honoured (`v8::Context::DetachGlobal()` called first), can a
retained global object be handed to a freshly created snapshot-based context so the new context
keeps that object's identity while getting a completely fresh realm?

It is NOT an engine change, NOT a deno integration test, and NOT evidence about live behaviour.
Separate, unproven gates remain: deno ops/modules, document retirement, security tokens at the
deno layer, queued-message incarnation, and retained removed references.

Layout:
- `src/bridge.cc` — the only new compilation unit: header-free declaration of the public
  non-inline member from the locked crate's shipped header (`v8/include/v8-context.h:68`), called
  on a pointer handed over from Rust. Links through the crate's existing archive; no duplicate
  archive, no hand-written decorated name, no `binding.cc` edit.
- `build.rs` — compiles that TU with MSVC (MSVC-ABI compatible with the clang-cl-built archive).
- `src/main.rs` — the probe sequence and its printed verdict.

Hard stop conditions, by design: if the crate's snapshot path is unavailable, if V8 rejects the
reuse, or if any configuration step would require reconstructing V8's build system.
