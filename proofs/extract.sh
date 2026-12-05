#!/bin/sh
# Called by Tauten for the real crate and every isolated source mutant.
set -eu
src=$1 dest=$2
if [ "${DEBURR_WHOLE_KERNEL:-0}" = 1 ]; then
  exec sh "$(dirname "$0")/translate.sh" "$src" "$dest" --sysroot default -- -impl-namespace -abort-on-error
fi
exec sh "$(dirname "$0")/translate.sh" "$src" "$dest" --sysroot default \
  --start-from crate::span::Span::contains --start-from crate::span::Span::hull \
  --start-from crate::span::Span::disjoint --start-from crate::verdict::judge \
  --start-from crate::verdict::resolve --start-from crate::exit::exit_status \
  -- -impl-namespace -abort-on-error
