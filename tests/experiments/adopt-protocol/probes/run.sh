#!/bin/sh
# Reproduces every compiler answer the formal section relies on.
# Usage: sh run.sh /absolute/path/to/xtex   (from any directory)
# Runs only the given binary and Python on the small files of this folder.
set -u
XTEX="$1"
HERE="$(cd "$(dirname "$0")" && pwd)"
echo "binary sha256: $(shasum -a 256 "$XTEX" | cut -c1-64)"
cd "$HERE/cases"
for file in *.xtex; do
  python3 -I "$HERE/diagnostics.py" "$XTEX" "$file"
done
echo "== classes assigned by position (xtex inventory cases/class-by-position.xtex)"
"$XTEX" inventory class-by-position.xtex | sed 's/^/   /'
cd "$HERE"
echo "== every partial erasure of probe.xtex (a declaration in every position the class function names)"
python3 -I partial_erasure.py "$XTEX" "$HERE" probe.xtex --uses-sample 2000
echo "== every partial erasure of nested.xtex (two names in one align, a name in a field of a typed block)"
python3 -I partial_erasure.py "$XTEX" "$HERE" nested.xtex --uses-sample 2000
echo "== every partial erasure of rules.xtex (environments between a name and its float, a switched-off environment, a name written elsewhere)"
python3 -I partial_erasure.py "$XTEX" "$HERE" rules.xtex --uses-sample 2000
echo "== every partial erasure of bracket.xtex (two names in one \\[...\\])"
python3 -I partial_erasure.py "$XTEX" "$HERE" bracket.xtex
echo "== every partial erasure of dollars.xtex (two names between \$\$ delimiters)"
python3 -I partial_erasure.py "$XTEX" "$HERE" dollars.xtex
echo "== every partial erasure of blockfloat.xtex (a float inside a field of a typed block)"
python3 -I partial_erasure.py "$XTEX" "$HERE" blockfloat.xtex
echo "== every erasure of the declarations of failing.xtex (a rejected document)"
python3 -I partial_erasure.py "$XTEX" "$HERE" failing.xtex
