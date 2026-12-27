# Rust Traits & Generics

Traits define shared behavior; how you *dispatch* to it (static, dynamic, or enum) is the
decision that shapes performance and extensibility. Type-driven design then uses traits and
generics to make illegal states unrepresentable. Deep dives in the sections below.

## When to Use

- Designing an abstraction over multiple types
- Choosing generics vs `dyn Trait` vs enum dispatch
- Fixing trait-bound / "method not found" / object-safety errors
- Encoding invariants in types (newtype, typestate, sealed traits)

## Quick model

```rust
trait Area { fn area(&self) -> f64; }       // shared behavior

fn total<T: Area>(items: &[T]) -> f64 {     // generic: monomorphized per T
    items.iter().map(Area::area).sum()
}

fn describe(s: &impl Area) -> String {      // impl Trait in arg = generic sugar
    format!("area {}", s.area())
}

fn make() -> impl Area { Circle { r: 1.0 } }// impl Trait in return = one opaque concrete type
```

Bounds go inline (`<T: Area + Clone>`) or in a `where` clause when they get long. Prefer
**associated types** when a trait has one natural output type per impl (`Iterator::Item`);
use **generic parameters** when a type can implement the trait many ways (`From<T>`).

## The dispatch decision

The central choice when you have several types behind one trait:

| Approach | Set of types | Layout | Cost | Pick when |
|---|---|---|---|---|
| Generics / `impl Trait` | one per call site (homogeneous) | monomorphized, inlinable | code bloat, no runtime cost | the type is known at compile time |
| `dyn Trait` (`Box<dyn>`, `&dyn`) | open, heterogeneous | vtable indirection, usually boxed | alloc + no inlining | **open** extensibility, plugins, `Vec` of mixed types |
| **enum dispatch** | **closed**, heterogeneous | enum on stack, `match` | a little boilerplate | a **known, fixed** set; hot path; `Vec` without `Box` |

Full treatment with code in [Dispatch](#dispatch-static-dynamic-and-enum) — including enum dispatch (and the
`enum_dispatch` crate) as the static, allocation-free middle ground between generics and `dyn`.

## Coherence (the orphan rule)

