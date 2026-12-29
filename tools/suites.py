"""Runs each test of some suites of tests by itself, 12 at once, and says the slowest and
those that fail: python3 tools/suites.py core rack notes... Build the tests first."""
import os, re, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
def one(job):
    exe, name = job
    t = time.time()
    r = subprocess.run([exe, "--exact", name, "--nocapture"], cwd=ROOT, capture_output=True, text=True)
    return time.time() - t, name, r.returncode, r.stdout + r.stderr
jobs = []
for suite in sys.argv[1:]:
    crate = {"panel": "prodigee", "tools": "prodigee-tools"}.get(suite, "prodigee-core")
    out = subprocess.run(["cargo", "test", "-p", crate, "--test", suite, "--no-run"], cwd=ROOT, capture_output=True, text=True)
    exe = ROOT + "/" + re.search(r"\((target/[^)]*)\)", out.stdout + out.stderr).group(1)
    names = subprocess.run([exe, "--list"], cwd=ROOT, capture_output=True, text=True).stdout
    jobs += [(exe, l[:-6]) for l in names.splitlines() if l.endswith(": test")]
with ThreadPoolExecutor(12) as pool:
    done = sorted(pool.map(one, jobs), reverse=True)
print(len(done), "tests")
for t, name, code, _ in done[:8]:
    print(f"{t:6.1f} s  {name}")
bad = [(n, o) for _, n, c, o in done if c]
print("FAILED:", ", ".join(n for n, _ in bad) or "none")
for name, out in bad[:4]:
    i = out.find("panicked")
    print(f"--- {name}: {out[i:i+420]}")
sys.exit(bool(bad))
