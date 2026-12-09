//! The crates the example crate leaves out, each with why: a block naming one is skipped as needing it.

/// Crates the example crate leaves out, each with why; a block naming one is skipped as needing it.
const LEFT_OUT: &[(&str, &str)] = &[
    (
        "sqlx",
        "its query macros need a live database or prepared offline data",
    ),
    (
        "tonic",
        "a service's code is generated from .proto files by a build script",
    ),
    ("tonic_prost_build", "a build script's crate"),
    (
        "prost",
        "a service's code is generated from .proto files by a build script",
    ),
    ("utoipa_swagger_ui", "its build script downloads Swagger UI"),
    (
        "wasmtime",
        "a whole WebAssembly runtime, minutes to compile",
    ),
    ("extism", "a whole WebAssembly runtime, minutes to compile"),
    (
        "testcontainers",
        "a Docker client and its TLS stack, a large build for one block",
    ),
    (
        "testcontainers_modules",
        "a Docker client and its TLS stack, a large build for one block",
    ),
    ("cucumber", "a large build for one block"),
    ("libfuzzer_sys", "builds libFuzzer's C++ sources"),
    ("tikv_jemallocator", "builds jemalloc's C sources"),
    ("cortex_m", "a bare-metal target's crate"),
    ("cortex_m_rt", "a bare-metal target's crate"),
    ("rtic", "a bare-metal target's runtime"),
    ("embassy_executor", "a bare-metal target's runtime"),
    ("embassy_stm32", "a bare-metal target's runtime"),
    ("embassy_time", "a bare-metal target's runtime"),
];

/// The left-out crate the code names as a path's first segment, as `name::` (in a path or a `use`) or `name!`.
pub fn left_out(code: &str) -> Option<(&'static str, &'static str)> {
    LEFT_OUT.iter().copied().find(|(name, _)| {
        code.match_indices(name).any(|(at, _)| {
            let before = code.get(..at).and_then(|s| s.chars().next_back());
            let after = code.get(at + name.len()..).unwrap_or_default();
            !before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == ':')
                && (after.starts_with("::") || after.starts_with('!'))
        })
    })
}
