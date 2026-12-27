# Rust Concurrency

Two questions decide everything: **what kind of work** (CPU vs I/O) and **what's the sharing
model** (messages vs shared memory). Get those right and the `Send`/`Sync` errors resolve
themselves. Mechanics in the sections below.

## When to Use

- Parallelizing work across threads, or running many I/O tasks concurrently
- Sharing state across threads (`Arc`, `Mutex`, `RwLock`, channels)
- Deciding between OS threads and async
- Fixing "cannot be sent between threads" / "future is not `Send`" / deadlocks

## Decision 1 — threads or async?

| Workload | Use | Why |
|---|---|---|
| CPU-bound (compute, parsing, hashing) | OS threads — `std::thread`, or `rayon` for data parallelism | real parallelism across cores; async gives you nothing here |
| I/O-bound (network, many sockets, DB) | async — `tokio` | thousands of cheap tasks, no thread-per-connection |
| Mixed | async runtime + `spawn_blocking` for the CPU/blocking parts | keep the executor unblocked |

Don't reach for async by default. If you have a handful of CPU tasks, threads are simpler and
faster. Async earns its complexity at high I/O concurrency. Details: [Threads](#threads-spawn-share-synchronize),
[Async](#async-tokio-tasks-send-futures-and-the-await-traps).

## Decision 2 — how do threads share?

| Sharing | Use |
|---|---|
| Nothing — hand off ownership | channels (message passing) — the default, fewest footguns |
| Read-only shared data | `Arc<T>` |
| Shared mutable data | `Arc<Mutex<T>>` (or `Arc<RwLock<T>>` for read-heavy) |
| Simple counters/flags | atomics (`AtomicUsize`, `AtomicBool`) |

Prefer message passing. "Share memory by communicating" — channels turn data races into
ownership transfers the compiler already checks.

Higher-level compositions — structured concurrency (`JoinSet`), cooperative cancellation
(`CancellationToken`), the **actor pattern** (own state in one task), graceful shutdown of a task
tree, and choosing `watch`/`broadcast`/`DashMap` — are in [Patterns](#concurrency-patterns-structured-tasks-cancellation-actors-shutdown).

## `Send` and `Sync`

Two auto-traits the compiler derives; they're the whole basis of thread safety.

- **`Send`** — a value can be **moved** to another thread. Almost everything is; `Rc` and raw
  pointers are not.
- **`Sync`** — `&T` can be **shared** across threads (equivalently: `T: Sync` ⇔ `&T: Send`).
  `Mutex`/`RwLock` are `Sync`; `RefCell`/`Cell` are **not**.

The single-thread vs multi-thread pointer pairs:

| Single thread | Across threads (here) |
|---|---|
| `Rc<T>` (not `Send`/`Sync`) | `Arc<T>` (atomic count) |
| `RefCell<T>` (not `Sync`) | `Mutex<T>` / `RwLock<T>` |

## Error → fix

| Error | Cause | Fix |
|---|---|---|
| **E0277** `Rc` cannot be sent between threads | `Rc`/`RefCell` shared across threads | `Rc`→`Arc`, `RefCell`→`Mutex`; or pass via a channel |
| **E0277** future is not `Send` | a non-`Send` value (e.g. `Rc`, `MutexGuard`) is **held across an `.await`** | drop it before the await, or don't use a non-`Send` type (see [Async](#async-tokio-tasks-send-futures-and-the-await-traps)) |
| closure may outlive borrowed value (spawn) | thread closure borrows a local | `move` the data in, or use `std::thread::scope` (see [Threads](#threads-spawn-share-synchronize)) |
| deadlock (no error — it hangs) | locks acquired in inconsistent order, or a lock held across `.await` | consistent lock order; never hold a lock across `.await` |

## Defects vs failures here

A poisoned `Mutex` (`lock()` returns `Err` because a holder panicked) is a **defect**, not a
domain failure — see the failures-vs-defects model in `rust-review/errors.md`. Don't model `PoisonError`
as a recoverable case; `unwrap()`/`expect()` the lock or propagate it as opaque.

## Boundary

- Single-threaded sharing/mutation (`Rc`, `RefCell`, `Cell`) → ownership & borrowing conventions.
- Timeouts and retry around concurrent I/O → `rust-review/errors.md` (recovery).

## Threads: spawn, share, synchronize

For CPU-bound work and real parallelism across cores.

### Spawning

```rust
use std::thread;

let handle = thread::spawn(move || {        // `move` takes ownership of captures
    expensive_compute()
});
let result = handle.join().unwrap();        // join returns the closure's value
```

A spawned closure must be `Send + 'static`: it may outlive the spawning function, so it can't
borrow locals. Either `move` owned data in, or use scoped threads.

### Scoped threads — borrow locals safely

`std::thread::scope` guarantees all threads finish before it returns, so they *can* borrow
stack data without `'static`:

```rust
let data = vec![1, 2, 3];
std::thread::scope(|s| {
    s.spawn(|| println!("{:?}", &data));    // borrows data — no move, no Arc needed
    s.spawn(|| println!("len {}", data.len()));
}); // all scoped threads joined here
```

This removes most needs for `Arc` when the work is bounded to a scope.

### Data parallelism — `rayon`

For "do this to every element in parallel," `rayon` is the easy win — change `iter` to
`par_iter`:

```rust
use rayon::prelude::*;
let total: u64 = items.par_iter().map(|x| heavy(x)).sum();
```

```toml
[dependencies]
rayon = "1"
```

Reach for `rayon` before hand-rolling a thread pool for CPU-bound collection work.

### Shared mutable state — `Arc<Mutex<T>>`

When threads must share *and* mutate, wrap the data:

```rust
use std::sync::{Arc, Mutex};
use std::thread;

let counter = Arc::new(Mutex::new(0));
let mut handles = vec![];
for _ in 0..4 {
    let c = Arc::clone(&counter);
    handles.push(thread::spawn(move || {
        let mut n = c.lock().unwrap();      // guard; lock released when `n` drops
        *n += 1;
    }));
}
for h in handles { h.join().unwrap(); }
assert_eq!(*counter.lock().unwrap(), 4);
```

`RwLock<T>` instead of `Mutex<T>` when reads vastly outnumber writes (many concurrent readers,
exclusive writer). Keep critical sections short — hold the guard only as long as needed.

#### Poisoning

If a thread panics while holding the lock, the `Mutex` is *poisoned* and later `lock()` calls
return `Err(PoisonError)`. That's a **defect** (a holder already crashed), not a domain case —
`unwrap()` it or propagate opaquely (see `rust-review/errors.md`). `.lock().unwrap()` is the norm.

#### `parking_lot` — faster, non-poisoning alternative

`parking_lot::Mutex` / `RwLock` are smaller and faster under low contention, and **don't poison** —
`lock()` returns the guard directly, no `unwrap()`:

```rust
// parking_lot = "0.12"
let counter = Arc::new(parking_lot::Mutex::new(0));
*counter.lock() += 1;          // no unwrap, no PoisonError
```

The trade-offs: a third-party dep, and you lose poisoning as a "holder crashed" signal. `std`'s
locks have closed much of the historical gap — swap only if a profiler shows lock overhead (or the
no-poison ergonomics are worth it to you), and benchmark it (→ `rust-review/performance.md`).

### Atomics — lock-free for simple values

For a counter or flag, skip the mutex:

```rust
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

let hits = Arc::new(AtomicUsize::new(0));
hits.fetch_add(1, Ordering::Relaxed);       // Relaxed is fine for a plain counter
let n = hits.load(Ordering::Relaxed);
```

Use `Relaxed` for independent counters; reach for `Acquire`/`Release` only when an atomic guards
*other* memory (publishing a value). When in doubt and it's not a hot path, a `Mutex` is easier
to reason about than picking orderings.

### Channels — share by communicating

```rust
use std::sync::mpsc;
use std::thread;

let (tx, rx) = mpsc::channel();              // unbounded; sync_channel(n) for bounded
for id in 0..3 {
    let tx = tx.clone();                     // multiple producers
    thread::spawn(move || tx.send(id * 10).unwrap());
}
drop(tx);                                    // drop the original so rx ends
for msg in rx { println!("got {msg}"); }    // iterates until all senders drop
```

Prefer `sync_channel(n)` (bounded) for back-pressure — an unbounded channel under a fast
producer is an unbounded memory leak.

### Avoiding deadlock

A deadlock isn't a compile error — the program just hangs. Rules:

- **Acquire multiple locks in a consistent global order** everywhere.
- Hold one lock at a time when you can; never call back into code that locks the same mutex.
- Keep critical sections tiny; don't do I/O or call unknown code while holding a lock.
- `try_lock()` to fail fast instead of blocking when contention is expected.

## Async: tokio tasks, Send futures, and the await traps

For I/O-bound work: thousands of concurrent tasks on a few threads. The hard parts are all
about what happens **at an `.await`**.

```toml
[dependencies]
tokio = { version = "1", features = ["rt-multi-thread", "macros", "sync", "time"] }
```

### Runtime and tasks

```rust
#[tokio::main]                       // sets up the multi-thread runtime
async fn main() {
    let handle = tokio::spawn(async {    // a task — scheduled onto the runtime
        fetch("https://example.com").await
    });
    let body = handle.await.unwrap();    // await the task's result
}
```

`async fn` returns a `Future` that does nothing until polled (`.await`ed or `spawn`ed). An
`.await` is a **yield point**: the task may suspend there and the thread runs other tasks.

### The Send rule for tasks

`tokio::spawn` requires the future to be `Send + 'static` — it can move between worker threads.
A future is `Send` only if **everything held across an `.await`** is `Send`. This is the #1
async error:

```rust
// Bad — Rc is not Send, and it's alive across the await -> "future cannot be sent"
let counter = std::rc::Rc::new(0);
tokio::spawn(async move {
    do_io().await;            // counter is held across this await
    println!("{counter}");
});
```

```rust
// Fix: use a Send type (Arc), or scope the non-Send value so it's dropped before the await
let counter = std::sync::Arc::new(0);
tokio::spawn(async move {
    do_io().await;
    println!("{counter}");
});
```

A value used only *between* awaits (created and dropped without an await in between) doesn't
have to be `Send` — it never crosses a yield.

### Never hold a lock across `.await`

The most common async deadlock/perf bug:

```rust
// Bad — std MutexGuard held across await: blocks the worker thread, risks deadlock,
// and isn't Send -> future-not-Send error
let mut g = state.lock().unwrap();
g.value = fetch().await;        // ✗ guard alive across await
```

Fixes, in order:

```rust
// 1. Best: don't hold the lock across the await — compute, then lock briefly
let v = fetch().await;
state.lock().unwrap().value = v;

// 2. If you truly must hold it across an await, use tokio's async Mutex
let mut g = state.lock().await;     // tokio::sync::Mutex
g.value = fetch().await;            // allowed, but serializes tasks — use sparingly
```

Prefer the std `Mutex` with short, await-free critical sections; reach for `tokio::sync::Mutex`
only when the lock genuinely must span an await.

### Async channels

`tokio::sync` channels, chosen by shape:

```rust
use tokio::sync::{mpsc, oneshot};

let (tx, mut rx) = mpsc::channel::<Job>(100);   // bounded -> back-pressure (preferred)
tx.send(job).await.unwrap();                    // .await blocks when the buffer is full
while let Some(job) = rx.recv().await { handle(job).await; }

let (done_tx, done_rx) = oneshot::channel();    // single value, request/response
done_tx.send(result).unwrap();
let r = done_rx.await.unwrap();
```

- `mpsc::channel(n)` — bounded work queue (use this); `unbounded_channel()` only with a reason.
- `oneshot` — one task hands one result back to another.
- `broadcast` / `watch` — fan-out / latest-value-state, when you need them.

### Blocking and CPU work inside async

Never run blocking or heavy-CPU code directly in an async task — it stalls the executor thread
and starves every other task. Offload it:

```rust
let parsed = tokio::task::spawn_blocking(move || {
    expensive_sync_parse(&bytes)        // blocking/CPU work on a dedicated pool
}).await.unwrap();
```

Use `spawn_blocking` for blocking I/O and short CPU bursts; for sustained CPU parallelism, do it
on real threads / `rayon` (see [Threads](#threads-spawn-share-synchronize)) and `await` the result via a channel.

### Concurrency within a task

```rust
use tokio::join;
let (a, b) = join!(fetch_a(), fetch_b());   // run both, wait for both

use tokio::select;
select! {                                    // race: take whichever finishes first
    r = fetch() => handle(r),
    _ = tokio::time::sleep(timeout) => give_up(),
}
```

`select!` is how you add a timeout or cancellation. Beware **cancellation safety**: when a
branch loses the race its future is dropped mid-flight — only `.await` cancel-safe operations in
`select!` arms, or restructure so a dropped future leaves no half-done state. (Timeout/retry
patterns themselves: `rust-review/errors.md` → recovery.)

## Concurrency patterns: structured tasks, cancellation, actors, shutdown

The primitives in [Threads](#threads-spawn-share-synchronize)/[Async](#async-tokio-tasks-send-futures-and-the-await-traps) compose into a few patterns that
keep concurrent code correct under failure and shutdown. Most use `tokio-util`:

```toml
[dependencies]
tokio = { version = "1", features = ["rt-multi-thread", "macros", "sync"] }
tokio-util = "0.7"   # CancellationToken, TaskTracker
```

### Structured concurrency — `JoinSet`

Don't scatter `tokio::spawn` and forget the handles — orphan tasks leak and swallow errors.
A `JoinSet` owns a group of tasks so you await them together and propagate the first failure:

```rust
use tokio::task::JoinSet;

let mut set = JoinSet::new();
for job in jobs { set.spawn(async move { process(job).await }); }   // task body returns a Result -> enables joined??

let mut results = Vec::new();
while let Some(joined) = set.join_next().await {
    let out = joined??;          // ?? : first ? = JoinError (panic/abort), second = your Result
    results.push(out);
}
// Dropping the JoinSet aborts any still-running tasks — no orphans.
```

To fail fast: on the first `Err`, drop/abort the set so siblings stop instead of running on
wastefully.

### Cancellation — `CancellationToken`

Async tasks are cancelled by **dropping** their future, but you often need *cooperative*
cancellation across a tree of tasks. A shared token broadcasts "stop":

```rust
use tokio_util::sync::CancellationToken;

let token = CancellationToken::new();
let child = token.clone();
tokio::spawn(async move {
    loop {
        tokio::select! {
            _ = child.cancelled() => break,        // someone called token.cancel()
            item = source.next()  => handle(item).await,
        }
    }
    // cleanup runs here, deterministically
});

// later, from anywhere:
token.cancel();                                    // every clone's cancelled() resolves
```

`select!` on `cancelled()` is how a long-running task stays interruptible. Mind **cancel safety**
(async.md): only `.await` cancel-safe operations in `select!` arms, or a dropped branch may leave
half-done state.

### The actor pattern — own state in one task, talk via channels

The idiomatic Rust answer to "shared mutable state" is often **no sharing**: give the state to one
task and send it messages. No `Arc<Mutex>`, no lock contention, no deadlocks.

```rust
use tokio::sync::{mpsc, oneshot};

enum Msg { Get { key: String, reply: oneshot::Sender<Option<String>> } }

struct Actor { rx: mpsc::Receiver<Msg>, store: std::collections::HashMap<String, String> }
impl Actor {
    async fn run(mut self) {
        while let Some(msg) = self.rx.recv().await {   // ends when all handles drop
            match msg {
                Msg::Get { key, reply } => { let _ = reply.send(self.store.get(&key).cloned()); }
            }
        }
    }
}

#[derive(Clone)]
pub struct Handle { tx: mpsc::Sender<Msg> }           // cheap to clone, share freely
impl Handle {
    pub async fn get(&self, key: String) -> Option<String> {
        let (reply, rx) = oneshot::channel();
        self.tx.send(Msg::Get { key, reply }).await.ok()?;
        rx.await.ok().flatten()                        // request/response over oneshot
    }
}
```

State is single-owned and `Send`-clean; the `Handle` is the public API. Bounded `mpsc` gives
back-pressure. This is the standard pattern for connection managers, caches, schedulers.

### Graceful shutdown of a task tree — `TaskTracker` + token

Combine the two: a token to *signal* stop, a tracker to *wait* for tasks to drain.

```rust
use tokio_util::{sync::CancellationToken, task::TaskTracker};

let tracker = TaskTracker::new();
let token = CancellationToken::new();

for w in 0..workers {
    let (t, tk) = (tracker.clone(), token.clone());   // TaskTracker is cheap to clone
    t.spawn(async move {
        tokio::select! { _ = tk.cancelled() => {}, _ = worker(w) => {} }
    });
}
tracker.close();                 // no more tasks will be added

shutdown_signal().await;         // SIGTERM/ctrl-c
token.cancel();                  // tell everyone to stop
tracker.wait().await;            // wait for in-flight work to finish, then exit
```

### Async cleanup needs an explicit `shutdown().await` — `Drop` can't await

`Drop` is synchronous: it can't `.await`, and blocking inside it (`block_on`, sync I/O) stalls the
runtime. So a type holding an async resource — a connection that must send a close frame, a writer
that must flush over the network — can't clean itself up in `Drop` the way a `File` can. Give it an
explicit async teardown and call it before the value drops:

```rust
impl Connection {
    pub async fn shutdown(mut self) -> Result<(), Error> {
        self.flush().await?;            // the work Drop cannot do
        self.send_close_frame().await?;
        Ok(())
    }
}

let conn = Connection::connect(addr).await?;
// ... use conn ...
conn.shutdown().await?;                 // explicit — don't rely on Drop
```

Keep a best-effort `Drop` as a backstop (abort/log if `shutdown` wasn't called), but the correct
path is the explicit `await`. This is the async face of the destructor rules of ownership
(Drop); `AsyncWriteExt::shutdown` and `Sink::close` follow the same shape.

### Choosing a shared-state primitive

When sharing *is* the right model, pick by access pattern:

| Need | Use |
|---|---|
| exclusive mutation, short critical section | `Mutex<T>` |
| many readers, rare writer | `RwLock<T>` |
| broadcast the *latest* value (config, state) | `tokio::sync::watch` |
| fan out *every* event to many consumers | `tokio::sync::broadcast` |
| a concurrent map that's the contention point | `dashmap::DashMap` (`dashmap = "6"`) — sharded, no global lock |
| a counter / flag | an atomic (threads.md) |

Default to **message passing** (channels/actor) over shared mutable state; reach for locks only
when the data genuinely must be shared in place.
