#!/usr/bin/env python3
"""Sums up the instrumented tests' JUnit XML (test-app.sh): each failure with its first lines, each skipped test and
the count (test-app.sh names the device: the XML gives its serial, which stays out of logs). Exits 1 when a test failed or none ran (a refused install gives "0 tests").

    test-results.py DIR
"""
import glob
import sys
import xml.etree.ElementTree as ET


def summary(folder):
    tests, fails, lines = 0, 0, []
    for f in sorted(glob.glob(folder + "/**/*.xml", recursive=True)):
        for case in ET.parse(f).getroot().iter("testcase"):
            tests += 1
            name = f"{case.get('classname', '').split('.')[-1]}.{case.get('name')}"
            if case.find("skipped") is not None:
                lines.append(f"SKIP {name}")
            for bad in list(case.iter("failure")) + list(case.iter("error")):
                fails += 1
                lines.append(f"FAIL {name}")
                lines.append("  " + "\n  ".join((bad.text or "").strip().splitlines()[:6]))
    lines.append(f"{tests} tests, {fails} failed")
    return lines, tests > 0 and fails == 0


def main(argv):
    lines, ok = summary(argv[1])
    print("\n".join(lines))
    if not ok and lines[-1].startswith("0 tests"):
        print("test-app: no test ran: failed", file=sys.stderr)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
