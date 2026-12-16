#!/bin/sh
# Lay out a local Antigravity plugin from a release checkout (realm @nick/craft, node #995).
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd -P)
out=${1:?usage: sh integrations/agy/package.sh NEW_DIRECTORY}
version=$(sed -n 's/^version=\([^ ]*\) .*/\1/p' "$root/integrations/shared/craft-cli.sh")
test -n "$version"
mkdir "$out"
printf '{"name":"craft","version":"%s","description":"Review a diff, triage findings or audit a project with craft."}\n' "$version" > "$out/plugin.json"
cp -R "$root/integrations/agy/skills" "$out/"
cp "$root/integrations/agy/run.sh" "$root/integrations/agy/launch.md" "$out/"

# Keep internal rubrics and agent files out of Antigravity's skill and agent discovery.
dir=$out/craft
mkdir -p "$dir/bin" "$dir/integrations/shared"
cp "$root/bin/craft" "$dir/bin/"
cp -R "$root/skills" "$root/content" "$dir/"
cp -R "$root/integrations/claude-code/.claude-plugin" "$root/integrations/claude-code/agents" "$dir/"
for file in craft-cli.sh craft-fetch.sh craft-fetch-http.sh; do
  cp "$root/integrations/shared/$file" "$dir/integrations/shared/"
done
