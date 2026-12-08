import { createApp } from 'vue'
import App from './App.vue'
import './style.css'

async function bootstrap() {
  if (import.meta.env.DEV && typeof window !== 'undefined') {
    const params = new URLSearchParams(window.location.search)
    if (params.has('preview')) {
      const { installPreviewMock } = await import('./preview/mockTauriPreview')
      installPreviewMock(params.get('preview') || 'default', params.get('theme'))
    }
  }
  createApp(App).mount('#app')
}

void bootstrap()
