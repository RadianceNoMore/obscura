#!/usr/bin/env python3
"""Verify from page script that the engine's frame registries are unreachable.

Read-only: one local `data:` page, no network. The registries are published under a
random per-process name (see crates/obscura-js/src/registry.rs), so this checks
that (a) no fixed or predictable name reaches them, by direct read, by `in`, and by
property descriptor; (b) the replacement names the engine used before this change
are gone too; (c) reflection lists expose nothing engine-shaped; and (d) the frame
machinery still works, so the absence of a finding is not the absence of the thing.

Exit status is non-zero on any leak. `--annotate` emits GitHub workflow commands so
the result is readable from the check-run annotations when logs are not.
"""

import json
import subprocess
import sys

PROBE = r"""(function () {
  var legacy = ['__obscura_frameWindows', '__obscura_frameElements', '__obscura_frameObjects',
                '__obscura_liveFrameIds', '__obscura_forgetFrame', '__obscura_frameId',
                '__obscura_parentFrameId', '__obscura_init_frames', '__obscura_activateSummary'];
  var renamed = ['_o_fw', '_o_fe', '_o_fo', '_o_lf', '_o_ff', '_o_fi', '_o_pf', '_o_if', '_o_as'];
  var guesses = ['frameWindows', 'frameRegistry', '_registry', '_reg', '__reg', 'obscura',
                 '__obscura', '_frames', '__frames', 'registry', '_frameRegistry',
                 '__obscura_registry', 'frameElements'];
  var probes = legacy.concat(renamed).concat(guesses);
  var leaks = [];
  for (var i = 0; i < probes.length; i++) {
    var n = probes[i];
    if (typeof window[n] !== 'undefined') leaks.push(n + ':typeof');
    if (n in window) leaks.push(n + ':in');
    if (typeof Object.getOwnPropertyDescriptor(window, n) !== 'undefined') leaks.push(n + ':descriptor');
  }
  // Frame state is created with the frame: create one before concluding anything.
  var f = document.createElement('iframe');
  f.src = 'about:blank';
  document.body.appendChild(f);
  var own = Object.getOwnPropertyNames(window);
  // Reported, not asserted: the frame element itself carries engine internals. That
  // leaks frame ids and window objects (not the registry), and is a separate vector.
  var elementInternals = ['_frameId', '_iframeWin', '_iframeOpaque']
    .filter(function (k) { return typeof f[k] !== 'undefined'; });
  return JSON.stringify({
    leaks: leaks,
    frameElementInternals: elementInternals,
    obscuraNamedGlobals: own.filter(function (k) { return /obscura/i.test(k); }),
    oldStyleGlobals: own.filter(function (k) { return /^_o_/.test(k); }),
    randomHandleLooking: own.filter(function (k) { return /^__r[0-9a-f]{32}$/.test(k); }),
    frameCount: window.length,
    ownPropertyCount: own.length
  });
})()"""


def main():
    if len(sys.argv) < 2:
        print("usage: verify_globals.py <path-to-obscura.exe> [--annotate]")
        return 2
    binary = sys.argv[1]
    annotate = "--annotate" in sys.argv
    page = "data:text/html,<title>globals</title><body>x</body>"
    out = subprocess.run([binary, "fetch", page, "--eval", PROBE],
                         capture_output=True, text=True, timeout=120)
    payload = None
    for line in (out.stdout or "").splitlines():
        line = line.strip()
        if line.startswith("{") and '"frameCount"' in line:
            payload = line
    if payload is None:
        message = "no probe result from --eval (stdout tail: %s)" % (
            (out.stdout or out.stderr or "").strip().splitlines()[-1:] or "empty")
        print("GLOBALS VERIFY FAILED: " + message)
        if annotate:
            print("::error::globals-probe: " + message)
        return 1
    r = json.loads(payload)

    failures = []
    def report(_level, name, detail, ok):
        print("%-34s %s  %s" % (name, "ok  " if ok else "FAIL", detail))
        if annotate:
            print("::%s::globals-%s: %s" % ("notice" if ok else "error", name.replace(" ", "-"), detail))
        if not ok:
            failures.append(name)

    report("x", "fixed-or-guessable names", "leaks: %s" % (", ".join(r["leaks"]) or "none"), not r["leaks"])
    report("x", "obscura-named globals", ", ".join(r["obscuraNamedGlobals"]) or "none", not r["obscuraNamedGlobals"])
    report("x", "old internal names", ", ".join(r["oldStyleGlobals"]) or "none", not r["oldStyleGlobals"])
    report("x", "handle visible by reflection", ", ".join(r["randomHandleLooking"]) or "none", not r["randomHandleLooking"])
    report("x", "frame machinery", "window.length=%s" % r["frameCount"], r["frameCount"] >= 1)
    print("reported separately (not this fix): frame element internals readable: %s"
          % (", ".join(r.get("frameElementInternals") or []) or "none"))
    print("own property count: %s" % r["ownPropertyCount"])
    if failures:
        print("GLOBALS VERIFY FAILED: " + ", ".join(failures))
        return 1
    print("GLOBALS VERIFY PASSED: no fixed, replacement or guessable name reaches the "
          "frame registries, reflection lists are clean, and frames still work")
    return 0


if __name__ == "__main__":
    sys.exit(main())
