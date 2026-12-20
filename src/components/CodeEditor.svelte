<script lang="ts">
  import { onMount } from 'svelte'
  import {
    autocompletion,
    closeBrackets,
    closeBracketsKeymap,
    completionKeymap,
  } from '@codemirror/autocomplete'
  import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands'
  import { java } from '@codemirror/lang-java'
  import { javascript } from '@codemirror/lang-javascript'
  import {
    bracketMatching,
    HighlightStyle,
    indentOnInput,
    indentUnit,
    syntaxHighlighting,
  } from '@codemirror/language'
  import { Annotation, Compartment, EditorState } from '@codemirror/state'
  import {
    drawSelection,
    EditorView,
    highlightActiveLine,
    highlightActiveLineGutter,
    keymap,
    lineNumbers,
  } from '@codemirror/view'
  import { tags as t } from '@lezer/highlight'
  import { javaCompletion } from '../lib/java-completion'
  import type { Language } from '../lib/types'

  let {
    value,
    language,
    onchange,
  }: { value: string; language: Language; onchange: (code: string) => void } = $props()

  let host: HTMLDivElement
  let view: EditorView | undefined
  const languageSlot = new Compartment()
  // Marks documents loaded from outside so they are not reported as edits.
  const external = Annotation.define<boolean>()

  // Colours come from tokens.css so the editor follows the light/dark theme.
  const highlight = HighlightStyle.define([
    { tag: [t.keyword, t.modifier, t.controlKeyword, t.operatorKeyword], color: 'var(--syntax-keyword)' },
    { tag: [t.function(t.variableName), t.function(t.propertyName)], color: 'var(--syntax-function)' },
    { tag: [t.typeName, t.className, t.standard(t.typeName)], color: 'var(--syntax-type)' },
    { tag: [t.string, t.special(t.string), t.character], color: 'var(--syntax-string)' },
    { tag: [t.number, t.bool, t.null], color: 'var(--syntax-literal)' },
    { tag: [t.comment, t.lineComment, t.blockComment], color: 'var(--syntax-comment)', fontStyle: 'italic' },
  ])

  const theme = EditorView.theme({
    '&': { height: '100%', backgroundColor: 'var(--bg)', color: 'var(--text)', fontSize: 'var(--code-size, 14px)' },
    '.cm-scroller': { fontFamily: 'var(--font-mono)', lineHeight: '24px' },
    '.cm-content': { padding: '16px 0', caretColor: 'var(--primary)' },
    '.cm-line': { padding: '0 20px 0 8px' },
    '.cm-cursor, .cm-dropCursor': { borderLeftColor: 'var(--primary)', borderLeftWidth: '2px' },
    '&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection': {
      backgroundColor: 'var(--selected)',
    },
    '.cm-activeLine': { backgroundColor: 'color-mix(in srgb, var(--selected) 45%, transparent)' },
    '.cm-gutters': { backgroundColor: 'var(--bg)', color: 'var(--text-faint)', border: 'none' },
    '.cm-lineNumbers .cm-gutterElement': { padding: '0 12px 0 20px' },
    '.cm-activeLineGutter': { backgroundColor: 'transparent', color: 'var(--text-muted)' },
    '.cm-matchingBracket': { backgroundColor: 'var(--selected)', outline: '1px solid var(--border-strong)' },
    '&.cm-focused': { outline: 'none' },
    '.cm-tooltip.cm-tooltip-autocomplete': {
      backgroundColor: 'var(--surface-raised)',
      border: '1px solid var(--border)',
      borderRadius: 'var(--radius)',
      overflow: 'hidden',
    },
    '.cm-tooltip-autocomplete > ul': { fontFamily: 'var(--font-mono)', maxHeight: '14em' },
    '.cm-tooltip-autocomplete > ul > li': { padding: '2px 10px', color: 'var(--text)' },
    '.cm-tooltip-autocomplete > ul > li[aria-selected]': {
      backgroundColor: 'var(--selected)',
      color: 'var(--text)',
    },
    '.cm-completionMatchedText': { textDecoration: 'none', color: 'var(--accent)', fontWeight: '600' },
    '.cm-completionDetail': { color: 'var(--text-muted)', fontStyle: 'normal' },
  })

  function languageSupport(lang: Language) {
    return lang === 'java' ? [java(), javaCompletion] : javascript({ typescript: true })
  }

  onMount(() => {
    view = new EditorView({
      parent: host,
      state: EditorState.create({
        doc: value,
        extensions: [
          lineNumbers(),
          highlightActiveLineGutter(),
          highlightActiveLine(),
          drawSelection(),
          history(),
          indentOnInput(),
          indentUnit.of(language === 'java' ? '    ' : '  '),
          bracketMatching(),
          closeBrackets(),
          autocompletion(),
          syntaxHighlighting(highlight),
          languageSlot.of(languageSupport(language)),
          keymap.of([...closeBracketsKeymap, ...completionKeymap, ...defaultKeymap, ...historyKeymap, indentWithTab]),
          theme,
          EditorView.contentAttributes.of({ 'aria-label': 'Código de la solución' }),
          EditorView.updateListener.of((update) => {
            const loaded = update.transactions.some((tr) => tr.annotation(external))
            if (update.docChanged && !loaded) onchange(update.state.doc.toString())
          }),
        ],
      }),
    })
    return () => view?.destroy()
  })

  /** Replaces the whole document as one undoable edit that autosave sees. */
  export function replace(code: string) {
    view?.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: code }, selection: { anchor: 0 } })
  }

  export function focus() {
    view?.focus()
  }

  // A new value from outside (another language's solution) replaces the
  // document; the user's own edits never come back through `value`.
  $effect(() => {
    const code = value
    const lang = language
    if (!view) return
    view.dispatch({ effects: languageSlot.reconfigure(languageSupport(lang)) })
    if (view.state.doc.toString() !== code) {
      view.dispatch({
        changes: { from: 0, to: view.state.doc.length, insert: code },
        selection: { anchor: 0 },
        annotations: external.of(true),
      })
    }
  })
</script>

<div class="editor" bind:this={host}></div>

<style>
  .editor {
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }
</style>
