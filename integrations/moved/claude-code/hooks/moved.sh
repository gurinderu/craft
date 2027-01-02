#!/bin/sh
# Prints hooks/moved.json, the line that says where craft's review went, unless craft-review looks installed here or its
# user turned it off. It goes by the name in the settings files Claude Code applies to a session (the user's, the
# project's two, and the local one of the main checkout, which a worktree and a subdirectory take too, not its
# settings.json) and by a copy in the plugin cache this plugin itself runs from, not by what Claude Code loaded. A name
# or a copy it does not find counts as not installed: a line too many is better than a review gone without a word. Where
# it finds both it is silent, loaded or not: say, the file with the name is rejected whole for a trailing comma, or the
# project's committed settings name craft-review and the copy is another project's or left over. It is never run, so
# silent too, in the first session of a fresh home whose plugins come from a seed directory (seen on Claude Code 2.1.358).
root=${0%/hooks/*}
project=${CLAUDE_PROJECT_DIR:-.}
main=$(git -C "$project" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)

says() {
  grep -Eqs -- "\"craft-review@craft\"[[:space:]]*:[[:space:]]*$1" "${CLAUDE_CONFIG_DIR:-${HOME:-}/.claude}/settings.json" \
    "$project/.claude/settings.json" "$project/.claude/settings.local.json" "${main%/.git}/.claude/settings.local.json"
}

# The cache is <any directory>/cache/<marketplace>/<plugin>/<version>; run from anywhere else, a checkout at craft/craft
# or the temporary directory Claude Code unpacks its zip cache into, the plugin has the settings alone to go by:
# craft-review turned on there and installed nowhere keeps it silent.
cached() {
  case $root in */cache/craft/craft/*) ;; *) return 0 ;; esac
  set -- "${root%/craft/*}"/craft-review/*/
  [ -d "$1" ]
}

says false || { says true && cached; } || cat "$root/hooks/moved.json"
