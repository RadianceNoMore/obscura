// Disposable feasibility bridge: the ONLY thing this TU does is call the public, non-inline
// v8::Context::DetachGlobal() declared in the locked crate's own shipped header
// (v8/include/v8-context.h:68) on a pointer handed over from Rust.
//
// Deliberately header-free. Including v8-context.h would pull in v8config.h and thereby depend on
// the archive's compile-time configuration (pointer compression / sandbox / simdutf / checks),
// which the locked crate does not export. This TU declares only the member function with the
// signature the shipped header declares, and never touches a v8 object's layout: it takes a
// pointer, calls one non-virtual member, and returns. The compiler emits the ordinary MSVC-ABI
// mangled name; the linker resolves it against the SAME locked archive the Rust crate links.
// No hand-written decorated name, no second copy of the archive.

namespace v8 {
class Context {
 public:
  void DetachGlobal();
};
}  // namespace v8

extern "C" void probe_detach_global(const v8::Context* ctx) {
  const_cast<v8::Context*>(ctx)->DetachGlobal();
}
