# Rust Error Handling

The decisions, the crates, and the recovery patterns. This entry covers *which* type to
return and the day-to-day mechanics; the deep crate usage and resilience patterns are in the
sections below.

## When to Use

- Designing error handling for a new module, function, or crate
- Choosing between `Result`, `Option`, and `panic!`
- Choosing/structuring an error type (`thiserror` vs `anyhow` vs hand-rolled)
- Making fallible code resilient (retry, fallback, degrade)

## Decision: which return type?

Start from the nature of the failure, not the syntax.

| Situation | Return | Why |
|---|---|---|
| Can fail in normal operation (I/O, parse, network, validation) | `Result<T, E>` | caller must decide |
| Absence is normal and carries no reason | `Option<T>` | no error to report |
| Violated invariant / programmer bug / "can't happen" | `panic!` (or `unwrap`/`expect`) | not recoverable; fail loud |
| Unrecoverable startup precondition | `panic!`/`expect` at boot | better to crash than run broken |

### `unwrap` vs `expect`

- **Avoid `unwrap()` in code that ships.** It panics with only a line number — when it fires
  you learn *where* but never *why*.
- **Prefer `expect("…")` over `unwrap()`** when a panic is genuinely justified: the message
  documents the invariant you relied on and appears in the panic output.
- **`unwrap`/`expect` are fine in tests, benches, examples, and prototypes** — there a broken
  assumption *should* fail loudly and immediately.
- On a reachable production path, both are a bug: return `Result`/`?`, or handle the
  `None`/`Err`. See `rust-review` (CRITICAL — Safety).

```rust
// tests — fine: a broken fixture should blow up the test
let user = User::new("a", "a@x.com").expect("valid fixture");

// production — not fine
let cfg = load_config().unwrap();   // ✗ panics with no context
let cfg = load_config()?;           // ✓ propagate
let port = env_port.unwrap_or(8080);// ✓ sensible default

// justified panic (provably impossible) — document why with expect
let re = Regex::new(r"^\d+$").expect("hardcoded regex is valid"); // ✓ message explains it
```

## Two channels: domain failures vs defects

A useful frame from ZIO (Scala): keep two kinds of "went wrong" strictly apart.

