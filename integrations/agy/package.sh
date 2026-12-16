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
mkdir -m 700 "$out"
trap 'if [ . -ef "$out" ]; then rm -rf "$out"; fi' EXIT
trap 'exit 1' HUP INT TERM
cd -P "$out"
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
test . -ef "$out"
trap - EXIT HUP INT TERM
