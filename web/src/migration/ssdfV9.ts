import type { EditableBody } from '../reader/types.ts'

type Obj = Record<string, unknown>
type Position = 'first_row' | 'first_column' | 'none'
type Interval = { start: number; end: number; until: number }

function check(condition: unknown, message: string): asserts condition {
  if (!condition) throw new RangeError(message)
}

function object(value: unknown): Obj {
  check(value !== null && typeof value === 'object' && Object.getPrototypeOf(value) === Object.prototype,
    'Expected an SSDF object')
  return value as Obj
}

function fields(node: Obj, required: string[], optional: string[] = []) {
  check(required.every(field => Object.hasOwn(node, field)), 'Missing SSDF field')
  check(Object.keys(node).every(field => required.includes(field) || optional.includes(field)), 'Unknown SSDF field')
}

function array(value: unknown): unknown[] {
  check(Array.isArray(value), 'Expected an SSDF array')
  return value
}

function string(value: unknown): asserts value is string {
  check(typeof value === 'string', 'Expected an SSDF string')
}

function optionalString(node: Obj, field: string) {
  if (Object.hasOwn(node, field)) string(node[field])
}

function boolean(value: unknown) {
  check(typeof value === 'boolean', 'Expected an SSDF boolean')
}

function position(value: unknown): Position {
  check(value === 'none' || value === 'first_row' || value === 'first_column', 'Invalid table header position')
  return value
}

function span(value: unknown, max: number): number {
  check(typeof value === 'number' && Number.isInteger(value) && value > 0 && value <= max, 'Invalid table cell span')
  return value
}

function spans(cell: Obj) {
  const h = Object.hasOwn(cell, 'rowspan') ? span(cell.rowspan, 65_534) : 1
  const w = Object.hasOwn(cell, 'colspan') ? span(cell.colspan, 1_000) : 1
  check(h * w <= 65_536, 'Table cell span exceeds its limit')
  return { h, w }
}

function keyBytes(key: string) {
  return Uint8Array.from(atob(key.replace(/-/g, '+').replace(/_/g, '/') + '='), ch => ch.charCodeAt(0))
}

function encodeKey(bytes: Uint8Array) {
  return btoa(String.fromCharCode(...bytes)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '')
}

class Migration {
  readonly keys = new Set<string>()
  readonly tables: Obj[] = []
  private paddingRemaining = 65_536

  readonly version: number

  constructor(version: number) {
    this.version = version
  }

  key(value: unknown) {
    check(typeof value === 'string' && value.length === 11 && /^[A-Za-z0-9_-]{10}[AEIMQUYcgkosw048]$/.test(value),
      'Missing or invalid SSDF node key')
    check(!this.keys.has(value), 'Duplicate SSDF node key')
    this.keys.add(value)
  }

  // Use the v4 padding namespace and byte layout to retain its deterministic
  // keys. Paragraphs have a separate namespace derived from their cell key.
  async generatedKey(domain: string, parent: unknown, col?: number) {
    string(parent)
    const prefix = new TextEncoder().encode(domain + '\0')
    const seed = new Uint8Array(prefix.length + 8 + (col === undefined ? 0 : 8) + 8)
    seed.set(prefix)
    seed.set(keyBytes(parent), prefix.length)
    const view = new DataView(seed.buffer)
    if (col !== undefined) view.setBigUint64(prefix.length + 8, BigInt(col))
    for (let attempt = 0n; ; attempt++) {
      view.setBigUint64(seed.length - 8, attempt)
      const hash = await crypto.subtle.digest('SHA-256', seed)
      const key = encodeKey(new Uint8Array(hash, 0, 8))
      if (!this.keys.has(key)) {
        this.keys.add(key)
        return key
      }
    }
  }

  minimum(version: number) {
    check(this.version >= version, 'Node or field requires a later SSDF version')
  }