- **Domain failure** — expected, recoverable, part of the contract ("not found",
  "insufficient funds", "invalid input"). The caller acts on it → typed
  `Result<T, DomainError>` (a `thiserror` enum). *(This is ZIO's typed error channel `E`.)*
- **Defect** — unexpected, unrecoverable, a bug or broken invariant (poisoned lock, a reached
  `unreachable!`, an "impossible" `None`). The caller can't do anything useful → `panic!`.
  *(This is ZIO's defect / `die`.)*

Keep the domain enum to failures a caller would actually branch on. Polluting it with
"can't happen" infrastructure noise forces every caller to `match` cases they can't handle and
buries the real ones. **Domain failures go in the type; defects panic.**

| Question | Yes → | No → |
|---|---|---|
| Can a caller sensibly recover? | domain failure: `Result<_, DomainError>` | defect: `panic!` |
| Is it part of the operation's contract? | a typed variant | opaque variant or panic |

Middle ground for "unexpected but don't kill the whole process" (e.g. one bad web request):
carry the defect **opaquely** instead of enumerating it, and recover only at the boundary —
patterns in [Design](#error-design-thiserror-anyhow-and-the-boundary-between-them).

## The `?` operator

`?` returns early on `Err`/`None`, converting the error via `From`:

```rust
fn read_count(path: &str) -> Result<usize, MyError> {
    let text = std::fs::read_to_string(path)?; // io::Error -> MyError via From
    let n: usize = text.trim().parse()?;       // ParseIntError -> MyError via From
    Ok(n)
}
```

The conversion is what makes `?` ergonomic — `thiserror`'s `#[from]` generates those `From`
impls for you (see [Design](#error-design-thiserror-anyhow-and-the-boundary-between-them)). `?` also works in functions returning `Option`.

## Return the consumed value on failure

When a fallible method takes an owned value *by value* (often `self`) and can fail, hand the value
back inside the `Err` so the caller can retry or recover without re-acquiring it:

```rust
fn connect(self) -> Result<Live, ConnectError>;          // ✗ on failure the caller has lost `self`
fn connect(self) -> Result<Live, (Self, ConnectError)>;  // ✓ failure returns the value to retry with
```

The same shape works for any owned input (a `Vec`, a buffer, a builder). Reserve it for values that
are expensive or impossible to reconstruct — for cheap `Copy`/clonable inputs it is just noise.
→ Rust Design Patterns (idiom: "Return consumed arg on error").

## Decision: which error crate?

This is the single most important error choice in Rust:

| You're writing | Use | Because |
|---|---|---|
| A **library** (others depend on it) | `thiserror` — typed enum | callers must `match` on failure modes; errors are part of your API |
| An **application** (binary, top level) | `anyhow` — one opaque error + context | you just need to report and exit; no caller to match |

Mixing is normal: libraries return typed errors; the app collects them into `anyhow` and adds
context at each boundary. Full patterns for both in [Design](#error-design-thiserror-anyhow-and-the-boundary-between-them).

```toml
[dependencies]
thiserror = "2.0"   # libraries
anyhow    = "1.0"   # applications
```

## Adding context

A bare error says *what* failed, not *where* or *with what input*. Add context at boundaries:

```rust
use anyhow::Context;

let config = std::fs::read_to_string(&path)
    .with_context(|| format!("reading config from {}", path.display()))?;
```

Include the *value* that broke (`path`, `id`, the bad input) — generic strings like
"parse error" waste the context. Use `with_context(|| …)` (lazy) over `context(…)` when the
message allocates.

## Cheatsheet

```rust
opt.ok_or(MyError::NotFound)?;          // Option -> Result (static)
opt.ok_or_else(|| MyError::Missing(id))?;// Option -> Result (lazy/owned)
res.map_err(MyError::Wrap)?;            // convert error type inline
let x = res.unwrap_or(default);         // swallow error -> default
let x = res.unwrap_or_else(|_| …);      // swallow -> computed default
if matches!(res, Err(MyError::NotFound)) { /* branch on a variant */ }
anyhow::bail!("bad state: {x}");     // early return an ad-hoc error (app)
anyhow::ensure!(cond, "must hold");  // bail unless cond (app)
```

## Boundaries

- *Recovery* (retry/backoff/circuit-breaker/fallback) → [Recovery](#recovery-retry-timeout-fallback-circuit-breaker).
- *Is this idiomatic?* / "unwrap everywhere" as a smell → `rust-review/idioms.md`.
- *Flagging* bad error handling in a diff → `rust-review`.
- Errors that cross threads (`Send + Sync` bounds on error types) → `rust-review/concurrency.md`.
- Translating domain errors into transport responses at a service boundary → `rust-review/architecture.md`.

## Error design: thiserror, anyhow, and the boundary between them

### Libraries — `thiserror`

A library's errors are part of its public API. Make them a typed enum so callers can match.

```rust
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("record not found: {id}")]
    NotFound { id: String },

    #[error("connection to {host}:{port} failed")]
    Connection {
        host: String,
        port: u16,
        #[source]                      // preserves the cause for the error chain
        source: std::io::Error,
    },

    #[error(transparent)]              // delegate Display+source to the inner error
    Other(#[from] anyhow::Error),

    #[error("invalid data: {0}")]
    InvalidData(String),
}
```

- `#[error("…")]` is the `Display` impl; `{field}` / `{0}` interpolate fields.
- `#[from]` generates `From<Inner>` **and** sets it as the source — this is what powers `?`.
- `#[source]` marks the cause without generating `From` (use when several variants wrap the
  same inner type, which would make multiple `From` impls ambiguous).
- `#[error(transparent)]` forwards `Display` and `source` to the wrapped error — for a single
  pass-through variant.

Expose a crate `Result` alias so signatures stay short:

```rust
pub type Result<T> = std::result::Result<T, StorageError>;

pub fn get(id: &str) -> Result<Record> { /* ... */ }
```

Keep library error types `Send + Sync + 'static` so they work in async and can be boxed.

#### thiserror 2.0 notes

`thiserror` 2.0 is a drop-in for most 1.0 code; it adds more flexible format-string field
access (e.g. referencing fields by name in more positions) and improved support for generic
error types. The derive attributes above are unchanged.

### Failures vs defects, in practice

ZIO splits the error channel `E` (typed, recoverable failures) from defects (untyped, fatal).
Rust has the same split — `Result`'s `E` vs `panic!` — but keeping the enum disciplined is on you.

**Keep the domain enum narrow** — only variants a caller branches on. Collapse everything
unexpected into one opaque variant that callers bubble up instead of matching:

```rust
#[derive(Debug, thiserror::Error)]
pub enum OrderError {
    #[error("order {0} not found")]
    NotFound(OrderId),
    #[error("insufficient funds: need {need}, have {have}")]
    InsufficientFunds { need: Money, have: Money },

    // The "carry a defect" escape hatch: unexpected failures ride here, untyped.
    // Callers don't match it — they propagate it.
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}
```

A caller handles the real cases and lets the rest flow:

```rust
match place_order(id) {
    Err(OrderError::InsufficientFunds { need, have }) => prompt_topup(need - have),
    Err(OrderError::NotFound(_))                      => show_404(),
    Err(e)                                            => return Err(e), // Internal: not ours to handle
    Ok(order)                                         => confirm(order),
}
```

**Turn a "can't fail here" `Result` into a defect** — ZIO's `orDie`. When *this* call site has
already proven the precondition, an `Err`/`None` is a bug, not a domain case → panic with a
message:

```rust
// We inserted this key one line above; its absence is an invariant violation, not a failure.
let v = cache.get(&key).expect("key inserted above must be present");
```

**Recover defects only at the edge** — ZIO's `catchAllCause` at the boundary. A defect inside
one request must not crash the server: map the opaque `Internal` to 500 and log the detail
(never leak it):

```rust
ApiError::Internal(e) => {
    tracing::error!("{e:#}");                              // defect detail -> logs only
    (StatusCode::INTERNAL_SERVER_ERROR, "internal error") // generic message -> client
}
```

The discipline in one line: **domain failures are typed and few; defects panic, or ride in one
opaque variant and are handled only at the process/request boundary.**

### Applications — `anyhow`

A binary doesn't need a typed taxonomy — it needs to report and exit. `anyhow::Error` boxes
any `std::error::Error` and accumulates context.

```rust
use anyhow::{Context, Result, bail, ensure};

fn load(path: &str) -> Result<Config> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("reading {path}"))?;

    ensure!(!raw.is_empty(), "{path} is empty");

    let cfg: Config = toml::from_str(&raw)
        .with_context(|| format!("parsing {path}"))?;

    if cfg.workers == 0 {
        bail!("workers must be > 0");
    }
    Ok(cfg)
}

fn main() -> Result<()> {
    let cfg = load("app.toml").context("startup failed")?;
    run(cfg)
}
```

Printing with `{:#}` (or returning `Result` from `main`) shows the full chain:

```text
Error: startup failed
Caused by:
    0: parsing app.toml
    1: TOML parse error at line 3 ...
```

`thiserror` typed errors slot straight into `anyhow` via `?` (they implement `Error`), so the
app layer never has to enumerate library variants — unless it wants to branch on one:

```rust
match storage::get(id) {                 // returns Result<_, StorageError>
    Ok(rec) => Ok(rec),
    Err(StorageError::NotFound { .. }) => Ok(Record::default()), // handle one case
    Err(e) => Err(e.into()),             // everything else -> anyhow::Error
}
```

To recover a typed error back out of an `anyhow::Error`, use `downcast_ref`:

```rust
if let Some(StorageError::NotFound { id }) = err.downcast_ref::<StorageError>() {
    // special-case
}
```

### The layering rule

```
Application (anyhow): add context at boundaries, log, map to user/exit code
        ▲  uses
Service  (your error or anyhow): map between layers, attach business context
        ▲  uses
Library  (thiserror): typed variants, #[source] chains, NO logging
```

Logging belongs at the application boundary, not inside libraries — a library that logs robs
the caller of the choice. Libraries return; applications decide and report.

### Mapping errors to the outside world

#### HTTP (axum)

```rust
use axum::{response::IntoResponse, http::StatusCode, Json};

pub enum ApiError {
    NotFound(String),
    BadRequest(String),
    Internal(anyhow::Error),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        let (status, msg) = match self {
            ApiError::NotFound(m)   => (StatusCode::NOT_FOUND, m),
            ApiError::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            ApiError::Internal(e)   => {
                tracing::error!("{e:#}");                 // log internals, don't leak them
                (StatusCode::INTERNAL_SERVER_ERROR, "internal error".into())
            }
        };
        (status, Json(serde_json::json!({ "error": msg }))).into_response()
    }
}
```

#### CLI

```rust
fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e:#}");   // full chain
        std::process::exit(1);
    }
}
```

## Recovery: retry, timeout, fallback, circuit breaker

Returning an error is step one. Resilience is deciding *which* errors to recover from and how.

### First: classify the failure

You cannot recover correctly without knowing the failure's nature.

| Class | Examples | Strategy |
|---|---|---|
| **Transient** | timeout, 503, connection reset, lock contention | retry (with backoff) |
| **Permanent** | 404, validation error, auth failure, parse error | do **not** retry — fail fast |
| **Throttling** | 429, rate-limit | back off, respect `Retry-After` |
| **Catastrophic** | disk full, OOM, config invalid | stop; surface to operator |

Encode this on your error type so callers branch on intent, not on string matching:

```rust
impl StorageError {
    fn is_transient(&self) -> bool {
        matches!(self, StorageError::Connection { .. })
    }
}
```

Retrying a permanent error just multiplies latency and load — the most common recovery bug.

### Timeout

Bound every external call. With tokio:

```rust
use tokio::time::{timeout, Duration};

let resp = timeout(Duration::from_secs(5), client.get(url).send())
    .await                      // Err on timeout
    .map_err(|_| MyError::Timeout)?
    .map_err(MyError::Http)?;   // the inner call's own error
```

### Retry with backoff

Retry only transient failures, with exponential backoff + jitter, and a cap. Hand-rolled:

```rust
use tokio::time::{sleep, Duration};

async fn with_retry<T, E, F, Fut>(mut op: F, max: u32) -> Result<T, E>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, E>>,
    E: Retryable,                  // your trait exposing is_transient()
{
    // precondition: max >= 1 (with max == 0 the loop never runs and we'd hit unreachable!)
    let mut delay = Duration::from_millis(100);
    for attempt in 0..max {
        match op().await {
            Ok(v) => return Ok(v),
            Err(e) if e.is_transient() && attempt + 1 < max => {
                sleep(delay).await;
                delay = (delay * 2).min(Duration::from_secs(10)); // cap
                // jitter omitted for brevity — see the closing note below
            }
            Err(e) => return Err(e),
        }
    }
    unreachable!("loop returns on the final attempt; max >= 1 by precondition")
}
```

Or use a crate instead of rolling your own — `backon` adds backoff to any fallible future:

```toml
[dependencies]
backon = "1.6"
```

```rust
use backon::{ExponentialBuilder, Retryable};

let result = (|| async { fetch(url).await })
    .retry(ExponentialBuilder::default().with_jitter())
    .when(|e: &MyError| e.is_transient())   // gate on classification
    .await?;
```

Always add jitter — backon via `.with_jitter()`, hand-rolled loops by randomizing the delay —
so retries from many clients don't synchronize into a thundering herd.

### Fallback / graceful degradation

When the primary path fails permanently, degrade instead of propagating — if the domain allows it.

```rust
let rate = fetch_live_rate(pair).await
    .unwrap_or_else(|e| {
        tracing::warn!("live rate failed: {e}; using cached");
        cached_rate(pair)            // stale but serviceable
    });
```

Degrade only where a worse-but-valid answer beats an error. Never fabricate data for a domain
that requires correctness (payments, auth) — there, fail closed.

### Circuit breaker

When a dependency is down, stop hammering it: after N consecutive failures, "open" the circuit
and fail fast for a cooldown, then allow a trial request.

```rust
enum State { Closed, Open { until: Instant }, HalfOpen }

// Closed   -> count failures; at threshold -> Open(now + cooldown)
// Open      -> reject immediately until `until`, then -> HalfOpen
// HalfOpen  -> allow one trial: success -> Closed, failure -> Open again
```

This protects both the caller (fast failure, no pile-up of blocked tasks) and the struggling
dependency (no retry storm). For production, prefer a maintained crate (e.g. `failsafe`) over a
hand-rolled breaker — the state transitions and metrics are easy to get subtly wrong.

### What not to do

- Don't retry permanent errors, or non-idempotent operations without an idempotency key.
- Don't retry without a cap and a timeout — unbounded retries become an outage.
- Don't `unwrap()` in a recovery path; that turns degradation into a crash.
- Don't swallow the final error after exhausting retries — report it with how many attempts failed.
