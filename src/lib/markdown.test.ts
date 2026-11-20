// @vitest-environment jsdom
import { describe, expect, it } from 'vitest'
import { renderStatement } from './markdown'

describe('renderStatement', () => {
  it('renders_code_and_emphasis', () => {
    const html = renderStatement('`s` and **x**')
    expect(html).toContain('<code>s</code>')
    expect(html).toContain('<strong>x</strong>')
  })

  it('strips_scripts_and_event_handlers', () => {
    const html = renderStatement('<script>alert(1)</script>\n\n<img src=x onerror=alert(1)>')
    expect(html).not.toContain('script')
    expect(html).not.toContain('onerror')
    expect(html).not.toContain('<img')
  })

  it('links_become_inert_spans', () => {
    const html = renderStatement('[a](https://x.y)')
    expect(html).toContain('<span class="link">a</span>')
    expect(html).not.toContain('href')
    expect(html).not.toContain('<a')
  })

  it('renders_fenced_code_blocks', () => {
    expect(renderStatement('```\nx\n```')).toContain('<pre><code>')
  })

  it('sanitizes_content_inside_links', () => {
    const html = renderStatement(
      '<a href="javascript:x"><b onclick=1>t</b><img src=x onerror=1><script>1</script></a>',
    )
    expect(html).not.toMatch(/onclick|onerror|script|href/)
    expect(html).toContain('<span class="link">')
  })

  it('keeps_only_data_images', () => {
    const html = renderStatement('![a](data:image/png;base64,AAAA) ![b](https://x.y/i.png)')
    expect(html).toContain('src="data:image/png;base64,AAAA"')
    expect(html).not.toContain('https://x.y')
  })

  it('svg_links_are_removed', () => {
    const html = renderStatement(
      '<svg><a href="https://evil.example" xlink:href="https://evil.example"><text>x</text></a></svg>',
    )
    expect(html).not.toMatch(/href|evil/)
  })

  it('image_map_areas_are_removed', () => {
    const html = renderStatement('<map name="m"><area href="https://e.x" shape="rect"></map>')
    expect(html).not.toMatch(/href|<area|e\.x/)
  })
})
