import { createApp } from 'vue'
// Manrope from the app's own origin, bundled by Vite (ADR-0053, decision 8), then the
// global layers: reset, tokens, base (decision 6).
import '@fontsource-variable/manrope'
import './styles/index.css'
import App from './App.vue'
import { router } from './router'

createApp(App).use(router).mount('#app')
