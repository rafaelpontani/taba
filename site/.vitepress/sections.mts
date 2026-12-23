// The shape of the site, built from the files of doc/<language>/ and site/pages/<language>/: the tab that owns each
// page (its URL), the menu of each tab, the pairing of pages across languages and the titles used as link text.
// The identity of a document is its number prefix (NN- or NNx-): the rest of the name is in the folder's language
// (doc 24). Everything is listed once, by prefix, and labelled by each file's own `title`.
import fs from 'node:fs'
import path from 'node:path'

export const REPO_ROOT = path.resolve(import.meta.dirname, '../..')
const DOC = path.join(REPO_ROOT, 'doc')
const SITE_PAGES = path.join(REPO_ROOT, 'site/pages')

/** Site locale key (VitePress `locales`) → folder in doc/. en-US is the site root. */
export const LANGUAGES = { root: 'en-US', 'pt-BR': 'pt-BR' } as const
export type Locale = keyof typeof LANGUAGES
export type Language = (typeof LANGUAGES)[Locale]
const LOCALES = Object.keys(LANGUAGES) as Locale[]
export const localeOf = (language: string): Locale => (language === 'en-US' ? 'root' : (language as Locale))

/** `/` or `/pt-BR/`: where a locale's pages start (without the site base). */
export const linkBase = (locale: Locale) => (locale === 'root' ? '/' : `/${locale}/`)

type Tab = 'install' | 'architecture' | 'tutorials' | 'docs' | 'api'
type Text = Record<Locale, string>

/** The tab that owns a document, and so its URL. Every other document belongs to `docs`. */
const OWNER: Record<string, Tab> = {
  '42': 'install', '43': 'install', '44': 'install', '45': 'install',
  '46': 'architecture',
  '47': 'tutorials', '48': 'tutorials', '49': 'tutorials', '50': 'tutorials', '51': 'tutorials', '52': 'tutorials',
}

interface Group {
  label: Text
  /** Number prefixes of doc/ or paths of site/pages (`api/client`). */
  items: string[]
  collapsed?: boolean
}

interface TabDef {
  tab: Tab
  label: Text
  groups: Group[]
}

const TABS: TabDef[] = [
  {
    tab: 'install',
    label: { root: 'Install', 'pt-BR': 'Instalação' },
    groups: [
      { label: { root: 'Install', 'pt-BR': 'Instalação' }, items: ['42', '43', '44', '45'] },
      { label: { root: 'More', 'pt-BR': 'Mais' }, items: ['02', '34', '35', '33', '40', '41'] },
    ],
  },
  {
    tab: 'architecture',
    label: { root: 'Architecture', 'pt-BR': 'Arquitetura' },
    groups: [
      { label: { root: 'Architecture', 'pt-BR': 'Arquitetura' }, items: ['46'] },
      { label: { root: 'Going further', 'pt-BR': 'Para ir além' }, items: ['03', '04', '06', '07', '08', '37'] },
    ],
  },
  {
    tab: 'tutorials',
    label: { root: 'Tutorials', 'pt-BR': 'Tutoriais' },
    groups: [{ label: { root: 'Tutorials', 'pt-BR': 'Tutoriais' }, items: ['47', '48', '49', '50', '51', '52'] }],
  },
  {
    tab: 'docs',
    label: { root: 'Documentation', 'pt-BR': 'Documentação' },
    groups: [
      { label: { root: 'Getting started', 'pt-BR': 'Começando' }, items: ['README', '01', '02', '03', '28', '29', '54'] },
      { label: { root: 'Using Taba', 'pt-BR': 'Usando o Taba' }, items: ['09', '53', '10', '11', '12', '55', '37'] },
      { label: { root: 'Clients and protocols', 'pt-BR': 'Clientes e protocolos' }, items: ['21', '39', '20', '20b'] },
      { label: { root: 'Reference', 'pt-BR': 'Referência' }, items: ['15', '16', '17', '19', '22'] },
      {
        label: { root: 'Operations', 'pt-BR': 'Operação' },
        items: ['07', '23', '13', '14', '33', '34', '35', '40', '41', '38'],
      },
      { label: { root: 'Inside Taba', 'pt-BR': 'Por dentro' }, items: ['04', '05', '06', '08', '18'], collapsed: true },
      {
        label: { root: 'The project', 'pt-BR': 'O projeto' },
        items: ['24', '25', '26', '26a', '26b', '27', '30', '32', '36', '36a', '36f'],
        collapsed: true,
      },
    ],
  },
  {
    tab: 'api',
    label: { root: 'API', 'pt-BR': 'API' },
    groups: [
      { label: { root: 'OpenAPI', 'pt-BR': 'OpenAPI' }, items: ['api/client', 'api/monitoring'] },
      { label: { root: 'The API in the documentation', 'pt-BR': 'A API na documentação' }, items: ['15', '16', '17', '19'] },
    ],
  },
]

