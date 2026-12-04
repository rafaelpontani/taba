// The API reference of the site, written as Markdown from the OpenAPI documents that the server generates from its
// routes (openapi/client.json and openapi/monitoring.json, checked by crates/taba-node/tests/openapi.rs). Being
// Markdown, it gets the outline, the search and the anchors of every other page. The text is the English of the
// documents: the server is the source.
import fs from 'node:fs'
import path from 'node:path'
import GithubSlugger from 'github-slugger'
import { REPO_ROOT } from './sections.mts'

type Schema = Record<string, any>
const METHODS = ['get', 'post', 'put', 'patch', 'delete']

const cell = (s: unknown) =>
  String(s ?? '')
    .replace(/\r?\n/g, ' ')
    .replace(/\|/g, '\\|')
    .replace(/</g, '&lt;')
    .trim()
const block = (s: unknown) => String(s ?? '').replace(/</g, '&lt;').trim()
const slug = (s: string) => new GithubSlugger().slug(s)

function typeOf(schema: Schema | undefined): string {
  if (!schema) return ''
  if (schema.$ref) {
    const name = schema.$ref.split('/').pop()
    return `[${name}](#${slug(name)})`
  }
  for (const key of ['oneOf', 'anyOf', 'allOf']) {
    if (schema[key]) return schema[key].map(typeOf).join(key === 'allOf' ? ' & ' : ' \\| ')
  }
  const types: string[] = Array.isArray(schema.type) ? schema.type : schema.type ? [schema.type] : []
  const shown = types.map((t) => {
    if (t === 'array') return `${typeOf(schema.items) || 'any'}[]`
    if (t === 'object' && schema.additionalProperties && typeof schema.additionalProperties === 'object') {
      return `map of ${typeOf(schema.additionalProperties)}`
    }
    return t + (schema.format ? ` (${schema.format})` : '')
  })
  let text = shown.join(' \\| ') || 'any'
  if (schema.enum) text += ': ' + schema.enum.map((v: unknown) => `\`${v}\``).join(', ')
  return text
}

function bodyType(content: Record<string, { schema?: Schema }> | undefined) {
  if (!content) return ''
  return Object.entries(content)
    .map(([type, { schema }]) => `\`${type}\`${schema ? ' ' + typeOf(schema) : ''}`)
    .join(', ')
}

export function renderOpenApi(name: string): string {
  const file = path.join(REPO_ROOT, 'openapi', `${name}.json`)
  const spec = JSON.parse(fs.readFileSync(file, 'utf8'))
  const out: string[] = []
  out.push(block(spec.info?.description), '')
  out.push(
    `Version ${spec.info?.version}. Download: [\`${name}.json\`](https://github.com/rafaelpontani/taba/blob/main/openapi/${name}.json) (OpenAPI ${spec.openapi}).`,
    '',
  )

  const tags: { name: string; description?: string }[] = spec.tags ?? []
  const byTag = new Map<string, string[]>(tags.map((t) => [t.name, []]))
  for (const [route, item] of Object.entries<Record<string, Schema>>(spec.paths)) {
    for (const method of METHODS) {
      const op = item[method]
      if (!op) continue
      const tag = op.tags?.[0] ?? 'Other'
      if (!byTag.has(tag)) byTag.set(tag, [])
      const lines: string[] = []
      lines.push(`### \`${method.toUpperCase()} ${route}\``, '')
      if (op.summary) lines.push(block(op.summary), '')
      if (op.description) lines.push(block(op.description), '')
      const params: Schema[] = [...(item.parameters ?? []), ...(op.parameters ?? [])]
      if (params.length) {
        lines.push('| Parameter | In | Type | Required | Description |', '|---|---|---|---|---|')
        for (const p of params) {
          lines.push(`| \`${p.name}\` | ${p.in} | ${typeOf(p.schema)} | ${p.required ? 'yes' : 'no'} | ${cell(p.description)} |`)
        }
        lines.push('')
      }
      if (op.requestBody) {
        lines.push(`**Request body**${op.requestBody.required ? '' : ' (optional)'}: ${bodyType(op.requestBody.content)}`, '')
        if (op.requestBody.description) lines.push(block(op.requestBody.description), '')
      }
      lines.push('| Status | Description | Body |', '|---|---|---|')
      for (const [status, response] of Object.entries<Schema>(op.responses ?? {})) {
        lines.push(`| ${status} | ${cell(response.description)} | ${bodyType(response.content)} |`)
      }
      lines.push('')
      byTag.get(tag)!.push(lines.join('\n'))
    }
  }
  for (const [tag, ops] of byTag) {
    if (!ops.length) continue
    out.push(`## ${tag}`, '')
    const description = tags.find((t) => t.name === tag)?.description
    if (description) out.push(block(description), '')
    out.push(...ops)
  }

  const schemas: Record<string, Schema> = spec.components?.schemas ?? {}
  if (Object.keys(schemas).length) {
    out.push('## Schemas', '')
    for (const [schemaName, schema] of Object.entries(schemas)) {
      out.push(`### ${schemaName}`, '')
      if (schema.description) out.push(block(schema.description), '')
      const props: Record<string, Schema> = schema.properties ?? {}
      const required = new Set<string>(schema.required ?? [])
      if (Object.keys(props).length) {
        out.push('| Field | Type | Required | Description |', '|---|---|---|---|')
        for (const [prop, ps] of Object.entries(props)) {
          out.push(`| \`${prop}\` | ${typeOf(ps)} | ${required.has(prop) ? 'yes' : 'no'} | ${cell(ps.description)} |`)
        }
        out.push('')
      } else {
        out.push(`Type: ${typeOf(schema)}`, '')
      }
    }
  }
  return out.join('\n')
}
