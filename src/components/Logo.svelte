<script lang="ts">
  // The CodeArena mark: white < > and a yellow arrow going up, on a
  // blue-to-maroon gradient. Same colours in both themes.
  let { size = 32, label }: { size?: number; label?: string } = $props()

  // Several logos can be on screen; each gradient needs its own id.
  const uid = $props.id()
  const gradient = `logo-gradient-${uid}`
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 96 96"
  role={label ? 'img' : undefined}
  aria-label={label}
  aria-hidden={label ? undefined : 'true'}
>
  <defs>
    <linearGradient id={gradient} x1="0" y1="1" x2="1" y2="0">
      <stop offset="0" stop-color="var(--brand)" />
      <stop offset="1" stop-color="var(--brand-alt)" />
    </linearGradient>
  </defs>
  <rect width="96" height="96" rx="24" fill="url(#{gradient})" />
  <g transform="translate(48 48) scale(0.82) translate(-48 -48)" fill="none" stroke-linecap="round" stroke-linejoin="round">
    <polyline points="32,30 14,48 32,66" stroke="#ffffff" stroke-width="9" />
    <polyline points="64,30 82,48 64,66" stroke="#ffffff" stroke-width="9" />
    <line x1="38" y1="70" x2="58" y2="26" stroke="var(--primary)" stroke-width="8" />
    <polyline points="47,33 58,26 60,39" stroke="var(--primary)" stroke-width="8" />
  </g>
</svg>

<style>
  svg {
    flex: none;
  }
</style>
