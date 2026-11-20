import {
  completeAnyWord,
  completeFromList,
  ifNotIn,
  type Completion,
  type CompletionContext,
} from '@codemirror/autocomplete'
import { javaLanguage } from '@codemirror/lang-java'

// @codemirror/lang-java ships no completions, so Java gets its keywords,
// the types exercises use most, and every word already in the document.
const keywords = [
  'abstract', 'boolean', 'break', 'byte', 'case', 'catch', 'char', 'class', 'continue',
  'default', 'do', 'double', 'else', 'enum', 'extends', 'final', 'finally', 'float', 'for',
  'if', 'implements', 'import', 'instanceof', 'int', 'interface', 'long', 'new', 'null',
  'package', 'private', 'protected', 'public', 'return', 'short', 'static', 'super', 'switch',
  'this', 'throw', 'throws', 'true', 'false', 'try', 'var', 'void', 'while', 'record',
].map((label): Completion => ({ label, type: 'keyword' }))

const types = [
  'String', 'StringBuilder', 'Integer', 'Long', 'Double', 'Boolean', 'Character', 'Math',
  'Object', 'System', 'List', 'ArrayList', 'LinkedList', 'Map', 'HashMap', 'TreeMap', 'Set',
  'HashSet', 'TreeSet', 'Deque', 'ArrayDeque', 'Queue', 'PriorityQueue', 'Arrays',
  'Collections', 'Optional', 'Stream', 'Collectors', 'Iterator', 'Comparator',
].map((label): Completion => ({ label, type: 'class' }))

// Nodes where suggesting code would only get in the way.
const literalNodes = ['LineComment', 'BlockComment', 'StringLiteral', 'CharacterLiteral', 'TextBlock']

const known = [...keywords, ...types]
const knownLabels = new Set(known.map((c) => c.label))

// Document words, minus those the fixed list already offers (no duplicates).
async function documentWords(context: CompletionContext) {
  const result = await completeAnyWord(context)
  if (!result) return null
  return { ...result, options: result.options.filter((o) => !knownLabels.has(o.label)) }
}

export const javaCompletion = [
  javaLanguage.data.of({ autocomplete: ifNotIn(literalNodes, completeFromList(known)) }),
  javaLanguage.data.of({ autocomplete: ifNotIn(literalNodes, documentWords) }),
]
