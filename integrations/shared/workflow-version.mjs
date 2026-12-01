// Whether a workflow files its own run record, and the CRAFT_VERSION stamp it carries, as the JavaScript tests read
// them (the record-filing roster in run-logging.test.mjs, the stamp the build lifts). The gate that holds every
// record-filing workflow to the manifest's version is `cargo xtask check-workflows` (cli/xtask/src/workflows/version.rs),
// whose test holds these two readers to its own through Node. A workflow files a record by calling `logRun(...)`, the
// persister it imports from integrations/shared/run-logging.mjs: derived from the source, never listed.

const CALLS_LOG_RUN = /(^|[^\w.])logRun\s*\(/m
const VERSION_STAMP = /^const CRAFT_VERSION = '([^']*)'/m

/** @param {string} src */
export function filesRunRecord(src) {
  return CALLS_LOG_RUN.test(src)
}

/** @param {string} src */
export function versionStamp(src) {
  const m = src.match(VERSION_STAMP)
  return m ? m[1] : null
}
