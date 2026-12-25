"""Compare the December modernization counts on committed revisions. See docs/idiomatic.md."""

import argparse
from collections import Counter
from pathlib import Path
import re
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from unsafe_census import ROOT, revision_files


# Keep the survey's path and inline-test exclusions stable across revisions. A large file
# counts in full, including its inline tests. Other patterns stop at the first test module.
EXCLUDED = re.compile(
    r"(^|/)(tests?|golden\w*|fixture|benches|examples|generated)(/|\.rs$)|_tests?\.rs$|_golden\w*\.rs$"
)
TEST_MODULE = re.compile(r"^#\[cfg\(test\)\]\nmod \w+ \{", re.M)
VISIBLE = r"^\s*(?:pub(?:\([a-z: ]+\))? )?"
STATIC = VISIBLE + r"static (?:mut )?\w+: [^=;]*"
PATTERNS = {
    "Numeric constants": re.compile(VISIBLE + r"const \w+: *[iu](?:8|16|32|64|size) = ", re.M),
    "Global locks": re.compile(STATIC + r"(?:Mutex|RwLock|OnceLock|LazyLock|Condvar)", re.M),
    "Global atomics": re.compile(STATIC + r"Atomic", re.M),
    "Thread locals": re.compile(r"^\s*(?:std::)?thread_local!", re.M),
    "Unsafe mentions": re.compile(r"\bunsafe\b(?! *_code)"),
    "Raw conversions": re.compile(r"\bfrom_u64\(|\.to_u64\(\)|\bfrom_raw\("),
    "mFoo fields": re.compile(VISIBLE + r"m[A-Z]\w*: ", re.M),
}
LARGE = "Files over 1,500 lines"


def counts(files):
    result = Counter()
    for _, path, source in files:
        if EXCLUDED.search(path):
            continue
        result[LARGE] += source.count("\n") > 1500
        code = TEST_MODULE.split(source, maxsplit=1)[0]
        for name, pattern in PATTERNS.items():
            result[name] += len(pattern.findall(code))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("revisions", nargs="*", default=["HEAD"], help="Git revisions in display order")
    args = parser.parse_args()
    columns = []
    for revision in args.revisions:
        commit = subprocess.check_output(
            ["git", "-C", str(ROOT), "rev-parse", "--verify", "--end-of-options", revision + "^{commit}"], text=True
        ).strip()
        columns.append((commit[:10], counts(revision_files(commit))))

    print("| Measure | " + " | ".join(commit for commit, _ in columns) + " |")
    print("| --- |" + " ---: |" * len(columns))
    for name in (*PATTERNS, LARGE):
        print(f"| {name} | " + " | ".join(f"{values[name]:,}" for _, values in columns) + " |")


if __name__ == "__main__":
    main()
