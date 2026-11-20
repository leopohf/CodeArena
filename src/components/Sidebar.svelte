<script lang="ts">
  export type Section = 'list' | 'progress'

  let { current, onnavigate }: { current: Section; onnavigate: (to: Section) => void } = $props()

  function go(event: MouseEvent, to: Section) {
    event.preventDefault()
    onnavigate(to)
  }
</script>

<nav aria-label="Navegación principal">
  <div class="logo">
    <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <polyline points="8 6 2 12 8 18" /><polyline points="16 6 22 12 16 18" />
    </svg>
    <span>CodeArena</span>
  </div>
  <a
    href="#exercises"
    aria-current={current === 'list' ? 'page' : undefined}
    onclick={(e) => go(e, 'list')}
  >
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <line x1="8" y1="6" x2="21" y2="6" /><line x1="8" y1="12" x2="21" y2="12" /><line x1="8" y1="18" x2="21" y2="18" />
      <circle cx="4" cy="6" r="1" /><circle cx="4" cy="12" r="1" /><circle cx="4" cy="18" r="1" />
    </svg>
    Ejercicios
  </a>
  <a
    href="#progress"
    aria-current={current === 'progress' ? 'page' : undefined}
    onclick={(e) => go(e, 'progress')}
  >
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <line x1="18" y1="20" x2="18" y2="10" /><line x1="12" y1="20" x2="12" y2="4" /><line x1="6" y1="20" x2="6" y2="14" />
    </svg>
    Mi progreso
  </a>
</nav>

<style>
  nav {
    width: 220px;
    flex: none;
    padding: 24px 16px;
    background: var(--bg-sidebar);
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .logo {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 8px 20px;
    font-size: 18px;
    font-weight: 700;
    letter-spacing: -0.01em;
  }
  .logo svg {
    color: var(--accent);
  }
  a {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    padding: 0 12px;
    border-radius: var(--radius);
    color: var(--text-muted);
    text-decoration: none;
    font-weight: 500;
  }
  a:hover {
    color: var(--text);
  }
  a[aria-current='page'] {
    background: var(--selected);
    color: var(--text);
    font-weight: 600;
  }
</style>
