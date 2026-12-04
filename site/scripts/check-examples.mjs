// The tutorials (doc/<language>/47 to 51) show the programs of connectors/*/examples/ as they are: each code block
// between `<!-- tabs -->` and `<!-- /tabs -->` that names an example file in its first lines (the file's own header
// comment) must hold exactly that file, the one connectors/examples/run.sh runs against a real node. And every example
// file must be shown in every language folder, so none is tested without being read.
//
//   node site/scripts/check-examples.mjs          # fails on a difference
//   node site/scripts/check-examples.mjs --fix    # writes the files into the pages
import fs from 'node:fs'
import path from 'node:path'

const root = path.resolve(import.meta.dirname, '../..')
const fix = process.argv.includes('--fix')
const EXAMPLE = /(connectors\/[\w./-]*examples\/[\w./-]+\.(?:sh|cs|java|js|py|rs|go|php|rb))/

const problems = []
const shown = new Map() // example file -> set of languages

function examples(dir, out = []) {
  if (!fs.existsSync(dir)) return out
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name)
    const rel = path.relative(root, full).replace(/\\/g, '/')
    if (entry.isDirectory()) {
      if (!['bin', 'obj', 'target', 'node_modules'].includes(entry.name)) examples(full, out)
    } else if (new RegExp(EXAMPLE.source + '$').test(rel)) out.push(rel)
  }
  return out
}
const all = [
  ...examples(path.join(root, 'connectors/examples/curl')),
  ...['csharp', 'java', 'node', 'python', 'go', 'php', 'ruby'].flatMap((l) => examples(path.join(root, 'connectors', l, 'examples'))),
  ...examples(path.join(root, 'connectors/rust/client/examples')),
]

const languages = fs.readdirSync(path.join(root, 'doc')).filter((d) => /^[a-z]{2}-[A-Z]{2}$/.test(d))
for (const language of languages) {
  for (const name of fs.readdirSync(path.join(root, 'doc', language)).filter((f) => f.endsWith('.md'))) {
    const file = path.join(root, 'doc', language, name)
    // CRLF (a Windows checkout with core.autocrlf) would keep the block patterns, written for \n, from matching.
    const text = fs.readFileSync(file, 'utf8').replace(/\r\n/g, '\n')
    let changed = false
    const out = text.replace(/^<!-- tabs -->\s*\n[\s\S]*?^<!-- \/tabs -->\s*$/gm, (block) =>
      block.replace(/^(`{3,})(\S*)\n([\s\S]*?)\n\1$/gm, (fence, ticks, lang, body) => {
        const example = body.split('\n').slice(0, 2).join('\n').match(EXAMPLE)?.[1]
        if (!example) return fence
        if (!fs.existsSync(path.join(root, example))) {
          problems.push(`doc/${language}/${name}: shows ${example}, which does not exist`)
          return fence
        }
        if (!shown.has(example)) shown.set(example, new Set())
        shown.get(example).add(language)
        const content = fs.readFileSync(path.join(root, example), 'utf8').replace(/\r\n/g, '\n').replace(/\n+$/, '')
        if (content === body) return fence
        if (fix) {
          changed = true
          return `${ticks}${lang}\n${content}\n${ticks}`
        }
        problems.push(`doc/${language}/${name}: the block of ${example} differs from the file (node site/scripts/check-examples.mjs --fix)`)
        return fence
      }),
    )
    if (changed) fs.writeFileSync(file, out)
  }
}

for (const example of all) {
  const missing = languages.filter((l) => !shown.get(example)?.has(l))
  if (missing.length) problems.push(`${example}: not shown in doc/${missing.join(', doc/')}`)
}

console.log(`${all.length} example files, ${languages.length} languages`)
if (problems.length) {
  for (const p of problems) console.log('  ' + p)
  process.exit(1)
}
console.log('ok: the tutorials show the example files as they are')
