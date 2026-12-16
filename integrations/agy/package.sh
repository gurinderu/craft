#!/bin/sh
# Lay out a local Antigravity plugin from a release checkout (realm @nick/craft, node #995).
set -eu
# The shell also writes diagnostics itself, including on failed redirections.
trap '' PIPE XFSZ
root=$(CDPATH= cd "$(dirname "$0")/../.." && pwd -P)
out=${1:?usage: sh integrations/agy/package.sh NEW_DIRECTORY}
case $out in
  /*) ;;
  *) out=$PWD/$out ;;
esac
version=$(sed -n 's/^version=\([^ ]*\) .*/\1/p' "$root/integrations/shared/craft-cli.sh")
test -n "$version"
while [ "$out" != / ] && [ "${out%/}" != "$out" ]; do out=${out%/}; done
name=${out##*/}
cd -P "${out%/*}/"
warn() {
  (printf 'craft: %s\n' "$1" >&2) || :
}
if [ -z "$name" ] || [ -e "./$name" ] || [ -L "./$name" ]; then
  warn "destination already exists: $out"
  exit 1
fi

enter_empty() {
  cd -P "$1"
  if [ -L "$2" ] || ! [ . -ef "$2" ]; then
    warn "private directory changed: $1"
    exit 1
  fi
  for item in ./* ./.[!.]* ./..?*; do
    if [ -e "$item" ] || [ -L "$item" ]; then
      warn "private directory not empty: $1"
      exit 1
    fi
  done
}

parent=$PWD
if ! (exec 3<. && [ . -ef /dev/fd/3 ]); then
  warn 'packaging requires directory identity checks through /dev/fd'
  exit 1
fi
interrupted=0
trap 'interrupted=1' HUP INT TERM
stage=$(mktemp -d "$parent/.craft-agy.XXXXXXXXXX")
enter_empty "$stage" "$stage"
# Retain the stage independently of the package, whose parent changes at publication.
exec 3<.
remove_stage() {
  if ! [ /dev/fd/3 -ef "$stage" ] || ! rmdir "$stage"; then
    warn "warning: could not remove private stage: $stage"
  fi
}
trap remove_stage EXIT
mkdir -m 700 "./$name" || {
  status=$?
  # mkdir may have created its child before failing in this private, empty stage.
  if [ . -ef /dev/fd/3 ] && [ -d "./$name" ] && [ ! -L "./$name" ]; then
    rmdir "./$name" || :
  fi
  exit "$status"
}
enter_empty "./$name" "../$name"
test .. -ef /dev/fd/3
still_staged() {
  [ .. -ef /dev/fd/3 ] && [ . -ef "../$name" ] && [ ! -L "../$name" ]
}
# Only clean our own build, relative to the directory we entered. Never
# recursively remove a path looked up again through the public parent.
discard() {
  trap '' HUP INT TERM
  rm -rf ./plugin.json ./skills ./run.sh ./launch.md ./craft || :
  if still_staged && cd -P ..; then
    rmdir "./$name" || :
  fi
  remove_stage
}
trap discard EXIT
trap 'exit 1' HUP INT TERM
test "$interrupted" = 0
printf '{"name":"craft","version":"%s","description":"Review a diff, triage findings or audit a project with craft."}\n' "$version" > plugin.json
cp -R "$root/integrations/agy/skills" .
cp "$root/integrations/agy/run.sh" "$root/integrations/agy/launch.md" .

# Keep internal rubrics and agent files out of Antigravity's skill and agent discovery.
dir=craft
mkdir -p "$dir/bin" "$dir/integrations/shared"
cp "$root/bin/craft" "$dir/bin/"
cp -R "$root/skills" "$root/content" "$dir/"
cp -R "$root/integrations/claude-code/.claude-plugin" "$root/integrations/claude-code/agents" "$dir/"
for file in craft-cli.sh craft-fetch.sh craft-fetch-http.sh; do
  cp "$root/integrations/shared/$file" "$dir/integrations/shared/"
done
# Publication commits when the destination is this working directory.
# mv -n can silently skip a move; a late signal cannot undo a completed one.
still_staged
trap '' HUP INT TERM
trap remove_stage EXIT
mv -n "../$name" "$parent" || :
if ! [ . -ef "$parent/$name" ] || ! [ .. -ef "$parent" ] || [ -L "$parent/$name" ]; then
  # A consumer may already have taken the published package.
  trap - EXIT
  if still_staged; then discard; else remove_stage; fi
  warn "destination was not published: $out"
  exit 1
fi
exit 0
