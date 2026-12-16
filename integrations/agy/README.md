# Google Antigravity CLI

Use `agy` (CLI surface checked on 1.5.30), a POSIX shell and a checkout of a craft release with this adapter.
From the checkout's root, pick a destination that does not exist under a directory you control.
Keep that parent path stable. The script needs exclusive use of its private `.craft-agy.*`
directory from creation through cleanup. Other installers may compete for the destination;
they must not modify the private workspaces. Packaging requires `mktemp -d`, `mv -n`
(no overwrite) and a shell that can compare directory identities through `/dev/fd`.
On a copy error you can retry at the same path.
Once publication starts the script ignores HUP, INT and TERM; failure to remove an empty build
directory issues a warning without invalidating the published package.

```sh
sh integrations/agy/package.sh ../craft-agy
agy plugin validate ../craft-agy --strict
agy plugin install ../craft-agy
agy plugin list --json
```

Check that `craft` is enabled and lists `craft-review`, `craft-triage` and `craft-audit`. To upgrade, build
and validate a new directory from the new tag, uninstall the old copy with `agy plugin uninstall craft`,
then install the new one. The installed copy includes the rubrics and agents; the checkout is no longer
needed. First use fetches the matching craft binary. For an unreleased checkout set `CRAFT_BIN` to the
absolute path of the binary you built from that checkout.

Sign in with `agy login`. In a new session ask for a craft review, triage of a report or an audit. To run
directly from the repository under review, use the installed path printed by `agy plugin list --json`:

```sh
root="$HOME/.gemini/config/plugins/craft"
sh "$root/run.sh" review --base origin/main
sh "$root/run.sh" triage --report "$PWD/report.md"
sh "$root/run.sh" audit --path src
```

Each command runs `craft <kind> run --backend agy`. Use `--models <slug>` from `agy models`, or omit it
for the host default. Model probes and each attempt use a fresh process and your account. On interruption
use `sh "$root/run.sh" <kind> --run <directory>` with the host options from the resume hint.
For a pinned MCP store, supply the records from the calling session as [launch.md](launch.md) describes.

## Permissions

The [headless CLI](https://antigravity.google/docs/cli/headless) can finish successfully even when a tool
needed approval. Craft discards an answer on a tool error or an approval or denial notice on stderr.
Check the reported tool if the run is incomplete. Some prompts need `git diff`, `git show` or other read
commands; review your host's permissions for these specific reads. A triage task reads the report by
path. For a report outside the workspace, allow `read_file(/absolute/path/to/report.md)` for that file
in the [CLI permissions](https://antigravity.google/docs/permissions). Avoid blanket command approval.

Craft requests the default mode, review of commands, a terminal sandbox, explicit access to the installed
rubrics, and denials for file writes, MCP and unsandboxed access. This does not make the shell read-only.
The host can inherit local rules, credentials and plugins, and sandbox support varies. Run untrusted code in
an isolated environment with `--no-gate`. Plugin installation and the missing-login path were checked with
the CLI; successful model responses and tool refusals were tested with a stand-in. Enforcement after login
has not been verified.
