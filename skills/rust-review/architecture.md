# Rust Architecture — Hexagonal (Ports & Adapters)

One rule drives everything: **dependencies point only toward the domain.** Business logic sits
at the center knowing nothing about HTTP, SQL, or any framework; the outside world plugs in
through traits (ports) implemented at the edges (adapters). The Rust mechanics — ports as
traits, the service struct, error translation — are in the sections below.

## When to Use

- Structuring a service/application beyond a single file
- Keeping business logic independent of axum/sqlx/etc. so frameworks can change
- Making logic testable without a database or network
- Deciding "where does this code go?"

When **not** to: a tiny CLI or script doesn't need ports — the indirection costs more than it
saves. Reach for this when the app has real business rules and more than one external dependency.
Read **Criticism** below before adopting it wholesale — this pattern is frequently over-applied.

## Criticism — when to keep it simple

The Rust community pushes back hard on cargo-culting this pattern (HN/Lobsters/Reddit on the
guide that inspired this rubric). Take the critiques seriously:

- **Don't abstract before you have 2–3 real implementations.** A port (trait) with a single
  implementor is pure indirection — "hell is full of single-implementation abstractions." Start
  with concrete types; extract a port when a *second* adapter actually appears.
- **The "where tf" problem.** Layers scatter logic; to follow control flow you hop through traits
  to find the one impl. Indirection has a real readability cost — pay it only for real flexibility.
- **Generics everywhere fight the language.** `Service<R, M, N>` and `Clone + Send + Sync +
  'static` bounds propagate, collide with lifetimes, and push you toward `Arc`/`Mutex` — losing
  the stack allocation and borrowing that make Rust fast. `async fn` in traits needs the
  `-> impl Future + Send` desugar or `trait-variant`; that tax is real.
- **The swap rarely happens.** "We might switch databases" almost never materializes, and when
  it does the semantic differences dwarf the abstraction's help.

Pragmatic middle grounds many prefer:
- **Functional core, imperative shell** — pure logic over plain data in the center, side effects
  at the edges; often gets you testability without a web of traits.
- **Colocated trait-based injection** — `repo.upsert(&conn).await?` keeps logic readable without
  a full ports layer.
- **Integration tests over mocks** — `testcontainers` or a real local DB exercises the actual
  adapter; mocking the database can test your mock instead of your code.

Rule: **start concrete, introduce ports when a real second implementation or a genuine testing
seam demands one.** Use the full structure below for apps that have earned it — not by default.

## The three layers

```
        inbound adapters                         outbound adapters
   (HTTP handler, CLI, gRPC)                  (sqlx repo, email, metrics)
            │  call                                   ▲  implement
            ▼                                         │
   ┌─────────────────────────────  DOMAIN  ─────────────────────────────┐
   │  models (validated)   inbound ports (traits)   outbound ports (traits)│
   │  Service: implements inbound ports, orchestrates outbound ports       │
   │  domain errors        — depends on NOTHING external —                 │
   └──────────────────────────────────────────────────────────────────────┘
```

