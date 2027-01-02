# Release scripts

The scripts the maintainer runs to release AutoShade, as they stood for
v1.19.4. They are kept here so the next release starts from them. They are
the maintainer's own tooling for one machine: paths under
`D:\Projects\.worktrees\autoshade\` and the repository at
`D:\Projects\autoshade` are written into them.

A file's suffix names the release it last ran in. v1.19.4 changed the
library and the desktop window, so every step ran. `ORDER.md` is the order
it ran in, step by step, with what each step needs first, what it writes and
how long it took; read it before the table below. Scripts not run for
v1.19.4 keep the suffix of the release they last ran in.

## How they are used

1. Make the release's scratch folder, outside the repository:
   `D:\Projects\.worktrees\autoshade\rel<version>\release-<version>\`
   (for v1.19.4: `rel1194\release-1194\`).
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
| The last release's test-name lists and a local build of its tag | `names_1193.sh` |
| Local checks on the last code commit (the contract programs, changed library modules, the window, the command line, clippy, the test-name lists, the document checks, and the same lists again with the calibration photos read) | `local_1194.sh` |
| The same steps in a clean copy of the commit, when the repository's own folder or a full machine turned one red | `rerun_lane_1194.sh` |
| The short form of those checks, for a release whose whole battery runs online on the same commit (v1.19.10): the contract programs, clippy, the window, the changed modules and the command line with the calibration photos, the document checks | `lean_local_11910.sh` |
| The pictures of the last release's program against the new one's, file against file | `pictures_1194.py`, `pictures_when_free_1194.sh` |
| The command-line program under the release profile, of the last tag and of the code commit, for the reference fits | `build_release_cli_1194.sh` |
| The reverse fit on the reference pair by both programs, compared byte for byte | `ref_legs_1194.sh`, `legs_when_free_1194.sh`, `tools/leg.sh`, `tools/same_leg.py` |
| Break each new rule once and see its test turn red | `mutate_1194.py`, `mutate_1194.sh` |
| Read the online run on the code commit into figures | `online_read_1194.sh`, `gates_read_1194.py` |
| The battery counts in the documents | `predoc_1194.py` |
| The release notes' Gates section: by hand from the logs (v1.19.0's scripts for it: `fill_gates_1190.py`, `reflow_gates_1190.py`) | |
| Every version literal | `bump_1194.py` |
| The same by hand-listed anchors, with the battery counts and the release notes, when the name lists `predoc` and `bump` read were not made (v1.19.10) | `bump_hand_11910.py` |
| Checks on the version commit | `post_bump_1194.sh` |
| How many long tests the version commit's online run set aside | `scoped_read_1194.sh` |
| Download every published file and check it | `verify_assets_1194.sh` |
| The download tables, from the downloaded bytes | `backfill_1180.py` (with `BACKFILL_V` and `REL_TREE`) |
| The deployed website against the committed files | `verify_site_1180.py` |
| Upgrade the installed app in place and check it | `upgrade_1180.ps1` |
| The roadmap's ledger entry and banner | `ledger_1194.py` (v1.19.0's, with its arguments apart: `roadmap_1190.py`, `run_roadmap_1190.py`) |
| Delete a scratch copy | `remove_lane_copy_1194.sh` |

`tools/pinned.sh` runs a command on a fixed set of processors (`PIN_MASK`
names another set). `tools/with_build_flag.sh` runs one of the release's
building steps with a flag set that the reference fits wait on.
`tools/with_saved_roles.py` runs one command with the saved AI-role settings
handed to it through its environment, so a trial in a scratch data folder
needs no second copy of the settings file. `tools/stub_endpoint.py` is a
local stand-in for a model endpoint, for runs that must not spend.

## Memory and time, as measured for v1.19.4

- Every comparison of bytes or pixels is between two builds made on this
  machine: the published program is built online by another compiler, and
  its pictures of reverse-fitted cards differ slightly from a local build's
  of the same code.
- Two local profiles. The test steps leave a test-profile program
  (`target/debug`), which the picture comparison uses. A reverse fit by that
  program was still solving after an hour, so the reference fits take a
  release-profile build of each side (`build_release_cli_1194.sh`, about six
  minutes once the dependencies are built). Never compare a fit of one
  profile with a fit of the other.
- A fit's helper programs take about 7 GB of memory for the first nine to
  sixteen minutes of a leg; the solving after them takes about 0.3 GB and
  twenty to forty minutes. So legs may overlap as long as no two are in
  their helper part at once (a leg writes the line `fit:` to its
  `match.log` when the helpers are done). Nothing may compile beside a
  helper part.
- A render for the picture comparison takes about 1.4 GB;
  `pictures_when_free_1194.sh` starts it only with memory to spare and stops
  it when memory runs short (the run resumes).
- `local_1194.sh` and `mutate_1194.sh` wait before each build until
  `MIN_FREE_MB` (default 4000) of memory is available; with less than that
  free for long they stand still, and `MIN_FREE_MB=0` switches the wait off.
  They build with `-j 2` on eight processors at low priority; the first
  build in an empty target folder then takes over an hour.
- A Workshop test needs about 1.8 GB of free memory and says so when it
  refuses. Such a red is the machine's: run that name again alone, on one
  test thread, before calling it a finding.

The calibration photographs the gated tests and the reference fit read are
in `fixtures/fit-calibration/` at the repository root. The folder is ignored
by git — the photographs are the maintainer's own and are never committed —
so it exists on the maintainer's machine only; `tools/leg.sh` points
`AUTOSHADE_FIT_CALIBRATION_DIR` at it.

Nothing is kept from one release to the next outside this folder. The
reference fits a release is compared against are made again by a local
release-profile build of the last release's tag (three legs, half an hour to
an hour each), and the last release's test-name lists by building its tag
(`names_1193.sh`, about forty minutes).
