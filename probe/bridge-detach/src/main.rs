
//! Disposable embedding feasibility probe. NOT an engine change, NOT a live test.
//!
//! Question: with the documented precondition honoured (public `DetachGlobal` called first),
//! can a retained global-proxy object be handed to a freshly created context, so that the new
//! context keeps that object's identity while getting a completely fresh realm?
//!
//! Shape follows the planner's gate:
//!   * snapshot-based context creation (`Context::from_snapshot`), the same V8 API path deno_core
//!     uses for a realm -- this is NOT deno's snapshot blob or global template, and is labelled so;
//!   * the documented, supported detach: a separately compiled TU calling the public
//!     `v8::Context::DetachGlobal()` on the handle, linking through the one locked archive;
//!   * fresh context created with the retained proxy as its global object;
//!   * strict identity (same handles compared with `strict_equals`), fresh lexical/global/prototype
//!     state, a receiver/creation-context check, and a full GC before re-asserting.
//!
//! Any V8 CHECK/abort is a result: the workflow records the real exit code and the raw log.

unsafe extern "C" {
  /// Implemented in src/bridge.cc. Takes the pointer convention the crate's own externs use
  /// (the dereferenced handle), calls one non-inline public member, returns.
  fn probe_detach_global(ctx: *const v8::Context);
}

macro_rules! eval_str {
  ($scope:expr, $code:expr) => {{
    let src = v8::String::new($scope, $code).unwrap();
    let script = v8::Script::compile($scope, src, None).unwrap();
    let out = script.run($scope).unwrap();
    out.to_string($scope).unwrap().to_rust_string_lossy($scope)
  }};
}

macro_rules! eval_local {
  ($scope:expr, $code:expr) => {{
    let src = v8::String::new($scope, $code).unwrap();
    let script = v8::Script::compile($scope, src, None).unwrap();
    script.run($scope).unwrap()
  }};
}

fn main() {
  let platform = v8::new_default_platform(0, false).make_shared();
  v8::V8::initialize_platform(platform);
  v8::V8::initialize();
  println!("probe: v8 initialised");

  let isolate = &mut v8::Isolate::new(v8::CreateParams::default());
  v8::scope!(let hs, isolate);

  // ---- Context A, snapshot-based (same creation API path as a deno realm).
  let a = match v8::Context::from_snapshot(hs, 0, v8::ContextOptions::default()) {
    Some(context) => context,
    None => {
      println!("probe_result=NO_SNAPSHOT_CONTEXT: the crate ships no usable default snapshot at index 0");
      return;
    }
  };
  println!("A: created via Context::from_snapshot(index 0, default options)");

  let a_global = a.global(hs);
  let a_proxy = v8::Global::new(hs, a_global);

  let a_setup = {
    let scope = &v8::ContextScope::new(hs, a);
    eval_str!(scope,
      "(() => { globalThis.marker = 'A'; let lexical = 'A'; \
                Object.getPrototypeOf([]).__patched = 'A'; \
                return JSON.stringify({ marker: globalThis.marker, lexical: typeof lexical, \
                  ownMarker: Object.prototype.hasOwnProperty.call(globalThis, 'marker') }); })()")
  };
  println!("A setup: {a_setup}");

  let a_array = v8::Global::new(hs, {
    let scope = &v8::ContextScope::new(hs, a);
    eval_local!(scope, "Array")
  });

  // ---- Supported detach: the documented precondition for reuse.
  println!("detach: calling public v8::Context::DetachGlobal() through the bridge TU");
  // Established conversion: Local<T> derefs to T (handle.rs:226), so the deref'd object's
  // address is the pointer convention the crate's own externs use (binding.cc ptr_to_local).
  unsafe { probe_detach_global(&*a as *const v8::Context) };
  println!("detach: returned");

  // ---- Context B reusing A's global object.
  let proxy_local = v8::Local::new(hs, &a_proxy);
  let b = match v8::Context::from_snapshot(hs, 0, v8::ContextOptions {
    global_object: Some(proxy_local.into()),
    ..Default::default()
  }) {
    Some(context) => context,
    None => {
      println!("probe_result=REUSE_REJECTED: from_snapshot returned None when given the detached global object");
      return;
    }
  };
  println!("B: created via Context::from_snapshot with the detached global object");

  let identity = b.global(hs).strict_equals(proxy_local.into());
  println!("STRICT IDENTITY  B.global === A proxy: {identity}");

  let b_state = {
    let scope = &v8::ContextScope::new(hs, b);
    eval_str!(scope,
      "(() => { const proto = Object.getPrototypeOf([]); \
                return JSON.stringify({ ownMarker: Object.prototype.hasOwnProperty.call(globalThis, 'marker'), \
                  marker: typeof globalThis.marker, lexical: typeof lexical, \
                  patched: ('__patched' in proto) ? proto.__patched : 'absent' }); })()")
  };
  println!("B realm state: {b_state}");

  let receiver_same = {
    let scope = &v8::ContextScope::new(hs, b);
    let b_array = eval_local!(scope, "Array");
    b_array.strict_equals(v8::Local::new(hs, &a_array))
  };
  println!("RECEIVER/CREATION CONTEXT  B.Array === A.Array: {receiver_same} (false means B has its own intrinsics)");

  // A's own realm, if it is still usable after the detach (informational, not an error).
  let a_after = {
    let scope = &v8::ContextScope::new(hs, a);
    eval_str!(scope, "JSON.stringify({ marker: (typeof globalThis.marker==='undefined')?'absent':globalThis.marker, lexical: typeof lexical })")
  };
  println!("A after detach: {a_after}");

  // ---- Teardown/GC: the retained proxy must survive a full collection.
  isolate.request_garbage_collection_for_testing(v8::GarbageCollectionType::Full);
  println!("GC: full collection requested");
  let identity_after_gc = b.global(hs).strict_equals(v8::Local::new(hs, &a_proxy).into());
  println!("AFTER GC  B.global === A proxy: {identity_after_gc}");

  println!("probe_result=DONE identity={identity} identity_after_gc={identity_after_gc} b_state={b_state}");
  unsafe { v8::V8::dispose(); }
  v8::V8::dispose_platform();
}
