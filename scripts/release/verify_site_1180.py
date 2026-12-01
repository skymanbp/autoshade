"""Verify autoshade.dev serves exactly the bytes git tracks under site/ (v1.6.1 copy).

Three things make this not a plain `cmp`:

* Cloudflare injects its analytics beacon into every HTML response. It is the
  ONE permitted difference, so it is removed by SHAPE - a script tag loading
  `static.cloudflareinsights.com` - rather than by a byte count, which drifts.
  The matched text is never printed: it carries a site token, and this
  script's output goes into a transcript.
* `_headers` is Pages CONFIGURATION, not a route. Fetching it returns 404.html
  at a 404, by design, so it is checked by EFFECT: each rule it declares must
  show up on a response from the paths it covers.
* Pages answers any unmatched path with 404.html at a 404 status, so a 404 body
  matching 404.html is not evidence that the requested file was served.

A browser User-Agent is sent because the edge varies its HTML for bots.

On top of the byte comparison, the SERVED front page is asked directly for the
things a visitor of this release sees: the cache keys on its links, the
download button's version, the asset names.

usage: python verify_site_1180.py <repo root> 1.18.0   (verify 75 s or more after the deploy: v1.17.0 read 29/31 straight after it, v1.17.1 31/31 at 75 s) [--base https://autoshade.dev]
"""
import argparse
import pathlib
import re
import subprocess
import sys
import urllib.error
import urllib.request

UA = ("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
      "(KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36")
BEACON = re.compile(
    rb"<script[^>]*src=[\"'][^\"']*(?:static\.cloudflareinsights\.com|/cdn-cgi/)[^\"']*[\"']"
    rb"[^>]*>\s*</script>\n?")
# Effects of site/_headers that a response must actually carry.
EFFECTS = [
    ("index.html", "content-security-policy", "script-src 'self'"),
    ("index.html", "x-content-type-options", "nosniff"),
    ("index.html", "x-frame-options", "DENY"),
    ("index.html", "referrer-policy", "strict-origin-when-cross-origin"),
    ("fonts/Inter-autoshade.woff2", "cache-control", "max-age=31536000"),
    ("images/formats/arw.jpg", "cache-control", "max-age=604800"),
    ("favicon.png", "cache-control", "max-age=604800"),
]


def tracked(repo):
    out = subprocess.run(["git", "ls-files", "site"], cwd=repo, capture_output=True,
                         text=True, check=True).stdout.split()
    return [p[len("site/"):] for p in out]


def fetch(url):
    req = urllib.request.Request(url, headers={"User-Agent": UA,
                                               "Accept-Encoding": "identity"})
    # Header names are case-INSENSITIVE on the wire and this edge does not use
    # one casing, so every lookup goes through a lower-cased copy.
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return r.status, r.read(), {k.lower(): v for k, v in r.headers.items()}
    except urllib.error.HTTPError as e:
        return e.code, e.read(), {k.lower(): v for k, v in e.headers.items()}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("repo")
    ap.add_argument("version")
    ap.add_argument("--base", default="https://autoshade.dev")
    a = ap.parse_args()
    repo = pathlib.Path(a.repo)
    ok = bad = 0
    for name in tracked(repo):
        local = (repo / "site" / name).read_bytes()
        if name == "_headers":
            print(f"CONFIG  {name}  {len(local)} B - not a route, checked by effect below")
            continue
        status, body, _ = fetch(f"{a.base}/{name}")
        served, note = body, ""
        if name.endswith(".html"):
            served, n = BEACON.subn(b"", served)
            note = f", beacon x{n} stripped ({len(body) - len(served)} B)"
        if served == local and status == 200:
            ok += 1
            print(f"OK      {name}  {len(local)} B  [{status}]{note}")
        else:
            bad += 1
            print(f"DIFFER  {name}  local {len(local)} B vs served {len(served)} B "
                  f"[{status}]{note}")

    # `/` must serve the same document as index.html.
    status, body, _ = fetch(a.base + "/")
    root, _n = BEACON.subn(b"", body)
    same = root == (repo / "site/index.html").read_bytes() and status == 200
    print(f"{'OK     ' if same else 'DIFFER '} /  -> index.html  [{status}]")
    ok, bad = (ok + 1, bad) if same else (ok, bad + 1)

    print("\n=== _headers, by effect ===")
    for path, header, needle in EFFECTS:
        _s, _b, h = fetch(f"{a.base}/{path}")
        got = h.get(header, "")
        if needle in got:
            ok += 1
            print(f"OK      {path}: {header} carries {needle!r}")
        else:
            bad += 1
            print(f"MISSING {path}: {header} = {got!r}, wanted {needle!r}")

    print("\n=== what the SERVED front page says about this release ===")
    text = root.decode("utf-8", errors="replace")
    keys = re.findall(r"\?v=([0-9][0-9.]*)", text)
    this = [k for k in keys if k == a.version]
    print(f"cache keys on the served page: {len(keys)} total, {len(this)} are ?v={a.version}, "
          f"others: {sorted(set(k for k in keys if k != a.version))}")
    for needle in (f"Download v{a.version}", f"AutoShade-Setup-{a.version}.exe",
                   f"autoshade-{a.version}-windows-x64.zip",
                   f"AutoShade-{a.version}-macos-universal.zip",
                   f"AutoShade-{a.version}-linux-x64.zip",
                   f"AutoShade-{a.version}-macos-cli.zip"):
        n = text.count(needle)
        print(f"  {needle!r}: x{n}")
        if n == 0:
            bad += 1
    if len(this) != len(keys) or not keys:
        bad += 1
        print("  a cache key on the served page does not name this release")

    print(f"\n{ok}/{ok + bad} checks passed" if not bad else f"\n{ok} passed, {bad} FAILED")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
