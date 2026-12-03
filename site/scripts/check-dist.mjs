// Checks the built site (.vitepress/dist): every internal link points to a page that exists and, when it has an
// anchor, to an id in that page; every image exists. VitePress already fails on a missing page, but not on a missing
// anchor or image. Usage: node scripts/check-dist.mjs [dist folder]
import fs from 'node:fs'
import path from 'node:path'

const dist = path.resolve(process.argv[2] ?? new URL('../.vitepress/dist', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1'))
const base = '/taba/'

const pages = new Map() // file path -> html
const walk = (dir) => {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name)
    if (entry.isDirectory()) walk(full)
    else if (entry.name.endsWith('.html')) pages.set(full, fs.readFileSync(full, 'utf8'))
  }
}
walk(dist)

const ids = new Map()
const idsOf = (file) => {
  if (!ids.has(file)) {
    const set = new Set()
    for (const m of pages.get(file).matchAll(/\sid="([^"]+)"/g)) set.add(decodeEntities(m[1]))
    ids.set(file, set)
  }
  return ids.get(file)
}
const decodeEntities = (s) => s.replace(/&amp;/g, '&').replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&lt;/g, '<').replace(/&gt;/g, '>')

// The file a site URL is served from, as GitHub Pages does with cleanUrls.
const fileOf = (urlPath) => {
  let rel = decodeURIComponent(urlPath.slice(base.length))
  const candidates = rel === '' || rel.endsWith('/') ? [rel + 'index.html'] : [rel, rel + '.html', rel + '/index.html']
  for (const c of candidates) {
    const full = path.join(dist, c)
    if (fs.existsSync(full) && fs.statSync(full).isFile()) return full
  }
  return null
}

const problems = []
let links = 0
let anchors = 0
let images = 0
for (const [file, html] of pages) {
  if (file.endsWith('404.html')) continue
  const page = path.relative(dist, file)
  // Only the page content: the theme's navigation is not ours to check.
  const content = html.match(/<main[\s\S]*<\/main>/)?.[0] ?? ''
  for (const m of content.matchAll(/<a\s[^>]*href="([^"]+)"/g)) {
    const href = decodeEntities(m[1])
    if (/^[a-z]+:/i.test(href)) continue
    links++
    const [target, hash] = href.split('#', 2)
    const pageUrl = base + page.replace(/\\/g, '/').replace(/(index)?\.html$/, '')
    const resolved = new URL(target, 'http://site' + pageUrl).pathname
    const targetFile = target === '' ? file : resolved.startsWith(base) ? fileOf(resolved) : null
    if (!targetFile) {
      problems.push(`${page}: link to a page that does not exist: ${href}`)
      continue
    }
    if (hash) {
      anchors++
      if (!idsOf(targetFile).has(decodeURIComponent(hash))) problems.push(`${page}: anchor not found: ${href}`)
    }
  }
  for (const m of content.matchAll(/<img\s[^>]*src="([^"]+)"/g)) {
    const src = decodeEntities(m[1])
    if (/^[a-z]+:/i.test(src)) continue
    images++
    if (!src.startsWith(base) || !fs.existsSync(path.join(dist, decodeURIComponent(src.slice(base.length))))) {
      problems.push(`${page}: image not found: ${src}`)
    }
  }
}

console.log(`${pages.size} pages, ${links} internal links (${anchors} with an anchor), ${images} images`)
if (problems.length) {
  for (const p of problems) console.log('  ' + p)
  console.log(`${problems.length} problem(s)`)
  process.exit(1)
}
console.log('ok')
