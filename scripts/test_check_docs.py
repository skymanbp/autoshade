"""scripts/check_docs.py: the contract test count, written as one count per program joined by "+" (v1.19.0).

The documents write the contract programs' counts in the order the programs were added ("2+2+1": the two
repro programs of v1.18.5, then pair_cli_json). A release-battery transcript must have run exactly the
programs in CONTRACT_PROGRAMS, and its counts are compared program by program in that order, whatever order
cargo ran them in.

Run: python -m unittest discover -s scripts -p 'test_*.py'
"""
import argparse
import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import check_docs  # noqa: E402 — because the import needs the path line above it


def transcript(programs):
    """A two-block battery transcript; `programs` is [(tests/<file>.rs, passed)] in the order cargo ran them."""
    lines = ["=== test default ===",
             "     Running unittests src/lib.rs (target/release/deps/autoshade-0)",
             "test result: ok. 10 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 1.00s",
             "     Running unittests src/main.rs (target/release/deps/autoshade-1)",
             "test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s"]
    for name, n in programs:
        lines += [f"     Running {name} (target/release/deps/x-2)",
                  f"test result: ok. {n} passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s"]
    lines += ["   Doc-tests autoshade",
              "test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s",
              "=== test gui ===",
              "     Running unittests src/bin/gui/main.rs (target/release/deps/autoshade_gui-3)",
              "test result: ok. 7 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.50s"]
    f = tempfile.NamedTemporaryFile("w", suffix=".log", delete=False, encoding="utf-8")
    f.write("\n".join(lines) + "\n")
    f.close()
    return f.name


REPRO_A, REPRO_B, PAIR = check_docs.CONTRACT_PROGRAMS


class ContractWord(unittest.TestCase):
    def counts(self, programs):
        path = transcript(programs)
        try:
            return check_docs.battery_test_counts(argparse.Namespace(gates=path))
        finally:
            os.unlink(path)

    def test_the_word_follows_the_registry_order_not_cargos(self):
        # cargo runs tests/ alphabetically: pair_cli_json first
        t = self.counts([(PAIR, 1), (REPRO_A, 2), (REPRO_B, 2)])
        self.assertEqual(t.value, ("12", "3", "8", "2+2+1"))

    def test_each_program_is_compared_in_its_own_place(self):
        t = self.counts([(PAIR, 2), (REPRO_A, 1), (REPRO_B, 2)])
        self.assertEqual(t.value[3], "1+2+2")

    def test_a_transcript_without_a_registered_program_is_refused(self):
        with self.assertRaises(LookupError) as e:
            self.counts([(REPRO_A, 2), (REPRO_B, 2)])
        self.assertIn("pair_cli_json", str(e.exception))

    def test_a_program_the_registry_does_not_name_is_refused(self):
        with self.assertRaises(LookupError) as e:
            self.counts([(PAIR, 1), (REPRO_A, 2), (REPRO_B, 2), ("tests/new_one.rs", 4)])
        self.assertIn("tests/new_one.rs", str(e.exception))

    def test_the_documents_word_is_one_group_of_two_or_more_counts(self):
        import re
        pattern = re.compile(check_docs.CONTRACT + r" contract")
        self.assertEqual(pattern.search("383 GUI / 2+2+1 contract tests").group("contract"), "2+2+1")
        self.assertEqual(pattern.search("383 GUI / 2+2 contract tests").group("contract"), "2+2")
        self.assertIsNone(pattern.search("383 GUI / 5 contract tests"))

    def test_every_count_claim_still_finds_its_sentence_in_the_documents(self):
        # without a transcript the count rows SKIP and the doc-internal row compares; none may FAIL
        args = argparse.Namespace(gates=None)
        rows = [c for c in check_docs.CLAIMS if isinstance(c, check_docs.Claim) and "contract" in c.pattern]
        # three since 2026-12-01: ARCHITECTURE's two and TECH_STACK's one (README's two left with its test counts)
        self.assertEqual(len(rows), 3)
        for row in rows:
            status, detail = check_docs.run_claim(row, args)
            self.assertIn(status, ("PASS", "SKIP"), (row.name, detail))


if __name__ == "__main__":
    unittest.main()
