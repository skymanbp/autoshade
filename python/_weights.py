"""Where the model weights live when nobody says — the ONE default every
sidecar and every developer script gives `--cache`.

`AUTOSHADE_WEIGHTS_DIR` from the environment when it is set and not blank,
else `weights/` beside the sidecars in `python/`. The program resolves the same
folder (`config::Config::weights_dir`: the settings file's 「Models folder」,
then this variable, then its own default) and passes `--cache` whenever its
answer is not the one this function gives, so a sidecar it spawns and the same
script run by hand agree. Before this module each script spelled
`<dir>/weights` itself, which meant a script run by hand on a machine whose
models had moved went back to `python/weights` and downloaded everything again.

Its own module, not `_sidecar.py`: three sidecars cannot import that one
(denoise.py is imported BY it, and segment.py and face.py keep numpy out of
their import), while this file imports nothing but `os`. A blank value counts
as unset, the same rule the program applies to every environment value.
"""

import os

ENV = "AUTOSHADE_WEIGHTS_DIR"
HERE = os.path.dirname(os.path.abspath(__file__))


def default_weights_dir(environ=None):
    """The `--cache` default: the variable when set and not blank, else `python/weights`."""
    value = (os.environ if environ is None else environ).get(ENV, "")
    if value.strip():
        return value
    return os.path.join(HERE, "weights")
