export type DiffLineKind = 'context' | 'add' | 'del' | 'meta'

export interface DiffLine {
  kind: DiffLineKind
  content: string
  oldNumber: number | null
  newNumber: number | null
}

export interface DiffHunk {
  header: string
  oldStart: number
  oldLines: number
  newStart: number
  newLines: number
  lines: DiffLine[]
}

export type DiffFileStatus =
  | 'added'
  | 'deleted'
  | 'modified'
  | 'renamed'
  | 'binary'

export interface ParsedDiffFile {
  oldPath: string
  newPath: string
  path: string
  status: DiffFileStatus
  added: number
  removed: number
  binary: boolean
  hunks: DiffHunk[]
}

const HUNK_RE = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@(.*)$/

function unquote(path: string): string {
  if (path.startsWith('"') && path.endsWith('"')) {
    return path
      .slice(1, -1)
      .replace(/\\"/g, '"')
      .replace(/\\\\/g, '\\')
  }
  return path
}

function stripPrefix(path: string): string {
  if (path === '/dev/null') return path
  if (path.startsWith('a/') || path.startsWith('b/')) return path.slice(2)
  return path
}

/**
 * Parse a unified Git diff into files, hunks, and numbered lines.
 *
 * The parser is deliberately tolerant: unknown metadata is kept as a `meta`
 * line so a diff from a newer Git version still renders instead of vanishing.
 */
export function parsePatch(patch: string): ParsedDiffFile[] {
  const files: ParsedDiffFile[] = []
  let current: ParsedDiffFile | null = null
  let hunk: DiffHunk | null = null
  let oldNumber = 0
  let newNumber = 0

  const finishHunk = () => {
    if (current && hunk) current.hunks.push(hunk)
    hunk = null
  }

  const finishFile = () => {
    finishHunk()
    if (current) files.push(current)
    current = null
  }

  for (const line of patch.split('\n')) {
    if (line.startsWith('diff --git ')) {
      finishFile()
      const match = line.match(/^diff --git a\/(.+) b\/(.+)$/)
      const oldPath = match ? unquote(match[1]) : ''
      const newPath = match ? unquote(match[2]) : ''
      current = {
        oldPath,
        newPath,
        path: newPath || oldPath,
        status: 'modified',
        added: 0,
        removed: 0,
        binary: false,
        hunks: [],
      }
      continue
    }
    if (!current) continue

    if (line.startsWith('new file mode')) {
      current.status = 'added'
      continue
    }
    if (line.startsWith('deleted file mode')) {
      current.status = 'deleted'
      continue
    }
    if (line.startsWith('rename from ')) {
      current.status = 'renamed'
      current.oldPath = unquote(line.slice('rename from '.length))
      continue
    }
    if (line.startsWith('rename to ')) {
      current.status = 'renamed'
      current.newPath = unquote(line.slice('rename to '.length))
      current.path = current.newPath
      continue
    }
    if (line.startsWith('Binary files ') || line === 'GIT binary patch') {
      current.binary = true
      current.status = 'binary'
      continue
    }
    if (line.startsWith('--- ')) {
      const path = unquote(line.slice(4).trim())
      if (path !== '/dev/null') current.oldPath = stripPrefix(path)
      continue
    }
    if (line.startsWith('+++ ')) {
      const path = unquote(line.slice(4).trim())
      if (path !== '/dev/null') {
        current.newPath = stripPrefix(path)
        current.path = current.newPath
      }
      continue
    }

    const hunkMatch = line.match(HUNK_RE)
    if (hunkMatch) {
      finishHunk()
      const oldStart = Number(hunkMatch[1])
      const oldLines = hunkMatch[2] === undefined ? 1 : Number(hunkMatch[2])
      const newStart = Number(hunkMatch[3])
      const newLines = hunkMatch[4] === undefined ? 1 : Number(hunkMatch[4])
      hunk = {
        header: line,
        oldStart,
        oldLines,
        newStart,
        newLines,
        lines: [],
      }
      oldNumber = oldStart
      newNumber = newStart
      continue
    }
    if (!hunk) continue

    if (line.startsWith('+')) {
      hunk.lines.push({
        kind: 'add',
        content: line.slice(1),
        oldNumber: null,
        newNumber,
      })
      newNumber += 1
      current.added += 1
    } else if (line.startsWith('-')) {
      hunk.lines.push({
        kind: 'del',
        content: line.slice(1),
        oldNumber,
        newNumber: null,
      })
      oldNumber += 1
      current.removed += 1
    } else if (line.startsWith(' ')) {
      hunk.lines.push({
        kind: 'context',
        content: line.slice(1),
        oldNumber,
        newNumber,
      })
      oldNumber += 1
      newNumber += 1
    } else if (line.startsWith('\\')) {
      hunk.lines.push({
        kind: 'meta',
        content: line,
        oldNumber: null,
        newNumber: null,
      })
    } else if (line !== '') {
      hunk.lines.push({
        kind: 'meta',
        content: line,
        oldNumber: null,
        newNumber: null,
      })
    }
  }

  finishFile()
  return files
}

const LANGUAGE_BY_EXTENSION: Record<string, string> = {
  ts: 'tsx',
  tsx: 'tsx',
  js: 'jsx',
  jsx: 'jsx',
  mjs: 'jsx',
  cjs: 'jsx',
  json: 'json',
  jsonc: 'json',
  css: 'css',
  scss: 'css',
  sass: 'css',
  less: 'css',
  html: 'markup',
  htm: 'markup',
  xml: 'markup',
  svg: 'markup',
  vue: 'markup',
  svelte: 'markup',
  md: 'markdown',
  mdx: 'markdown',
  py: 'python',
  rs: 'rust',
  go: 'go',
  kt: 'kotlin',
  kts: 'kotlin',
  swift: 'swift',
  c: 'c',
  h: 'c',
  cpp: 'cpp',
  cc: 'cpp',
  cxx: 'cpp',
  hpp: 'cpp',
  java: 'clike',
  cs: 'clike',
  php: 'clike',
  sh: 'plain',
  bash: 'plain',
  zsh: 'plain',
  yml: 'yaml',
  yaml: 'yaml',
  toml: 'plain',
  sql: 'sql',
  graphql: 'graphql',
  gql: 'graphql',
}

/** Best-effort Prism language for a file path. */
export function languageForPath(path: string): string {
  const name = path.split('/').pop()?.toLowerCase() ?? ''
  if (name === 'dockerfile' || name === 'makefile') return 'plain'
  const extension = name.includes('.') ? name.split('.').pop()! : ''
  return LANGUAGE_BY_EXTENSION[extension] ?? 'plain'
}

export interface SplitRow {
  left: DiffLine | null
  right: DiffLine | null
}

/**
 * Pair deletions and additions for a side-by-side view.
 *
 * A run of deletions followed by a run of additions is paired index by index,
 * which is what GitHub does. Unpaired lines get an empty cell on the other
 * side so the two columns stay aligned.
 */
export function pairHunkLines(lines: DiffLine[]): SplitRow[] {
  const rows: SplitRow[] = []
  let index = 0
  while (index < lines.length) {
    const line = lines[index]
    if (line.kind === 'context') {
      rows.push({ left: line, right: line })
      index += 1
      continue
    }
    if (line.kind === 'del') {
      const deletions: DiffLine[] = []
      while (index < lines.length && lines[index].kind === 'del') {
        deletions.push(lines[index])
        index += 1
      }
      const additions: DiffLine[] = []
      while (index < lines.length && lines[index].kind === 'add') {
        additions.push(lines[index])
        index += 1
      }
      const count = Math.max(deletions.length, additions.length)
      for (let offset = 0; offset < count; offset += 1) {
        rows.push({
          left: deletions[offset] ?? null,
          right: additions[offset] ?? null,
        })
      }
      continue
    }
    if (line.kind === 'add') {
      rows.push({ left: null, right: line })
      index += 1
      continue
    }
    rows.push({ left: line, right: line })
    index += 1
  }
  return rows
}
