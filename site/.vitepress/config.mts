import { defineConfig } from 'vitepress'
import GithubSlugger from 'github-slugger'
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { createRequire } from 'node:module'
import { repoLinks, inlineCodeVerbatim, sourceTransforms } from './markdown.mts'
import { REPO_ROOT, LANGUAGES, nav, sidebar, translations, rewrites, keyOfSource, pageOfSource, linkOf } from './sections.mts'

const require = createRequire(import.meta.url)

// The pages live in doc/ and site/pages/, outside site/node_modules: the imports the compiled pages make are resolved
// from here.
const here = (file: string) => fileURLToPath(new URL(file, import.meta.url))
// The package folder, not require.resolve(id): that is the CommonJS entry, which would load a second copy of Vue in
// the client bundle ("Cannot read properties of undefined (reading 'shallowRef')").
const VUE = path.dirname(require.resolve('vue/package.json'))
const fromSite = (id: string) => ({
  find: new RegExp('^' + id + '$'),
  replacement: path.join(VUE, ...id.split('/').slice(1)),
})

// GitHub-compatible anchors: keeps accents, like the links written in doc/ expect.
const slugger = new GithubSlugger()

// The source is the repository root, so that doc/ (shared with GitHub) and site/pages/ (pages that only exist on the
// site: the home and the API) are read in place. Everything else at the root is left out, including what is added
// later.
const KEEP = new Set(['doc', 'site'])
const srcExclude = [
  ...fs.readdirSync(REPO_ROOT).filter((entry) => !KEEP.has(entry)).map((entry) => `${entry}/**`),
  ...fs.readdirSync(REPO_ROOT).filter((entry) => entry.endsWith('.md')),
  'doc/README.md', 'doc/plans/**', 'doc/diagrams/**', 'doc/*/scripts/**',
  'site/*.md', 'site/node_modules/**', 'site/.vitepress/**', 'site/scripts/**', 'site/public/**',
]

const GITHUB = 'https://github.com/rafaelpontani/taba'
const SITE = 'https://rafaelpontani.github.io/taba'

// The llms.txt of doc/ links the files next to it, as GitHub shows them. On the site those links become the absolute
// URLs of the pages (and a link out of doc/, the file on GitHub): relative ones would end in a 404 for whoever follows
// them, an AI assistant above all.
function siteLlms(language: string) {
  const text = fs.readFileSync(path.join(REPO_ROOT, 'doc', language, 'llms.txt'), 'utf8')
  return text.replace(/\]\(([^)\s#]+)(#[^)\s]*)?\)/g, (whole: string, target: string, anchor = '') => {
    if (/^[a-z]+:/.test(target)) return whole
    const source = path.posix.normalize(`doc/${language}/${target}`)
    const page = pageOfSource(source)
    return page ? `](${SITE}${linkOf(page)}${anchor})` : `](${GITHUB}/blob/main/${source}${anchor})`
  })
}

const pt = {
  outline: { label: 'Nesta página', level: [2, 3] as [number, number] },
  docFooter: { prev: 'Anterior', next: 'Próxima' },
  editLink: { pattern: editLink, text: 'Editar esta página no GitHub (a mudança vale para os dois idiomas)' },
  langMenuLabel: 'Mudar o idioma',
  darkModeSwitchLabel: 'Tema',
  lightModeSwitchTitle: 'Mudar para o tema claro',
  darkModeSwitchTitle: 'Mudar para o tema escuro',
  sidebarMenuLabel: 'Menu',
  returnToTopLabel: 'Voltar ao topo',
  notFound: { title: 'PÁGINA NÃO ENCONTRADA', quote: 'Esta página não existe.', linkText: 'Ir para o início' },
}

// Serialized into the client bundle: it must not use anything from this module.
function editLink({ filePath }: { filePath: string }) {
  return `https://github.com/rafaelpontani/taba/edit/main/${filePath}`
}

