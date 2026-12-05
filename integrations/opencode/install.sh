#!/usr/bin/env bash
# Install craft's opencode adapters by symlinking them into an opencode tree.
# Usage: integrations/opencode/install.sh [--project | --global]   (default: --project)
set -euo pipefail

# Repo root = two levels above this script's dir (integrations/opencode/), so the script works from anywhere.
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
# The same two directories as the file system spells them, symlinks resolved: what the stale-link pass compares with.
SCRIPT_DIR_P="$(cd "$SCRIPT_DIR" && pwd -P)"
REPO_ROOT_P="$(cd "$REPO_ROOT" && pwd -P)"

SCOPE="project"
for arg in "$@"; do
  case "$arg" in
    --project) SCOPE="project" ;;
    --global)  SCOPE="global" ;;
    -h|--help) echo "usage: $0 [--project|--global]"; exit 0 ;;
    *) echo "unknown arg: $arg" >&2; exit 2 ;;
  esac
done

if [ "$SCOPE" = "global" ]; then
  TARGET="${XDG_CONFIG_HOME:-$HOME/.config}/opencode"
else
  TARGET="$PWD/.opencode"
fi

# Idempotent symlink: repoint craft's own if wrong, leave alone if already correct, never clobber a real file or a
# link that is not craft's (#831). An agent registration is never repointed: an editor may save its own agent there
# after the check (#828).
MADE=()  # every destination this run links, so the stale-link pass below knows what is current
PENDING=()  # agent registrations this run would change: each is kept for its owner to remove
link() {  # link <source> <destination>
  local src="$1" dst="$2"
  MADE+=("$dst")
  mkdir -p "$(dirname "$dst")"
  if [ -L "$dst" ]; then
    [ "$(readlink "$dst")" = "$src" ] && { echo "  = $dst"; return; }
    if [[ $dst = "$TARGET/agents/"* ]]; then
      # The same file under another spelling of this checkout is current, not a registration to change.
      [[ $(resolved "$dst") != "$(cd "$(dirname "$src")" && pwd -P)/${src##*/}" ]] || { echo "  = $dst"; return; }
      case "$(resolved "$dst")" in "$SCRIPT_DIR_P"/*) ;; *) owned_lens_link "$dst" "${dst##*/}" || {
        echo "  ! keeping custom agent link $dst" >&2; return; } ;; esac
      PENDING+=("$dst"); echo "  ! $dst: kept; craft's registration differs from $src" >&2; return
    fi
    ours "$dst" || { echo "  ! keeping custom link $dst" >&2; return; }
    relink "$src" "$dst"; return
  elif [ -e "$dst" ]; then
    echo "  ! $dst exists and is not our symlink — skipping" >&2; return
  fi
  ln -s "$src" "$dst"; echo "  + $dst -> $src"
}

# Remove a link of craft's without removing anything unread (#831): the entry is first moved aside into a fresh
# directory beside it — one rename, so exactly one entry is taken — and is judged by <judge> only once taken. What the
# judge refuses (a save that landed before the take) is given back only where the name is still free. Plain calls,
# the same on Linux and macOS.
take() {  # take <link> <judge>: 0 when the link was craft's and is removed
  local dst="$1" judge="$2" stash taken
  stash=$(mktemp -d "$(dirname "$dst")/.craft-relink.XXXXXX") || return 1
  taken="$stash/${dst##*/}"
  mv "$dst" "$stash/" 2>/dev/null || { rmdir "$stash"; return 1; }
  if [[ -L $taken ]] && "$judge" "$taken" "$(dirname "$dst")"; then rm "$taken"; rmdir "$stash"; return 0; fi
  if give_back "$taken" "$dst"; then rmdir "$stash"; return 1; fi
  echo "  ! $dst saved during installation is in $stash" >&2; return 1
}

