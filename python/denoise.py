#!/usr/bin/env python3
"""AutoShade AI-denoise sidecar.

Real-photo denoiser for high-ISO / astro / low-light frames, in the spirit of
ACR/Lightroom "Denoise". Uses SCUNet (cszn/SCUNet) `color_real` weights — a
Swin-Conv-UNet trained on a *practical* (real sensor) degradation model, so it
targets the noise you actually get from a camera, not synthetic Gaussian.

The Rust engine (src/render/) hands us full-resolution developed sRGB-gamma
RGB, encoded through the temporary 16-bit PNG/TIFF bridge; we denoise the pixels
and write the result back at the same bit depth. The AI never decides *edits*
here — it only cleans noise; the rest of
the develop pipeline (tone/colour/sharpen) runs in Rust afterward.

Design choices (all verified in this environment 2026-06-26):
  * torch 2.8 + CUDA on an RTX 4060 Ti  -> GPU inference.
  * cv2 reads/writes 16-bit TIFF/PNG    -> no tifffile needed.
  * einops present; timm is shimmed      -> SCUNet's network file loads verbatim.
  * 60 MP is too big for one forward pass -> overlap-tiled inference, feathered.

Usage:
    python denoise.py --input in.tif --output out.tif
        [--model color_real_psnr|color_real_gan] [--strength 0..1]
        [--tile 512] [--overlap 32] [--cache DIR] [--fp16] [--cpu]

Strength (see `blend_luma_chroma`): the LUMINANCE is blended by the value
and the model's chroma is taken at min(1, 2*strength) — colour noise goes
first, luminance grain (and the texture that lives at the same frequencies)
comes back linearly. 0 = the input bytes, 1 = the model's whole output. The
default is the Rust side's `denoise::DEFAULT_STRENGTH` (pinned by a test).

Exit code 0 on success; non-zero with a message on stderr otherwise.
"""
import argparse
import importlib.util
import os
import sys
import types
import warnings

# The shared device rule. `_device.py` ships beside this script in `python/`,
# the same way `segment.py` requires its ADE20K class table to; `sys.path[0]`
# is the running script's own directory, which the Rust side resolves against
# the program's tree and never the working directory.
from _device import pick_device
from _weights import default_weights_dir
# Where our own copy of every pinned download lives. Stdlib-only table; the
# fetch below consults it so no caller has to know a mirror exists.
import _mirror

warnings.filterwarnings("ignore")  # silence requests/urllib3 version warnings only

import numpy as np

_BASE = "https://github.com/cszn/KAIR/releases/download/v1.0"
WEIGHT_URLS = {
    # Blind real-noise models (best for actual high-ISO / astro frames).
    "color_real_psnr": f"{_BASE}/scunet_color_real_psnr.pth",
    "color_real_gan": f"{_BASE}/scunet_color_real_gan.pth",
    # Non-blind AWGN models, trained for a fixed noise level (15/25/50 on 0..255).
    # Handy as explicit strength tiers when the noise is closer to synthetic.
    "color_15": f"{_BASE}/scunet_color_15.pth",
    "color_25": f"{_BASE}/scunet_color_25.pth",
    "color_50": f"{_BASE}/scunet_color_50.pth",
}
# PINNED to an immutable commit, not a branch. This file is EXECUTED
# (exec_module below), so `.../SCUNet/main/...` meant "run whatever upstream
# has at download time, with the user's privileges, beside their API keys and
# photo library" — an upstream compromise or force-push would have been enough.
# 9a6c650 (2022-03-23) is the last commit that touched this path.
NETWORK_COMMIT = "9a6c6507aaddde34712553babc5e1f7fb8522287"
NETWORK_URL = (
    f"https://raw.githubusercontent.com/cszn/SCUNet/{NETWORK_COMMIT}/models/network_scunet.py"
)
# SHA-256 of that exact file (11445 bytes), verified against the upstream
# commit on 2026-08-04. A poisoned cache, a corrupted download or a MITM now
# fails LOUDLY instead of executing.
NETWORK_SHA256 = "77aeefd31e37080db7f0bf46bca5efcecc800fcfddb502081340a10b2b949c60"
NETWORK_BYTES = 11445