export default defineConfig({
  title: 'Taba',
  description: 'Messaging (queues, FIFO, pub/sub and Kafka-style streams) that scales and manages itself, from a single Docker image. Run your SQS, SNS, RabbitMQ and Kafka clients unchanged.',
  base: '/taba/',
  srcDir: '..',
  srcExclude,
  rewrites: rewrites(),
  cleanUrls: true,
  lastUpdated: false,
  // sitemap.xml for the search engines (and the AI assistants that read their index) to find new pages sooner.
  sitemap: { hostname: `${SITE}/` },
  head: [['link', { rel: 'icon', type: 'image/svg+xml', href: '/taba/logo.svg' }]],
  markdown: {
    config: (md) => md.use(sourceTransforms).use(repoLinks).use(inlineCodeVerbatim),
    anchor: { slugify: (s: string) => { slugger.reset(); return slugger.slug(s) } },
  },
  // The page summary of doc/ (summary / resumo) is the page description; the key pairs the page across languages.
  transformPageData(pageData) {
    const fm = pageData.frontmatter
    const summary = fm.summary ?? fm.resumo
    if (summary && !fm.description) pageData.description = summary
    fm.pageKey = keyOfSource(pageData.filePath)
  },
  locales: {
    root: { label: 'English', lang: 'en-US', themeConfig: { nav: nav('root'), sidebar: sidebar('root') } },
    'pt-BR': {
      label: 'Português (Brasil)',
      lang: 'pt-BR',
      description: 'Mensageria (filas, FIFO, pub/sub e streams no estilo Kafka) que escala e se administra sozinha, numa única imagem Docker. Rode seus clients de SQS, SNS, RabbitMQ e Kafka sem mudar o código.',
      themeConfig: { nav: nav('pt-BR'), sidebar: sidebar('pt-BR'), ...pt },
    },
  },
  themeConfig: {
    logo: '/logo.svg',
    search: {
      provider: 'local',
      options: {
        locales: {
          'pt-BR': {
            translations: {
              button: { buttonText: 'Buscar', buttonAriaLabel: 'Buscar' },
              modal: {
                displayDetails: 'Mostrar detalhes',
                resetButtonTitle: 'Limpar a busca',
                backButtonTitle: 'Fechar a busca',
                noResultsText: 'Nada encontrado para',
                footer: { selectText: 'abrir', navigateText: 'navegar', closeText: 'fechar' },
              },
            },
          },
        },
      },
    },
    outline: { level: [2, 3] },
    editLink: { pattern: editLink, text: 'Edit this page on GitHub (the change goes to both languages)' },
    socialLinks: [{ icon: 'github', link: GITHUB }],
    footer: {
      message: 'Apache-2.0 · <a href="https://github.com/rafaelpontani/taba">github.com/rafaelpontani/taba</a>',
    },
    // Read by the language switcher (theme/translations.ts).
    translations: translations(),
  },
  // Files served next to the pages: the machine-readable indexes and the OpenAPI documents.
  buildEnd({ outDir }) {
    for (const [locale, language] of Object.entries(LANGUAGES)) {
      const target = path.join(outDir, locale === 'root' ? '' : locale)
      fs.mkdirSync(target, { recursive: true })
      fs.writeFileSync(path.join(target, 'llms.txt'), siteLlms(language))
    }
    fs.mkdirSync(path.join(outDir, 'openapi'), { recursive: true })
    for (const file of ['client.json', 'monitoring.json']) {
      fs.copyFileSync(path.join(REPO_ROOT, 'openapi', file), path.join(outDir, 'openapi', file))
    }
  },
  vite: {
    publicDir: here('../public'),
    server: { fs: { allow: [REPO_ROOT] }, watch: { ignored: ['**/target/**', '**/node_modules/**', '**/.git/**'] } },
    resolve: {
      alias: [
        fromSite('vue/server-renderer'),
        fromSite('vue'),
        // The theme's language switcher, replaced by one that pairs pages by their key (number prefix).
        { find: /^.*\/VPNavBarTranslations\.vue$/, replacement: here('./theme/NavBarTranslations.vue') },
        { find: /^.*\/VPNavScreenTranslations\.vue$/, replacement: here('./theme/NavScreenTranslations.vue') },
      ],
    },
  },
})
