"""Contract tests for `_weights.py`, the one `--cache` default every sidecar
and every developer script uses. Plain `unittest`, no model loaded, excluded
from both installers by the `test_*.py` rule.

Run: python -m unittest test_weights -v   (from python/)
"""

import os
import pathlib
import re
import unittest

import _weights

HERE = pathlib.Path(__file__).resolve().parent
SCRIPT_RELATIVE = os.path.join(_weights.HERE, "weights")


class DefaultWeightsDir(unittest.TestCase):
    def test_the_variable_names_the_folder(self):
        """MUTATION: the environment lookup dropped (always `python/weights`)."""
        self.assertEqual(_weights.default_weights_dir({_weights.ENV: "D:/Models/x"}), "D:/Models/x")

    def test_unset_or_blank_is_the_folder_beside_the_scripts(self):
        """MUTATION: a blank value taken as a folder name (the program counts
        blank as unset, so the two would name different folders)."""
        for env in ({}, {_weights.ENV: ""}, {_weights.ENV: "   "}):
            self.assertEqual(_weights.default_weights_dir(env), SCRIPT_RELATIVE, env)
        self.assertEqual(pathlib.Path(SCRIPT_RELATIVE).parent, HERE, "beside the sidecars in python/")

    def test_the_live_environment_is_read_when_none_is_given(self):
        """MUTATION: the default argument reads something other than `os.environ`."""
        saved = os.environ.get(_weights.ENV)
        try:
            os.environ[_weights.ENV] = "D:/Models/live"
            self.assertEqual(_weights.default_weights_dir(), "D:/Models/live")
            del os.environ[_weights.ENV]
            self.assertEqual(_weights.default_weights_dir(), SCRIPT_RELATIVE)
        finally:
            if saved is None:
                os.environ.pop(_weights.ENV, None)
            else:
                os.environ[_weights.ENV] = saved

    def test_no_script_spells_its_own_cache_default(self):
        """Every `--cache` default in `python/` and `scripts/` is this function.

        MUTATION: one script's `--cache` default written back as `<dir>/weights`,
        which is the script that goes back to `python/weights` when run by hand.
        """
        repo = HERE.parent
        found = 0
        for path in sorted([*repo.joinpath("python").glob("*.py"), *repo.joinpath("scripts").glob("*.py")]):
            for n, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                if re.search(r"""add_argument\(\s*["']--cache["']""", line):
                    found += 1
                    self.assertIn("default_weights_dir()", line, f"{path.name}:{n}")
        self.assertGreaterEqual(found, 15, "premise: the sweep sees the scripts' --cache flags")


if __name__ == "__main__":
    unittest.main()
