# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Run a command with a time limit and report its exit code and run time.

ADR-0062: the shell scripts run on stock macOS (Bash 3.2, BSD date, no
GNU coreutils), so they use this instead of GNU `timeout` and
`date +%s%N`.

    python3 scripts/timed.py SECONDS STDOUT_FILE STDERR_FILE CMD [ARG...]

Prints "EXIT MILLISECONDS". A command still running after SECONDS is killed
and reported with exit 124, as GNU timeout does.
"""
import subprocess
import sys
import time


def main(argv):
    if len(argv) < 5:
        sys.stderr.write(__doc__)
        return 2
    limit = float(argv[1])
    with open(argv[2], "wb") as out, open(argv[3], "wb") as err:
        t0 = time.monotonic()
        try:
            rc = subprocess.run(argv[4:], stdout=out, stderr=err, timeout=limit).returncode
        except subprocess.TimeoutExpired:
            rc = 124
        ms = int((time.monotonic() - t0) * 1000)
    # A command killed by a signal reports it as 128 + N, as a shell does.
    if rc < 0:
        rc = 128 - rc
    print(f"{rc} {ms}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