# Every weight download is pinned exactly like the network file: a .pth is a
# PICKLE handed to torch, so the CHANNEL must be authenticated, not just the
# loader flagged (weights_only defends the load; this defends the bytes).
# All five digests + byte counts verified 2026-08-11 two independent ways:
# streamed from github.com/cszn/KAIR/releases/download/v1.0/ and hashed, and
# (for color_real_psnr / color_25) matched byte-for-byte against the local
# cache this machine downloaded on 2026-06-26 — so existing caches revalidate
# without a re-download. The KAIR v1.0 release assets are immutable tags; if
# upstream ever re-cuts them the fetch fails loudly by design.
WEIGHT_SHA256 = {
    "color_real_psnr": "fa78899ba2caec9d235a900e91d96c689da71c42029230c2028b00f09f809c2e",
    "color_real_gan": "892c83f812c59173273b74f4f34a14ecaf57a2fdb68df056664589beb55c966e",
    "color_15": "fa3a95efb4add693a78917e70757a3d535c5a8c905ace9f93ba7e5897351e1b2",
    "color_25": "6b4e572fe69b1530aade8b7856b18b9e6ddf9cf2bd87c21bf045b51662096320",
    "color_50": "11f6839726c10dad327a75ce578be661a3e208f01fd7ab6d3eb763a5464bfdfe",
}
# Exact upstream sizes: the in-stream download cap (an endpoint that serves
# more than the pinned asset is refused mid-transfer, before the disk fills).
WEIGHT_BYTES = {
    "color_real_psnr": 71982841,
    "color_real_gan": 71982835,
    "color_15": 71982831,
    "color_25": 71982761,
    "color_50": 71982757,
}


def log(msg):
    print(f"[denoise] {msg}", file=sys.stderr, flush=True)


def _where(url):
    """`host/owner` — enough to tell our mirror from the upstream it copies
    (both are huggingface.co) without putting a 150-character URL in a
    progress line."""
    parts = url.split("/")
    return "/".join(parts[2:4]) if len(parts) > 3 else url


def _download(url, dest, max_bytes):
    import requests

    log(f"downloading {os.path.basename(dest)} from {_where(url)} ...")
    # Unique temp per process: two first-time runs racing on ONE ".part"
    # truncated each other and could publish a corrupted download.
    tmp = f"{dest}.{os.getpid()}.part"
    try:
        # `identity`: Content-Length counts the bytes ON THE WIRE, while
        # `iter_content` hands back the DECODED body — two different numbers
        # the moment the server compresses. raw.githubusercontent.com gzips
        # the pinned network_scunet.py (2908 on the wire, 11445 decoded), so a
        # PERFECT download was refused below as "stopped at 11445 of 2908" and
        # the .py could never be fetched onto a cold cache. Asking for no
        # encoding makes the two the same quantity again — and it is what
        # gives the guard anything to check on huggingface.co, which gzips the
        # pinned JSON files and then sends no Content-Length at all.
        with requests.get(url, stream=True, timeout=60,
                          headers={"Accept-Encoding": "identity"}) as r:
            r.raise_for_status()
            # A server may compress anyway. Its Content-Length is then not
            # comparable to what we write, and the honest move is to not
            # compare: zero is the value the rest of this function already
            # reads as "the endpoint did not tell us a size". The sha256 in
            # _fetch_verified is the authority in either case.
            encoding = r.headers.get("Content-Encoding", "").strip().lower()
            total = (0 if encoding not in ("", "identity")
                     else int(r.headers.get("Content-Length", 0)))
            done = 0
            with open(tmp, "wb") as f:
                for chunk in r.iter_content(chunk_size=1 << 20):
                    done += len(chunk)
                    # Enforced DURING the stream, not after — a post-hoc
                    # check runs with the disk already full. The cap comes
                    # from the pinned byte tables, so overshooting it means
                    # the endpoint is not serving the pinned asset.
                    if done > max_bytes:
                        raise SystemExit(
                            f"refusing {os.path.basename(dest)}: the download exceeded "
                            f"its pinned size ({max_bytes} bytes) — the endpoint is not "
                            f"serving the pinned asset")
                    f.write(chunk)
                    if total:
                        pct = 100 * done / total
                        print(f"\r[denoise]   {done >> 20}/{total >> 20} MB ({pct:4.1f}%)",
                              end="", file=sys.stderr, flush=True)
        print("", file=sys.stderr)
        # A server (or proxy) that closed early must not publish a SHORT
        # file onto the cache name — that surfaced later as a confusing
        # torch/pickle error instead of the true reason.
        if total and done != total:
            raise SystemExit(
                f"refusing {os.path.basename(dest)}: the download stopped at "
                f"{done} of {total} bytes")
        os.replace(tmp, dest)
    finally:
        # A failed / interrupted download must not accumulate per-process
        # .part litter in the cache (after os.replace this is a no-op).
        if os.path.exists(tmp):
            try:
                os.remove(tmp)
            except OSError:
                # why: best-effort cleanup on the ERROR path — the original
                # download exception is already propagating; an unremovable
                # .part (AV lock) must not replace it with a cleanup error.
                pass


