"""rel1190: run one command with the owner's SAVED AI-role settings supplied through the child's environment.

Why: a live trial runs in a lane's own data directory (AUTOSHADE_DATA_DIR, edict WT01), and that variable also
moves where the program looks for its settings file — so the saved key is not found there. Copying the settings
file into the lane would put a second copy of the key on disk. This launcher reads the central file in its own
process and hands each value to the child's environment only (the live environment is a trusted source in
`Config::load`). Nothing is written but the child's output, and every line of that output passes a filter that
replaces the key's text, should a server ever echo it.

usage: with_saved_roles.py <log file> -- <command...>
exit code = the child's. Prints one line: which names were supplied (never a value of a key).
"""
import json
import os
import subprocess
import sys

# settings field -> environment name; the table in src/config.rs (`SETTINGS`), both roles.
NAMES = {
    "image_api_key": "OPENAI_API_KEY",
    "image_base_url": "AUTOSHADE_OPENAI_BASE_URL",
    "image_model": "AUTOSHADE_OPENAI_MODEL",
    "image_gen_model": "AUTOSHADE_OPENAI_IMAGE_MODEL",
    "image_provider": "AUTOSHADE_IMAGE_PROVIDER",
    "image_effort": "AUTOSHADE_IMAGE_EFFORT",
    "image_api_family": "AUTOSHADE_IMAGE_API_FAMILY",
    "analysis_api_key": "AUTOSHADE_ANALYSIS_API_KEY",
    "analysis_base_url": "AUTOSHADE_ANALYSIS_BASE_URL",
    "analysis_provider": "AUTOSHADE_ANALYSIS_PROVIDER",
    "analysis_model": "AUTOSHADE_ANALYSIS_MODEL",
    "analysis_effort": "AUTOSHADE_ANALYSIS_EFFORT",
}
MASKED = [k for k in NAMES if k.endswith("_api_key")]


def main() -> int:
    if "--" not in sys.argv or len(sys.argv) < 4:
        print(__doc__)
        return 2
    log_path = sys.argv[1]
    command = sys.argv[sys.argv.index("--") + 1:]
    central = os.path.join(os.environ["LOCALAPPDATA"], "autoshade", "autoshade.local.json")
    with open(central, encoding="utf-8") as fh:
        saved = json.load(fh)
    env = dict(os.environ)
    supplied, hidden = [], []
    for field, name in NAMES.items():
        value = saved.get(field)
        if isinstance(value, str) and value.strip():
            env[name] = value
            supplied.append(name)
            if field in MASKED:
                hidden.append(value)
    print("supplied from the saved settings:", ", ".join(supplied))
    child = subprocess.Popen(command, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    with open(log_path, "w", encoding="utf-8", newline="\n") as log:
        for raw in child.stdout:
            line = raw.decode("utf-8", errors="replace").replace("\r", "")
            for text in hidden:
                line = line.replace(text, "***")
            log.write(line)
            log.flush()
    return child.wait()


if __name__ == "__main__":
    sys.exit(main())
