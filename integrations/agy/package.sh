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

stage=
trap 'if [ -n "$stage" ]; then rm -rf "$stage"; fi' EXIT
trap 'exit 1' HUP INT TERM
stage=$(mktemp -d ./.craft-agy.XXXXXXXXXX)
pkg=$stage/$name
mkdir -m 700 "$pkg"
printf '{"name":"craft","version":"%s","description":"Review a diff, triage findings or audit a project with craft."}\n' "$version" > "$pkg/plugin.json"
cp -R "$root/integrations/agy/skills" "$pkg/"
cp "$root/integrations/agy/run.sh" "$root/integrations/agy/launch.md" "$pkg/"

# Keep internal rubrics and agent files out of Antigravity's skill and agent discovery.
dir=$pkg/craft
mkdir -p "$dir/bin" "$dir/integrations/shared"
cp "$root/bin/craft" "$dir/bin/"
cp -R "$root/skills" "$root/content" "$dir/"
cp -R "$root/integrations/claude-code/.claude-plugin" "$root/integrations/claude-code/agents" "$dir/"
for file in craft-cli.sh craft-fetch.sh craft-fetch-http.sh; do
  cp "$root/integrations/shared/$file" "$dir/integrations/shared/"
done
# Use the parent as target so a concurrent directory cannot become a container.
# Some versions of mv -n report success even when they skip the move.
mv -n "$pkg" .
if [ -d "$pkg" ]; then
  echo "craft: destination was not published: $out" >&2
  exit 1
fi
trap - EXIT HUP INT TERM
rmdir "$stage"
