#!/bin/sh
# craft's PreToolUse hook on the Bash tool (integrations/claude-code/hooks/hooks.json, which the Codex manifest names
# too): hands the hook input on stdin to `craft hook pr-reply`, which refuses a command publishing to a pull request
# while its head carries fix commits no craft review has read (realm @nick/craft, node #838), and prints what it says.
# Every Bash call passes through here, so a cheap text test comes first: the input must name `gh`, and `comment` or
# `review` (whatever stands around them: quotes, a line continuation, more spaces, an API route) before anything
# runs; the binary decides, reading the command's words.
#
# It runs the binary of this plugin version from the cache (~/.craft/bin/<version>/craft), or CRAFT_BIN, and never
# downloads it: a hook has its time limit. It fails open: when the binary is absent or fails, the command runs, and
# where the hooks speak (the repo test of integrations/shared/craft-hook-repo.sh) the human hears one line
# (systemMessage) that the check could not be made, once per session and repo (a marker under ~/.craft/hook-failed/,
# as integrations/shared/craft-hook.sh keeps; none without HOME, so silence then). It refuses only through the
# binary's output, and always exits 0.
set -u

version=0.63.0 # x-release-please-version

input=$(cat)

# Each test one substring between two stars: dash matches a glob with more stars by backtracking.
case $input in
  *gh*) ;;
  *) exit 0 ;;
esac
case $input in
  *comment* | *review*) ;;
  *) exit 0 ;;
esac

here=$(cd "$(dirname "$0")/../.." && pwd -P)

# The input's cwd (the paths the harness writes carry no escapes), else this directory.
cwd=$(printf '%s' "$input" | tr -d '\n' | sed -n 's/.*"cwd"[[:space:]]*:[[:space:]]*"\([^"\\]*\)".*/\1/p')

# One line for the human where the hooks speak, once per session and repo, the reason escaped for a JSON string;
# silence elsewhere.
notice() {
  . "$here/integrations/shared/craft-hook-repo.sh"
  harness=claude-code
  [ -z "${PLUGIN_ROOT:-}" ] || harness=codex
  root=$(repo_root "${cwd:-.}")
  role_signs "$root" "$harness" || exit 0
  [ -n "${HOME:-}" ] || exit 0
  session=$(printf '%s' "$input" | tr -d '\n' | sed -n 's/.*"session_id"[[:space:]]*:[[:space:]]*"\([^"\\]*\)".*/\1/p' | tr -c 'A-Za-z0-9._-' '_')
  if [ -n "$session" ]; then
    mark=$HOME/.craft/hook-failed/pr-reply-$session-$(printf '%s' "$root" | cksum | cut -d' ' -f1)
    [ ! -e "$mark" ] || exit 0
    # A marker a day old is pruned as the next is written; the marker is written whatever the prune does. Its
    # directory, and ~/.craft when this is the first to make it, private to the user whatever the umask (realm
    # @nick/craft, #653).
    { (umask 077 && mkdir -p "${mark%/*}") && { find "${mark%/*}" -type f -mtime +0 -exec rm -f {} + || :; } && : >"$mark"; } 2>/dev/null
  fi
  why=$(printf '%s' "$1" | sed 's/[\\"]/\\&/g' | tr -d '\000-\037')
  printf '{"systemMessage":"craft: could not check this PR reply for a re-review of its fix commits: %s."}\n' "$why"
  exit 0
}

if [ -n "${CRAFT_BIN:-}" ]; then
  bin=$CRAFT_BIN
elif [ -n "${HOME:-}" ]; then
  bin=$HOME/.craft/bin/$version/craft
else
  exit 0
fi
[ -f "$bin" ] && [ -x "$bin" ] || notice "the craft binary $version is not on this machine yet ($bin); a craft review fetches it"
out=$(printf '%s' "$input" | "$bin" hook pr-reply 2>/dev/null) || notice "the craft binary $version failed"
[ -z "$out" ] || printf '%s\n' "$out"
exit 0
