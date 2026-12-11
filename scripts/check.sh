#!/bin/sh
# Every check, run before each push (and later in CI). Works offline.
set -e
cd "$(dirname "$0")/.."

echo "fmt";    cargo fmt --all --check
echo "clippy"; cargo clippy --workspace --all-targets --offline -- -D warnings
echo "test";   cargo test --workspace --offline --quiet

if [ -d ui/node_modules ]; then
  echo "ui typecheck"; pnpm -C ui --silent typecheck
  echo "easing matches"; node scripts/ease-check.mts
fi

echo "banned patterns"
if grep -rnE '(: any\b|as any\b|@ts-ignore|dangerouslySetInnerHTML)' ui/src 2>/dev/null; then
  echo "No any, @ts-ignore or raw HTML in the screens (RULE.md)." >&2
  exit 1
fi
if grep -rnE '<select[ >]|<select$' --include='*.tsx' ui/src 2>/dev/null | grep -v '^ui/src/select.tsx:'; then
  echo "Use the Select menu from ui/src/select.tsx, not the web view's <select> (RULE.md)." >&2
  exit 1
fi
if grep -rnE 'todo!\(|unimplemented!\(|dbg!\(' crates cli app 2>/dev/null; then
  echo "Remove todo!, unimplemented! and dbg! before pushing (RULE.md)." >&2
  exit 1
fi
if grep -rn "—" README.md RULE.md CLAUDE.md CHANGELOG.md docs 2>/dev/null; then
  echo "No em dashes in text people read (RULE.md)." >&2
  exit 1
fi
echo "file length"
long=$(git ls-files -co --exclude-standard -- '*.rs' '*.ts' '*.tsx' '*.mts' '*.swift' '*.css' '*.sh' \
  | while IFS= read -r f; do [ -f "$f" ] && n=$(wc -l < "$f") && [ "$n" -gt 500 ] && echo "$n $f"; done || true)
if [ -n "$long" ]; then
  echo "$long" >&2
  echo "Keep every source file at 500 lines or fewer: split it by topic (RULE.md)." >&2
  exit 1
fi
echo "all checks passed"
