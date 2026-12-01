# Silent in-place upgrade of the per-user AutoShade install from a downloaded, verified
# installer. Runs under PowerShell on purpose: Git Bash's MSYS path conversion rewrites the
# Inno switches (/VERYSILENT -> a path) and the wizard pops up instead. Never launches the GUI
# executable (not even --version: it opens the window); only the CLI is asked for its version.
# Refuses to run while AutoShade is open, and verifies the installer's digest first.
param(
    [Parameter(Mandatory = $true)][string]$Dir,      # directory holding the release assets + checksums.txt
    [Parameter(Mandatory = $true)][string]$Version,  # 1.18.0
    [Parameter(Mandatory = $true)][string]$RepoRoot  # the checkout to compare sidecars against
)
$ErrorActionPreference = "Stop"
$app = Join-Path $env:LOCALAPPDATA "Programs\AutoShade"   # essential: the per-user install root Inno uses
if (-not (Test-Path $app)) { throw "no install at $app" }

$sums = @{}
Get-Content (Join-Path $Dir "checksums.txt") | ForEach-Object {
    $parts = $_ -split "\s+"
    if ($parts.Length -ge 2) { $sums[$parts[1]] = $parts[0].ToLower() }
}
$inst = Join-Path $Dir "AutoShade-Setup-$Version.exe"
$got = (Get-FileHash -Algorithm SHA256 $inst).Hash.ToLower()
if ($got -ne $sums["AutoShade-Setup-$Version.exe"]) { throw "installer digest mismatch" }
Write-Output "installer digest OK ($got)"

function Snapshot([string]$root) {
    $m = @{}
    Get-ChildItem -Recurse -File $root | ForEach-Object {
        $m[$_.FullName.Substring($root.Length)] = "$($_.Length)|$($_.LastWriteTimeUtc.Ticks)"
    }
    return $m
}
$weightExt = ".pth", ".safetensors", ".bin", ".onnx", ".pt"
$before = Snapshot $app
$weightsBefore = Get-ChildItem -Recurse -File $app | Where-Object { $_.Extension -in $weightExt }
$bytesBefore = (Get-ChildItem -Recurse -File $app | Measure-Object Length -Sum).Sum
Write-Output ("before: {0} files / {1:N0} B; weight-like files {2} / {3:N0} B; CLI FileVersion {4}; GUI FileVersion {5}" -f `
    $before.Count, $bytesBefore, @($weightsBefore).Count, (($weightsBefore | Measure-Object Length -Sum).Sum), `
    (Get-Item (Join-Path $app "autoshade.exe")).VersionInfo.FileVersion, `
    (Get-Item (Join-Path $app "autoshade-gui.exe")).VersionInfo.FileVersion)

$running = Get-Process -Name "autoshade-gui", "autoshade" -ErrorAction SilentlyContinue
if ($running) { throw ("AutoShade is running (pids {0}); not upgrading under it" -f ($running.Id -join ",")) }

$p = Start-Process -FilePath $inst -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART" -Wait -PassThru
Write-Output ("installer exit {0}" -f $p.ExitCode)
if ($p.ExitCode -ne 0) { throw "installer failed" }

$after = Snapshot $app
$changed = @($after.Keys | Where-Object { -not $before.ContainsKey($_) -or $before[$_] -ne $after[$_] })
$added = @($after.Keys | Where-Object { -not $before.ContainsKey($_) })
$removed = @($before.Keys | Where-Object { -not $after.ContainsKey($_) })
$bytesAfter = (Get-ChildItem -Recurse -File $app | Measure-Object Length -Sum).Sum
Write-Output ("after: {0} files / {1:N0} B; changed-or-new {2}; new {3}; removed {4}" -f $after.Count, $bytesAfter, $changed.Count, $added.Count, $removed.Count)
$added | Sort-Object | ForEach-Object { Write-Output ("  new      {0}" -f $_) }
$removed | Sort-Object | ForEach-Object { Write-Output ("  removed  {0}" -f $_) }
$weightsAfter = Get-ChildItem -Recurse -File $app | Where-Object { $_.Extension -in $weightExt }
Write-Output ("weight-like files after {0} / {1:N0} B" -f @($weightsAfter).Count, (($weightsAfter | Measure-Object Length -Sum).Sum))

foreach ($exe in "autoshade.exe", "autoshade-gui.exe") {
    $h = (Get-FileHash -Algorithm SHA256 (Join-Path $app $exe)).Hash.ToLower()
    $ok = if ($h -eq $sums[$exe]) { "== checksums.txt" } else { "!= checksums.txt ($($sums[$exe]))" }
    Write-Output ("{0}: sha256 {1} {2}; FileVersion {3}" -f $exe, $h, $ok, (Get-Item (Join-Path $app $exe)).VersionInfo.FileVersion)
}
Write-Output ("CLI says: {0}" -f (& (Join-Path $app "autoshade.exe") --version 2>&1))

$reg = Get-ChildItem "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall" | ForEach-Object { Get-ItemProperty $_.PSPath } |
    Where-Object { $_.DisplayName -like "AutoShade*" }
$reg | ForEach-Object { Write-Output ("uninstall entry: {0} {1} -> {2}" -f $_.DisplayName, $_.DisplayVersion, $_.InstallLocation) }
Write-Output ("uninstall entries: {0}" -f @($reg).Count)
$pfr = (Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager" -Name PendingFileRenameOperations -ErrorAction SilentlyContinue).PendingFileRenameOperations
$pfrAuto = @($pfr | Where-Object { $_ -like "*AutoShade*" })
Write-Output ("PendingFileRenameOperations: {0} entries, {1} mention AutoShade" -f @($pfr).Count, $pfrAuto.Count)

# Every installed sidecar is compared by digest against the checkout (pass the checkout at the tag),
# so a sidecar the release changed or added is noticed by content, not by count.
$py = Join-Path $app "python"
$sidecars = @(Get-ChildItem -File $py -Filter *.py)
Write-Output ("sidecar .py files installed: {0}; test_*.py among them: {1}" -f $sidecars.Count, @($sidecars | Where-Object { $_.Name -like "test_*" }).Count)
$bad = 0
foreach ($s in $sidecars | Sort-Object Name) {
    $repo = Join-Path $RepoRoot ("python\" + $s.Name)
    if (-not (Test-Path $repo)) { Write-Output ("{0}: NOT IN THE CHECKOUT" -f $s.Name); $bad++; continue }
    $a = (Get-FileHash -Algorithm SHA256 $s.FullName).Hash.ToLower()
    $b = (Get-FileHash -Algorithm SHA256 $repo).Hash.ToLower()
    if ($a -eq $b) { Write-Output ("{0}: == repo ({1})" -f $s.Name, $a.Substring(0, 12)) } else { Write-Output ("{0}: != repo (installed {1}, repo {2})" -f $s.Name, $a, $b); $bad++ }
}
$expected = @(Get-ChildItem -File (Join-Path $RepoRoot "python") -Filter *.py | Where-Object { $_.Name -notlike "test_*" })
$missing = @($expected | Where-Object { -not (Test-Path (Join-Path $py $_.Name)) })
Write-Output ("sidecars in the checkout (non-test): {0}; missing from the install: {1}; digest mismatches: {2}" -f $expected.Count, $missing.Count, $bad)
