import DefaultTheme from 'vitepress/theme'
import { h, nextTick, onMounted, watch } from 'vue'
import { useRoute } from 'vitepress'
import PageMeta from './PageMeta.vue'
import HeroLogos from './HeroLogos.vue'
import './style.css'

// The language picked in one block of code tabs (a tutorial's "C#", "Python"...) is picked in every block, on this
// page and on the next ones.
const CODE_TAB = 'taba-code-tab'

function applyCodeTab() {
  const wanted = localStorage.getItem(CODE_TAB)
  if (!wanted) return
  for (const label of document.querySelectorAll<HTMLLabelElement>('.vp-code-group .tabs label')) {
    const input = label.previousElementSibling as HTMLInputElement | null
    if (label.textContent?.trim() === wanted && input && !input.checked) label.click()
  }
}

export default {
  extends: DefaultTheme,
  Layout: () =>
    h(DefaultTheme.Layout, null, {
      'doc-before': () => h(PageMeta),
      // Beside the title of the home: the logos of what Taba works with.
      'home-hero-image': () => h(HeroLogos),
    }),
  setup() {
    const route = useRoute()
    onMounted(() => {
      document.addEventListener('click', (event) => {
        const label = (event.target as HTMLElement).closest?.('.vp-code-group .tabs label')
        if (!label || !event.isTrusted) return
        localStorage.setItem(CODE_TAB, label.textContent?.trim() ?? '')
        nextTick(applyCodeTab)
      })
      applyCodeTab()
    })
    watch(() => route.path, () => nextTick(applyCodeTab))
  },
}
