Rust's forms of these: a blocking call inside async code; a lock guard held across `.await`; an unbounded channel; an inconsistent lock order (deadlock); a missing `Send`/`Sync` bound.