# Put a taken entry back under its name, never over a save made there meanwhile: symlink(2) and link(2) never
# replace, and rename(2) never puts a directory over a non-directory (a directory saved meanwhile takes it inside).
give_back() {  # give_back <taken> <name>: 0 when the entry is back, or inside a directory saved under the name
  local taken="$1" dst="$2" made
  if [[ -L $taken ]]; then
    made=$(readlink "$taken")
    ln -s "$made" "$dst" 2>/dev/null || return 1
    if [[ ! -L $dst || $(readlink "$dst") != "$made" ]]; then
      [[ ! -L $dst/${made##*/} || $(readlink "$dst/${made##*/}") != "$made" ]] || rm "$dst/${made##*/}"
      return 1
    fi
  elif [[ -d $taken ]]; then
    [[ ! -L $dst && ! -e $dst ]] && mv "$taken" "$dst" 2>/dev/null || return 1
    return 0
  else
    ln "$taken" "$dst" 2>/dev/null || return 1
    if [[ -L $dst || ! $dst -ef $taken ]]; then
      [[ ! $dst/${taken##*/} -ef $taken ]] || rm "$dst/${taken##*/}"
      return 1
    fi
  fi
  rm "$taken"
}

# Repoint craft's link: taken first, then created where ln refuses a name saved in between — that save keeps the name.
relink() {  # relink <source> <destination>
  local src="$1" dst="$2"
  take "$dst" ours || { echo "  ! keeping $dst saved during installation" >&2; return; }
  if ln -s "$src" "$dst" 2>/dev/null && [[ -L $dst && $(readlink "$dst") = "$src" ]]; then
    echo "  + $dst -> $src"; return
  fi
  # A directory saved under the name took the link inside it: remove only that link of ours.
  [[ ! -L $dst/${src##*/} || $(readlink "$dst/${src##*/}") != "$src" ]] || rm "$dst/${src##*/}"
  echo "  ! keeping $dst saved during installation" >&2
}

echo "Installing craft opencode adapters into: $TARGET  (scope: $SCOPE)"

# Anchor relative output in the selected config, not in a directory link supplied by a project.
mkdir -p "$(dirname "$TARGET")"
config_parent=$(cd "$(dirname "$TARGET")" && pwd -P)
mkdir -p "$TARGET"
cd -P "$TARGET"
[[ $PWD = "${config_parent%/}/${TARGET##*/}" ]] || { echo "refusing redirected config: $TARGET" >&2; exit 1; }
config=$PWD
TARGET=.
for dir in agents skills commands plugins; do
  [[ ! -L $dir ]] || { echo "refusing redirected config directory: $dir" >&2; exit 1; }
done

# Resolve a link's existing directories, retaining the missing tail of a dead target (no readlink -f).
resolved() {  # resolved <link> [<directory a relative target is read from>]
  local p rest=""
  p="$(readlink "$1")"
  case "$p" in /*) ;; *) p="${2:-$(dirname "$1")}/$p" ;; esac
  while [ ! -d "$p" ]; do rest="/$(basename "$p")$rest"; p="$(dirname "$p")"; done
  echo "$(cd "$p" && pwd -P)$rest"
}

# Capture the previous checkout from the plugin link before replacing it, even if the checkout is gone.
lens_dirs=("$SCRIPT_DIR_P")
if [[ -L $TARGET/plugins/craft-rust.ts ]]; then
  previous=$(resolved "$TARGET/plugins/craft-rust.ts")
  case "$previous" in */integrations/opencode/plugin/index.ts) lens_dirs+=("${previous%/plugin/index.ts}") ;; esac
fi
# An install from before the move to integrations/ linked plugins/craft-rust to <checkout>/opencode/plugin. The link
# alone does not prove that directory is craft's (a dotfiles tree, a project named opencode): it is trusted only when
# it is a craft checkout — skills/ and its installer, before the move or after a pull past it — and never inside the
# config itself. Then it is trusted as the previous checkout is; the stale pass trusts it no further than that plugin
# link itself. This checkout's own pre-move layout is always craft's.
lens_dirs+=("$REPO_ROOT_P/opencode")
legacy_plugin=""
craft_checkout() {  # craft_checkout <directory>
  [[ -d $1/skills && ( -f $1/opencode/install.sh || -f $1/integrations/opencode/install.sh ) ]]
}
if [[ -L $TARGET/plugins/craft-rust ]]; then
  previous=$(resolved "$TARGET/plugins/craft-rust")
  case "$previous" in "$config"/*) ;; */opencode/plugin)
    if craft_checkout "${previous%/opencode/plugin}"; then lens_dirs+=("${previous%/plugin}"); legacy_plugin=$previous; fi ;;
  esac
fi
# Whether a link is one craft made: into this checkout, or into the previous one the plugin link names (#831).
ours() {  # ours <link> [<directory a relative target is read from>]
  local target dir
  target=$(resolved "$@")
  case "$target" in "$REPO_ROOT_P"/skills/*|"$REPO_ROOT_P"/opencode/*) return 0 ;; esac
  for dir in "${lens_dirs[@]}"; do
    case "$target" in "$dir"/*|"${dir%/integrations/opencode}"/skills/*|"${dir%/opencode}"/skills/*) return 0 ;; esac
  done
  return 1
}

# Skills — one symlink per skill dir (target dir may hold other skills).
for d in "$REPO_ROOT"/skills/*/; do
  [ -f "$d/SKILL.md" ] || continue
  # codex-review, codex-triage and codex-audit run each agent as `codex exec`, which only Codex has. OpenCode's review
  # is the `review` tool (/craft-review), its triage the `triage-findings` tool, its audit the `audit` tool (/audit).
  case "$(basename "$d")" in codex-review|codex-triage|codex-audit) continue ;; esac
  # OpenCode's own skill of the same name stands in for it (below).
  [ -f "$SCRIPT_DIR/skills/$(basename "$d")/SKILL.md" ] && continue
  link "${d%/}" "$TARGET/skills/$(basename "$d")"
done
# OpenCode's own skills: the entry skill `craft`, whose checkout copy under skills/ is a switch between hosts.
for d in "$SCRIPT_DIR"/skills/*/; do
  [ -f "$d/SKILL.md" ] || continue
  link "${d%/}" "$TARGET/skills/$(basename "$d")"
done

# On 2.2.7 config-folder tool denials are applied after the package editor. Put the
# checkout's installation-specific exception last in the same file (also works on 1.x).
literal_resource() {
  # Match lens-permissions.ts: pattern syntax, controls and Unicode line separators are not literal resources.
  local LC_ALL=C c1=$'\xc2[\x80-\x9f]'
  case $1 in *['\*?[]{}()']*|*[[:cntrl:]]*|*$'\xe2\x80\xa8'*|*$'\xe2\x80\xa9'*) return 1 ;; esac
  [[ ! $1 =~ $c1 ]] && printf %s "$1" | iconv -f UTF-8 -t UTF-8 >/dev/null
}
render_lens() {
  local src="$1" skills="${SCRIPT_DIR_P%/integrations/opencode}/skills"
  if literal_resource "$skills"; then
    SKILLS="${skills//\'/\'\'}" awk '
      NR > 1 && !added && /^---$/ {
        printf "permission:\n  external_directory:\n    \047%s/**\047: allow\n", ENVIRON["SKILLS"]; added=1
      }
      { print }
      END { if (!added) exit 1 }
    ' "$src"
  else
    echo "  ! no external skills permission for nonliteral install path: $skills" >&2
    cat "$src"
  fi
}

digest() { # hash stdin, not a possibly escaped filename (GNU and BSD)
  if command -v sha256sum >/dev/null; then sha256sum; else shasum -a 256; fi | cut -d ' ' -f1
}
file_mode() { stat -c %a "$1" 2>/dev/null || stat -f %Lp "$1"; }

owned_lens_link() {  # owned_lens_link <link> <name>
  local target dir prefix="../.craft-rendered-${2%.md}-" sum
  target=$(readlink "$1") || return 1
  if [[ $target = "$prefix"*.md ]]; then
    sum=${target#"$prefix"}; sum=${sum%.md}
    [[ $sum =~ ^([0-9a-f]{64})(-m[0246][04][04])?$ ]] || return 1
    sum=${BASH_REMATCH[1]}
    target="$(dirname "$1")/$target"
    [[ ! -L $target ]] || return 1
    [[ ! -e $target ]] || { [[ -f $target ]] && [[ $(digest < "$target") = "$sum" ]]; }
    return $?
  fi
  target=$(resolved "$1")
  for dir in "${lens_dirs[@]}"; do
    case "$target" in "$dir/agents/$2"|"$dir/.installed-agents/$2") return 0 ;; esac
  done
  return 1
}

# A lens registration is only ever created on a free name, never replaced or removed: no check can keep an
# editor from saving its own agent there between the check and the write (#828). Exit 3: needs the owner.
install_lens() (
  set -e # The caller turns errexit off to read the status; this subshell keeps it on.
  local src=$1 name=$2 stage out current
  mkdir -p agents
  stage=$(mktemp -d .craft-render.XXXXXX)
  trap 'rm -rf "$config/$stage"' EXIT
  out=$(publish_render "$stage" "$src" "$name")
  cd -P agents
  [[ $PWD = "$config/agents" ]] || { echo 'refusing redirected agents directory' >&2; exit 1; }
  if [[ -L $name ]]; then
    owned_lens_link "$name" "$name" || { echo "  ! keeping custom agent link $name" >&2; exit 0; }
    current=$(readlink "$name") || { echo "  ! keeping custom agent $name saved during installation" >&2; exit 0; }
    [[ $current != "../$out" ]] || { echo "  = $config/agents/$name"; exit 0; }
    echo "  ! $config/agents/$name: kept; craft's registration differs from ../$out" >&2; exit 3
  elif [[ -e $name ]]; then
    echo "  ! keeping custom agent file $name" >&2; exit 0
  fi
  if ! ln -s "../$out" "$name"; then
    [[ -L $name || -e $name ]] || exit 1
    echo "  ! keeping custom agent $name created during installation" >&2; exit 0
  fi
  if [[ ! -L $name || $(readlink "$name") != "../$out" ]]; then
    # A directory saved under the name took the link inside it: remove only that link of ours.
    [[ ! -L $name/$out || $(readlink "$name/$out") != "../$out" ]] || rm "$name/$out"
    echo "  ! keeping custom agent $name created during installation" >&2; exit 0
  fi
  echo "  + $config/agents/$name -> ../$out"
)
lens() {  # lens <source> <name> <destination>
  local status
  set +e; install_lens "$1" "$2"; status=$?; set -e
  case $status in 0) ;; 3) PENDING+=("$3") ;; *) exit "$status" ;; esac
}

render_mode() { # inspect an existing render, never chmod or replace its inode (#714)
  local file=$1 previous_mode
  if [[ -L $file || -e $file ]]; then
    [[ ! -L $file && -f $file ]] && cmp -s render "$file" || { echo "  ! rendered destination occupied: $file" >&2; exit 1; }
    previous_mode=$(file_mode "$file"); mode=$((mode & 8#$previous_mode))
  fi
}

publish_render() (
  set -e # This subshell supplies the registration target through a command substitution.
  local stage=$1 src=$2 name=$3 out stem mode mask previous previous_mode
  cd -P "$stage"
  [[ $PWD = "$config/$stage" ]] || { echo 'refusing redirected staging directory' >&2; exit 1; }
  render_lens "$src" > render
  stem=".craft-rendered-${name%.md}-$(digest < render)"
  mode=$(file_mode "$src"); mask=$(umask)
  mode=$((8#$mode & 0644 & ~8#$mask))
  render_mode "../$stem.md" # hash-only installations remain readable on upgrade
  previous=$(readlink "../agents/$name" || :)
  case "$previous" in
    ../"$stem".md|../"$stem"-m[0246][04][04].md) render_mode "../agents/$previous" ;;
  esac
  # A hash-only registration of these bytes at this mode is current: keep it rather than ask to replace it.
  if [[ $previous = ../"$stem".md && -f ../$stem.md ]] && ((8#$(file_mode "../$stem.md") == mode)); then
    printf '%s\n' "$stem.md"; exit 0
  fi
  while :; do
    out="$stem-m$(printf '%03o' "$mode").md"
    if [[ -L ../$out || -e ../$out ]]; then
      previous_mode=$mode
      render_mode "../$out"
      ((mode == previous_mode)) || continue # Each retry removes at least one permission bit.
      previous_mode=$(file_mode "../$out")
      ((8#$previous_mode == mode)) || { echo "  ! rendered destination mode changed: $out" >&2; exit 1; }
    else
      chmod "$(printf '%o' "$mode")" render
      mv render "$out"
      # The physical parent and basename avoid following a supplied destination directory.
      ln "$out" ..
    fi
    break
  done
  printf '%s\n' "$out"
)
for f in "$SCRIPT_DIR"/agents/*.md; do
  [ -e "$f" ] || continue
  name=$(basename "$f"); dst="$TARGET/agents/$name"
  case "$name" in
    rust-reviewer.md|rust-miri.md|rust-security-scanner.md|rust-architecture-reviewer.md)
      MADE+=("$dst")
      if [[ -L $dst ]] && ! owned_lens_link "$dst" "$name" || [[ ! -L $dst && -e $dst ]]; then
        echo "  ! keeping custom agent $dst" >&2; continue
      fi
      lens "$f" "$name" "$dst"; continue ;;
  esac
  link "$f" "$dst"
done
for f in "$SCRIPT_DIR"/commands/*.md; do [ -e "$f" ] && link "$f" "$TARGET/commands/$(basename "$f")"; done

# Plugin — ONE file link to its entry: opencode 1.x discovers only `plugins/*.{ts,js}` files (a directory link
# is never loaded there), 2.x takes files and directories alike. An earlier install's directory link is
# removed as stale below, so 2.x does not load the plugin twice.
[ -d "$SCRIPT_DIR/plugin" ] && link "$SCRIPT_DIR/plugin/index.ts" "$TARGET/plugins/craft-rust.ts"
# The review's footer line on 2.x — a DIRECTORY link: a 2.x TUI plugin is a directory in plugins/ (a single file is
# skipped there), with a `tui` module and no server entry; 1.x ignores directories, so it costs 1.x nothing.
[ -d "$SCRIPT_DIR/plugin/tui" ] && link "$SCRIPT_DIR/plugin/tui" "$TARGET/plugins/craft-review-footer"

# Stale links — one an earlier install made from this checkout (it points at a skill or into integrations/opencode/)
# that this run did not make: its target is gone, or no longer installed (codex-review, the plugin's directory link).
# Under agents/ such a link, or one an earlier checkout's install made, is kept and named instead of removed.
# A link pointing anywhere else, and every real file, is left alone.
made() { local d; for d in "${MADE[@]+"${MADE[@]}"}"; do [ "$d" = "$1" ] && return 0; done; return 1; }
stale() {  # stale <link> [<directory a relative target is read from>]
  local target dir
  target=$(resolved "$@")
  # A pre-move install's links: into this checkout's opencode/, or the previous checkout's plugin link itself.
  case "$target" in "$REPO_ROOT_P"/skills/*|"$SCRIPT_DIR_P"/*|"$REPO_ROOT_P"/opencode/*) return 0 ;; esac
  [[ -n $legacy_plugin && ${1##*/} = craft-rust && $target = "$legacy_plugin" ]]
}
for l in "$TARGET"/skills/* "$TARGET"/agents/* "$TARGET"/commands/* "$TARGET"/plugins/*; do
  [ -L "$l" ] || continue
  made "$l" && continue
  # An agent registration is never removed: an editor may save its own agent there after the check (#828).
  if [[ $l = "$TARGET/agents/"* ]]; then
    case "$(resolved "$l")" in "$SCRIPT_DIR_P"/*) ;; *) owned_lens_link "$l" "${l##*/}" || continue ;; esac
    PENDING+=("$l"); echo "  ! $l: kept; craft no longer ships this agent" >&2; continue
  fi
  stale "$l" || continue
  take "$l" stale && echo "  - $l (stale)"
done

# Plugin dependencies — opencode 2.x does not install a plugin directory's package.json (1.x did, through Bun), so
# install the locked closure here when it is missing, or when npm's own record of the installed tree
# (node_modules/.package-lock.json) is older than the lockfile (a pull that moved the lock). A tree with no npm record
# (Bun's, another installer's) that has the dependencies is left alone rather than risk stripping it. Not on every
# run: `npm ci` deletes the tree first, under an opencode that has the plugin loaded. A tree that holds dev packages
# (a development checkout's `npm ci`) is reinstalled whole, so it keeps them.
PLUGIN="$SCRIPT_DIR/plugin"
INSTALLED="$PLUGIN/node_modules/.package-lock.json"
deps_stale() {
  [ -d "$PLUGIN/node_modules/@opencode-ai/plugin" ] || return 0
  [ -f "$INSTALLED" ] && [ "$PLUGIN/package-lock.json" -nt "$INSTALLED" ]
}
dev_tree() { [ -d "$PLUGIN/node_modules/typescript" ] || { [ -f "$INSTALLED" ] && grep -q '"dev": *true' "$INSTALLED"; }; }
if [ -d "$PLUGIN" ] && deps_stale; then
  omit="--omit=dev"
  if dev_tree; then omit=""; fi
  if command -v npm >/dev/null 2>&1; then
    echo "  installing the plugin's locked dependencies (npm ci ${omit:-with dev dependencies})"
    npm ci --prefix "$PLUGIN" ${omit:+"$omit"} --no-audit --no-fund
  else
    echo "  ! npm not found: run 'npm ci --omit=dev' in $PLUGIN before starting opencode" >&2
  fi
fi

if ((${#PENDING[@]})); then
  echo "" >&2
  echo "Kept ${#PENDING[@]} agent registration(s) that this install would change:" >&2
  for l in "${PENDING[@]}"; do echo "  $config/${l#./}" >&2; done
  echo "Close any editor holding them, remove each one, then rerun install.sh with the same scope." >&2
  exit 1
fi

cat <<EOF

Done.
  • Restart opencode (or reopen the project) so it rescans skills/agents/commands/plugins.
  • The plugin's dependencies live in its own directory ($SCRIPT_DIR/plugin/node_modules);
    see integrations/opencode/README.md.
EOF
