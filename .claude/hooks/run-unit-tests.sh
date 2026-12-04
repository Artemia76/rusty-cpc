#!/bin/sh
# Hook PostToolUse (Edit|Write) : après modification d'un source Rust ou d'un
# Cargo.toml du workspace, lance les tests unitaires rapides (hors #[ignore]).
# En cas d'échec, sortie 2 : le résumé est renvoyé à Claude pour correction.
f=$(jq -r '.tool_input.file_path // .tool_response.filePath // empty')
case "$f" in
  *.rs|*/Cargo.toml) ;;
  *) exit 0 ;;
esac
root=$(cd "$(dirname "$0")/../.." && pwd)
case "$f" in
  "$root"/kernel/*) exit 0 ;;   # noyau aarch64 : workspace séparé, testé à part
  "$root"/*) ;;
  *) exit 0 ;;
esac
cd "$root" || exit 0
out=$(cargo test --workspace -q 2>&1)
if [ $? -ne 0 ]; then
  {
    echo "Tests unitaires en ÉCHEC après modification de $f :"
    echo "$out" | grep -E "^(error|warning: unused)|panicked|FAILED|failures:|test result|^---- " | head -40
  } >&2
  exit 2
fi
echo "$out" | grep "test result" | awk '{p+=$4; f+=$6} END {printf "{\"systemMessage\": \"Tests unitaires OK (%d réussis, %d échecs)\"}\n", p, f}'
