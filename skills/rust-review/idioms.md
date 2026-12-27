# Rust Idioms

What makes Rust read like Rust: naming the standard library would recognize, constructs the
ecosystem expects, and the anti-patterns that mark code as ported-from-another-language. The
idiomatic-construct catalog is in [Patterns](#idiomatic-constructs); the smell catalog (Good/Bad) is in
[Anti-patterns](#anti-patterns-and-code-smells).

## When to Use

- Writing new Rust you want to read as native
- Naming types, functions, methods, conversions
- Polishing / reviewing for idiom and code smells
- Settling "is this the Rust way?"

## Naming conventions

Follow the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/) — these are what
clippy and other Rustaceans expect:

| Item | Convention | Example |
|---|---|---|
| Types, traits, enum variants | `UpperCamelCase` | `HashMap`, `IntoIterator`, `Pending` |
| Functions, methods, vars, modules | `snake_case` | `read_to_string`, `max_len` |
| Constants & statics | `SCREAMING_SNAKE_CASE` | `MAX_SIZE` |
| Conversions | `as_` borrow→borrow (cheap), `to_` →owned (costly), `into_` consume (owning) | `as_str`, `to_owned`, `into_bytes` |

- **Getters have no `get_` prefix** — `name()`, not `get_name()` (`get`/`get_mut` are for
  indexing-style access like `slice.get(i)`).
- **Iterators**: `iter` (`&T`), `iter_mut` (`&mut T`), `into_iter` (`T`); the iterator *types* they
  return mirror the method names — `Iter`, `IterMut`, `IntoIter`.
- **Constructors**: `new` for the obvious one; `with_capacity`/`from_*` for variants.
- **Don't stutter**: `author::Author`, not `author::AuthorStruct`; a method on `Error` isn't
  `error_kind()`, it's `kind()`.
- **Booleans** read as predicates: `is_empty`, `has_root`, `should_retry`.
- **Consistent word order**: pick one order for a family of names and keep it — siblings of
  `RecvError` are `SendError`, not `ErrorOnSend`. Don't mix verb-noun and noun-verb in one crate.

## Idiomatic constructs (the short list)

Full examples in [Patterns](#idiomatic-constructs):

- Implement `From`/`TryFrom`; you get `Into`/`TryInto` for free. Don't write `to_x`/`from_x`
  methods where a `From` impl belongs.
- `Default` + struct-update (`..Default::default()`) over many-arg constructors.
- Iterator chains (`.iter().map().filter().collect()`) over index loops; `collect::<Result<_,
  _>>()` to short-circuit fallible iteration.
- `matches!`, `if let`, and `let … else` over verbose `match` for one-armed checks.
- Accept `&str` / `impl AsRef<str>`, return owned.
- `derive` the common set in a conventional order: `Debug, Clone, Copy, PartialEq, Eq, Hash,
  PartialOrd, Ord, Default` (then `Serialize, Deserialize`).
- Minimal visibility: default private, `pub(crate)` for crate-internal, `pub` only at the API.

## Clippy & rustfmt are the enforcers

Don't argue style by hand — let the tools. Turn them up and keep them green:

```toml
# Cargo.toml — lint this crate
[lints.clippy]
all = "warn"
pedantic = "warn"
```
```bash
cargo fmt            # formatting is not a matter of opinion
cargo clippy --all-targets -- -D warnings
```

clippy's categories: `correctness` (bugs), `suspicious`, `complexity`, `perf`, `style`,
`pedantic` (opt-in). When you must `#[allow(clippy::lint)]`, add a comment saying why — an
unexplained `allow` is itself a smell.

## Documentation

Doc comments are part of the code's quality, not an afterthought — and they compile.

```rust
//! Crate- or module-level docs: what this is for, a quickstart. (top of lib.rs / a module)

/// One-line summary of what the item does (this line shows in the item list).
///
/// More detail in following paragraphs. Link other items with intra-doc links:
/// see [`Config`] and [`parse`].
///
/// # Examples
/// ```
/// # use mycrate::parse;
/// let cfg = parse("port = 8080").unwrap();   // examples are compiled & run as tests
/// assert_eq!(cfg.port, 8080);
/// ```
///
/// # Errors
/// Returns [`ParseError`] when the input isn't valid TOML.
///
/// # Panics
/// State any panic path here — or that it never panics.
pub fn parse(input: &str) -> Result<Config, ParseError> { /* ... */ }
```

Conventions:

- `///` documents the item that follows; `//!` documents the enclosing crate/module (use it for
  a crate-level overview at the top of `lib.rs`).
- First line is a concise summary — it's what appears in the generated item list; lead with the
  verb ("Parses…", "Returns…").
- Use the standard sections where they apply: **`# Examples`**, **`# Errors`** (for `Result`),
  **`# Panics`**, **`# Safety`** (for `unsafe fn` — required; → `rust-review/unsafe.md`).
- Examples are doc tests — they're compiled and run, so they can't go stale (→ `rust-review/testing.md`).
- Link with intra-doc links (``[`Type`]``) rather than bare names — they resolve and stay valid.
- Document the *why/contract*, not the obvious *what*: `/// Returns the cached value` on
  `fn cached_value()` is noise; document the invariant, the units, the edge cases.
- For published crates, enforce coverage with `#![warn(missing_docs)]` and treat docs as part of
  the semver contract → `rust-review/ecosystem.md` (libraries).

## Boundaries

- This rubric is the **catalog** (how to write it well). The review *process* — gate, severity,
  verdict — is `rust-review`, which cites this rubric for the "why" and the fix.
- Topic mechanics live in their own rubrics: ownership fixes → ownership & borrowing conventions, error design →
  `rust-review/errors.md`, dispatch → `rust-review/traits.md`, sharing → `rust-review/concurrency.md`. This rubric links to
  them rather than re-explaining.

## Further reading

- [Rust Design Patterns](https://rust-unofficial.github.io/patterns/) (rust-unofficial) — the
  broader community catalog of idioms, design patterns, and anti-patterns. craft owns the
  action-first, review-relevant subset; the book covers the rest, including the GoF patterns craft
  deliberately doesn't duplicate (mapped by mechanism in the GoF/SOLID Rosetta in
  [Patterns](#idiomatic-constructs)).

## Idiomatic constructs

The patterns the standard library and ecosystem expect. Using them makes your API feel native
and composable.

### Conversions: `From` / `Into` / `TryFrom`

Implement `From`; `Into` comes free. Accept `impl Into<T>` to let callers pass either side.

```rust
struct Celsius(f64);
struct Fahrenheit(f64);

impl From<Celsius> for Fahrenheit {
    fn from(c: Celsius) -> Self { Fahrenheit(c.0 * 9.0 / 5.0 + 32.0) }
}

let f: Fahrenheit = Celsius(100.0).into();   // free via From

// Fallible conversions use TryFrom (and give TryInto free)
impl TryFrom<i64> for Age {
    type Error = AgeError;
    fn try_from(n: i64) -> Result<Self, AgeError> { /* ... */ }
}
```

Don't write `to_fahrenheit()` / `from_celsius()` methods where a `From` impl is the idiom — it
plugs into `?`, generic bounds, and `.into()` everywhere.

### `Default` + struct-update

```rust
#[derive(Default)]
struct Config { workers: usize, verbose: bool, name: String }

let cfg = Config { workers: 4, ..Default::default() };   // override some, default the rest
```

Prefer this to a constructor with many arguments. For staged/validated construction, use a
builder (→ typestate builder in `rust-review/traits.md`).

### Constructors and builders

```rust
impl Server {
    pub fn new(addr: SocketAddr) -> Self { /* the obvious constructor */ }
    pub fn with_tls(mut self, cfg: TlsConfig) -> Self { self.tls = Some(cfg); self } // chainable
}
let s = Server::new(addr).with_tls(tls);
```

### Iterators over loops

Express transformations as iterator chains — clearer, and often faster (→ `rust-review/performance.md`).

```rust
// Idiomatic
let names: Vec<_> = users.iter().filter(|u| u.active).map(|u| &u.name).collect();

// Fallible iteration: collect into Result to short-circuit on the first Err
let parsed: Result<Vec<i32>, _> = lines.iter().map(|l| l.parse::<i32>()).collect();

// Sum/find/any/all instead of manual accumulation
let total: u64 = items.iter().map(|i| i.size).sum();
```

### Concise control flow

```rust
if let Some(name) = maybe_name { greet(name); }          // one case
let Some(cfg) = load() else { return Err(Error::NoConfig); }; // bind-or-bail
if matches!(status, Status::Active | Status::Trial) { /* ... */ } // shape test, no PartialEq
```

### `Display` + `Error` for your types

User-facing string is `Display`; debugging is `Debug`. For error types use `thiserror`
(→ `rust-review/errors.md`) rather than hand-writing `Display`/`Error`.

```rust
impl std::fmt::Display for Money {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "${}.{:02}", self.dollars, self.cents)
    }
}
```

### Derives, in the conventional order

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
struct Point { x: i32, y: i32 }
```

Derive `Debug` on essentially everything public. Add `Serialize, Deserialize` after the std
derives. Don't derive `Copy` on types that own heap data (it won't compile) or large types. A
`Debug` impl should never be empty — `{:?}` must print something useful (the derive guarantees
this; don't hand-write a no-op).

### Visibility: expose the minimum

```rust
mod internal {
    pub(crate) fn helper() {}   // visible in the crate, not the public API
}
pub fn api() {}                 // pub only at the real boundary
```

A smaller `pub` surface is less to document, test, and keep stable. Prefer `pub(crate)` until
something genuinely needs to be public.

### Accept borrows, return owned

```rust
fn greet(name: &str) -> String { format!("hi {name}") }   // flexible in, owned out
fn longest(items: &[Item]) -> Option<&Item> { /* ... */ } // slice, not &Vec
```

Details and the `Cow` "borrow-usually-own-sometimes" return → ownership & borrowing conventions.

### Plug into std: implement the traits callers expect

These impls let your types compose with `for`, `.collect()`, and generic std functions — being a
good ecosystem citizen costs a few lines and saves every caller a workaround.

```rust
// A collection you own: FromIterator enables .collect(), Extend enables .extend().
impl FromIterator<Item> for Bag { /* ... */ }
impl Extend<Item> for Bag {
    fn extend<I: IntoIterator<Item = Item>>(&mut self, it: I) { /* ... */ }
}
let bag: Bag = items.into_iter().collect();

// Take readers/writers generically, by value — works with File, TcpStream, Vec<u8>, Cursor, ...
fn write_report<W: Write>(mut w: W, r: &Report) -> io::Result<()> { writeln!(w, "{r}") }
fn parse_stream<R: Read>(mut r: R) -> io::Result<Data> { /* ... */ }

// Integer-/flag-like types: offer the alternative bases callers reach for with {:x}/{:o}/{:b}.
impl fmt::LowerHex for Mask { /* ... */ }   // plus UpperHex / Octal / Binary as relevant
```

- **`FromIterator` + `Extend`** on a collection you define (C-COLLECT) — `.collect()` / `.extend()`
  then work without callers writing a loop.
- **`R: Read` / `W: Write` by value** (C-RW-VALUE), not `&mut File` — the caller picks the
  source/sink, and `&mut R` itself impls the trait, so passing a borrow still works.
- **`Hex`/`Octal`/`Binary`** for numeric and bitflag types (C-NUM-FMT) so `{:x}`/`{:b}` format them.

### OOP design vocabulary in Rust (GoF & SOLID)

craft is organized by *mechanism*, not by GoF/SOLID name — so the patterns you know from OOP mostly
already live here under their Rust form. These tables are a bridge: they map the name you'd search
for to how Rust expresses it and the craft skill that owns it. The fuller catalog (and the patterns
craft deliberately skips) is in the
[Rust Design Patterns book](https://rust-unofficial.github.io/patterns/).

#### GoF patterns → Rust

| GoF pattern | Rust form | Owns it | What to avoid |
|---|---|---|---|
| Strategy | choose a dispatch mechanism (generics / `dyn` / enum / a `fn`/closure field) | `rust-review/traits.md` (dispatch) | a `StrategyFactory` interface hierarchy — pick a dispatch and move on |
| State | an enum + `match`, or typestate for compile-checked transitions | `rust-review/traits.md` (type-driven) | a `dyn State` that downcasts to recover its type |
| Command | an enum of actions (+ `match`), or a boxed `FnOnce` | `rust-review/traits.md` (dispatch) | a `Command` trait with one `execute()` impl per verb when an enum fits |
| Observer | channels (`mpsc`/broadcast) or a `Vec` of callbacks | `rust-review/concurrency.md` | a self-referential observer graph fighting the borrow checker |
| Visitor | `match` for a closed variant set; a visitor trait for an open one | [rust-review/traits.md](traits.md) (dispatch) | a visitor trait when a plain `match` over your own enum is enough |
| Builder | chainable `with_*` methods; typestate builder for required fields | here / `rust-review/traits.md` | a builder for a struct `Default` + struct-update already handles |
| Newtype | a tuple struct wrapping one field | `rust-review/traits.md` (type-driven) | `Deref` to fake inheritance (see [Anti-patterns](#anti-patterns-and-code-smells)) |
| RAII guard | a value whose `Drop` releases the resource | ownership & borrowing conventions | a manual `close()`/`release()` the caller must remember |
| Fold / accumulator | `Iterator::fold` / `try_fold` | here / `rust-review/performance.md` | a hand-rolled accumulator loop where an iterator reads clearer |
| Generics as type classes | generic bounds `T: Trait` | `rust-review/traits.md` | reaching for `dyn` when a generic bound expresses the constraint |
| Object-Based API / Wrapper (FFI) | an opaque handle + a safe wrapper over the raw pointer | `rust-review/unsafe.md` (ffi) | leaking raw pointers across the FFI boundary |

Intentionally out of scope (use the book): **Interpreter**, **Functional Optics** — niche enough
that craft doesn't carry them.

#### SOLID principles → Rust

| Principle | Rust form | Owns it | What to avoid |
|---|---|---|---|
| **S** — Single Responsibility | module/type cohesion; flagged as god-modules and giant functions in review | `rust-architecture-review`, `rust-review` | a `utils`/`manager` module that accretes unrelated responsibilities |
| **O** — Open/Closed | the **expression problem**: an enum is closed to new types but open to new operations; a trait is open to new types but closed to new operations — pick by the axis you expect to extend | `rust-review/traits.md` (dispatch; ties to Visitor) | forcing `dyn` extensibility on a set that is actually closed, or vice-versa |
| **L** — Liskov substitution | largely *dissolves* — Rust has no implementation inheritance; what remains is "honor the trait's documented contract/laws" (a total `Ord`, a `Hash` consistent with `Eq`) | `rust-review/traits.md` | an impl that breaks the trait's laws (e.g. a partial order claiming to be total `Ord`) |
| **I** — Interface Segregation | many small, focused traits (std splits `Read`/`Write`/`Seek`); object-safety pushes the same way | `rust-review/traits.md` | one fat trait forcing impls to stub methods they don't support |
| **D** — Dependency Inversion | ports as traits: the domain depends on a trait, adapters implement it, dependencies flow toward the domain | `rust-review/architecture.md` (ports) | the domain `use`-ing a concrete adapter (sqlx, axum) directly |

## Anti-patterns and code smells

The catalog of "this marks code as un-idiomatic," with the fix. `rust-review` cites these by
name; each links to the skill that owns the deeper explanation.

### `unwrap()` / `expect()` on a reachable path

```rust
let cfg = std::fs::read_to_string(path).unwrap();   // ✗ panics with no context
let cfg = std::fs::read_to_string(path)?;           // ✓ propagate
```

Fine in tests/prototypes; a bug in shipping code. → `rust-review/errors.md` (unwrap vs expect).

### `.clone()` to satisfy the borrow checker

```rust
let copy = data.clone(); use_it(&copy);             // ✗ allocates to dodge a borrow
use_it(&data);                                      // ✓ just borrow
```

→ ownership & borrowing conventions. Clone deliberately, not reflexively.

### `&Vec<T>` / `&String` parameters

```rust
fn sum(xs: &Vec<i32>) -> i32 { /* ... */ }          // ✗ over-specific
fn sum(xs: &[i32]) -> i32 { /* ... */ }             // ✓ accepts Vec, array, slice
fn greet(name: &String) { }                         // ✗
fn greet(name: &str) { }                            // ✓
```

clippy flags this (`ptr_arg`). → ownership & borrowing conventions.

### Stringly-typed data

```rust
fn set_status(s: &str) { /* "active"? "Active"? typo? */ }   // ✗ invalid states compile
enum Status { Active, Suspended, Closed }
fn set_status(s: Status) { }                                 // ✓ compiler-checked
```

→ `rust-review/traits.md` (make illegal states unrepresentable).

### Boolean parameters

```rust
file.open(true, false);                             // ✗ what do these mean at the call site?
file.open(Mode::ReadOnly, Create::No);              // ✓ self-documenting enums
```

A `bool` argument loses meaning at the call site; an enum names it.

### Index loops instead of iterators

```rust
for i in 0..v.len() { process(&v[i]); }             // ✗ bounds checks, off-by-one risk
for item in &v { process(item); }                   // ✓ clearer, often faster
```

→ `rust-review/performance.md` (iterators elide bounds checks), [Patterns](#idiomatic-constructs).

### Premature `Arc<Mutex<T>>`

```rust
let shared = Arc::new(Mutex::new(state));           // ✗ reflexive, single-threaded code
process(state);                                     // ✓ just pass `state` by value — no wrapper
```

Reach for `Arc<Mutex>` only when data truly crosses threads. → `rust-review/concurrency.md`.

### Overusing `dyn` where generics or an enum fit

```rust
fn run(handlers: Vec<Box<dyn Handler>>) { }         // ✗ alloc + vtable for a closed set
enum AnyHandler { A(A), B(B) }                       // ✓ enum dispatch — no alloc, static
```

Pick by open vs closed set. → `rust-review/traits.md` (dispatch).

### Returning `Result<_, String>`

```rust
fn parse() -> Result<T, String> { }                 // ✗ callers can't match; loses source
fn parse() -> Result<T, ParseError> { }             // ✓ typed (thiserror)
```

→ `rust-review/errors.md` (typed errors for libraries).

### Needless `collect` / `clone` in iterator chains

```rust
let v: Vec<_> = items.iter().collect();             // ✗ allocate just to iterate again
for x in v { }
for x in items.iter() { }                           // ✓ no intermediate Vec

ids.iter().cloned().filter(|x| *x > 0)              // ✗ cloning to compare
ids.iter().filter(|&&x| x > 0)                       // ✓ borrow
```

clippy's `needless_collect` / `redundant_clone` catch many of these — but both live in the
`nursery` group (allow-by-default), so the `all` + `pedantic` config this rubric recommends won't fire them. Opt
in with `nursery = "warn"` (expect some false positives).

### Giant functions / deep nesting

A function over ~50 lines or nested past ~4 levels is doing too much — extract helpers, use
early returns and `?` to flatten. Readability is a correctness feature.

### Wildcard `match` on a business enum

```rust
match status {
    Status::Paid => ship(),
    _ => {}                                          // ✗ a new variant slips through silently
}
match status {
    Status::Paid => ship(),
    Status::Pending | Status::Failed => {}           // ✓ adding a variant = compile error
}
```

Use `_` only for genuinely open sets; on your own domain enums, stay exhaustive.

### `Deref` to fake inheritance

```rust
struct Stack { items: Vec<i32>, name: String }
impl std::ops::Deref for Stack {                    // ✗ "Stack is-a Vec" — every Vec method leaks onto Stack
    type Target = Vec<i32>;
    fn deref(&self) -> &Vec<i32> { &self.items }
}

impl Stack {                                        // ✓ expose what you mean, explicitly
    fn items(&self) -> &[i32] { &self.items }
    fn push(&mut self, x: i32) { self.items.push(x); }
}
```

`Deref`/`DerefMut` are for **smart pointers** — types that *are* a pointer to their `Target`
(`Box`, `Rc`, `Arc`). Using them for field access or inheritance makes every `Target` method
silently appear on your type, breaks when you later add an inherent method of the same name, and
confuses readers about what your type *is*. Smart pointers also shouldn't add inherent methods
(call them via the `Target`). → API guideline C-DEREF / C-SMART-PTR; smart-pointer mechanics →
ownership & borrowing conventions.

### Out-parameters instead of return values

```rust
fn parse(input: &str, out: &mut Vec<Token>) -> bool { }        // ✗ &mut out-param + bool status
fn parse(input: &str) -> Result<Vec<Token>, ParseError> { }    // ✓ return the value
fn min_max(xs: &[i32]) -> (i32, i32) { }                        // ✓ multiple results → tuple/struct
```

Rust returns values cheaply (moves, no hidden copy). Reserve `&mut` parameters for genuine
in-place mutation of something the caller already owns — not for handing results back. → C-NO-OUT.

### Surprising operator overloads

```rust
impl std::ops::Add for Matrix {                     // ✗ `+` that actually multiplies
    type Output = Matrix;
    fn add(self, rhs: Matrix) -> Matrix { self.multiply(rhs) }
}
let total = a + b;                                  // reader expects addition, gets a product
```

Overload an operator only when the result is what the symbol means (`+` adds, `*` scales). If the
operation isn't obviously the operator's meaning, give it a named method. For domain types where a
bare `+` could silently lose precision or mix currencies, prefer explicit checked methods.
→ C-OVERLOAD.

### Crate-level `#![deny(warnings)]`

```rust
#![deny(warnings)]   // ✗ in lib.rs/main.rs — a future rustc/clippy lint turns into a hard build break
```
```bash
# ✓ deny warnings where the toolchain is fixed — in CI, not baked into the source
RUSTFLAGS="-D warnings" cargo build
cargo clippy --all-targets -- -D warnings
```

Baking `#![deny(warnings)]` into a crate pins it to a toolchain: the next compiler or clippy
release can add a lint that becomes a hard error for you *and* everyone downstream, with no code
change on their part. Keep the crate lenient and enforce `-D warnings` in CI, where the toolchain
is pinned. → Rust Design Patterns (anti-pattern: `#[deny(warnings)]`).
