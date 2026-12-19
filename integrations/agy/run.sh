#!/bin/sh
set -eu
case ${1-} in
  review|triage|audit) kind=$1; shift ;;
  *) echo 'usage: sh run.sh review|triage|audit [flags]' >&2; exit 2 ;;
esac
CRAFT_ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/craft" && pwd -P)
export CRAFT_ROOT
exec sh "$CRAFT_ROOT/bin/craft" "$kind" run --backend agy "$@"
