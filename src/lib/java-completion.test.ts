import { describe, expect, it } from 'vitest'
import { CompletionContext, type CompletionResult, type CompletionSource } from '@codemirror/autocomplete'
import { java } from '@codemirror/lang-java'
import { ensureSyntaxTree } from '@codemirror/language'
import { EditorState } from '@codemirror/state'
import { javaCompletion } from './java-completion'

// Runs every Java completion source at `|` (or the end of `text`), as typing would.
async function labelsAt(text: string): Promise<string[]> {
  const pos = text.includes('|') ? text.indexOf('|') : text.length
  const doc = text.replace('|', '')
  const state = EditorState.create({ doc, extensions: [java(), javaCompletion] })
  ensureSyntaxTree(state, state.doc.length)
  const context = new CompletionContext(state, pos, false)
  const sources = state.languageDataAt<CompletionSource>('autocomplete', pos)
  const results = await Promise.all(sources.map((source) => source(context)))
  return results
    .filter((r): r is CompletionResult => r !== null)
    .flatMap((r) => r.options.map((o) => o.label))
}

describe('javaCompletion', () => {
  it('suggests keywords and common types', async () => {
    expect(await labelsAt('class A { void f() { ret')).toContain('return')
    expect(await labelsAt('class A { void f() { Str')).toContain('StringBuilder')
  })

  it('suggests words already written in the document', async () => {
    const labels = await labelsAt('class A { int contador; void f() { cont')
    expect(labels).toContain('contador')
  })

  it('offers each word only once', async () => {
    const labels = await labelsAt('class A { String s; void f() { Str')
    expect(labels.filter((l) => l === 'String')).toHaveLength(1)
  })

  it('stays quiet inside strings and comments', async () => {
    expect(await labelsAt('class A { String s = "ret|"; }')).toEqual([])
    expect(await labelsAt('class A { // ret')).toEqual([])
  })
})
