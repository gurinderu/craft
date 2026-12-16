#!/bin/sh
# Lay out a local Antigravity plugin from a release checkout (realm @nick/craft, node #995).
set -eu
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
if [ -z "$name" ] || [ -e "./$name" ] || [ -L "./$name" ]; then
  echo "craft: destination already exists: $out" >&2
  exit 1
fi

parent=$PWD
interrupted=0
trap 'interrupted=1' HUP INT TERM
stage=$(mktemp -d "$parent/.craft-agy.XXXXXXXXXX")
cd -P "$stage"
remove_stage() {
  if ! [ . -ef "$stage" ] || ! rmdir "$stage"; then
    echo "craft: warning: could not remove private stage: $stage" >&2
  fi
}
trap remove_stage EXIT
mkdir -m 700 "./$name"
cd -P "./$name"
# Only clean our own build, relative to the directory we entered. Never
# recursively remove a path looked up again through the public parent.
discard() {
  trap '' HUP INT TERM
  rm -rf ./plugin.json ./skills ./run.sh ./launch.md ./craft
  if [ . -ef "../$name" ]; then
    cd -P ..
    rmdir "./$name"
    remove_stage
  fi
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
test . -ef "../$name"
trap '' HUP INT TERM
trap - EXIT
mv -n "../$name" "$parent" || :
if ! [ . -ef "$parent/$name" ] || [ -L "$parent/$name" ]; then
  echo "craft: destination was not published: $out" >&2
  # A consumer may already have taken the published package.
  if [ .. -ef "$stage" ] && [ . -ef "../$name" ]; then discard; fi
  exit 1
fi
rmdir "$stage" || echo "craft: warning: published $out but could not remove private stage: $stage" >&2