def _install_timm_shim():
    """SCUNet's network file imports trunc_normal_ + DropPath from timm. Those are
    init-only / inference-noop, so a tiny shim satisfies the import without pulling
    timm (which would drag in torchvision). State-dict keys are unaffected."""
    import torch.nn as nn

    def trunc_normal_(tensor, mean=0.0, std=1.0, a=-2.0, b=2.0):
        return nn.init.trunc_normal_(tensor, mean, std, a, b)

    class DropPath(nn.Module):
        def __init__(self, drop_prob=0.0):
            super().__init__()
            self.drop_prob = drop_prob

        def forward(self, x):  # identity at inference (eval mode)
            return x

    timm = types.ModuleType("timm")
    models = types.ModuleType("timm.models")
    layers = types.ModuleType("timm.models.layers")
    layers.trunc_normal_ = trunc_normal_
    layers.DropPath = DropPath
    sys.modules.setdefault("timm", timm)
    sys.modules.setdefault("timm.models", models)
    sys.modules["timm.models.layers"] = layers

    # thop is a FLOPs counter the network file imports only for its __main__
    # self-test; a no-op stub satisfies the top-level import without the dep.
    thop = types.ModuleType("thop")
    thop.profile = lambda *a, **k: (0, 0)
    sys.modules.setdefault("thop", thop)


def _sha256(path):
    import hashlib

    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


# Reclamation age for orphaned .part files: a HARD kill (the Rust side's
# 30-minute budget is TerminateProcess — the `finally` never runs) orphans a
# ~72 MB temp beside the cache. Well past 2x the default sidecar budget, so a
# live peer's in-flight transfer can never be swept; do not tune down without
# re-deriving from AUTOSHADE_SIDECAR_TIMEOUT_SECS.
STALE_PART_SECS = 24 * 3600


def _reclaim_stale_parts(dest):
    """Remove day-old `<dest>.<pid>.part` orphans (and ONLY those — globbing
    on the dest prefix keeps the sweep away from the image-output .part names
    in the user's out/ directory)."""
    import glob
    import time

    now = time.time()
    for p in glob.glob(f"{glob.escape(dest)}.*.part"):
        # ONLY the documented `<dest>.<pid>.part` shape — the wildcard alone
        # would also delete an unrelated stale `<dest>.backup.part`.
        middle = p[len(dest) + 1 : -len(".part")]
        if not middle.isdigit():
            continue
        try:
            if now - os.path.getmtime(p) > STALE_PART_SECS:
                os.remove(p)
                log(f"reclaimed orphaned download {os.path.basename(p)}")
        except OSError:
            pass  # why: a live peer's file or an AV lock — reclamation is never fatal