- **Domain / core** — models, ports, errors, and the `Service`. No framework types here, ever.
- **Ports** — traits the domain *owns*. **Inbound (driving)**: how the world calls the domain
  (e.g. `AuthorService`). **Outbound (driven)**: what the domain needs from the world
  (`AuthorRepository`, `Notifier`, `Metrics`). Details: [Ports](#domain-core-and-ports).
- **Adapters** — concrete impls at the edges. **Inbound**: an axum handler that translates an
  HTTP DTO into a domain call. **Outbound**: a `Sqlite` struct wrapping `sqlx` that implements
  `AuthorRepository`. Details: [Adapters](#adapters-error-translation-and-testing).

## The dependency rule

Adapters depend on the domain; the domain never depends on an adapter. Because the domain
defines the ports and adapters implement them, the compile-time dependency arrow is inverted —
this is dependency inversion, enforced by the module graph. If `domain/` `use`s anything from
`outbound/` or a framework crate, the architecture is already broken.

## Wiring: `main` is the only place that knows everything

The domain is generic over its ports; `main` picks concrete adapters and assembles them:

```rust
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let repo     = Sqlite::new(&cfg.database_url).await?;  // outbound adapter
    let metrics  = Prometheus::new();                      // outbound adapter
    let notifier = EmailNotifier::new(&cfg.smtp);          // outbound adapter
    let service  = Service::new(repo, metrics, notifier);  // domain, wired (all three ports)
    let server   = HttpServer::new(service).await?;        // inbound adapter
    server.run().await
}
```

`main` is bootstrapping only — no business logic.

## Generics vs `dyn` for wiring

Wire ports with **generics by default** — `Service<R: AuthorRepository>` — for static dispatch
and zero overhead. Use `Arc<dyn AuthorRepository>` only when you genuinely need runtime
polymorphism or the set of impls isn't known at compile time. (The full static/dyn/enum
trade-off is in `rust-review/traits.md` → dispatch.)

Note: the generic port as written in [Ports](#domain-core-and-ports) is **not dyn-compatible**, so
`Arc<dyn AuthorRepository>` won't compile against it unchanged. Two things block a vtable: the
`Clone` supertrait is `Sized` (a `dyn` value has no statically known size), and the RPITIT
`-> impl Future` has no single vtable-able return type. To use `dyn`, the port must drop the
`Clone` bound, box the future (`async-trait`, or a hand-written `-> Pin<Box<dyn Future + Send>>`),
and recover cheap cloning by wrapping the trait object in `Arc` (clone the `Arc`, not the impl).
See `rust-review/traits.md` → dispatch for the full dyn-compatibility constraints.

## Module layout

```
src/
├── domain/
│   └── author/
│       ├── models.rs     # Author, CreateAuthorRequest (validated constructors)
│       ├── ports.rs      # AuthorService (inbound), AuthorRepository/Metrics (outbound)
│       ├── errors.rs     # CreateAuthorError
│       └── service.rs    # Service<R, M, ...> implementing the inbound port
├── inbound/
│   └── http/             # axum handlers + HTTP DTOs ⇄ domain
├── outbound/
│   ├── sqlite.rs         # AuthorRepository impl (wraps sqlx)
│   └── prometheus.rs     # AuthorMetrics impl
└── main.rs               # wiring only
```

Names are yours to choose — keep the *direction* (inbound/domain/outbound) clear.

## Boundaries

This rubric owns the *structure*: layers, the dependency rule, ports as traits, the service, and
adapter/error-translation seams. It deliberately does **not** cover the mechanics that other
craft skills own — go there for the details:

- **Dispatch (static/`dyn`/enum), dyn-compatibility, newtype & typestate** → `rust-review/traits.md`.
  Validated newtype models ("parse, don't validate") and the generics-vs-`dyn` choice live there.
- **Failures-vs-defects error design** → `rust-review/errors.md`. The catch-all `Unknown(anyhow::Error)`
  and the library-vs-app split are defined and justified there; this rubric only *applies* them at
  the boundary.
- **axum handler/extractor mechanics** (`State`, `Json`, status codes, routing) → the web framework's own conventions.
  Here we only show the translate-don't-compute shape of an inbound adapter.
- **Port mocks/fakes** (`mockall` `#[automock]`, fake injection, integration tests) → `rust-review/testing.md`.

Cross-links for scaling up: separate read/write models and event-as-source-of-truth →
[CQRS and event sourcing](#cqrs-and-event-sourcing) (CQRS & event sourcing — with a "when not to" warning).

## Domain core and ports

The domain is the part that would survive switching from axum to actix, or sqlx to diesel,
untouched. It holds models, ports, errors, and the service — and imports no framework.

### Models: validate at construction

A domain model is valid by construction — push validation into the constructor and keep fields
private, so once you hold the type it's trustworthy (this is `rust-review/traits.md` → newtype,
"parse, don't validate").

```rust
#[derive(Clone)]
pub struct AuthorName(String);

impl AuthorName {
    pub fn new(raw: &str) -> Result<Self, AuthorNameError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() { return Err(AuthorNameError::Empty); }
        Ok(Self(trimmed.to_string()))
    }
}
```

#### Separate the request from the entity

What you need to *create* something differs from the persisted thing — and the two diverge over
time. Model them separately so the API contract isn't chained to storage:

```rust
pub struct CreateAuthorRequest { name: AuthorName }        // input to a use case
pub struct Author { id: Uuid, name: AuthorName }           // persisted entity

impl CreateAuthorRequest {
    pub fn name(&self) -> &AuthorName { &self.name }       // read access for adapters
}
```

### Ports are traits the domain owns

#### Outbound (driven) — what the domain needs from the world

```rust
use std::future::Future;

pub trait AuthorRepository: Clone + Send + Sync + 'static {
    fn create_author(
        &self,
        req: &CreateAuthorRequest,
    ) -> impl Future<Output = Result<Author, CreateAuthorError>> + Send;
}
```

The bounds aren't ceremony — each earns its place when this port is shared as web state:

| Bound | Why |
|---|---|
| `Clone` | frameworks like axum clone shared state per request |
| `Send + Sync` | shared across worker threads via `Arc` |
| `'static` | lives for the whole program |
| `-> impl Future + Send` | the returned future must cross threads |

> The explicit `-> impl Future<…> + Send` is the desugaring of `async fn` in a trait that lets
> you add the `Send` bound (plain `async fn` in traits can't, yet). The `trait-variant` crate's
> `#[trait_variant::make(Send)]` generates this for you if you prefer writing `async fn`.

Define one outbound port per external concern: `AuthorRepository` (storage),
`AuthorNotifier` (email), `AuthorMetrics` (telemetry). Each wraps a capability the domain
requires, named in domain terms — not "the sqlx pool".

#### Inbound (driving) — how the world calls the domain

```rust
pub trait AuthorService: Clone + Send + Sync + 'static {
    fn create_author(
        &self,
        req: &CreateAuthorRequest,
    ) -> impl Future<Output = Result<Author, CreateAuthorError>> + Send;
}
```

Inbound adapters (HTTP, CLI) depend on *this* trait, never on the concrete `Service` — so the
handler is testable against a fake and the wiring stays swappable.

### The Service implements the inbound port and orchestrates outbound ports

The service is the use-case layer: it's generic over its outbound ports, so it has zero
knowledge of which adapters back them.

```rust
#[derive(Clone)]
pub struct Service<R, M, N>
where
    R: AuthorRepository,
    M: AuthorMetrics,
    N: AuthorNotifier,
{
    repo: R,
    metrics: M,
    notifier: N,
}

impl<R, M, N> AuthorService for Service<R, M, N>
where R: AuthorRepository, M: AuthorMetrics, N: AuthorNotifier {
    async fn create_author(&self, req: &CreateAuthorRequest)
        -> Result<Author, CreateAuthorError>
    {
        let author = self.repo.create_author(req).await?;   // primary work
        self.metrics.author_created();                       // cross-cutting
        self.notifier.author_created(&author).await;
        Ok(author)
    }
}
```

Business rules live here, expressed only in terms of ports and domain types. Keeping the inbound
port a trait "keeps your unit-test surface area sane" — you test the service against fake
outbound ports, and test handlers against a fake inbound port.

## Adapters, error translation, and testing

Adapters are where framework types are allowed — and where they must **stop**. Their job is to
translate between the outside world and the domain.

### Outbound adapter — wrap the library, expose only the port

Wrap the external crate in your own struct and implement the domain port; translate the
library's errors into domain errors at this seam.

```rust
#[derive(Clone)]
pub struct Sqlite { pool: sqlx::SqlitePool }   // sqlx lives here, nowhere else

impl AuthorRepository for Sqlite {
    async fn create_author(&self, req: &CreateAuthorRequest)
        -> Result<Author, CreateAuthorError>
    {
        sqlx::query(/* ... */).execute(&self.pool).await
            .map_err(|e| match e {
                // translate storage-specific failure -> domain failure
                e if is_unique_violation(&e) =>
                    CreateAuthorError::Duplicate { name: req.name().clone() },
                // everything unexpected becomes the catch-all defect
                other => CreateAuthorError::Unknown(other.into()),
            })?;
        Ok(/* Author */)
    }
}
```

"Expose only the functionality your application requires" — the rest of `sqlx` never leaks past
`Sqlite`.

### Domain errors → transport errors at the boundary

Domain error enums are exhaustive descriptions of business failures, plus one `Unknown` for the
unexpected. This is the failures-vs-defects split from `rust-review/errors.md`, applied per use case:

```rust
#[derive(Debug, thiserror::Error)]
pub enum CreateAuthorError {
    #[error("author with name {name} already exists")]
    Duplicate { name: AuthorName },           // domain failure — callers branch on it
    #[error(transparent)]
    Unknown(#[from] anyhow::Error),           // defect — carried opaquely
}
```

The **inbound adapter** maps domain errors to its transport, keeping internal detail out of the
response (and the public error type separate from the domain one):

```rust
impl From<CreateAuthorError> for ApiError {
    fn from(e: CreateAuthorError) -> Self {
        match e {
            CreateAuthorError::Duplicate { name } =>
                ApiError::UnprocessableEntity(format!("{name} already exists")),
            CreateAuthorError::Unknown(cause) => {
                tracing::error!("{cause:?}");                // detail to logs
                ApiError::InternalServerError                // generic to client
            }
        }
    }
}
```

Rule: **always separate your public errors from their domain representations** — never serialize
a domain error straight to the client.

### Inbound adapter — translate, don't compute

The handler converts an HTTP DTO to a domain request, calls the inbound port, and converts the
result back. It contains no business logic. Generic over the port for static dispatch:

```rust
pub async fn create_author<AS: AuthorService>(
    State(state): State<AppState<AS>>,
    Json(body): Json<CreateAuthorHttpRequestBody>,
) -> Result<Json<AuthorResponse>, ApiError> {
    let req = body.try_into_domain()?;                 // HTTP DTO -> domain (validates)
    let author = state.service.create_author(&req).await?;
    Ok(Json(author.into()))                            // domain -> HTTP DTO
}
```

`CreateAuthorHttpRequestBody`, `AuthorResponse`, JSON/`serde` annotations, status codes — all
live in `inbound/http`, never on the domain models.

### Testing: fake the ports, skip the infrastructure

Because the service depends on traits, unit tests inject fakes and run with no database or
network — fast and cheap instead of slow and flaky.

```rust
// CreateAuthorError holds anyhow::Error and is NOT Clone, so don't clone a stored
// Result — store a factory closure that produces a fresh Result on each call.
#[derive(Clone)]
struct StubRepo {
    make: Arc<dyn Fn() -> Result<Author, CreateAuthorError> + Send + Sync>,
}

impl AuthorRepository for StubRepo {
    async fn create_author(&self, _: &CreateAuthorRequest)
        -> Result<Author, CreateAuthorError> {
        (self.make)()
    }
}

#[tokio::test]
async fn create_author_reports_duplicates() {
    let repo = StubRepo {
        make: Arc::new(|| Err(CreateAuthorError::Duplicate {
            name: AuthorName::new("ada").unwrap(),
        })),
    };
    let service = Service::new(repo, NoopMetrics, NoopNotifier);
    let err = service.create_author(&req()).await.unwrap_err();
    assert!(matches!(err, CreateAuthorError::Duplicate { .. }));
}
```

Hand-written fakes are clearest for a couple of methods; for larger ports use `mockall`'s
`#[automock]` (see `rust-review/testing.md` → mocking). Either way, you exhaustively test every error path
without standing up infrastructure.

But don't mistake mocked tests for proof the adapter works — a green test against a fake repo
says nothing about your SQL. **Cover the real adapters with integration tests** (`testcontainers`
or a local DB); reserve mocks/fakes for the *business logic* in the service. Over-mocking tests
your mocks, not your code (see the Criticism section in the skill entry).

## CQRS and event sourcing

Two related-but-separable patterns that sit on top of the hexagonal core. Both are **powerful and
frequently over-applied** — read "when not to" before reaching for them.

### CQRS — separate the write model from the read model

Commands (change state) and queries (read state) often want different shapes: the write side
enforces invariants; the read side is denormalized for fast display. CQRS gives them separate
models instead of one struct serving both badly.

```
Command side: CreateOrder ─▶ domain Service ─▶ enforce invariants ─▶ persist
Query side:   GET /orders ─▶ read model (denormalized view) ─▶ return DTO directly
```

- The **command** path is your normal hexagonal domain (→ [Ports](#domain-core-and-ports)): validated
  models, typed errors, repository.
- The **query** path can bypass the domain entirely — read an optimized projection/view straight
  to a response DTO. Forcing reads through aggregates is a common source of needless complexity.

CQRS does **not** require two databases or event sourcing — at its lightest it's just "don't reuse
the write entity as the read DTO" (which a web service already does). Scale up to separate
stores only when read/write load genuinely diverges.

### Event sourcing — events are the source of truth

Instead of storing current state, store the **sequence of events** that produced it; current
state is a fold over events.

```rust
enum AccountEvent {                          // immutable facts, past tense
    Opened { owner: CustomerId },
    Deposited { amount: Money },
    Withdrawn { amount: Money },
}

#[derive(Default)]
struct Account { balance: Money, open: bool }

impl Account {
    fn apply(&mut self, e: &AccountEvent) {  // pure: event -> state transition
        match e {
            AccountEvent::Opened { .. }      => self.open = true,
            AccountEvent::Deposited { amount } => self.balance += *amount,
            AccountEvent::Withdrawn { amount } => self.balance -= *amount,
        }
    }
    fn rebuild(events: &[AccountEvent]) -> Self {     // fold the log to get current state
        let mut a = Account::default();
        for e in events { a.apply(e); }
        a
    }
}
```

The flow: a **command** is validated against current (rebuilt) state → emits one or more
**events** → events are appended to an immutable **event store** → **projections** consume the
event stream to build read models (CQRS read side).

- **Append-only**: events are never mutated or deleted; a mistake is corrected by a new
  compensating event. This is exactly the ledger discipline of financial code (a double-entry
  ledger *is* event sourcing).
- **Snapshots**: for long streams, persist periodic state snapshots so `rebuild` doesn't replay
  from the beginning every time.
- **Schema evolution**: events are persisted forever — version them and write upcasters; you
  can't "migrate" history the way you alter a table.
- **Audit & time-travel** come for free: the log *is* the history; you can replay to any point.

### When NOT to (read this first)

Event sourcing is a big commitment with real costs: eventual consistency on the read side, event
versioning forever, more moving parts, harder debugging. Don't adopt it because it's elegant.

- Reach for **event sourcing** only when you genuinely need an audit trail, temporal queries, or
  to derive many read models from one write stream (finance, ledgers, workflow/audit-heavy
  domains).
- Reach for **CQRS (the heavy kind)** only when read and write scaling/shapes truly diverge.
- For most CRUD apps, a plain hexagonal service over a normal database (→ [Ports](#domain-core-and-ports))
  is correct — and the lightweight "read DTO ≠ write entity" is all the CQRS you need.

### Boundaries

- The base hexagonal structure these build on → the sections above / [Ports](#domain-core-and-ports).
- The ledger instance of event sourcing (idempotency, balanced entries) → financial-code conventions.
- Event/command types as `enum`s with exhaustive handling → `rust-review/traits.md`; their errors →
  `rust-review/errors.md`.
