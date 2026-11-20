<script lang="ts">
  import { onMount } from 'svelte'
  import { Terminal } from '@xterm/xterm'
  import { FitAddon } from '@xterm/addon-fit'
  import '@xterm/xterm/css/xterm.css'
  import { ackPty, killPty, resizePty, spawnPty, writePty } from '../lib/api'
  import { terminalTheme } from '../lib/terminal-theme'
  import type { AppErrorPayload, TerminalTarget } from '../lib/types'

  let {
    target,
    active,
    onexit,
  }: { target: TerminalTarget; active: boolean; onexit?: (code: number | null) => void } = $props()

  let host = $state<HTMLDivElement>()
  let shell = $state('')
  let cwd = $state('')
  let exited = $state(false)
  let spawnError = $state<string | null>(null)

  let term: Terminal | null = null
  let fit: FitAddon | null = null
  let session: number | null = null
  let destroyed = false
  // Keeps keystrokes and pastes in order across the async writes.
  let writes: Promise<unknown> = Promise.resolve()

  // pty_write accepts up to 64 KiB; 16 Ki UTF-16 units are at most 48 KiB of UTF-8.
  const WRITE_CHUNK = 16 * 1024

  function chunks(data: string): string[] {
    const parts: string[] = []
    let start = 0
    while (start < data.length) {
      let end = Math.min(start + WRITE_CHUNK, data.length)
      // Never split a surrogate pair.
      const last = data.charCodeAt(end - 1)
      if (end < data.length && last >= 0xd800 && last <= 0xdbff) end -= 1
      parts.push(data.slice(start, end))
      start = end
    }
    return parts
  }

  function send(data: string) {
    const id = session
    if (id === null) return
    for (const part of chunks(data)) {
      writes = writes.then(() => writePty(id, part)).catch(() => {})
    }
  }

  function refit() {
    if (!term || !fit || !active) return
    try {
      fit.fit()
    } catch {
      // A hidden or zero-sized host has no dimensions; the next resize fits it.
    }
  }

  /** Font and colours from the CSS variables the appearance settings set. */
  function appearance() {
    const styles = getComputedStyle(document.documentElement)
    const size = parseInt(styles.getPropertyValue('--code-size'), 10) || 14
    return {
      // Nerd Fonts, when installed, draw the symbols of prompts like Starship
      // or powerlevel10k that the code font lacks.
      fontFamily: `${styles
        .getPropertyValue('--font-mono')
        .trim()
        .replace(/,\s*monospace$/, '')}, 'JetBrainsMono Nerd Font', 'Symbols Nerd Font Mono', 'MesloLGS NF', 'Hack Nerd Font', monospace`,
      // One px under the editor: the terminal shows more columns.
      fontSize: size - 1,
      theme: terminalTheme((token) => styles.getPropertyValue(token)),
    }
  }

  // Output drawn before spawnPty resolved, acknowledged once the id is known.
  let unacked = 0

  function acknowledge(bytes: number) {
    if (session === null) {
      unacked += bytes
      return
    }
    void ackPty(session, bytes).catch(() => {})
  }

  async function start() {
    if (!term) return
    unacked = 0
    exited = false
    spawnError = null
    const opened = term
    const { cols, rows } = opened
    try {
      const info = await spawnPty(
        target,
        cols,
        rows,
        (bytes) => {
          // Acknowledge once xterm has parsed it: the backend stops reading
          // while too much output is in flight, which slows a runaway program.
          if (!destroyed) opened.write(bytes, () => acknowledge(bytes.length))
        },
        (code) => {
          if (destroyed) return
          session = null
          exited = true
          const ending =
            target.kind === 'script' && code !== null
              ? `[El proceso terminó con código ${code}]`
              : '[El proceso terminó]'
          opened.write(`\r\n\x1b[2m${ending}\x1b[0m\r\n`)
          onexit?.(code)
        },
      )
      if (destroyed) {
        void killPty(info.session).catch(() => {})
        return
      }
      // The shell may already have exited while it was starting.
      if (!exited) session = info.session
      if (session !== null && unacked > 0) {
        void ackPty(session, unacked).catch(() => {})
        unacked = 0
      }
      shell = info.shell
      cwd = info.cwd
      // The panel may have changed size while the shell was starting.
      if (opened.cols !== cols || opened.rows !== rows) {
        void resizePty(info.session, opened.cols, opened.rows).catch(() => {})
      }
      if (active) opened.focus()
    } catch (e) {
      if (destroyed) return
      spawnError = (e as AppErrorPayload)?.message ?? String(e)
      // Nothing is running: whoever waits for the end must not wait forever.
      onexit?.(null)
    }
  }

  function restart() {
    term?.write('\r\n')
    void start()
  }

  onMount(() => {
    const element = host
    if (!element) return
    const opened = new Terminal({
      ...appearance(),
      // Needed by the unicode version API.
      allowProposedApi: true,
      lineHeight: 1.2,
      cursorBlink: true,
      scrollback: 5000,
    })
    const fitAddon = new FitAddon()
    opened.loadAddon(fitAddon)
    term = opened
    fit = fitAddon

    const dataListener = opened.onData(send)
    const resizeListener = opened.onResize(({ cols, rows }) => {
      if (session !== null) void resizePty(session, cols, rows).catch(() => {})
    })

    // Theme and code font live on <html> (lib/appearance.ts).
    const appearanceObserver = new MutationObserver(() => {
      Object.assign(opened.options, appearance())
      refit()
    })
    appearanceObserver.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['data-theme', 'style'],
    })

    let timer: ReturnType<typeof setTimeout> | undefined
    const observer = new ResizeObserver(() => {
      if (!active) return
      clearTimeout(timer)
      timer = setTimeout(refit, 50)
    })

    // Measure the cells with the real font, not a fallback.
    document.fonts
      .load('13px "JetBrains Mono Variable"')
      .catch(() => {})
      .then(async () => {
        if (destroyed) return
        opened.open(element)
        // Loaded separately so that any failure (no WebGL, a module that does
        // not evaluate) leaves xterm on its DOM renderer instead of breaking
        // the whole terminal.
        try {
          const { WebglAddon } = await import('@xterm/addon-webgl')
          if (destroyed) return
          const webgl = new WebglAddon()
          webgl.onContextLoss(() => webgl.dispose())
          opened.loadAddon(webgl)
        } catch {
          // xterm keeps its DOM renderer.
        }
        // Unicode 11 widths: emoji take two cells, as zsh and fish expect.
        try {
          const { Unicode11Addon } = await import('@xterm/addon-unicode11')
          if (destroyed) return
          opened.loadAddon(new Unicode11Addon())
          opened.unicode.activeVersion = '11'
        } catch {
          // Older widths: an emoji may overlap the next character.
        }
        if (destroyed) return
        refit()
        observer.observe(element)
        void start()
      })

    return () => {
      destroyed = true
      clearTimeout(timer)
      observer.disconnect()
      appearanceObserver.disconnect()
      dataListener.dispose()
      resizeListener.dispose()
      if (session !== null) void killPty(session).catch(() => {})
      session = null
      opened.dispose()
      term = null
      fit = null
    }
  })

  // Showing the tab again: the panel may have changed size while hidden.
  $effect(() => {
    if (!active) return
    const frame = requestAnimationFrame(() => {
      refit()
      term?.focus()
    })
    return () => cancelAnimationFrame(frame)
  })
