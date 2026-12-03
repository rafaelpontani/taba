// The language switcher of the default theme keeps the path and changes only the locale, which fails here: the same
// document has a different name in each language (22-configuration × 22-configuracao). This one finds the page by
// its key (the number prefix, set by transformPageData in config.mts) in the map built from doc/ and site/pages/
// (sections.mts → themeConfig.translations).
import { computed } from 'vue'
import { useData } from 'vitepress'

export function useTranslations() {
  const { site, localeIndex, page, theme } = useData()
  const home = (key: string) => (key === 'root' ? '/' : `/${key}/`)
  const currentLang = computed(() => ({ label: site.value.locales[localeIndex.value]?.label }))
  const localeLinks = computed(() => {
    const pairs: Record<string, string> = theme.value.translations?.[page.value.frontmatter.pageKey] ?? {}
    return Object.entries(site.value.locales)
      .filter(([key]) => key !== localeIndex.value)
      .map(([key, locale]) => ({ text: locale.label ?? key, link: pairs[key] ?? home(key) }))
  })
  return { localeLinks, currentLang }
}
