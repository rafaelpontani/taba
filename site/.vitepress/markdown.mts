// markdown-it plugins of the site. doc/ is written to be read on GitHub; these adapt it to the site without changing it.
import type MarkdownIt from 'markdown-it'
import path from 'node:path'
import { REPO_ROOT, pageOfSource, linkOf } from './sections.mts'
import { renderOpenApi } from './openapi.mts'

const REPO = 'https://github.com/rafaelpontani/taba/blob/main/'

// Links in doc/ are relative paths that work on GitHub. A link to another page becomes the page's absolute site path
// (the site moves pages into tab folders, so a relative path no longer reaches them), and when its text is only the
// file name (`06-ring-and-replication.md`) it shows the page title. A link to an image stays (Vite resolves it); any
// other file (AGENTS.md, scripts, connectors) becomes the file on GitHub, at main (the branch the site is built from).
export function repoLinks(md: MarkdownIt) {
  md.core.ruler.push('taba_repo_links', (state) => {
    // env.realPath is the source file; env.path and env.relativePath are already rewritten.
    const source: string | undefined = state.env?.realPath ?? state.env?.path
    if (!source) return
    const dir = path.posix.dirname(path.relative(REPO_ROOT, source).replace(/\\/g, '/'))
    for (const block of state.tokens) {
      const children = block.children ?? []
      children.forEach((token, i) => {
        if (token.type !== 'link_open') return
        const href = token.attrGet('href')
        if (!href || /^([a-z]+:|#|\/)/i.test(href)) return
        const [target, hash] = href.split('#', 2)
        const resolved = path.posix.normalize(path.posix.join(dir, decodeURI(target))).replace(/\/$/, '')
        const anchor = hash ? '#' + hash : ''
        const page = pageOfSource(resolved) ?? pageOfSource(resolved + '/README.md')
        if (page) {
          token.attrSet('href', linkOf(page) + anchor)
          const text = children[i + 1]
          const name = path.posix.basename(target)
          if (text && (text.type === 'text' || text.type === 'code_inline') && children[i + 2]?.type === 'link_close'
              && /\.md$/.test(name) && [name, target, href].includes(text.content)) {
            text.type = 'text'
            text.content = page.title
          }
          return
        }
        if (/^doc\/diagrams\/img\//.test(resolved)) return
        token.attrSet('href', REPO + encodeURI(resolved) + anchor)
      })
    }
  })
}

// The pages are compiled as Vue templates. Code blocks are already left alone (v-pre), but inline code is not, and
// text such as `${{ runner.temp }}` would be read as an expression. Inline code is shown as written.
export function inlineCodeVerbatim(md: MarkdownIt) {
  const render = md.renderer.rules.code_inline!
  md.renderer.rules.code_inline = (tokens, idx, options, env, self) => {
    tokens[idx].attrSet('v-pre', '')
    return render(tokens, idx, options, env, self)
  }
}

// Rewrites of the Markdown source before it is parsed (the page and the search index both go through md.parse).
export function sourceTransforms(md: MarkdownIt) {
  const parse = md.parse.bind(md)
  // CRLF (a Windows checkout with core.autocrlf) would keep the patterns below, written for \n, from matching.
  md.parse = (src, env) => parse(openApiBlocks(codeTabs(src.replace(/\r\n/g, '\n'), env?.realPath ?? '')), env)
}

// A tutorial shows its code once per language. On GitHub it is a sequence of `#### <language>` sections, each with one
// code block, between `<!-- tabs -->` and `<!-- /tabs -->` (comments GitHub does not show); on the site it is one
// block with a tab per language (VitePress `code-group`, which remembers the choice across the page).
export function codeTabs(src: string, file: string) {
  return src.replace(/^<!-- tabs -->\s*\n([\s\S]*?)^<!-- \/tabs -->\s*$/gm, (_all, body: string) => {
    const parts = body.split(/^#### (.+)\n/m)
    if (parts[0].trim() !== '') throw new Error(`${file}: text before the first "#### <language>" of a tabs block`)
    const tabs: string[] = []
    for (let i = 1; i < parts.length; i += 2) {
      const label = parts[i].trim()
      const fence = parts[i + 1].trim().match(/^(`{3,})(\S*)[^\n]*\n([\s\S]*?)\n\1$/)
      if (!fence) throw new Error(`${file}: the tab "${label}" must hold exactly one code block and nothing else`)
      tabs.push(`${fence[1]}${fence[2]} [${label}]\n${fence[3]}\n${fence[1]}`)
    }
    return `::: code-group\n\n${tabs.join('\n\n')}\n\n:::\n`
  })
}

// `<!-- openapi: client -->` in a page of site/pages becomes the reference of openapi/client.json.
function openApiBlocks(src: string) {
  return src.replace(/^<!-- openapi: (\w+) -->\s*$/gm, (_all, name: string) => renderOpenApi(name))
}
