# Unsafe Rust

`unsafe` doesn't turn Rust off — it unlocks five extra abilities and **moves the proof of
soundness from the compiler to you**. The whole craft is: do the minimum unsafe, wrap it in a
safe API, and prove every invariant in writing. Mechanics in the sections below.

## When to Use

- Writing or reviewing `unsafe` blocks / `unsafe fn` / `unsafe impl`
- FFI — calling C, or exposing Rust to C ([FFI](#ffi--crossing-the-c-boundary))
- Building something the borrow checker can't express (intrusive lists, custom containers)
- A hot-path optimization that profiling proved needs it (→ `rust-review/performance.md` decides *whether*)

## What `unsafe` does and doesn't do

It does **not** disable the borrow checker, type checking, or lifetimes inside the block. It
unlocks exactly **five superpowers** — and nothing else:

1. Dereference a raw pointer (`*const T` / `*mut T`)
2. Call an `unsafe fn` / unsafe method
3. Access or modify a mutable `static`
4. Implement an `unsafe trait` (`Send`, `Sync`, …)
5. Access the fields of a `union`

Everything else still obeys the normal rules. The danger is only ever one of these five — when
reviewing, find which one and check its invariant.

## The SAFETY discipline (non-negotiable)

- Every `unsafe { … }` block carries a `// SAFETY:` comment stating **why** the invariants hold
  here.
- Every `unsafe fn` documents a `# Safety` section listing the preconditions the **caller** must
  uphold (these are the obligations the function can't check).
- Every `unsafe impl Send/Sync` explains why it's actually thread-safe.

```rust
/// # Safety
/// `ptr` must be non-null, aligned, and valid for `len` reads of `T`,
/// and the memory must not be mutated for the duration of `'a`.
unsafe fn view<'a, T>(ptr: *const T, len: usize) -> &'a [T] {
    // SAFETY: guaranteed by this fn's contract, which the caller upholds.
    unsafe { std::slice::from_raw_parts(ptr, len) }
}
```

clippy's `undocumented_unsafe_blocks` lint enforces the block comments — turn it on.

## Undefined behavior — the cardinal sins

UB is not "a crash" — it lets the optimizer assume the impossible and miscompile the **whole**
program, often far from the unsafe site. Never cause any of:

- a **data race** (unsynchronized concurrent access with a writer)
- dereferencing a **null, dangling, or misaligned** pointer
- violating **aliasing**: two `&mut` to the same place, or `&mut` aliasing a `&`
- producing an **invalid value**: a `bool` that isn't 0/1, an out-of-range enum discriminant, an
  uninitialized integer read, an invalid `char`
- breaking **pointer provenance** / using a pointer outside its allocation
- calling across FFI with the wrong signature/ABI, or letting a foreign exception (a C++ `throw`)
  unwind into Rust through a function declared plain `extern "C"`

If you can't prove none of these happen, the code is unsound even if it "works today".

A Rust panic that reaches the edge of an `extern "C"` function Rust defines is **not** on this list
any more: since Rust 1.81 the process aborts at that edge (it is UB only on an older toolchain —
check the MSRV and `rust-toolchain`). It is still a defect, but its harm is an outage — the C
program or the host that called in dies — not unsoundness, and a review rates it so. `extern
"C-unwind"` is the ABI that lets the unwind cross instead: a Rust panic unwinds out into the
foreign frames and a foreign exception unwinds into Rust, both defined, so choose it only when the
other side is built to be unwound through (C++ with exceptions, not plain C). Under
`panic = "abort"` a panic still aborts before crossing. Details in [FFI](#ffi--crossing-the-c-boundary).

## The golden rule: encapsulate

Keep `unsafe` tiny and wrap it in a safe, checked API so callers can't misuse it. `Vec`,
`RefCell`, and `Mutex` are exactly this — a sound safe surface over an unsafe core (built on
`UnsafeCell`; see [Raw pointers and invariants](#raw-pointers-invariants-and-safe-abstractions)). Unsafe that leaks its
obligations to ordinary callers is a bug.

## Verify with Miri

The compiler can't catch UB; **Miri** can (at runtime, under interpretation):

```bash
cargo +nightly miri test          # detects UB: OOB, use-after-free, alignment, data races, leaks
```

Run unsafe code under Miri in CI. It's the single highest-value tool for unsafe Rust. Pair it
with **fuzzing** to *reach* the UB: fuzz the unsafe/FFI surface, run the corpus under Miri so the
adversarial inputs are checked for undefined behavior (`cargo-fuzz` + `arbitrary`) → `rust-review/testing.md`.

## Boundaries

- The *safe* ownership model (when you **don't** need unsafe) → ownership & borrowing conventions. Most "the
  borrow checker won't let me" cases have a safe answer there first.
- *Whether* a perf optimization justifies unsafe (`get_unchecked`, arch-specific SIMD intrinsics)
  → `rust-review/performance.md` (which prefers safe autovectorization / portable SIMD first); *how* to
  write the unsafe version soundly → here ([Raw pointers and invariants](#raw-pointers-invariants-and-safe-abstractions)).
- Reviewing unsafe in a diff (require `// SAFETY:`) → `rust-review`.

## Raw pointers, invariants, and safe abstractions

### Raw pointers

`*const T` and `*mut T` carry no guarantees — they may be null, dangling, unaligned, or alias
freely. **Creating** one is safe; **dereferencing** is the unsafe act.

```rust
let x = 42;
let p: *const i32 = &x;       // safe to make
let v = unsafe { *p };        // SAFETY: p came from a live &x, so it's valid & aligned
```

Get them from references (`&x as *const _`), from `Box::into_raw`, or `ptr::null()`. Don't
fabricate addresses or keep a pointer past its referent's life.

### The safe-abstraction pattern (the core idiom)

Confine unsafe to a small core and expose a checked safe API. The checks turn caller mistakes
into safe errors instead of UB.

```rust
pub struct RingBuffer<T> { buf: Box<[MaybeUninit<T>]>, head: usize, len: usize }

impl<T> RingBuffer<T> {
    pub fn get(&self, i: usize) -> Option<&T> {
        if i >= self.len { return None; }                 // safe check at the boundary
        let idx = (self.head + i) % self.buf.len();
        // SAFETY: i < len, so slot `idx` was initialized by a prior push.
        Some(unsafe { self.buf[idx].assume_init_ref() })
    }
}
```

Callers of `get` can't trigger UB — the unsafe is sealed behind the bounds check. This is how
the standard library's containers are built.

### `get_unchecked` — the perf escape hatch

`slice::get_unchecked` skips the bounds check. It's `unsafe` and a **last resort** — only after
`rust-review/performance.md` profiling proves the check dominates a hot loop:

```rust
let mut sum = 0;
// SAFETY: loop runs 0..v.len(), so i is always in bounds.
// `*` derefs by value, so this assumes the element type is `Copy`.
for i in 0..v.len() { sum += unsafe { *v.get_unchecked(i) }; }
```

A correct iterator usually matches its speed without any unsafe — try that first.

### Uninitialized memory: `MaybeUninit`

Reading uninitialized memory is instant UB. Never `mem::uninitialized` (removed for this
reason); use `MaybeUninit` and only `assume_init` once you've actually written the value.

```rust
let mut slot = MaybeUninit::<Config>::uninit();
slot.write(Config::load());
let cfg = unsafe { slot.assume_init() };  // SAFETY: written on the line above
```

### `transmute` — almost always avoidable

`mem::transmute` reinterprets bits between same-size types and is the easiest way to cause UB
(invalid values, layout assumptions, lifetime laundering). Prefer the targeted alternative:

| Want | Use instead of transmute |
|---|---|
| integer ↔ bytes | `to_ne_bytes` / `from_ne_bytes` |
| pointer cast | `ptr as *const U`, `.cast()` |
| `&T` ↔ `&U` plain-old-data | `bytemuck` crate (checked) |
| enum from integer | a `match` / `TryFrom` |

If you truly must `transmute`, document that both types have identical size **and** the bit
pattern is valid for the target.

### `UnsafeCell` — the root of interior mutability

`UnsafeCell<T>` is the *only* sound way to get `&mut T` from a `&T`; it's the primitive under
`Cell`, `RefCell`, `Mutex`, and atomics. You rarely use it directly, but knowing it exists
explains *why* those safe types are sound — they wrap `UnsafeCell` and add the discipline
(runtime borrow flags, locks) that upholds the aliasing rule.

### `static mut` — avoid

A mutable `static` is a global with no synchronization; almost any access risks a data race and
recent editions lint hard against it. Reach for an atomic, a `Mutex`, or `OnceLock` instead —
all safe (→ `rust-review/concurrency.md`).

## FFI — crossing the C boundary

FFI is the most common reason to write unsafe. The compiler can't see across the boundary, so
the contract (signatures, layout, ownership, lifetimes) is entirely your responsibility.

### Calling C

```rust
// link against a C library exporting: int add(int, int);
unsafe extern "C" {
    fn add(a: i32, b: i32) -> i32;
}

let n = unsafe { add(2, 3) };   // SAFETY: signature matches the C declaration exactly
```

The signature must match the C side *exactly* — a wrong type or ABI is UB. Generate bindings
from the C headers with **`bindgen`** instead of hand-writing them when the surface is non-trivial.

### Layout: `#[repr(C)]`

Rust's default layout is unspecified and reorders fields. Any type crossing the boundary must
have a stable, C-compatible layout:

```rust
use std::ffi::c_void;

#[repr(C)]
struct Point { x: f64, y: f64 }      // C-compatible field order & padding

#[repr(transparent)]
struct Handle(*mut c_void);          // same ABI as the single field — for newtype wrappers
```

Use `#[repr(C)]` for structs/unions shared with C, and `#[repr(C)]` (or a primitive repr like
`#[repr(i32)]` to pin the width) for enums sent across, and assign explicit discriminant values
to match the C side.

### Exposing Rust to C

```rust
#[unsafe(no_mangle)]
pub extern "C" fn rust_add(a: i32, b: i32) -> i32 { a + b }
```

Generate the matching C header with **`cbindgen`**.

### Strings

C strings are null-terminated `char*`; Rust strings are length-prefixed and not null-terminated.
Convert explicitly and mind ownership:

```rust
use std::ffi::{CStr, CString};

// Rust -> C: keep the CString alive while C uses the pointer
let c = CString::new("hello").unwrap();
unsafe { c_takes_str(c.as_ptr()) };          // c must outlive this call

// C -> Rust: borrow a C pointer (must be valid, null-terminated)
let s = unsafe { CStr::from_ptr(ptr) }.to_str().unwrap();
```

### Ownership across the boundary

Raw pointers carry no ownership or lifetime — you must define and document who allocates and who
frees. The pattern for handing a Rust value to C and back:

```rust
// Rust allocates, C holds an opaque pointer, Rust frees later.
let boxed = Box::new(state);
let raw = Box::into_raw(boxed);              // leak to C; C now owns it
// ... later, when C returns it:
let state = unsafe { Box::from_raw(raw) };   // SAFETY: raw came from Box::into_raw, freed once
```

Free with the *same allocator* that allocated: memory from C is freed by C, memory from Rust by
Rust. Double-free and use-after-free across the boundary are classic FFI UB.

### Null and validity

Every incoming pointer is suspect — check for null and uphold the documented validity before
dereferencing:

```rust
if ptr.is_null() { return ERR_NULL; }
let r = unsafe { &*ptr };    // SAFETY: non-null checked; caller guarantees it's valid & aligned
```

### Send/Sync and panics

- Raw pointers are **not** `Send`/`Sync`. A wrapper that crosses threads needs an
  `unsafe impl Send`/`Sync` with a `// SAFETY:` justifying real thread-safety — don't assert it
  blindly.
- **A panic must not reach the edge of an `extern "C"` function you export.** Since Rust 1.81
  the process aborts there (on an older toolchain it is UB), so whatever called in — a C
  program, a host that loaded your library — dies with it: an outage, not unsoundness. Wrap
  fallible Rust exposed to C in `std::panic::catch_unwind` and convert to an error code.
- **`extern "C-unwind"` lets the unwind cross on purpose**: a Rust panic unwinds into the foreign
  frames, and a foreign exception into Rust, as defined behaviour. Use it only when the other side
  is built to be unwound through (C++ with exceptions, another Rust crate), never for plain C; with
  `panic = "abort"` the panic still aborts before crossing.
- **The other direction is still UB**: a foreign exception (a C++ `throw`) unwinding into Rust
  through an import declared plain `extern "C"`. Declare an import that can throw
  `extern "C-unwind"`, or catch the exception on the C++ side.
