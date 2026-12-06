#!/bin/sh
# The one download of the craft binary into ~/.craft/bin/<version>/craft (craft.exe on Windows) (realm @nick/craft, nodes #457, #500, #550):
# the release's craft-<target>.tar.gz and its .sha256, the SHA-256 checked, the binary unpacked into place. craft-cli.sh
# sources it before it runs the binary; integrations/shared/craft-hook.sh runs it in the background when a hook finds the binary absent
# (the Claude Code delivery has no bin/). Under Git Bash, MSYS and Cygwin on Windows, craft-cli.sh (and bin/craft through it)
# uses it too and caches craft.exe; the review engine and the skills get the binary through craft-cli.sh as well; the hooks
# do not cover Windows (craft-hook.sh). integrations/shared/craft-bin.mjs ensure, the Node fallback where there is no sh,
# hands the download to it only off win32: Node on win32, Git Bash included, keeps its own Node download.
# The cache layout and the binary's name are integrations/shared/craft-bin.mjs's. With the binary there, ~/.craft/current
# links to the highest version's run or fetched (craft_current).
#
#   sh integrations/shared/craft-fetch.sh <version> [--background | --failure]
#
#   CRAFT_RELEASE_BASE  the download directory (default https://github.com/<repo>/releases/download/v<version>)
#   CRAFT_REPO          owner/name of the release (default gurinderu/craft)
#   CRAFT_API_BASE      the REST API (default https://api.github.com)
#   CRAFT_TARGET        the release target (default: this machine's, by uname)
#   GITHUB_TOKEN, GH_TOKEN  a bearer for the API only
#
# With curl, a download URL failing transiently (a 5xx, a 429, a network error or timeout) is tried once more through
# the REST release assets (#457): the release read once, each asset by its API URL, the token and the API version header
# sent to the API's origin only, a 401 or 403 to the token asked once more without it. wget has no such fallback.
# A lock directory beside the binary (<dir>/.lock, its owner's token inside) keeps two sessions from downloading at
# once: a second caller waits for the first (up to 5 minutes), or with --background leaves at once; a lock older than 10
# minutes is a dead holder's and is taken over, and a holder removes the lock only while it is still its own. A
# signal or a failure removes the partial fetch and the lock. A failure prints one line on stderr naming what is
# missing, and exits 127.
#
# --background is the try every caller in the background makes (the start hook, OpenCode's work hook through
# bin/craft --ensure --background): at most once an hour, its output in ~/.craft/bin/<version>.log (cut back past
# 64 KiB), how it ended in <version>.status. --failure prints the line that says a failed try, once per failing
# streak: <version>.told stays across the retries until a try succeeds; a new version has its own.

# Directory $1 and every one missing above it made private to the user (umask 077), ~/.craft among them when this
# is the first to make it: under Ubuntu's umask 002 it would be open to the user's group (realm @nick/craft, node
# #653). One that stands is left as it is.
_cf_mkdir() {
  (umask 077 && mkdir -p "$1")
}

# Fetch the binary of version $1 unless it is there; $2 `--background` leaves when another holds the lock.
craft_fetch() {
  _cf_version=$1
  _cf_mode=${2:-}
  _cf_tmp=''
  _cf_token=''
  [ -n "${HOME:-}" ] || _cf_die "HOME is not set: no place for ~/.craft/bin/$_cf_version"
  _cf_dir=$HOME/.craft/bin/$_cf_version
  _cf_name=$(craft_bin_name)
  _cf_bin=$_cf_dir/$_cf_name
  if [ -f "$_cf_bin" ] && [ -x "$_cf_bin" ]; then
    craft_current "$_cf_version"
    return 0
  fi
  _cf_target=${CRAFT_TARGET:-$(_cf_target)} || exit 127
  _cf_tools
  _cf_mkdir "$_cf_dir" || _cf_die "cannot create $_cf_dir"
  _cf_lock "$_cf_mode" || return 0
  # A background try counts from the moment it holds the lock: one that left for another holder is not one.
  [ "$_cf_mode" != --background ] || : >"$(_cf_state "$_cf_version" attempt)"
  trap '_cf_cleanup; exit 130' INT TERM HUP
  # The holder before us may have installed it.
  if [ ! -f "$_cf_bin" ] || [ ! -x "$_cf_bin" ]; then
    _cf_install
  fi
  _cf_cleanup
  trap - INT TERM HUP
  craft_current "$_cf_version"
}

# The binary's file name in the cache: craft.exe for a Windows target (craft-bin.mjs's binaryName), craft otherwise.
craft_bin_name() {
  case ${CRAFT_TARGET:-$(uname -s 2>/dev/null)} in
    *-windows-* | MINGW*_NT* | MSYS_NT* | CYGWIN_NT*) printf craft.exe ;;
    *) printf craft ;;
  esac
}

