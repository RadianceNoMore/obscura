
//! Raw V8 feasibility probe. NOT an engine fix, NOT a deno_core test.
//!
//! Question: if the global proxy created by one context is handed to a brand new context via
//! `ContextOptions::global_object`, does V8 keep that object's identity while giving the new
//! context a completely fresh realm (globals, lexicals, prototypes)?
//!
//! Context for the question, from the locked sources:
//!   v8/include/v8-context.h:64-68  "Detaches the global object from its context before the
//!                                   global object can be reused to create a new context.
//!                                   void DetachGlobal();"
//!   v8/src/context.rs:86-89        "An optional global object to be reused for the newly created
//!                                   context. This global object must have been created by a
//!                                   previous call to Context::New with the same global template.
//!                                   The state of the global object will be completely reset and
//!                                   only object identify will remain."
//!
//! `Context::DetachGlobal` has no Rust binding in this crate and the prebuilt path never compiles
//! src/binding.cc (build.rs:103-124), so this probe deliberately does NOT detach: it establishes
//! whether reuse-without-detach is accepted at all. A CHECK/abort is a result, not a probe bug.
//!
//! Identity is proven inside JS (write from B, read from A) so no Rust identity API is used.

macro_rules! eval {
  ($scope:expr, $code:expr) => {{
    let src = v8::String::new(&mut *$scope, $code).unwrap();
    let script = v8::Script::compile(&mut *$scope, src, None).unwrap();
    let out = script.run(&mut *$scope).unwrap();
    out.to_string(&mut *$scope).unwrap().to_rust_string_lossy(&mut *$scope)
  }};
}

fn main() {
  let platform = v8::new_default_platform(0, false).make_shared();
  v8::V8::initialize_platform(platform);
  v8::V8::initialize();
  println!("probe: v8 initialised");

  let isolate = &mut v8::Isolate::new(v8::CreateParams::default());
  v8::scope!(let handle_scope, isolate);

  // ---- Context A: the "initial child window", default global template (the documented
  // precondition for reuse is that both contexts share the same global template).
  let a = v8::Context::new(handle_scope, Default::default());
  let a_global = a.global(&mut *handle_scope);
  println!("A: global proxy obtained");

  let a_setup = {
    let scope = &mut v8::ContextScope::new(&mut *handle_scope, a);
    eval!(scope,
      "(() => { globalThis.marker = 'A'; let lexical = 'A'; \
                globalThis.obj = { tag: 'A' }; \
                Object.getPrototypeOf([]).__patched = 'A'; \
                return JSON.stringify({ marker: globalThis.marker, lexical: typeof lexical, \
                  patched: Object.getPrototypeOf([]).__patched }); })()")
  };
  println!("A setup: {a_setup}");

  // ---- Context B: a brand new context told to reuse A's global object.
  println!("probe: creating Context B with global_object = A's global proxy (no detach)");
  let b = v8::Context::new(&mut *handle_scope, v8::ContextOptions {
    global_object: Some(a_global.into()),
    ..Default::default()
  });
  println!("probe: Context B created -- V8 accepted reuse without DetachGlobal");

  let b_state = {
    let scope = &mut v8::ContextScope::new(&mut *handle_scope, b);
    eval!(scope,
      "(() => { const own = Object.prototype.hasOwnProperty.call(globalThis, 'marker'); \
                const marker = typeof globalThis.marker; \
                const lexical = typeof lexical; \
                const proto = Object.getPrototypeOf([]); \
                const patched = ('__patched' in proto) ? proto.__patched : 'absent'; \
                globalThis.fromB = 'B'; \
                return JSON.stringify({ ownMarker: own, marker, lexical, patched }); })()")
  };
  println!("B state: {b_state}");

  let a_after = {
    let scope = &mut v8::ContextScope::new(&mut *handle_scope, a);
    eval!(scope,
      "JSON.stringify({ marker: globalThis.marker, lexical: typeof lexical, \
        patched: Object.getPrototypeOf([]).__patched, \
        fromB: (typeof globalThis.fromB === 'undefined') ? 'absent' : globalThis.fromB })")
  };
  println!("A after reuse: {a_after}");

  println!("probe: done -- identity/state verdict is in the lines above");
  unsafe { v8::V8::dispose(); }
  v8::V8::dispose_platform();
}
