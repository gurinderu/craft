#!/bin/sh
# Prints hooks/moved.json, the line that says where craft's review went, unless craft-review looks installed here or its
# user turned it off. It goes by the name in the settings files Claude Code applies to a session (the user's, the
# project's two, and the local one of the main checkout, which a worktree and a subdirectory take too, not its
# settings.json) and by a copy in the plugin cache this plugin itself runs from. A name or a copy it does not find
# counts as not installed: a line too many is better than a review gone without a word. In two states it stays silent
# though Claude Code loads no craft-review: the file that names it is rejected whole (a trailing comma, a schema error),
# or the project's committed settings name it and it was installed for another clone only.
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