def _fetch_verified(url, dest, want_sha256, max_bytes, what):
    """Download (if absent) and REFUSE to proceed unless the bytes match.

    A cache filled by an older build — which fetched this file from a moving
    branch — is exactly the case that must not be trusted, so an existing file
    is verified too: before any source is asked, and discarded on a mismatch
    (the benign legacy-cache / truncated-download case). Every source then
    gets its own download and its own verdict, and when none serves the
    pinned bytes the refusal names each one.

    The download is tried against `_mirror.sources(url)` in order: our own copy
    of the pinned bytes first, then the host the pin names. That is what keeps
    a model installable after its upstream repo is renamed, made private or
    deleted — and it is safe for exactly one reason: a source decides WHERE
    bytes come from, never whether they are acceptable. The sha256 below judges
    every source the same, so a stale or wrong mirror is refused by the gate a
    wrong upstream would be refused by, and the next source is tried.
    """
    _reclaim_stale_parts(dest)
    tried = []
    if os.path.exists(dest):
        # The cached copy is judged BEFORE any source is asked. Judged inside
        # the loop, it consumed the first source's turn without a download —
        # a legacy cache skipped our mirror outright and went to the upstream,
        # and the mismatch it logged was charged to a host that had served
        # nothing.
        got = _sha256(dest)
        if got == want_sha256:
            return
        log(f"{what}: checksum mismatch in the cached copy "
            f"(expected {want_sha256}, got {got})")
        tried.append("cached copy: checksum mismatch")
        try:
            os.remove(dest)
        except OSError:
            # why: cannot re-fetch over a file we may not delete — refuse
            # rather than execute unverified bytes.
            _refuse(what, tried)
    for source in _mirror.sources(url):
        try:
            _download(source, dest, max_bytes)
        except (Exception, SystemExit) as e:
            # why: a source that refuses, stalls or overshoots its cap is
            # one to move PAST while another holds the same pinned bytes,
            # not a reason to abandon a download that can still succeed.
            # Nothing is swallowed — every reason is carried into the
            # refusal below, which still fires if no source serves.
            log(f"{what}: {_where(source)} did not serve it ({e})")
            tried.append(f"{_where(source)}: {e}")
            continue
        if not os.path.exists(dest):
            # A download that produced nothing without raising must not crash
            # this gate with FileNotFoundError — refuse honestly instead.
            break
        got = _sha256(dest)
        if got == want_sha256:
            return
        log(f"{what}: checksum mismatch from {_where(source)} "
            f"(expected {want_sha256}, got {got})")
        tried.append(f"{_where(source)}: checksum mismatch")
        try:
            os.remove(dest)
        except OSError:
            # why: cannot re-fetch over a file we may not delete — fail below
            # rather than execute unverified bytes.
            break
    _refuse(what, tried)


def _refuse(what, tried):
    """The one refusal `_fetch_verified` ends in, naming every source it asked."""
    raise SystemExit(
        f"refusing to run {what}: no source served its pinned bytes "
        f"({'; '.join(tried) or 'nothing was tried'}). Delete the cache "
        f"directory and retry; if every source disagrees with the pin, the "
        f"download is not trustworthy."
    )


def load_model(model_name, cache_dir, device):
    import torch

    os.makedirs(cache_dir, exist_ok=True)
    net_path = os.path.join(cache_dir, "network_scunet.py")
    # Verified BEFORE exec_module — including a file an older build cached
    # from the moving branch. The small slack on the cap keeps an overshoot
    # message about the ENDPOINT, not an off-by-one.
    _fetch_verified(NETWORK_URL, net_path, NETWORK_SHA256, NETWORK_BYTES + 4096,
                    "the SCUNet network definition")
    if model_name not in WEIGHT_URLS or model_name not in WEIGHT_SHA256:
        raise SystemExit(f"unknown or unpinned model '{model_name}'")
    weight_path = os.path.join(cache_dir, f"scunet_{model_name}.pth")
    # Through the VERIFIED fetch, existing cache included — the whole point:
    # this machine's own cache was fetched by pre-pinning code, and a
    # poisoned cache is exactly the case the digest closes for the .py one
    # call above. No exists() guard: _fetch_verified skips the download when
    # the file is present and hashes it anyway.
    _fetch_verified(WEIGHT_URLS[model_name], weight_path, WEIGHT_SHA256[model_name],
                    WEIGHT_BYTES[model_name] + 4096,
                    f"the SCUNet '{model_name}' weights")

    _install_timm_shim()
    spec = importlib.util.spec_from_file_location("network_scunet", net_path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)

    # color_real models: 3-channel, dim=64, 7 stages of depth 4 (KAIR test config).
    model = mod.SCUNet(in_nc=3, config=[4, 4, 4, 4, 4, 4, 4], dim=64)
    # weights_only: a .pth is a PICKLE, and torch below 2.6 executes arbitrary
    # code while unpickling — a tampered or replaced weight download would run
    # as the user. A state dict is plain tensors, so the safe loader suffices.
    # A torch too old to know the flag is REFUSED, not degraded: the old
    # fallback logged to a captured stderr that only surfaces on failure, so
    # the unsandboxed load was silent in practice — and a code-execution
    # boundary is exactly where refuse-not-degrade is non-negotiable. The
    # except stays NARROW: a malformed checkpoint raises UnpicklingError /
    # RuntimeError under weights_only=True and must keep propagating.
    try:
        state = torch.load(weight_path, map_location="cpu", weights_only=True)
    except TypeError as e:
        raise SystemExit(
            f"refusing to load the SCUNet weights: this torch ({torch.__version__}) "
            f"predates weights_only=True, so the load would execute the weight "
            f"pickle unsandboxed. Upgrade torch (pip install -U torch) and retry. ({e})"
        )
    model.load_state_dict(state, strict=True)
    model.eval().to(device)
    return model


