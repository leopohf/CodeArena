# CodeArena

A Tauri 2 (Rust) + Svelte 5 desktop app where students practise programming:
they pick an exercise, write a Java or TypeScript function in the editor, run it
against test cases, use a real terminal, track their progress and generate
exercises with AI. The UI text is in Spanish.

- Frontend: `src/` (screens in `src/screens/`, components in `src/components/`,
  design tokens in `src/styles/tokens.css`); UI tests in `e2e/`.
- Backend: `src-tauri/src/`: running solutions (`execution/`), the terminal
  (`pty/`), AI generation (`ai/`), progress, config and exercise files.
