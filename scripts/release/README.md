# Release scripts

The scripts the maintainer runs to release AutoShade, as they stood for
v1.19.2. They are kept here so the next release starts from them. They are
the maintainer's own tooling for one machine: paths under
`D:\Projects\.worktrees\autoshade\` and the repository at
`D:\Projects\autoshade` are written into them.

A file's suffix names the release it last ran in. v1.19.2 changed the
renderer's radial masks but not the reverse fit (which never makes a radial),
so the reference-pair scripts and the generated Gates section were not run
for it and keep their `_1190` names; the calibration-photo tests were run
(`local_1192.sh calib`).

## How they are used

1. Make the release's scratch folder, outside the repository:
   `D:\Projects\.worktrees\autoshade\rel<version>\release-<version>\`
   (for v1.19.2: `rel1192\release-1192\`).
2. Copy this folder's files into it, `tools/` included, and rename the
   version suffix in each name and inside each file to the new version. The
   version numbers, run ids and commit ids written in them are the previous
   release's facts: each is read again off the thing itself.
3. Run them from the scratch folder. Every log, name list and downloaded
   file lands beside the scripts, never in the repository.
4. After the release, delete the scratch folder with
   `remove_lane_copy_*.sh`. If a script changed during the release, copy it
   back here first.

Before a script writes release notes or the roadmap, read its sentences
against this release's own logs: a script renamed from the last release
still says what was true of the last release.

## The order

| Step | Script |
|---|---|
| Local checks on the last code commit (changed library modules, the window, the command line, the contract programs, clippy, the test-name lists, the document checks, and the calibration-photo tests when the renderer changed) | `local_1192.sh` |
| The same steps in a clean copy of the commit, when the repository's own folder or a full machine turned one red | `rerun_lane_1191.sh` |
| The last release's test-name lists, made again from its tag | `names_1191.sh` |
| The reverse fit on the reference pair, against the fits kept from the last release (when the renderer or the fit changed) | `ref_legs_1190.sh`, `tools/leg.sh`, `tools/same_leg.py` |
| Break each new rule once and see its test turn red | `mutate_1192.py`, `mutate_1192.sh` |
| Read the online run on the code commit into figures | `online_read_1192.sh`, `gates_read_1192.py` |
| The battery counts in the documents | `predoc_1192.py` |
| The release notes' Gates section, from the logs (v1.19.1's and v1.19.2's were written by hand from the same logs) | `fill_gates_1190.py`, `reflow_gates_1190.py` |
| Every version literal | `bump_1192.py` |
| Checks on the version commit | `post_bump_1192.sh` |
| How many long tests the version commit's online run set aside | `scoped_read_1192.sh` |
| Download every published file and check it | `verify_assets_1192.sh` |
| The download tables, from the downloaded bytes | `backfill_1180.py` (with `BACKFILL_V` and `REL_TREE`) |
| The deployed website against the committed files | `verify_site_1180.py` |
| Upgrade the installed app in place and check it | `upgrade_1180.ps1` |
| The roadmap's ledger entry and banner | `ledger_1192.py` (v1.19.0's, with its arguments apart: `roadmap_1190.py`, `run_roadmap_1190.py`) |
| Delete a scratch copy | `remove_lane_copy_1191.sh` |

`tools/pinned.sh` runs a command on a fixed set of processors.
`tools/with_saved_roles.py` runs one command with the saved AI-role settings
handed to it through its environment, so a trial in a scratch data folder
needs no second copy of the settings file. `tools/stub_endpoint.py` is a
local stand-in for a model endpoint, for runs that must not spend.

The calibration photographs the gated tests and the reference fit read are
in `fixtures/fit-calibration/` at the repository root. The folder is ignored
by git — the photographs are the maintainer's own and are never committed —
so it exists on the maintainer's machine only; `tools/leg.sh` points
`AUTOSHADE_FIT_CALIBRATION_DIR` at it.

Nothing is kept from one release to the next outside this folder. The
reference fits a release is compared against are made again by the last
release's published command-line program (`tools/leg.sh` with `EXE` pointing
at it, about an hour), and the last release's test-name lists by building
its tag (`names_1191.sh`, about half an hour).
