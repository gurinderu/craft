# Nix review — rule catalog

Stable IDs for the severity checklist in `SKILL.md`. A finding that maps to a rule **cites its ID**
(e.g. `PUR-001`) so it is addressable, dedup-able across rounds, and greppable in a report. IDs are
append-only: never renumber or reuse a retired ID.

This catalog **mirrors** the `SKILL.md` checklist — the checklist is the prose, this is the index.
Severities match; each is the rule's **default**, bounded by the harm cap of the `review-rules`
skill (`severity.md`) — a finding is never rated above the harm it names. Finding classes and the
search sweeps live there too; this catalog keeps only what is specific to Nix. Not every finding maps to a catalog rule (novel issues are fine and encouraged —
report them without an ID).

| ID | Severity | Rule | Fix area |
|---|---|---|---|
| **PUR-001** | HIGH | Impure builtin in derivation (`builtins.currentTime`, `builtins.getEnv`, `<nixpkgs>` channel path) — breaks reproducibility | Nix packaging & pure derivations |
| **PUR-002** | HIGH | Fetcher without fixed output hash (`fetchgit`/`fetchurl` missing `sha256`/`hash`) | Nix packaging & pure derivations |
| **REP-001** | HIGH | Flake input unpinned or channel-based (no `flake.lock` entry / `follows` missing) | Nix flake inputs |
| **REP-002** | MEDIUM | Import-from-derivation (IFD) forcing eval-time builds, or `--impure` reliance | Nix flake evaluation |
| **INJ-001** | CRITICAL | Untrusted value interpolated directly into a build phase or shell script without sanitization | Nix packaging & shell quoting |
| **PKG-001** | HIGH | Wrong or missing dependency hash (`cargoHash`/`vendorHash`/`npmDepsHash`) | Nix packaging |
| **PKG-002** | MEDIUM | Missing `meta` (`description`/`license`/`mainProgram`) on a package | Nix packaging |
| **DEV-001** | MEDIUM | `allowUnfree`/config set in `flake.nix` but not propagated to `nix develop` | Nix dev-env & shells |
| **MOD-001** | CRITICAL | Secret embedded as plaintext string inside a derivation or store path instead of managed by agenix/sops-nix | NixOS / Home Manager modules |
| **MOD-002** | MEDIUM | NixOS/HM option without a `type` or `default`; non-cross-platform assumption | NixOS / Home Manager modules |
| **MNT-001** | LOW | Dead code (`deadnix`) / anti-idiom (`statix`) / needless `rec`/`with` | Nix lint hygiene & idioms |
| **DEP-001** | MEDIUM | Flake input pin stale or floating where it should be locked | Nix flake inputs |

## Adding a rule

Append a new ID under the right prefix (next free number); never renumber existing rows. Keep the
row in sync with the `SKILL.md` checklist prose. Prefixes: `PUR` purity · `REP` reproducibility ·
`INJ` injection · `PKG` packaging · `DEV` dev-env · `MOD` modules · `MNT` maintainability ·
`DEP` dependencies.
