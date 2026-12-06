//! The random name a realm publishes its frame bookkeeping under.
//!
//! The registries (`fw`/`fe`/`fo`/`liveFrameIds`/`forgetFrame`/`initFrames`/
//! `summary`, plus this realm's frame ids) used to live on `globalThis` under
//! fixed names. Those names were non-enumerable and filtered from the reflection
//! APIs, but any script that *guessed* one could still read the engine's frame
//! registry directly, so page script could identify the engine by probing a name.
//!
//! Instead the registries live in the bootstrap closure and are published under
//! one random name per process, regenerated every run:
//!
//! * the host reaches them through the name, which it learns from this module and
//!   hands to the JS layer at init (`__obscura_init(..., regName, ...)`);
//! * the bootstrap marks the name non-enumerable and adds it to the live hide
//!   list, so it is absent from `Object.keys`, `for...in`, `getOwnPropertyNames`
//!   and the descriptors as well as from direct reads of any fixed name;
//! * nothing derives the name from anything a page can observe.
//!
//! Engine snippets write the placeholder `__OBSCURA_REG__` and the evaluation
//! entry points substitute the real name, so the name appears in exactly one
//! place and no call site has to thread it through.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::OnceLock;

/// Placeholder used in engine scripts; replaced by [`handle`] before evaluation.
pub const PLACEHOLDER: &str = "__OBSCURA_REG__";

static HANDLE: OnceLock<String> = OnceLock::new();

/// 64 bits from the OS-seeded hasher, so the name differs per process without
/// pulling in an RNG dependency.
fn random_u64() -> u64 {
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u8(0);
    hasher.finish()
}

/// The name the frame registries are published under for this process.
pub fn handle() -> &'static str {
    HANDLE.get_or_init(|| format!("__r{:016x}{:016x}", random_u64(), random_u64()))
}

/// Replace [`PLACEHOLDER`] in an engine script with the real handle.
///
/// Scripts that do not contain the placeholder come back unchanged, so page and
/// CDP-supplied source is never rewritten.
pub fn substitute(source: &str) -> String {
    if source.contains(PLACEHOLDER) {
        source.replace(PLACEHOLDER, handle())
    } else {
        source.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handle_is_not_a_fixed_name_and_stays_stable() {
        // Bind to a different name: `let handle = handle();` shadows the function and
        // the later `handle()` call becomes "expected function, found &str".
        let first = handle();
        assert!(first.starts_with("__r"), "unexpected handle: {first}");
        assert_eq!(first.len(), 3 + 32, "handle should be 32 hex digits");
        assert_eq!(first, handle(), "the handle must not change within a process");
        assert!(!first.contains("obscura"), "the handle must not name the engine");
        assert!(!first.contains("_o_"), "the handle must not be guessable from the old names");
    }

    #[test]
    fn substitution_only_touches_scripts_that_use_the_placeholder() {
        let page_source = "console.log('__OBSCURA_REG__ is not mine')";
        assert_eq!(substitute("page code, untouched"), "page code, untouched");
        assert_eq!(substitute(page_source), page_source.replace(PLACEHOLDER, handle()));
        assert!(substitute("globalThis.__OBSCURA_REG__.fe[x]").contains(handle()));
    }
}
