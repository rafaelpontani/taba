# Documentation site

The site at **[rafaelpontani.github.io/taba](https://rafaelpontani.github.io/taba/)**, built by [VitePress](https://vitepress.dev/) from the documentation in [`doc/`](../doc/README.md), which stays the source and stays readable on GitHub. English is at the root, Portuguese under `/taba/pt-BR/`. Rules and design: [doc/en-US/24-conventions.md](../doc/en-US/24-conventions.md#documentation-site) (Portuguese: [doc/pt-BR/24-convencoes.md](../doc/pt-BR/24-convencoes.md#site-da-documentação)); publication: [doc/en-US/27-ci-cd.md](../doc/en-US/27-ci-cd.md#documentation-site).

## Run it

Node 22 or later.

```
cd site
npm ci                  # the exact versions of package-lock.json
npm run dev             # http://localhost:5173/taba/, reloads as doc/ changes
npm run build           # .vitepress/dist; fails on a missing page, a page in no menu or a template error
npm run preview         # serves the build at http://localhost:4173/taba/
npm run check           # every internal link, anchor and image of the build exists
npm run check-examples  # the tutorials show the programs of connectors/*/examples/ as they are
```

`node scripts/check-examples.mjs --fix` copies the example programs into the tutorials (both languages). The programs themselves run against a node with `connectors/examples/run.sh` (Docker).

On Windows, run the build from a folder whose drive letter is uppercase (`C:\`): with `c:\`, as the VS Code terminal opens, VitePress fails in `resolvePageImports`. `cmd //c "cd /d C:\path\to\taba\site && npx vitepress build"` works from Git Bash.

## Layout

| Path | What |
|---|---|
| `.vitepress/config.mts` | The site: `srcDir` is the repository root (only `doc/` and `site/pages/` are read), locales, search, the files copied next to the pages (`llms.txt`, `openapi/*.json`) |
| `.vitepress/sections.mts` | The single table of tabs and menus: which tab owns each page (its URL) and the groups of each menu, by the `NN` prefix. **A new document of `doc/` goes in a group here**, or the build fails |
| `.vitepress/markdown.mts` | Plugins: links between documents become site links (with the page title instead of a file name), links outside `doc/` go to GitHub, `<!-- tabs -->` blocks become code tabs, `<!-- openapi: x -->` becomes the API reference |
| `.vitepress/openapi.mts` | The API reference rendered from `openapi/client.json` and `openapi/monitoring.json` |
| `.vitepress/theme/` | Colours, the metadata badge (status, verified on, sources), the language switcher that pairs pages by prefix, the code tab remembered across pages |
| `pages/<language>/` | The pages that exist only on the site: the home and the two API pages |
| `public/` | The logo |
| `scripts/` | `check-dist.mjs` and `check-examples.mjs` |

Nothing is published from a pull request: `docs-site.yml` publishes `main` only.
