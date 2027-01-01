---
name: review-moved-to-craft-review
description: craft's code review moved to the plugin craft-review, and its skills for writing code to craft-developer. Read this when the user asks for a craft review, audit or triage, or for a craft skill that is not listed — it gives the commands that install them.
---

# craft is now two plugins

The plugin `craft` holds nothing but this notice. What it held is in two plugins of the same marketplace:

- `craft-review`: the code review, the triage of findings and the audit of a whole project;
- `craft-developer`: the skills for writing code — Rust, Nix, and engineering practice in any language.

If the user asks for one of these and the session lists no skill of its plugin (`craft-review:…`,
`craft-developer:…`), say so and give them these commands to run in a shell:

```sh
codex plugin add craft-review@craft
codex plugin add craft-developer@craft
```

Once both are added, they remove this notice:

```sh
codex plugin remove craft@craft
```

Then they start a new Codex session, open `/hooks` and trust the hooks of `craft-review`: Codex runs a plugin's hooks
only once they are trusted.

If `codex plugin add` says that `craft-review` was not found, their marketplace is an older copy. They add it again at
this release, then run the commands above:

<!-- x-release-please-start-version -->
```sh
codex plugin marketplace remove craft
codex plugin marketplace add gurinderu/craft --ref v0.72.0
```
<!-- x-release-please-end -->

Until `craft-review` is there, do not run a review in its place and call it craft's.
