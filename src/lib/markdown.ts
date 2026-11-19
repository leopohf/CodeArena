import { marked } from 'marked'
import createDOMPurify from 'dompurify'

// Dedicated instance so the hooks below never leak to other DOMPurify users.
const purify = createDOMPurify(window)

purify.addHook('afterSanitizeAttributes', (node) => {
  if (node.nodeName === 'IMG') {
    const src = node.getAttribute('src') ?? ''
    if (!src.startsWith('data:')) node.remove()
  }
})

// Links must never navigate the webview: replace each <a> with an inert span.
purify.addHook('uponSanitizeElement', (node) => {
  if (node.nodeName !== 'A') return
  const span = document.createElement('span')
  span.className = 'link'
  while (node.firstChild) span.appendChild(node.firstChild)
  node.parentNode?.replaceChild(span, node)
})

export function renderStatement(markdown: string): string {
  const html = marked.parse(markdown, { async: false, gfm: true })
  return purify.sanitize(html, {
    FORBID_TAGS: ['style', 'form', 'input', 'iframe'],
    FORBID_ATTR: ['style'],
  })
}
