# v1.19.4: the order to run things in

Written 2026-12-22, before the work was merged. `S` is this folder,
`/d/Projects/.worktrees/autoshade/rel1194/release-1194`. Commands are for Git Bash. Values in `<...>` are known
only at release time; every script that needs one refuses to run without it.

`WANT` = the code commit: the tip of main right after branch `layers` was fast-forwarded into it and pushed (step 3),
program and documents together. It is the commit the online run is made on. main stays there until the documents'
count step (10): nothing is committed on it before, or `local_1194.sh` refuses. Everything below that takes `WANT`
must get the same one.

Every byte-for-byte or pixel-for-pixel comparison of this release (steps 7 and 9) is a LOCAL build of v1.19.3 against
a LOCAL build of `WANT`, both under the test profile. The published v1.19.3 was built online by another compiler, and
its pictures of fitted cards differ from a local build's of the same code (at 8 bits by one level in 8 to 32 samples,
at the files' own 16 bits in some thousands).

Two local profiles are in use. The picture comparison (step 7) takes the TEST-profile pair that the test steps leave
(`target/debug/autoshade.exe`: opt-level 2 with debug assertions). The reference fits (steps 2 and 9) take a
RELEASE-profile pair built for them (steps 1b and 5c): under the test profile one fit was still solving after an hour
on 2026-12-22, where a published program needs about twenty minutes. Never compare a leg of one profile with a leg
of the other.

## Never at the same time (memory)

- A reference fit (steps 2 and 9; its helper takes 11.5 GB of private memory, 6.9 GB of it resident, measured 2026-12-22) and anything that compiles (steps 1, 1b, 5, 5b, 5c, 6, 8b, 13,
  and any lane build; a library test compile takes about 3.6 GB). Together they ran this machine out of memory on
  2026-12-22. `ref_legs_1194.sh` refuses to start while a `rustc` runs; nothing stops a build from starting beside a
  fit, so that side is yours to keep.
- Two of the compiling steps. Each script runs its own builds one after another; run one script at a time.
- A reference fit and `pictures_1194.py` (step 7). That one renders a single picture at a time and may run beside a
  compile; if the compile is in main's own target folder, give it a copy of the new program (step 7 says where).
- Steps 1, 2, 5, 6, 7, 9 and 13 run longer than ten minutes: start them in the background and read their summary line.
- Before a reference fit, tell the other sessions on this machine, with that figure; tell them again when it ended.
- The owner's use of the machine comes first. `legs_when_free_1194.sh base|new` (same variables as
  `ref_legs_1194.sh`) runs the three legs one at a time and starts each only when no game runs, enough memory is
  available and nothing builds; use it in place of calling `ref_legs_1194.sh` for steps 2 and 9. The release's own
  building steps on main (5, 5c, 6, 8b, 13) are started as `bash $S/tools/with_build_flag.sh <command>`, so the two
  never meet.

The online steps (3, 8, 14, 15) use no local memory and may run beside anything.

## Before the merge (each may be done as soon as nothing else is compiling)

| # | Command | Needs first | Writes | Rough duration |
|---|---|---|---|---|
| 0 | `python -B -X utf8 $S/mutate_1194.py collect && python -B -X utf8 $S/mutate_1194.py table` | the stages finished; `layers-tools/` still there | `stages/`; exit 5 names a stage script without a row in `mutate_1194.py` (add the row) | seconds |
| 1 | `bash $S/names_1193.sh` | tag v1.19.3 | worktree `rel1194/v1193`, `rel1194/v1193-target`, `names/*-1193.txt`, `names/cli-program-1193.txt`, lines in `local/summary.log` | about 40 min (four builds, the first from nothing) |
| 1b | `TREE=/d/Projects/.worktrees/autoshade/rel1194/v1193 TARGET='D:\Projects\.worktrees\autoshade\rel1194\v1193-target' bash $S/build_release_cli_1194.sh 1193` | 1 (the worktree) | `rel1194/v1193-target/release/autoshade.exe`, `names/cli-release-1193.txt`, `local/release-cli-1193.log` | a release build from nothing: see the log's start and end lines |
| 2 | `RUN=<base name> BASE_EXE="$(cat $S/names/cli-release-1193.txt)" bash $S/ref_legs_1194.sh base` (`INSTALLED=1` in place of `BASE_EXE=...` takes the installed program; its log then says that a byte comparison with a local build is not expected to hold) | step 1b (it builds that program and writes the file); 8000 MB of commit room | `legs/<base name>/ref-raw-{85,65,100}`, `logs/legs-base-<base name>.log` | about an hour |

## The code commit

