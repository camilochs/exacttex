"""Prints the exit status of `xtex check` on one file and every diagnostic it
reports, errors and advisories, each with its code.

Usage: diagnostics.py <xtex binary> <file.xtex>   (run from the file's folder)

Errors are printed as `error[XTnnnn]: message`, the form the human output of
`xtex check` uses, so logs of earlier runs compare line by line. Advisories
are printed as `advisory[XTnnnn]: message`; the human output prints them
without their code.
"""
import json
import subprocess
import sys

binary, name = sys.argv[1], sys.argv[2]
done = subprocess.run([binary, "check", "--json", name], capture_output=True, text=True)
print(f"== {name}: exit {done.returncode}")
try:
    found = json.loads(done.stdout)["diagnostics"]
except (ValueError, KeyError):
    print("   " + (done.stdout + done.stderr).strip())
    sys.exit(0)
for diagnostic in found:
    print(f"   {diagnostic['severity']}[{diagnostic['code']}]: {diagnostic['message']}")
