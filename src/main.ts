import { mount } from 'svelte'
import '@fontsource-variable/inter'
import '@fontsource-variable/jetbrains-mono'
import './styles/tokens.css'
import './styles/base.css'
import App from './App.svelte'
import { getConfig } from './lib/api'
import { applyAppearance } from './lib/appearance'

// The theme is applied before the first paint: the window is shown hidden
// until the page has loaded, so a light theme never flashes dark.
const config = await getConfig().catch(() => null)
if (config) applyAppearance(config.appearance)

const app = mount(App, {
  target: document.getElementById('app')!,
  props: { initialConfig: config },
})

export default app