| # | Command | Needs first | Writes | Rough duration |
|---|---|---|---|---|
| 3 | fast-forward `layers` into main, push (by hand); main's tip is now `WANT` | the reviews and stage gates done, the documents in | the online run on `WANT` starts | online: 104 to 123 min for v1.19.0 to v1.19.2, long tests included |
| 4 | read `git diff --stat v1.19.3 <WANT> -- python scripts/ci_scope.py tests` | 3 | nothing | seconds (all three were unchanged on 2026-12-22; `verify_assets_1194.sh` and the "2+2+1" rest on it) |
| 5 | `WANT=<sha> bash $S/local_1194.sh lib gui cli contract clippy names docs calib` | 3; main's tree clean on `WANT`; for `calib` the photos in `fixtures/fit-calibration` (refused at the start, with the names, if one is missing) | `local/<step>.log` (`calib`: `calib.log` and `calib-cli.log`), `local/summary.log`, `names/*-1194.txt`, and the new program, `D:/Projects/autoshade/target/debug/autoshade.exe` (step `contract`) | lib about 30 min, gui about 15, cli and contract about 5 each, clippy 2 to 5, names and docs a few; calib was never timed: it is the lib and cli lists again with the photos read, so longer than those two. In its summary line a name in `skipped:[]` other than the ones the script lists is a photo test that did not run |
| 5b | only if a step was red for the machine's or the folder's sake: `WANT=<sha> bash $S/rerun_lane_1194.sh <step>...` (`ONLY="<test names>"` for some tests alone) | 5 | worktree `rel1194/rerun`, `local-rerun/` | a first build from nothing, then as step 5 but on one test thread |
| 6 | `WANT=<sha> bash $S/mutate_1194.sh` | 0, 3 | worktree `rel1194/mut`, `rel1194/mut-target`, `local/mut-*.log`, `local/mut-summary.log`; exit 0 only if every round went as aimed | 2 to 4 h (21 builds, the first ones from nothing: by the table of 2026-12-22, 17 rounds make 19, two of them building both the library's tests and the window's, and BASE makes 2; that is 8 of the library's tests, 4.5 to 11 min each in the stages' own runs, and 13 of the window's, 3 to 8 min each there. `mutate_1194.py table` prints the count; read it again if `collect` brought a new stage script) |
| 7 | `OLD="$(cat $S/names/cli-program-1193.txt)" NEW=D:/Projects/autoshade/target/debug/autoshade.exe python -X utf8 $S/pictures_1194.py D:/Projects/autoshade/src/recipe.rs` | 1 (the old program), 5 (`contract`: the new one); `D:/Projects/.worktrees/autoshade/manual-priority` with its recipes, and the two pictures its `source.txt` and `ai_master.txt` name; main still on `WANT`; no reference fit running. If something will compile in main's target folder meanwhile, copy the new program to `rel1194/new-program/autoshade.exe` first and name that | `pictures/{old,new}/`, `pictures/pictures.log`, `manual-priority/new/` (an earlier build's pictures there are moved aside, not mixed in); exit 0 only with `one-layer recipes: N compared, N identical, 0 different`, `verify_final.py` ended with 0, and `two layers against one, and spelling against spelling: 12 pairs, 12 the same file, 0 not`. That last line closes the check of the new program against itself: one line per pair, `<file> = <file>: same bytes`, `DIFFERENT BYTES` or `NOT COMPARED, no <file>`, for the fitted and the filled AI card with an untouched manual layer (each in both spellings, against its one-layer card's picture) and for the two spellings of each of the 8 slider moves of the fitted card. The lines that compare with the published program's pictures, `verify_final.py`'s `[single]` and `[neutral]` among them, are expected to show small differences | about half an hour (3 to 20 s a picture, some 210 pictures) |
| 5c | `TREE=/d/Projects/autoshade bash $S/build_release_cli_1194.sh 1194` | 5 done (one build at a time); main on `WANT`, clean | `D:/Projects/autoshade/target/release/autoshade.exe`, `names/cli-release-1194.txt`, `local/release-cli-1194.log` | minutes to a quarter of an hour |
| 9 | `RUN=<new name> BASE=<base name> EXE="$(cat $S/names/cli-release-1194.txt)" bash $S/ref_legs_1194.sh new` | 2, with the local release-profile base; 5c (copy the program to `rel1194/new-program/` first if another release build in main's target folder will follow) | `legs/<new name>/`, `logs/legs-new-<new name>.log`; last line `good 3 of 3` means byte for byte the same | about an hour |
| 8 | `WANT=<sha> bash $S/online_read_1194.sh <run id>` | the run of step 3 green; names of 1 and 5 | `ci-logs/<run id>/`, `names/online.json`, `names/windows-only.txt`, `names/gui-names-online-1194.txt` | a few minutes |
| 8b | run by name what its last list, "NOT shown ok in any local library log", holds: `WANT=<sha> LOCAL_ONLY="<names>" bash $S/local_1194.sh lib` | 8 | `local/lib-only.log` | minutes |

## The documents and the version

| # | Command | Needs first | Writes | Rough duration |
|---|---|---|---|---|
| 10 | `python -X utf8 $S/predoc_1194.py D:/Projects/autoshade gui="<what the added window tests are about>" [removed="<...>"]`, then again with `--write` | names of 1 and 5; `local/contract.log`, or `local-rerun/contract.log` when that one is missing or red (it says which it read); the documents still say v1.19.3 | ARCHITECTURE, TECH_STACK, `site/index.html` counts | seconds |
| 11 | the notes' Gates section by hand, from `names/online.json`, `local/summary.log`, `local/mut-summary.log`, `pictures/pictures.log`, `logs/legs-new-*.log` | 5 to 9 | `docs/RELEASE_NOTES_v1.19.4.md` | by hand |
| 12 | `python -X utf8 $S/bump_1194.py D:/Projects/autoshade clause=<file>`, then again with `--write`; commit by name | 10, 11; a file with ARCHITECTURE's status clause | eleven files; prints the `git add` line | seconds |
| 13 | `git -C /d/Projects/.worktrees/autoshade/rel1194/mut checkout --detach <release commit>`, then `bash $S/post_bump_1194.sh` | 12 committed; 6 done and its tree restored | `postbump/*.log` | about 35 min |
| 14 | push the release commit; when its run is green: `bash $S/scoped_read_1194.sh <run id>` | 13 | `ci-logs/<run id>/rows.tsv`; it should say long tests set aside here, and 0 if run on the code commit's run; it ends with 1 and no sums if a job gave no row | online 15 to 25 min; reading 2 min |
| 15 | tag and push the tag (by hand); the release run | 14 green | the published release | online 16 to 25 min |

## After the publish

| # | Command | Needs first | Writes | Rough duration |
|---|---|---|---|---|
| 16 | `bash $S/verify_assets_1194.sh 2>&1 \| tee $S/logs/verify-assets.log` | 15 | `assets1194/`; last line `verify-exit=0` | 5 to 10 min, by the connection |
| 17 | `BACKFILL_V=1.19.4 python -X utf8 $S/backfill_1180.py $S/assets1194`, then again with `--write`; commit, push | 16 | README and `site/index.html` sizes and digests | a minute |
| 18 | deploy the site (the maintainer's own step, no script here), wait 75 s, then `python -X utf8 $S/verify_site_1180.py D:/Projects/autoshade 1.19.4` | 17 | prints `n/n checks passed` | 2 min |
| 19 | copy the user's develop store aside, AutoShade closed: `mkdir -p <rel1194>/store-backup && cp -a "$(cygpath -u "$LOCALAPPDATA")/AutoShade/develops" <rel1194>/store-backup/` (plus `masters` if wanted) | 16 | `rel1194/store-backup/` | minutes; two-layer cards cannot be opened by v1.19.3 |
| 20 | PowerShell, AutoShade closed: `powershell -NoProfile -ExecutionPolicy Bypass -File D:\Projects\.worktrees\autoshade\rel1194\release-1194\upgrade_1180.ps1 -Dir D:\Projects\.worktrees\autoshade\rel1194\release-1194\assets1194 -Version 1.19.4 -RepoRoot D:\Projects\autoshade` | 16, 19; main's `python/` as at the tag | the installed program | 2 min |
| 20b | right after it, before AutoShade is opened: `diff -rq "$(cygpath -u "$LOCALAPPDATA")/AutoShade/develops" <rel1194>/store-backup/develops \| wc -l` (the count alone: the names in it come from the photos) | 19, 20 | nothing; 0 = the store is unchanged. The backup is kept until this said 0, or every difference was explained | a minute |
| 21 | `python -X utf8 $S/ledger_1194.py banner=<file> entry=<file> date=<YYYY-MM-DD>`, then again with `--write` | 14 to 20, both texts written by hand from the logs | `docs/ROADMAP.md` | seconds |
| 22 | copy the changed scripts back to `scripts/release/` (old suffixes removed, README brought up to date), commit, push | 21 | the repository | by hand |
| 23 | `bash $S/remove_lane_copy_1194.sh <rel1194>/mut <rel1194>/v1193 [<rel1194>/rerun]`, then the lane `layers` | everything above; nothing running from them | nothing left of the copies | minutes |
| 24 | the copy of the script that step 22 put into the repository, from a folder outside `rel1194`: `bash /d/Projects/autoshade/scripts/release/remove_lane_copy_1194.sh --no-git-ok <W>/layers-tools <W>/manual-priority <W>/rel1194`, with `<W>` = `/d/Projects/.worktrees/autoshade` | 22, 23; 20b, because `rel1194/store-backup` goes with `rel1194` | the stage scripts, the experiment's renders and data folder, and this folder are gone | minutes |
| 25 | the plain files left beside them: `cd /d/Projects/.worktrees/autoshade && rm -- layers-prewarm.log layers-prewarm.out layers-prewarm.sh remove_*.log remove_*.log.unlink.txt`. A plain file is not a lane copy: the kit takes folders only, and an ordinary `rm` without `-r` cannot follow a link. The `remove_*` files are the kit's own logs, two per removal, so this comes last | 24 | only `lagwatch` is left there; it stays, the owner still uses it | seconds |

Steps 1 and 2 may wait until after the merge; 2, 7, 8 and 10 need 1, and only 9 needs 2. Never reuse the run name
`V1193` in `legs/`: it is the partial leg of an aborted run.