</script>

<div class="terminal" data-terminal>
  <div class="header">
    {#if shell}
      <span class="shell">{shell}</span>
      <span class="cwd" title={cwd}>{cwd}</span>
    {/if}
    {#if spawnError}
      <span class="error" role="alert">No se pudo abrir la terminal: {spawnError}</span>
    {/if}
    <!-- A script runs again only through its confirmation, never from here. -->
    {#if (exited || spawnError) && target.kind === 'exercise'}
      <button type="button" class="restart" onclick={restart}>Reiniciar terminal</button>
    {/if}
  </div>
  <div class="host" bind:this={host}></div>
</div>

<style>
  .terminal {
    height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--terminal-bg);
  }
  .header {
    flex: 0 0 32px;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 16px;
    border-bottom: 1px solid var(--divider);
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--text-muted);
    min-width: 0;
  }
  .shell {
    color: var(--text-soft);
  }
  .cwd {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .error {
    color: var(--err-text);
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .restart {
    margin-left: auto;
    flex: none;
    height: 24px;
    padding: 0 10px;
    border: 1px solid var(--border-strong);
    border-radius: 6px;
    background: var(--surface-raised);
    color: var(--text);
    font-family: var(--font-ui);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .host {
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }
  .host :global(.xterm) {
    height: 100%;
    padding: 6px 0 0 12px;
  }
  /* xterm paints its viewport black; it shows through the padding above. */
  .host :global(.xterm .xterm-viewport) {
    background-color: var(--terminal-bg) !important;
  }
</style>
