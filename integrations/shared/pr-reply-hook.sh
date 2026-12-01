#!/bin/sh
# craft's PreToolUse hook on the Bash tool (integrations/claude-code/hooks/hooks.json, which the Codex manifest names
# too): hands the hook input on stdin to `craft hook pr-reply`, which refuses a command publishing to a pull request
# while its head carries fix commits no craft review has read (realm @nick/craft, node #838), and prints what it says.
# Every Bash call passes through here, so a cheap text test comes first: the input must name `gh` and one of
# `pr comment`, `pr review`, or an API route's `/comments` or `/reviews` before anything runs; the binary decides,
# reading the command's words.
#
# It runs the binary of this plugin version from the cache (~/.craft/bin/<version>/craft), or CRAFT_BIN, and never
# downloads it: a hook has its time limit. It fails open: when the binary is absent or fails, the command runs, and
# where the hooks speak (the repo test of integrations/shared/craft-hook-repo.sh) the human hears one line
# (systemMessage) that the check could not be made. It refuses only through the binary's output, and always exits 0.
set -u

version=0.61.0 # x-release-please-version

input=$(cat)
# Each test one substring between two stars: dash matches a glob with more stars by backtracking.
case $input in
  *gh*) ;;
  *) exit 0 ;;
esac
case $input in
  *'pr comment'* | *'pr review'* | *'/comments'* | *'/reviews'*) ;;
  *) exit 0 ;;
esac

here=$(cd "$(dirname "$0")/../.." && pwd -P)

# The input's cwd (the paths the harness writes carry no escapes), else this directory.
cwd=$(printf '%s' "$input" | tr -d '\n' | sed -n 's/.*"cwd"[[:space:]]*:[[:space:]]*"\([^"\\]*\)".*/\1/p')

# One line for the human where the hooks speak, the reason escaped for a JSON string; silence elsewhere.
notice() {
  . "$here/integrations/shared/craft-hook-repo.sh"
  harness=claude-code
  [ -z "${PLUGIN_ROOT:-}" ] || harness=codex
  role_signs "$(repo_root "${cwd:-.}")" "$harness" || exit 0
  why=$(printf '%s' "$1" | sed 's/[\\"]/\\&/g' | tr -d '\000-\037')
  printf '{"systemMessage":"craft: could not check this PR reply for a re-review of its fix commits: %s."}\n' "$why"
  exit 0
}

if [ -n "${CRAFT_BIN:-}" ]; then
  bin=$CRAFT_BIN
elif [ -n "${HOME:-}" ]; then
  bin=$HOME/.craft/bin/$version/craft
else
  notice "HOME is not set, so there is no ~/.craft/bin/$version"
fi
[ -f "$bin" ] && [ -x "$bin" ] || notice "the craft binary $version is not on this machine yet ($bin); a craft review fetches it"
out=$(printf '%s' "$input" | "$bin" hook pr-reply 2>/dev/null) || notice "the craft binary $version failed"
[ -z "$out" ] || printf '%s\n' "$out"
exit 0
