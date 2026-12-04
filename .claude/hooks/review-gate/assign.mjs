// Assigns the reviewers a solution needs, for the checked-out branch:
//   node .claude/hooks/review-gate/assign.mjs qa security reviewer
// Run it again to change the assignment; the gate requires exactly these agents.
import { git, writeAssignment } from './lib.mjs'

const agents = process.argv.slice(2)
const cwd = process.cwd()
try {
  const branch = git(['rev-parse', '--abbrev-ref', 'HEAD'], cwd)
  writeAssignment(cwd, branch, agents)
  console.log(`Reviewers for ${branch}: ${[...new Set(agents)].join(', ')}`)
} catch (err) {
  console.error(`Could not assign reviewers: ${err.message}`)
  process.exit(1)
}
