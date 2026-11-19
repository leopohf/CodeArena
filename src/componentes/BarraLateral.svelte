<nav aria-label="Navegación principal">
  <div class="logo">
    <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <polyline points="8 6 2 12 8 18" /><polyline points="16 6 22 12 16 18" />
    </svg>
    <span>CodeArena</span>
  </div>
  <a href="#ejercicios" aria-current="page">
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <line x1="8" y1="6" x2="21" y2="6" /><line x1="8" y1="12" x2="21" y2="12" /><line x1="8" y1="18" x2="21" y2="18" />
      <circle cx="4" cy="6" r="1" /><circle cx="4" cy="12" r="1" /><circle cx="4" cy="18" r="1" />
    </svg>
    Ejercicios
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
  a[aria-current='page'] {
    background: var(--selected);
    color: var(--text);
    font-weight: 600;
  }
</style>
