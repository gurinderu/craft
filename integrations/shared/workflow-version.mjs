// The CRAFT_VERSION stamp a workflow carries, as the JavaScript tests read it (the stamp the build lifts). The gate
// that holds every shipped engine to the manifest's version is `cargo xtask check-workflows`
// (cli/xtask/src/workflows/version.rs), whose test holds this reader to its own through Node.

const VERSION_STAMP = /^const CRAFT_VERSION = '([^']*)'/m

/** @param {string} src */
export function versionStamp(src) {
  const m = src.match(VERSION_STAMP)
  return m ? m[1] : null
}