You may `impl Trait for Type` only if you own the trait **or** the type. To implement a foreign
trait on a foreign type, wrap it in a **newtype** (see [Type-driven design](#type-driven-design)). This
is why E0119 / "only traits defined in the current crate" appears.

## Error → fix

| Error | Meaning | Fix |
|---|---|---|
| **E0277** | trait bound `T: Trait` not satisfied | add the bound, or `impl Trait for T` |
| **E0599** | method not found | bring the trait into scope (`use`), or a bound is missing |
| **E0308** | mismatched types | two `impl Trait` returns aren't the *same* type; box them or use an enum |
| **E0038** | trait is not object-safe (not dyn-compatible) | can't make `dyn` — use generics or **enum dispatch** ([Dispatch](#dispatch-static-dynamic-and-enum)) |
| **E0119** | conflicting/orphan impl | you don't own trait or type — use a newtype |

## Boundaries

- Lifetimes in bounds and references are ownership mechanics; this rubric is the trait
  and generic system.
- The catalog of "idiomatic vs not" trait usage → `rust-review/idioms.md`.
- Using traits as **ports** to invert dependencies across an application → `rust-review/architecture.md`.

## Dispatch: static, dynamic, and enum

Three ways to be polymorphic over a trait. They differ in *when* the method is resolved and
*what it costs*.

### 1. Static — generics / `impl Trait`

The compiler generates a specialized copy per concrete type (**monomorphization**). Calls are
direct and inlinable — zero runtime overhead.

```rust
fn draw_all<T: Shape>(shapes: &[T]) {       // one copy of draw_all per T
    for s in shapes { s.draw(); }           // direct call, inlinable
}
```

- ✅ fastest; no allocation; no indirection
- ❌ one concrete type per instantiation — a `Vec<T>` is **homogeneous**
- ❌ code bloat (a copy per type); slower compiles

Use when the type is known at the call site and you want maximum speed.

### 2. Dynamic — `dyn Trait`

One copy of the code; the concrete method is found at runtime through a **vtable**. Lets you mix
types and stay open to new ones.

```rust
let shapes: Vec<Box<dyn Shape>> = vec![     // heterogeneous, open set
    Box::new(Circle { r: 1.0 }),
    Box::new(Square { s: 2.0 }),
];
for s in &shapes { s.draw(); }              // virtual call via vtable
```

- ✅ heterogeneous collections; **open** — new impls need no change to existing code
- ✅ smaller binary, faster compiles
- ❌ pointer indirection, no inlining; usually a heap allocation (`Box`)
- ❌ **object-safety** constraints (below); loses the concrete type

Use for plugin-style extensibility or genuinely open type sets.

#### Object safety (dyn-compatibility)

A trait can be `dyn` only if methods are callable through a pointer: **no generic methods**, no
`Self` by value in return position, no associated consts, etc. A method bounded by
`where Self: Sized` is exempt — it's simply unavailable on the trait object, but the trait stays
dyn-compatible (this is how std's `Iterator` adapters like `map`/`filter` coexist with
`dyn Iterator`). Some features make a trait **not** dyn-compatible outright: a `Clone` supertrait
(`Clone: Sized`), and return-position `impl Trait` in traits or `async fn` in traits (RPITIT —
both desugar to an associated type that can't be named through a vtable). When you hit E0038, the
trait isn't object-safe — gate the offending methods with `where Self: Sized`, or switch to
generics or enum dispatch.

### 3. Enum dispatch — the static, closed middle ground

When the set of implementors is **known and fixed**, wrap them in an enum and implement the
trait by matching. You get static dispatch and stack allocation *with* heterogeneous storage.

```rust
enum Shape { Circle(Circle), Square(Square) }   // the closed set

impl Shape {
    fn draw(&self) {
        match self {                            // dispatch by match — static, inlinable
            Shape::Circle(c) => c.draw(),
            Shape::Square(s) => s.draw(),
        }
    }
}

let shapes = vec![Shape::Circle(Circle { r: 1.0 }), Shape::Square(Square { s: 2.0 })];
for s in &shapes { s.draw(); }              // no Box, no vtable
```

- ✅ no allocation — `Vec<Shape>` lives on the stack/inline; no vtable; inlinable
- ✅ heterogeneous; the concrete type is recoverable via `match`
- ✅ `#[derive(Clone, PartialEq, …)]` just works on the enum
- ✅ adding/removing a variant is a **compile error** at every `match` — exhaustiveness keeps
  you honest (this is a feature for a closed domain)
- ❌ boilerplate: a `match` arm per method per variant
- ❌ closed: external code can't add a variant (that's exactly when you'd want `dyn` instead)

#### Kill the boilerplate — `enum_dispatch`

The [`enum_dispatch`](https://crates.io/crates/enum_dispatch) crate generates the enum and the
delegating `match` arms from the trait:

```toml
[dependencies]
enum_dispatch = "0.3"
```

```rust
use enum_dispatch::enum_dispatch;

#[enum_dispatch]
trait Shape { fn draw(&self); }

#[enum_dispatch(Shape)]          // generates the enum's Shape impl, matching each variant
enum AnyShape { Circle, Square } // variants named by their type

impl Shape for Circle { fn draw(&self) { /* ... */ } }
impl Shape for Square { fn draw(&self) { /* ... */ } }
```

It compiles to the same `match` you'd hand-write — static dispatch, no `Box` — and benchmarks
typically beat `dyn` on hot paths.

### Choosing

```
Is the set of types open (others add their own)?
  yes → dyn Trait
  no  → Is the type fixed at each call site (homogeneous)?
          yes → generics / impl Trait        (fastest, simplest)
          no  → enum dispatch                 (heterogeneous, no alloc, closed)
```

Rules of thumb: **generics** by default; **enum dispatch** when you need a mixed collection of a
known set and care about speed/allocation; **`dyn`** when the set must stay open or object
safety/compile-time/binary-size pushes you there.

### Operations over a variant set — the Visitor question

When you have a set of variants and want to run operations over them, the dispatch choice above
decides how — this is the classic Visitor pattern, and Rust answers it by whether the set is
**closed** or **open**:

- **Closed set → `match` on an enum.** Add a new operation freely (just write another function that
  matches). Adding a variant is a compile error at every `match` — a breaking change you *want* the
  compiler to surface. This is enum dispatch (above); no visitor trait needed.

```rust
enum Expr { Lit(i64), Add(Box<Expr>, Box<Expr>) }

fn eval(e: &Expr) -> i64 {                  // a new operation is just a new fn — no trait, no double dispatch
    match e {
        Expr::Lit(n) => *n,
        Expr::Add(a, b) => eval(a) + eval(b),
    }
}
```

- **Open set → a visitor trait (double dispatch).** When external code must add new node types
  without touching yours, expose a `Visitor` trait and have each node call back into it: new node
  types implement `accept`, new operations are new `Visitor` impls.

```rust
trait Visitor { fn visit_lit(&mut self, n: i64); fn visit_add(&mut self, a: &dyn Node, b: &dyn Node); }
trait Node    { fn accept(&self, v: &mut dyn Visitor); }
```

Reach for the trait only when the set is genuinely open — for your own closed AST a plain `match`
is simpler and exhaustiveness-checked. For walking large or generated ASTs, a derive macro can
generate the `accept`/visit plumbing.

## Type-driven design

Use the type system to make illegal states unrepresentable — push errors from runtime to
compile time.

### Newtype

Wrap a type in a single-field struct to give it meaning, enforce invariants, or implement a
foreign trait (the orphan-rule workaround).

```rust
// Meaning + no mixing up arguments of the same primitive
struct UserId(u64);
struct OrderId(u64);
fn fulfill(order: OrderId, user: UserId) { /* can't swap them — different types */ }

// Enforced invariant: a value that can only exist if valid
pub struct Email(String);
impl Email {
    pub fn parse(s: String) -> Result<Self, EmailError> {
        if s.contains('@') { Ok(Email(s)) } else { Err(EmailError) }
    }
}
// Once you hold an `Email`, it's valid by construction — no re-checking downstream.

// Wrap the foreign type in a local newtype so you CAN impl a foreign trait (orphan-rule workaround)
struct Wrapper(Vec<u8>);
impl std::fmt::Display for Wrapper { /* ... */ }
```

"Parse, don't validate": turn unstructured input into a type that *can't* be invalid, at the
boundary, once.

### Typestate — encode the state machine in types

Make invalid transitions un-compilable by carrying the state as a type parameter. A method
consumes one state and returns the next; calling a wrong-state method doesn't compile.

```rust
use std::marker::PhantomData;

struct Open;
struct Closed;

struct Door<State> { _state: PhantomData<State> }

impl Door<Closed> {
    fn new() -> Self { Door { _state: PhantomData } }
    fn open(self) -> Door<Open> { Door { _state: PhantomData } }
}
impl Door<Open> {
    fn close(self) -> Door<Closed> { Door { _state: PhantomData } }
}

let door = Door::<Closed>::new().open();
// door.open();  // ❌ won't compile: no `open` on Door<Open>
```

The classic real use is a builder that only exposes `build()` once required fields are set.

### `PhantomData`

A zero-sized marker that tells the compiler a type "uses" a parameter it doesn't store —
needed for typestate markers, for variance, and for FFI/ownership over a `T` you only hold by
raw pointer.

```rust
struct Id<T> { value: u64, _ty: PhantomData<T> }   // Id<User> vs Id<Order>, same runtime layout
```

It occupies no space; it exists only to make the type parameter real to the type checker.

### Sealed traits — allow impls only inside your crate

Let users *call* a trait but not *implement* it (so you can add methods later without breaking
them): bound it on a private trait they can't name.

```rust
mod sealed { pub trait Sealed {} }

pub trait Connector: sealed::Sealed {   // public API
    fn connect(&self);
}

pub struct Tcp;
impl sealed::Sealed for Tcp {}          // only your crate can do this
impl Connector for Tcp { fn connect(&self) {} }
```

### Make illegal states unrepresentable

Prefer types whose every value is valid over types you must remember to check.

```rust
// Bad — two bools allow the impossible (loading && done)
struct Task { loading: bool, done: bool, error: Option<String> }

// Good — the enum permits only the real states
enum Task {
    Idle,
    Loading,
    Done(Output),
    Failed(String),
}
```

Reach for `enum` over flag combinations, `NonZeroU32`/`NonZero` over "0 means none", and a
newtype over "a `String` that's been validated somewhere". The compiler then rejects the states
you'd otherwise have to test for.

### Flag sets: `bitflags`, not enums or bare integers

For a *set* of independent on/off flags, an `enum` can't represent combinations and a bare `u32`
carries no meaning. Use the `bitflags` crate (`bitflags = "2"`) — a typed set with `|`/`&`,
`contains`, and derived `Debug`:

```rust
use bitflags::bitflags;

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Permissions: u32 {
        const READ  = 0b001;
        const WRITE = 0b010;
        const EXEC  = 0b100;
    }
}

let p = Permissions::READ | Permissions::WRITE;
if p.contains(Permissions::WRITE) { /* ... */ }
```

Use an `enum` only when the cases are mutually exclusive (exactly one at a time). → C-BITFLAG.

### Don't bound the type definition — bound the impl

```rust
struct Cache<T: Hash + Eq> { map: HashMap<T, u32> }   // ✗ bound leaks into every mention of Cache<T>
struct Cache<T> { map: HashMap<T, u32> }              // ✓ bare data definition
impl<T: Hash + Eq> Cache<T> { /* require the bound only where you use it */ }
```

A bound on a struct/enum *definition* buys nothing — you still repeat it on every `impl` — but it
*does* force the bound onto every signature that names the type, and loosening it later is a
breaking change. Keep the data definition bare; put bounds on the `impl`s and `where` clauses.
(Exception: a bound the layout genuinely needs, e.g. `T: ?Sized`.) → C-STRUCT-BOUNDS.

### Keep fields private; expose via methods

A `pub` field is a permanent commitment: you can't add an invariant, change the representation, or
`#[non_exhaustive]` it later without a breaking change. Default struct fields to private and expose
constructors/accessors; a newtype's inner field is private precisely so its invariant holds
(→ Newtype above). The semver mechanics → `rust-review/ecosystem.md` (libraries). → C-STRUCT-PRIVATE /
C-NEWTYPE-HIDE.