# ~/.craft/current, a link for a person's shell to the binary of the highest version craft has run or fetched here
# (realm @nick/craft, node #500): version $1's binary, once it is there, unless the link already names a higher one that
# is there too, or is not craft's (a person's own link, a file). Relative to ~/.craft, swapped in by a rename. A Windows
# target makes none: Git Bash may copy where it is asked to link, and Cygwin and MSYS find craft.exe by the name craft.
# It never fails its caller.
craft_current() {
  [ "$(craft_bin_name)" = craft ] || return 0
  _cf_link=$HOME/.craft/current
  _cf_to=bin/$1/craft
  [ -f "$HOME/.craft/$_cf_to" ] && [ -x "$HOME/.craft/$_cf_to" ] || return 0
  if [ -L "$_cf_link" ]; then
    _cf_was=$(readlink "$_cf_link" 2>/dev/null) || return 0
    [ "$_cf_was" != "$_cf_to" ] || return 0
    case $_cf_was in
      bin/*/craft) _cf_old=${_cf_was#bin/} && _cf_old=${_cf_old%/craft} ;;
      *) return 0 ;;
    esac
    [ ! -x "$_cf_link" ] || _cf_above "$1" "$_cf_old" || return 0
  elif [ -e "$_cf_link" ]; then
    return 0
  fi
  _cf_new=$HOME/.craft/.current.$$
  { rm -f "$_cf_new" && ln -s "$_cf_to" "$_cf_new" && mv -f "$_cf_new" "$_cf_link" || rm -f "$_cf_new"; } 2>/dev/null
  return 0
}

# 0 when version $1 is above version $2, both <major>.<minor>.<patch> by number; 1 otherwise, or when either is not one.
_cf_above() {
  case $1$2 in
    *[!0-9.]*) return 1 ;;
  esac
  [ -n "$1" ] && [ -n "$2" ] || return 1
  _cf_a=$1.
  _cf_b=$2.
  while [ -n "$_cf_a$_cf_b" ]; do
    _cf_x=${_cf_a%%.*}
    _cf_y=${_cf_b%%.*}
    [ "${_cf_x:-0}" -gt "${_cf_y:-0}" ] && return 0
    [ "${_cf_x:-0}" -lt "${_cf_y:-0}" ] && return 1
    _cf_a=${_cf_a#*.}
    _cf_b=${_cf_b#*.}
  done
  return 1
}

# The state of version $1's download beside its directory: ~/.craft/bin/<version>.$2.
_cf_state() {
  printf '%s/.craft/bin/%s.%s' "$HOME" "$1" "$2"
}

# 0 when no try of version $1 began within the hour.
craft_fetch_due() {
  [ -z "$(find "$(_cf_state "$1" attempt)" -mmin -60 2>/dev/null)" ]
}

# 0 while version $1 is in a failing streak that was already said.
craft_fetch_failing() {
  [ -e "$(_cf_state "$1" told)" ]
}

# The background try of version $1: at most once an hour, logged, its end kept; a success ends the streak.
craft_fetch_background() {
  [ -n "${HOME:-}" ] || return 0
  craft_fetch_due "$1" || return 0
  _cf_mkdir "$HOME/.craft/bin" 2>/dev/null || return 0
  _cf_log=$(_cf_state "$1" log)
  [ ! -f "$_cf_log" ] || [ "$(wc -c <"$_cf_log")" -le 65536 ] || : >"$_cf_log"
  (craft_fetch "$1" --background) >>"$_cf_log" 2>&1 </dev/null
  _cf_rc=$?
  _cf_done=$HOME/.craft/bin/$1/$(craft_bin_name)
  if [ -f "$_cf_done" ] && [ -x "$_cf_done" ]; then
    echo 0 >"$(_cf_state "$1" status)"
    rm -f "$(_cf_state "$1" told)"
  elif [ "$_cf_rc" -ne 0 ]; then
    echo "$_cf_rc" >"$(_cf_state "$1" status)"
  fi
  return 0
}

# The line that says version $1's last try failed, the first time it is asked in a failing streak; 1 otherwise.
craft_fetch_failure() {
  [ -n "${HOME:-}" ] || return 1
  _cf_status=$(cat "$(_cf_state "$1" status)" 2>/dev/null)
  [ -n "$_cf_status" ] && [ "$_cf_status" != 0 ] && ! craft_fetch_failing "$1" || return 1
  : >"$(_cf_state "$1" told)" 2>/dev/null || return 1
  printf "the craft binary %s could not be downloaded (see ~/.craft/bin/%s.log); craft's hooks stay silent until it is there" "$1" "$1"
}

_cf_die() {
  printf 'craft: %s\n' "$1" >&2
  exit 127
}

_cf_target() {
  case "$(uname -s)/$(uname -m)" in
    Linux/x86_64 | Linux/amd64) printf x86_64-unknown-linux-musl ;;
    Linux/aarch64 | Linux/arm64) printf aarch64-unknown-linux-musl ;;
    Darwin/x86_64) printf x86_64-apple-darwin ;;
    Darwin/arm64 | Darwin/aarch64) printf aarch64-apple-darwin ;;
    MINGW*_NT*/x86_64 | MINGW*_NT*/amd64 | MSYS_NT*/x86_64 | MSYS_NT*/amd64 | CYGWIN_NT*/x86_64 | CYGWIN_NT*/amd64)
      printf x86_64-pc-windows-msvc ;;
    *) _cf_die "no released craft binary for $(uname -s)/$(uname -m): build it from cli/ and set CRAFT_BIN" ;;
  esac
}