export interface Page {
  /** Number prefix for doc/ (`22`), `README`, or the path of a site page (`api/client`). */
  key: string
  /** Source path from the repository root (`doc/en-US/22-configuration.md`). */
  source: string
  /** Site path without the base and without `.md` (`docs/22-configuration`, `pt-BR/install/42-instalacao-local`). */
  route: string
  title: string
}

const prefixOf = (file: string) => file.match(/^(\d+[a-z]?)-/)?.[1] ?? path.basename(file, '.md')

export const frontmatterTitle = (text: string) =>
  text.match(/^(?:title|título):\s*(.+)$/m)?.[1].trim().replace(/^(["'])(.*)\1$/, '$2')

function docPages(locale: Locale): Page[] {
  const folder = LANGUAGES[locale]
  return fs
    .readdirSync(path.join(DOC, folder))
    .filter((file) => file.endsWith('.md'))
    .map((file) => {
      const key = prefixOf(file)
      const name = file.slice(0, -3)
      const tab = OWNER[key] ?? 'docs'
      const route = linkBase(locale).slice(1) + (key === 'README' ? `${tab}/index` : `${tab}/${name}`)
      const title = frontmatterTitle(fs.readFileSync(path.join(DOC, folder, file), 'utf8')) ?? name
      return { key, source: `doc/${folder}/${file}`, route, title }
    })
}

/** The pages that only exist on the site (home, API), in site/pages/<language>/. */
function sitePages(locale: Locale): Page[] {
  const folder = path.join(SITE_PAGES, LANGUAGES[locale])
  const pages: Page[] = []
  const walk = (dir: string) => {
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      const full = path.join(dir, entry.name)
      if (entry.isDirectory()) walk(full)
      else if (entry.name.endsWith('.md')) {
        const key = path.relative(folder, full).replace(/\\/g, '/').slice(0, -3)
        const title = frontmatterTitle(fs.readFileSync(full, 'utf8')) ?? key
        pages.push({ key, source: path.relative(REPO_ROOT, full).replace(/\\/g, '/'), route: linkBase(locale).slice(1) + key, title })
      }
    }
  }
  walk(folder)
  return pages
}

export const PAGES = Object.fromEntries(
  LOCALES.map((locale) => [locale, new Map([...docPages(locale), ...sitePages(locale)].map((p) => [p.key, p]))]),
) as Record<Locale, Map<string, Page>>

// A page outside every menu would be on the site with no way to reach it, and a menu item with no page is a typo.
const listed = new Set(TABS.flatMap((t) => t.groups.flatMap((g) => g.items)))
for (const locale of LOCALES) {
  const pages = PAGES[locale]
  const missing = [...pages.keys()].filter((k) => k !== 'index' && !listed.has(k))
  if (missing.length) throw new Error(`${LANGUAGES[locale]}: not in any menu: ${missing.join(', ')}`)
  const unknown = [...listed].filter((k) => !pages.has(k))
  if (unknown.length) throw new Error(`${LANGUAGES[locale]}: menu items with no page: ${unknown.join(', ')}`)
}

/** Source path → site path: VitePress `rewrites`. */
export function rewrites() {
  const map: Record<string, string> = {}
  for (const locale of LOCALES) for (const page of PAGES[locale].values()) map[page.source] = page.route + '.md'
  return map
}

/** The site link of a page of doc/ or site/pages, from its source path, or undefined if it is not a page. */
const bySource = new Map(LOCALES.flatMap((l) => [...PAGES[l].values()].map((p) => [p.source, p] as const)))
export const pageOfSource = (source: string) => bySource.get(source)
export const linkOf = (page: Page) => '/' + page.route.replace(/(^|\/)index$/, '$1')

export function nav(locale: Locale) {
  const pages = PAGES[locale]
  return TABS.map(({ tab, label, groups }) => ({
    text: label[locale],
    link: linkOf(pages.get(groups[0].items[0])!),
    activeMatch: `^${linkBase(locale)}${tab}/`,
  }))
}

export function sidebar(locale: Locale) {
  const pages = PAGES[locale]
  return Object.fromEntries(
    TABS.map(({ tab, groups }) => [
      `${linkBase(locale)}${tab}/`,
      groups.map((group) => ({
        text: group.label[locale],
        collapsed: group.collapsed ?? false,
        items: group.items.map((key) => pages.get(key)!).map((page) => ({ text: page.title, link: linkOf(page) })),
      })),
    ]),
  )
}

/** key → { locale → link }: what the language switcher uses to open the same page in another language. */
export function translations() {
  const map: Record<string, Partial<Record<Locale, string>>> = {}
  for (const locale of LOCALES) for (const page of PAGES[locale].values()) (map[page.key] ??= {})[locale] = linkOf(page)
  return map
}

/** The key of a page from its source path (`doc/pt-BR/22-configuracao.md` → `22`), for the language switcher. */
export function keyOfSource(source: string) {
  return bySource.get(source)?.key
}
