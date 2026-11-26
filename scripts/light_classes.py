#!/usr/bin/env python3
"""Regenerate the reference library's LIGHT classes: `src/library/light_classes.json`.

The file names five kinds of light (daylight, golden hour, dusk, night,
overcast), a few plain-English prompts for each, and each class's SigLIP 2
TEXT vector — the mean of its prompts' vectors, re-normalised (prompt
ensembling). `src/library/light.rs` scores a photo's stored IMAGE vector
against these five vectors, so a search can ask "is this reference's light
like this photo's" without any model running during a develop.

The prompts in the file are the single source: edit them there, then run

    CUDA_VISIBLE_DEVICES=-1 python scripts/light_classes.py [--cache <weights dir>]

which reads the prompts back, embeds them through `python/embed.py`'s own text
door (pinned checkpoint, pinned tokenizer, CPU) and rewrites the vectors, the
model, the revision and the model's logit scale. A Rust test refuses a file
whose revision is not the pinned one (`embed::MODEL_REVISION`).
"""

import argparse
import importlib
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
TABLE = os.path.join(ROOT, "src", "library", "light_classes.json")


def main() -> None:
    sys.path.insert(0, os.path.join(ROOT, "python"))
    weights = importlib.import_module("_weights")
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--cache", default=weights.default_weights_dir(), help="the sidecars' weight directory")
    a = ap.parse_args()
    np = importlib.import_module("numpy")
    embed = importlib.import_module("embed")

    with open(TABLE, encoding="utf-8") as f:
        table = json.load(f)
    model = embed.load_model(a.cache, "cpu", False)
    tokenizer = embed.load_tokenizer(embed.model_dir(a.cache))
    for c in table["classes"]:
        v = embed.embed_texts(model, tokenizer, "cpu", c["prompts"], np).mean(axis=0)
        v = v / np.linalg.norm(v)
        c["vector"] = json.loads(embed.vec_json(np, v.astype(np.float32)))
    table["model"] = embed.MODEL["repo"]
    table["revision"] = embed.MODEL["revision"]
    table["logit_scale"] = round(float(model.logit_scale.exp().item()), 4)
    # One line per field and per vector, so a prompt edit is a readable diff.
    lines = ["{"]
    for k in ("model", "revision", "logit_scale"):
        lines.append(f"  {json.dumps(k)}: {json.dumps(table[k])},")
    lines.append('  "classes": [')
    for i, c in enumerate(table["classes"]):
        lines.append("    {")
        lines.append(f'      "name": {json.dumps(c["name"])},')
        lines.append(f'      "prompts": {json.dumps(c["prompts"], ensure_ascii=False)},')
        lines.append(f'      "vector": {json.dumps(c["vector"])}')
        lines.append("    }" + ("," if i + 1 < len(table["classes"]) else ""))
    lines.append("  ]")
    lines.append("}")
    with open(TABLE, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines) + "\n")
    print(f"wrote {TABLE} ({len(table['classes'])} classes, logit scale {table['logit_scale']})")


if __name__ == "__main__":
    main()