def _tile_window(th, tw, overlap):
    """Linear feather window so overlapping tiles blend without seams."""
    wy = np.ones(th, dtype=np.float32)
    wx = np.ones(tw, dtype=np.float32)
    # A tile smaller than the overlap (a tiny image or an edge sliver) must
    # shrink the ramp, or the [:overlap] slice is shorter than the ramp and
    # np.minimum fails to broadcast.
    overlap = min(overlap, th // 2, tw // 2)
    if overlap > 0:
        ramp = np.linspace(0, 1, overlap, dtype=np.float32)
        wy[:overlap] = np.minimum(wy[:overlap], ramp)
        wy[-overlap:] = np.minimum(wy[-overlap:], ramp[::-1])
        wx[:overlap] = np.minimum(wx[:overlap], ramp)
        wx[-overlap:] = np.minimum(wx[-overlap:], ramp[::-1])
    # Floor to a small positive value: the ramp reaches 0 at the very edge, and an
    # image-border pixel covered by only one tile would otherwise divide by ~0 and
    # turn black. With a floor, a lone tile normalises to exactly the model output,
    # while interior seams (where a neighbour has ~full weight) still blend cleanly.
    return np.clip(np.outer(wy, wx), 1e-3, 1.0)


def denoise_bands(model, src, to_float, device, tile=512, overlap=32, fp16=False):
    """Yield (r0, r1, den): the denoised float32 rows [r0, r1) of `src`, top to
    bottom, each band as soon as no later tile can touch it.

    `src` is any HxWx3 array (a view of the 16-bit file is fine) and
    `to_float(rows)` turns a slice of it into float32 RGB in [0,1]. Only one
    tile row is ever held in float: the whole-frame float copies this used to
    keep (input, accumulator, weights, quotient, then the blend's planes) cost
    86 B/px beside a ~3.3 GB model baseline — measured 2026-09-30, about 8 GB
    of commit for a 60 MP master, which paged the user's machine to a
    standstill. Tiles run in the same order and each pixel's weighted sum
    accumulates in the same order from zero, so every band is bit-identical
    to the whole-frame quotient's rows.
    """
    import torch

    # Guard the tiling maths: overlap >= tile turns the step into 1px
    # (millions of forward passes) and edge windows of mismatched sizes.
    tile = max(64, int(tile))
    overlap = int(np.clip(overlap, 0, tile // 2))
    h, w, _ = src.shape
    step = max(1, tile - overlap)
    ys = list(range(0, max(1, h - overlap), step)) if h > tile else [0]
    xs = list(range(0, max(1, w - overlap), step)) if w > tile else [0]
    # Every tile of a row spans the same rows; edge rows re-anchor to keep a
    # full tile, so the spans only move down.
    spans = [(max(0, min(y + tile, h) - tile), min(y + tile, h)) for y in ys]

    autocast = torch.autocast(device_type=device.split(":")[0], dtype=torch.float16) \
        if fp16 and device.startswith("cuda") else _nullctx()

    lo = 0  # first row not yet emitted; acc/wsum hold rows [lo, lo + len)
    acc = np.zeros((0, w, 3), dtype=np.float32)
    wsum = np.zeros((0, w, 1), dtype=np.float32)
    with torch.no_grad():
        for i, (y0, y1) in enumerate(spans):
            if y1 - lo > acc.shape[0]:
                grow = y1 - lo - acc.shape[0]
                acc = np.concatenate([acc, np.zeros((grow, w, 3), np.float32)])
                wsum = np.concatenate([wsum, np.zeros((grow, w, 1), np.float32)])
            band = to_float(src[y0:y1])
            for x in xs:
                x1 = min(x + tile, w)
                x0 = max(0, x1 - tile)  # keep full tile near edges
                patch = band[:, x0:x1, :]
                t = torch.from_numpy(patch.transpose(2, 0, 1)).unsqueeze(0).to(device)
                with autocast:
                    out = model(t)  # SCUNet pads to /64 internally
                out = out.squeeze(0).float().clamp(0, 1).cpu().numpy().transpose(1, 2, 0)
                win = _tile_window(y1 - y0, x1 - x0, overlap)[:, :, None]
                acc[y0 - lo:y1 - lo, x0:x1, :] += out * win
                wsum[y0 - lo:y1 - lo, x0:x1, :] += win
            done = spans[i + 1][0] if i + 1 < len(spans) else h
            if done > lo:
                k = done - lo
                ws = wsum[:k]
                ws[ws == 0] = 1.0
                yield lo, done, acc[:k] / ws
                acc, wsum, lo = acc[k:].copy(), wsum[k:].copy(), done


def denoise(model, img, device, tile=512, overlap=32, fp16=False):
    """img: float32 HxWx3 in [0,1]. Returns denoised float32 HxWx3 in [0,1]
    (the whole frame at once — for the bench; the sidecar streams bands)."""
    bands = denoise_bands(model, img, lambda rows: rows, device, tile, overlap, fp16)
    return np.concatenate([den for _, _, den in bands])


def _imread(path, flags):
    """`cv2.imread` that opens any path: the bytes through Python, then
    `cv2.imdecode`. `cv2.imread` cannot open a non-ASCII path on Windows (a
    store under a Chinese user name, an album called 相册) and says so only by
    returning None; `face.py` and `depth.py` read the same way. None for a
    missing, empty or undecodable file, as `cv2.imread` would."""
    import cv2

    try:
        buf = np.fromfile(path, dtype=np.uint8)
    except OSError:
        return None
    if buf.size == 0:
        return None
    return cv2.imdecode(buf, flags)


def _imwrite(path, img):
    """`cv2.imwrite` that writes to any path: `cv2.imencode` by the path's
    extension, then the bytes through Python (`cv2.imwrite` returns False for a
    non-ASCII path on Windows). False when the encoder refuses, as
    `cv2.imwrite` would; the callers' tmp + fsync + os.replace stays theirs."""
    import cv2

    ok, buf = cv2.imencode(os.path.splitext(path)[1], img)
    if not ok:
        return False
    with open(path, "wb") as f:
        f.write(buf.tobytes())
    return True


class _nullctx:
    def __enter__(self):
        return self

    def __exit__(self, *a):
        return False


# BT.709 luma weights on the sRGB-ENCODED values: a blend law needs a
# luma/chroma separation, not colorimetry, and the same weights invert the
# split exactly (see `blend_luma_chroma`).
_LUMA = (0.2126, 0.7152, 0.0722)


def blend_luma_chroma(den, rgb, s):
    """The strength law: luma blended by `s`, chroma from the model first.

    `den` / `rgb` are float32 HxWx3 RGB in [0,1]; `s` in [0,1]. The luminance
    (Y' = BT.709 weights) is `s*Y_den + (1-s)*Y_in`; the chroma differences
    (R'-Y', B'-Y') come from the model at `c = min(1, 2*s)` — in full from
    s = 0.5 up. Measured on the user's ISO-640 61 MP frame (2026-09-13): the
    plain per-channel blend at 0.5 left chroma HF at 2.26/255 (visible colour
    speckle) while this law leaves 0.07/255, with the same luminance grain and
    the same rock texture back. Colour noise is the ugly half of sensor noise
    and colour detail is low-frequency, so it goes first; luminance grain
    returns linearly and brings the texture that lives at the same
    frequencies with it. s = 0 reproduces `rgb` exactly (c = 0), s = 1 is the
    model's whole output — the same two endpoints the old blend had.
    """
    s = float(np.clip(s, 0.0, 1.0))
    if s >= 1.0:
        return den
    if s <= 0.0:
        return rgb
    wr, wg, wb = _LUMA
    y_den = wr * den[:, :, 0] + wg * den[:, :, 1] + wb * den[:, :, 2]
    y_in = wr * rgb[:, :, 0] + wg * rgb[:, :, 1] + wb * rgb[:, :, 2]
    c = min(1.0, 2.0 * s)
    y = s * y_den + (1.0 - s) * y_in
    # R'-Y' and B'-Y' blended at the chroma amount; G' follows from the luma
    # identity Y' = wr*R' + wg*G' + wb*B' (exact inverse, no clipping here —
    # the caller packs with the usual clip).
    ry = c * (den[:, :, 0] - y_den) + (1.0 - c) * (rgb[:, :, 0] - y_in)
    by = c * (den[:, :, 2] - y_den) + (1.0 - c) * (rgb[:, :, 2] - y_in)
    r = y + ry
    b = y + by
    g = (y - wr * r - wb * b) / wg
    return np.stack([r, g, b], axis=2).astype(np.float32)


def main():
    ap = argparse.ArgumentParser(description="AutoShade AI denoise (SCUNet)")
    ap.add_argument("--input", required=True)
    ap.add_argument("--output", required=True)
    ap.add_argument("--model", default="color_real_psnr", choices=list(WEIGHT_URLS))
    # default = the Rust side's denoise::DEFAULT_STRENGTH (pinned textually
    # by `the_sidecar_blends_luma_by_strength_and_takes_chroma_first`).
    ap.add_argument("--strength", type=float, default=0.5,
                    help="0..1: luminance blend; chroma from the model at min(1, 2*strength)")
    ap.add_argument("--tile", type=int, default=512)
    ap.add_argument("--overlap", type=int, default=32)
    ap.add_argument("--cache", default=default_weights_dir())
    ap.add_argument("--fp16", action="store_true")
    ap.add_argument("--cpu", action="store_true")
    args = ap.parse_args()

    import cv2
    import torch

    device = pick_device(args.cpu, "cuda:0")
    log(f"device={device} model={args.model} strength={args.strength}")

    raw = _imread(args.input, cv2.IMREAD_UNCHANGED)
    if raw is None:
        raise SystemExit(f"cannot read image: {args.input}")
    if raw.ndim == 2:
        raw = cv2.cvtColor(raw, cv2.COLOR_GRAY2BGR)
    # Only 8/16-bit integer data is supported: a float TIFF interpreted as
    # 8-bit would be destroyed, so refuse loudly (the Rust bridge always
    # hands over u8/u16).
    if raw.dtype not in (np.uint8, np.uint16):
        raise SystemExit(f"unsupported pixel dtype {raw.dtype} (only uint8/uint16)")
    is16 = raw.dtype == np.uint16
    maxv = 65535.0 if is16 else 255.0
    h, w = raw.shape[:2]
    # The file's own integers are the only whole-frame copies (input and
    # output); float exists one band at a time (`denoise_bands`). cv2 hands
    # BGR, so `rgb_of` is a reversed-channel VIEW, and the output is written
    # through the same reversal — the channel swap, without a copy.
    rgb_of = raw[:, :, 2::-1]
    out = np.empty_like(raw)
    # Preserve alpha through the round-trip instead of silently dropping it.
    if raw.shape[2] == 4:
        out[:, :, 3] = raw[:, :, 3]
    bgr_out = out[:, :, 2::-1]

    def to_float(rows):
        return rows.astype(np.float32) / maxv

    model = load_model(args.model, args.cache, device)
    log(f"input {w}x{h} ; denoising ...")
    s = float(np.clip(args.strength, 0.0, 1.0))
    for r0, r1, den in denoise_bands(model, rgb_of, to_float, device,
                                     tile=args.tile, overlap=args.overlap, fp16=args.fp16):
        rgb = to_float(rgb_of[r0:r1])
        den = blend_luma_chroma(den, rgb, s)
        bgr_out[r0:r1] = np.clip(den * maxv + 0.5, 0, maxv).astype(np.uint16 if is16 else np.uint8)
    # tmp + os.replace: a direct write could leave a NONZERO partial file
    # on interruption — which the caller deliberately preserves as "evidence"
    # while it also occupies the atomically claimed artifact name. The tmp
    # keeps the real extension so cv2 picks the right encoder.
    root, ext = os.path.splitext(args.output)
    tmp = f"{root}.{os.getpid()}.part{ext}"
    try:
        ok = _imwrite(tmp, out)
        if not ok:
            raise SystemExit(f"cannot write image: {tmp}")
        # fsync before the replace lands it (L03): the caller stages this
        # output and republishes it durably, but an older caller adopted it
        # as-is — the payload must not be able to vanish with the page cache.
        with open(tmp, "rb+") as f:
            os.fsync(f.fileno())
        os.replace(tmp, args.output)
    finally:
        if os.path.exists(tmp):
            try:
                os.remove(tmp)
            except OSError:
                # why: best-effort cleanup on the error path — the original
                # write exception is already propagating.
                pass
    log(f"wrote {args.output} ({'16-bit' if is16 else '8-bit'})")


if __name__ == "__main__":
    main()
