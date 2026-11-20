import { mount } from 'svelte'
import '@fontsource-variable/inter'
import '@fontsource-variable/jetbrains-mono'
import './styles/tokens.css'
import './styles/base.css'
import App from './App.svelte'
import { getConfig } from './lib/api'
import { applyAppearance } from './lib/appearance'

// Rust shows the window already painted for the saved theme and the page is
// transparent until this sets data-theme (base.css), so nothing flashes.
const config = await getConfig().catch(() => null)
if (config) applyAppearance(config.appearance)

const app = mount(App, {
  target: document.getElementById('app')!,
  props: { initialConfig: config },
})

export default app
