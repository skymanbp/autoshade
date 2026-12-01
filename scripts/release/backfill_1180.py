"""The v1.18.0 asset tables back-filled from the published bytes (as 9065aad
did for v1.6.6): every size and SHA-256 is read off the downloaded assets —
the SHA re-computed here and checked against the release's own
checksums.txt — and written into README's table (size + SHA) and the site's
download table (size). The weights row is not back-filled: it is checked
against the sidecar's pin. Line endings kept per file.
Pitfall-proofing against backfill_1171.py: the tree and the version can be overridden ($REL_TREE,
$BACKFILL_V) so the script is dry-run against a scratch copy and the v1.17.1 assets before the
release exists (expect 0 fields changed there).
usage: backfill_1180.py <asset dir> [--write]"""
import hashlib
import os
import re
import sys

ROOT = os.environ.get("REL_TREE", r"D:\Projects\autoshade")
D = sys.argv[1]
V = os.environ.get("BACKFILL_V", "1.18.0")
names = [f"autoshade.exe", "autoshade-gui.exe", f"AutoShade-Setup-{V}.exe", f"autoshade-{V}-windows-x64.zip",
         f"AutoShade-{V}-macos-universal.zip", f"AutoShade-{V}-linux-x64.zip", f"AutoShade-{V}-macos-cli.zip"]

sums = {}
for line in open(os.path.join(D, "checksums.txt"), encoding="ascii"):
    sha, name = line.split()
    sums[name] = sha
assert sorted(sums) == sorted(names), (sorted(sums), sorted(names))

facts = {}
for n in names:
    h = hashlib.sha256()
    with open(os.path.join(D, n), "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    sha = h.hexdigest()
    assert sha == sums[n], (n, sha, sums[n])
    facts[n] = (os.path.getsize(os.path.join(D, n)), sha)
    print(f"{n}: {facts[n][0]:,} B  {sha}")


def load(rel):
    raw = open(os.path.join(ROOT, rel), "rb").read()
    return raw.decode("utf-8").replace("\r\n", "\n"), b"\r\n" in raw


def save(rel, text, crlf):
    open(os.path.join(ROOT, rel), "wb").write((text.replace("\n", "\r\n") if crlf else text).encode("utf-8"))


readme, rc = load("README.md")
site, sc = load(r"site\index.html")
changed = 0
for n, (size, sha) in facts.items():
    pat = re.compile(r"(\| `" + re.escape(n) + r"` \([^)]*\) \| )([\d,]+)( bytes \| `)([0-9a-f]{64})(` \|)")
    m = pat.findall(readme)
    assert len(m) == 1, (n, len(m))
    readme, k = pat.subn(lambda mm: f"{mm.group(1)}{size:,}{mm.group(3)}{sha}{mm.group(5)}", readme)
    changed += (m[0][1] != f"{size:,}") + (m[0][3] != sha)
    pat = re.compile(r"(<td><code>" + re.escape(n) + r"</code></td><td class=\"asset-use\">[^<]*</td><td class=\"asset-bytes\">)([\d,]+)(</td>)")
    m = pat.findall(site)
    assert len(m) == 1, (n, len(m))
    site, k = pat.subn(lambda mm: f"{mm.group(1)}{size:,}{mm.group(3)}", site)
    changed += m[0][1] != f"{size:,}"

# the weights row: checked against the pin, not back-filled
pin = open(os.path.join(ROOT, "python", "denoise_raw.py"), encoding="utf-8").read()
# the entry's url line is an f-string (`{_AUTOSHADE_RELEASE}`), so the match runs
# to the entry's own closing `},` rather than to the first brace
m = re.search(r'"autoshade-raw-denoise-v2\.pth": \{\n(.*?)\n    \},', pin, re.S)
assert m, "pin not found"
m = re.search(r'"sha256": "([0-9a-f]{64})",\s*"bytes": (\d+),', m.group(1))
assert m, "pin not found"
psha, pbytes = m.group(1), int(m.group(2))
assert f"| `autoshade-raw-denoise-v2.pth` (RAW denoiser weights, fetched on demand from the v1.6.0 release) | {pbytes:,} bytes | `{psha}` |" in readme
assert f"<td class=\"asset-bytes\">{pbytes:,}</td>" in site
print(f"weights row equals the pin in README and on the site: {pbytes:,} B {psha[:12]}…")
print("fields changed:", changed)
if "--write" in sys.argv:
    save("README.md", readme, rc)
    save(r"site\index.html", site, sc)
    print("written")