  inline(value: unknown, formats: readonly string[] = []) {
    const node = object(value)
    this.key(node.key)
    const type = node.type
    switch (type) {
      case 'text': case 'code':
        fields(node, ['type', 'key', 'text'])
        string(node.text)
        return
      case 'strong': case 'emphasis':
        fields(node, ['type', 'key', 'children'])
        break
      case 'italic': case 'small': case 'strike':
        this.minimum(3)
        fields(node, ['type', 'key', 'children'])
        break
      case 'link':
        this.minimum(2)
        fields(node, ['type', 'key', 'href', 'children'])
        string(node.href)
        break
      case 'ruby':
        this.minimum(7)
        fields(node, ['type', 'key', 'reading', 'children'])
        string(node.reading)
        break
      case 'text_color': case 'background_color':
        this.minimum(7)
        fields(node, ['type', 'key', 'color', 'children'])
        check(typeof node.color === 'string' && node.color.length === 7 && /^#[0-9a-f]{6}$/.test(node.color), 'Invalid SSDF color')
        break
      default: throw new RangeError('Unknown SSDF inline node')
    }
    if (type === 'link' || type === 'ruby' || type === 'text_color' || type === 'background_color') {
      check(!formats.includes(type), 'Nested SSDF inline format')
      formats = [...formats, type]
    }
    for (const child of array(node.children)) this.inline(child, formats)
  }

  block(value: unknown, cell = false) {
    const node = object(value)
    check(!cell || node.type === 'paragraph' || node.type === 'image', 'Invalid table cell child')
    if (node.type === 'table') {
      this.table(node)
      return
    }
    this.key(node.type === 'section' ? node.anchor : node.key)
    switch (node.type) {
      case 'section': {
        fields(node, ['type', 'anchor', 'heading', 'children'])
        const heading = object(node.heading)
        fields(heading, ['level', 'title'])
        span(heading.level, 6)
        string(heading.title)
        break
      }
      case 'paragraph':
        fields(node, ['type', 'key', 'children'])
        array(node.children).forEach(child => this.inline(child))
        return
      case 'quote':
        fields(node, ['type', 'key', 'children'])
        break
      case 'collapse':
        this.minimum(7)
        fields(node, ['type', 'key', 'default_close', 'children'], ['title'])
        boolean(node.default_close)
        optionalString(node, 'title')
        break
      case 'box':
        this.minimum(7)
        fields(node, ['type', 'key', 'kind', 'children'], ['title'])
        check(['plain', 'note', 'tip', 'important', 'warning', 'caution'].some(kind => kind === node.kind), 'Invalid box kind')
        optionalString(node, 'title')
        break
      case 'list':
        fields(node, ['type', 'key', 'ordered', 'children'])
        boolean(node.ordered)
        for (const value of array(node.children)) {
          const item = object(value)
          fields(item, ['type', 'key', 'children'])
          check(item.type === 'list_item', 'Expected a list item')
          this.key(item.key)
          array(item.children).forEach(child => this.block(child))
        }
        return
      case 'code_block':
        this.minimum(2)
        fields(node, ['type', 'key', 'language', 'text'])
        string(node.language)
        string(node.text)
        return
      case 'horizontal_rule':
        this.minimum(6)
        fields(node, ['type', 'key'])
        return
      case 'image': {
        this.minimum(8)
        fields(node, ['type', 'key', 'image_key', 'viewer_enabled', 'alt', 'element_description'], ['thumbnail'])
        check(typeof node.image_key === 'string' && node.image_key.length === 36 && /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(node.image_key),
          'Invalid image key')
        boolean(node.viewer_enabled)
        string(node.alt)
        string(node.element_description)
        if (Object.hasOwn(node, 'thumbnail')) {
          const thumbnail = object(node.thumbnail)
          fields(thumbnail, [], ['height', 'width'])
          check(Object.keys(thumbnail).length, 'Empty image thumbnail')
          optionalString(thumbnail, 'width')
          optionalString(thumbnail, 'height')
        }
        return
      }
      default: throw new RangeError('Unknown SSDF block node')
    }
    array(node.children).forEach(child => this.block(child))
  }

  table(node: Obj) {
    let rows: unknown[]
    if (this.version === 9) {
      fields(node, ['type', 'header', 'body'])
      const header = object(node.header)
      fields(header, ['metadata', 'settings'])
      const metadata = object(header.metadata)
      fields(metadata, ['key'], ['id', 'display_name', 'description'])
      this.key(metadata.key)
      for (const field of ['id', 'display_name', 'description']) optionalString(metadata, field)
      const settings = object(header.settings)
      fields(settings, [], ['header_position'])
      if (Object.hasOwn(settings, 'header_position')) position(settings.header_position)
      const body = object(node.body)
      fields(body, ['rows'])
      rows = array(body.rows)
    } else {
      fields(node, ['type', 'anchor', 'children', ...(this.version >= 4 ? ['header_position'] : [])], ['caption'])
      this.key(node.anchor)
      optionalString(node, 'caption')
      if (this.version >= 4) position(node.header_position)
      rows = array(node.children)
    }
    for (const value of rows) {
      const row = object(value)
      const columnField = this.version === 9 ? 'cols' : 'children'
      fields(row, ['type', 'key', columnField])
      check(row.type === 'table_row', 'Expected a table row')
      this.key(row.key)
      for (const value of array(row[columnField])) {
        const cell = object(value)
        if (this.version === 9 && cell.type === 'dummy') {
          fields(cell, ['type', 'count'])
          span(cell.count, 0xffff_ffff)
          continue
        }
        fields(cell, ['type', 'key', 'children'], this.version < 4 ? ['header'] : ['rowspan', 'colspan'])
        check(cell.type === 'table_cell', 'Expected a table cell')
        this.key(cell.key)
        const children = array(cell.children)
        if (this.version < 4 && Object.hasOwn(cell, 'header')) boolean(cell.header)
        if (this.version >= 4) spans(cell)
        if (this.version === 9) {
          check(children.length, 'Table cell requires a paragraph or image')
          children.forEach(child => this.block(child, true))
        } else children.forEach(child => this.inline(child))
      }
    }
    this.tables.push(node)
  }

  async padLegacy(table: Obj) {
    const rows = array(table.children).map(object)
    let width = 0
    for (const row of rows) width = Math.max(width, array(row.children).length)
    for (const row of rows) {
      this.paddingRemaining -= width - array(row.children).length
      check(this.paddingRemaining >= 0, 'Legacy table padding exceeds document limit')
    }
    let anyHeader = false
    let firstColumn = !(rows.length === 1 && width === 1)
    for (const row of rows) {
      const cells = array(row.children).map(object)
      firstColumn &&= cells.length !== 0
      cells.forEach((cell, col) => {
        const header = cell.header === true
        anyHeader ||= header
        firstColumn &&= header === (col === 0)
        delete cell.header
      })
      for (let col = cells.length; col < width; col++) {
        cells.push({ type: 'table_cell', key: await this.generatedKey('sousarc-ssdf-table-padding-v4', row.key, col), children: [] })
      }
      row.children = cells
    }
    table.header_position = !anyHeader ? 'none' : firstColumn ? 'first_column' : 'first_row'
  }

  async upgradeTable(table: Obj) {
    const v9 = this.version === 9
    const header = v9 ? object(table.header) : {
      metadata: { key: table.anchor, ...(Object.hasOwn(table, 'caption') && { display_name: table.caption }) },
      settings: { header_position: table.header_position },
    }
    const settings = object(header.settings)
    const heading = settings.header_position === undefined ? 'none' : position(settings.header_position)
    if (heading === 'none') delete settings.header_position

    const rows = array(v9 ? object(table.body).rows : table.children).map(object)
    const cols = canonicalGrid(rows, heading, v9)
    for (let i = 0; i < rows.length; i++) {
      for (const cell of cols[i]) {
        if (cell.type === 'dummy') continue
        if (cell.rowspan === 1) delete cell.rowspan
        if (cell.colspan === 1) delete cell.colspan
        if (!v9) {
          cell.children = [{ type: 'paragraph', key: await this.generatedKey('sousarc-ssdf-table-paragraph-v9', cell.key), children: cell.children }]
        }
      }
      delete rows[i].children
      rows[i].cols = cols[i]
    }
    delete table.anchor
    delete table.caption
    delete table.header_position
    delete table.children
    table.header = header
    table.body = { rows }
  }
}

// Track occupied column intervals from earlier rows. Consume each owner at
// the first available coordinate and merge adjacent covered coordinates into
// one dummy. Neither horizontal nor vertical span areas are expanded.
function canonicalGrid(rows: Obj[], heading: Position, v9: boolean): Obj[][] {
  let active: Interval[] = []
  let width = 0
  return rows.map((row, index) => {
    const cells = array(v9 ? row.cols : row.children).map(object)
    const cols: Obj[] = []
    let cursor = 0
    let interval = 0
    const next: Interval[] = active.filter(run => run.until > index + 1)
    function dummy(count: number) {
      if (count === 0) return
      const previous = cols.at(-1)
      if (previous?.type === 'dummy') {
        check(typeof previous.count === 'number', 'Invalid dummy count')
        previous.count += count
        span(previous.count, 0xffff_ffff)
      } else {
        span(count, 0xffff_ffff)
        cols.push({ type: 'dummy', count })
      }
    }
    function covered() {
      while (active[interval]?.start === cursor) {
        const run = active[interval++]
        dummy(run.end - run.start)
        cursor = run.end
      }
    }
    for (const cell of cells) {
      if (cell.type === 'dummy') continue
      covered()
      const { h, w } = spans(cell)
      const end = cursor + w
      check(Number.isSafeInteger(end), 'Table width exceeds exact coordinate range')
      check(index + h <= rows.length, 'Rowspan exceeds table height')
      check(interval === active.length || end <= active[interval].start, 'Colspan overlaps another cell')
      check(!(heading === 'first_row' && index === 0 && h > 1 ||
        heading === 'first_column' && cursor === 0 && w > 1), 'Cell spans both header and data coordinates')
      if (h > 1) next.push({ start: cursor, end, until: index + h })
      cols.push(cell)
      dummy(w - 1)
      cursor = end
    }
    covered()
    check(interval === active.length, 'Uncovered table coordinate')
    if (index === 0) width = cursor
    check(cursor === width, 'Inconsistent table row width')
    if (v9) {
      check(cells.length === cols.length && cells.every((cell, i) =>
        cell.type === cols[i].type && (cell.type !== 'dummy' || cell.count === cols[i].count)),
      'Invalid table dummy coverage')
    }
    active = next.sort((a, b) => a.start - b.start)
    return cols
  })
}

/** Upgrade a keyed stored body or draft without changing the caller's input.
 * Text validation belongs to saving: unfinished draft titles, captions and
 * links must survive migration so the editor can correct them.
 */
export async function upgradeSsdfV9(value: unknown): Promise<EditableBody> {
  const body = object(structuredClone(value))
  fields(body, ['schema_version', 'doc-root'], ['metadata'])
  const version = body.schema_version
  check(typeof version === 'number' && Number.isInteger(version) && version >= 1 && version <= 9, 'Unsupported SSDF version')
  const migration = new Migration(version)
  if (Object.hasOwn(body, 'metadata')) {
    migration.minimum(5)
    const metadata = object(body.metadata)
    fields(metadata, [], ['links'])
    if (Object.hasOwn(metadata, 'links')) {
      for (const value of array(metadata.links)) {
        const link = object(value)
        fields(link, ['href'], ['label'])
        string(link.href)
        optionalString(link, 'label')
      }
    }
  }
  const root = object(body['doc-root'])
  check(root.type === 'section' && object(root.heading).level === 1, 'SSDF doc-root must be a level-1 section')
  migration.block(root)

  // Reserve all original keys first; legacy padding takes precedence over
  // newly inserted paragraphs regardless of where the tables occur.
  if (version < 4) for (const table of migration.tables) await migration.padLegacy(table)
  for (const table of migration.tables) await migration.upgradeTable(table)
  body.schema_version = 9
  return body as unknown as EditableBody
}
