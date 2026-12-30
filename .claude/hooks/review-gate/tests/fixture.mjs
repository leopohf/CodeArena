// Test helper: a throwaway git repo on branch main with one commit.
import { execFileSync } from 'node:child_process'
import { mkdtempSync, writeFileSync, mkdirSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, dirname } from 'node:path'

export function makeRepo() {
  const dir = mkdtempSync(join(tmpdir(), 'gate-'))
  const git = (...args) => execFileSync('git', args, { cwd: dir, encoding: 'utf8' }).trim()
  git('init', '-q', '-b', 'main')
  git('config', 'user.email', 'test@example.com')
  git('config', 'user.name', 'Test')
  git('config', 'commit.gpgsign', 'false')
  const commit = (file, text) => {
    mkdirSync(dirname(join(dir, file)), { recursive: true })
    writeFileSync(join(dir, file), text)
    git('add', file)
    git('commit', '-q', '-m', `change ${file}`)
    return git('rev-parse', 'HEAD')
  }
  commit('README.md', 'fixture\n')
  return { dir, git, commit, sha: () => git('rev-parse', 'HEAD') }
}