_cf_tools() {
  if command -v curl >/dev/null 2>&1; then
    _cf_curl=1
  elif command -v wget >/dev/null 2>&1; then
    _cf_curl=''
  else
    _cf_die "neither curl nor wget is on the PATH to download the craft binary $_cf_version"
  fi
  if command -v sha256sum >/dev/null 2>&1; then
    _cf_digest() { sha256sum "$1"; }
  elif command -v shasum >/dev/null 2>&1; then
    _cf_digest() { shasum -a 256 "$1"; }
  else
    _cf_die "neither sha256sum nor shasum is on the PATH to check the craft binary $_cf_version"
  fi
}

# Take <dir>/.lock with a token of our own; 1 when --background and another holds it (or a waiter saw the binary appear).
_cf_lock() {
  _cf_waited=0
  _cf_me="$$-$(date +%s)-${RANDOM:-0}"
  until mkdir "$_cf_dir/.lock" 2>/dev/null; do
    if [ -n "$(find "$_cf_dir/.lock" -maxdepth 0 -mmin +10 2>/dev/null)" ]; then
      rm -rf "$_cf_dir/.lock"
      continue
    fi
    [ "$1" = --background ] && return 1
    [ -f "$_cf_bin" ] && [ -x "$_cf_bin" ] && return 1
    [ "$_cf_waited" -lt 300 ] || _cf_die "another download of the craft binary $_cf_version holds $_cf_dir/.lock"
    sleep 1
    _cf_waited=$((_cf_waited + 1))
  done
  printf '%s\n' "$_cf_me" >"$_cf_dir/.lock/owner"
  _cf_token=$_cf_me
  return 0
}

# Remove the lock only while it is still ours: a holder taken over as stale must not remove its successor's.
_cf_unlock() {
  [ -n "$_cf_token" ] || return 0
  if [ "$(cat "$_cf_dir/.lock/owner" 2>/dev/null)" = "$_cf_token" ]; then
    rm -rf "$_cf_dir/.lock"
  fi
  _cf_token=''
  return 0
}

_cf_cleanup() {
  [ -z "$_cf_tmp" ] || rm -rf "$_cf_tmp"
  _cf_tmp=''
  _cf_unlock
}

_cf_fail() {
  _cf_cleanup
  _cf_die "$1"
}

# The HTTP side, beside this file: from bin/craft ($0 is bin/craft) and run as integrations/shared/craft-fetch.sh alike.
_cf_helpers=${CRAFT_FETCH_HELPERS:-$(dirname "$0")}
. "$_cf_helpers/craft-fetch-http.sh" || _cf_die "cannot read $_cf_helpers/craft-fetch-http.sh"

_cf_install() {
  _cf_repo=${CRAFT_REPO:-gurinderu/craft}
  _cf_asset=craft-$_cf_target.tar.gz
  _cf_base=${CRAFT_RELEASE_BASE:-https://github.com/$_cf_repo/releases/download/v$_cf_version}
  _cf_tmp=$(mktemp -d "$_cf_dir/.fetch-XXXXXX") || _cf_fail "cannot create a temporary directory in $_cf_dir"
  _cf_asset_get "$_cf_asset" "$_cf_tmp/$_cf_asset"
  _cf_asset_get "$_cf_asset.sha256" "$_cf_tmp/$_cf_asset.sha256"
  _cf_expected=$(sed -n '1s/^\([0-9a-fA-F]\{64\}\).*/\1/p' "$_cf_tmp/$_cf_asset.sha256" | tr 'A-F' 'a-f')
  [ -n "$_cf_expected" ] || _cf_fail "$_cf_asset.sha256 holds no SHA-256"
  _cf_actual=$(_cf_digest "$_cf_tmp/$_cf_asset" | cut -d' ' -f1)
  [ "$_cf_actual" = "$_cf_expected" ] || _cf_fail "$_cf_asset: SHA-256 $_cf_actual is not the published $_cf_expected"
  tar -xzf "$_cf_tmp/$_cf_asset" -C "$_cf_tmp" "$_cf_name" 2>/dev/null || _cf_fail "could not unpack $_cf_name from $_cf_asset"
  [ -f "$_cf_tmp/$_cf_name" ] && [ ! -L "$_cf_tmp/$_cf_name" ] || _cf_fail "$_cf_name in $_cf_asset is not a regular file"
  chmod 755 "$_cf_tmp/$_cf_name" && mv -f "$_cf_tmp/$_cf_name" "$_cf_bin" || _cf_fail "could not install $_cf_bin"
}

# Run as a script (not sourced): fetch the version it is given.
case ${0##*/} in
  craft-fetch.sh)
    [ -n "${1:-}" ] || _cf_die "usage: craft-fetch.sh <version> [--background | --failure]"
    case ${2:-} in
      --background) craft_fetch_background "$1" ;;
      --failure) craft_fetch_failure "$1" || : ;;
      *) craft_fetch "$1" ;;
    esac
    ;;
esac
