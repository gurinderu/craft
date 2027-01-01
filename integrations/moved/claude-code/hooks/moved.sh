#!/bin/sh
# Prints hooks/moved.json, the line that says where craft's review went, unless craft-review is installed here or its
# user turned it off. Both stand in the settings files Claude Code applies to a session: the user's, the project's two,
# and the local one of the main checkout, which a worktree and a subdirectory take too (not its settings.json). Named
# there and absent from the plugin cache this plugin itself runs from, it is not installed either. What cannot be read
# counts as not installed: a line too many is better than a review gone without a word.
root=${0%/hooks/*}
project=${CLAUDE_PROJECT_DIR:-.}
main=$(git -C "$project" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)

says() {
  grep -Eqs -- "\"craft-review@craft\"[[:space:]]*:[[:space:]]*$1" "${CLAUDE_CONFIG_DIR:-${HOME:-}/.claude}/settings.json" \
    "$project/.claude/settings.json" "$project/.claude/settings.local.json" "${main%/.git}/.claude/settings.local.json"
}

# The cache holds <marketplace>/<plugin>/<version>; run from anywhere else, the plugin has the settings alone to go by.
cached() {
  case $root in */craft/craft/*) ;; *) return 0 ;; esac
  set -- "${root%/craft/*}"/craft-review/*/
  [ -d "$1" ]
}

says false || { says true && cached; } || cat "$root/hooks/moved.json"
