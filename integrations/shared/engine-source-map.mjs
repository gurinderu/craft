// Moved into the craft binary as `craft engine-map` (realm @nick/craft, node #562 B12). Kept for one release so an
// instruction written before the move says where the reader went, and fails: a silent 0 would read as a place found.
console.error(
  'engine-source-map.mjs has moved into the craft binary: sh "<plugin root>/integrations/shared/craft-cli.sh" engine-map <engine> workflow.js:<line>:<column>',
)
process.exitCode = 1
