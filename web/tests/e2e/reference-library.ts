import { expect, type Page } from '@playwright/test'
import { randomBytes, randomUUID } from 'node:crypto'
import { readFileSync } from 'node:fs'
import type { EditableBody, SectionNode } from '../../src/reader/types.ts'
import { editPath, life, money, postDocument, snapshot } from './editor-library.ts'

export const nodeKey = () => randomBytes(8).toString('base64url')
export const exportId = '01900123-4567-7000-8000-000000000011'
export const sourceText = '北窓隊の青葉'
export const displayNumber = '24690'
export const expression = '12345 * 2'

export const bodyFunctionFixture = (): EditableBody => JSON.parse(readFileSync(
  new URL('../../../crates/ssdf/tests/fixtures/body-functions.json', import.meta.url), 'utf8'))

export async function replaceBody(page: Page, key: string, body: EditableBody) {
  const { revision } = await snapshot(page, key)
  expect(await postDocument(page, editPath(key), 'update', {
    request_id: randomUUID(), base_revision: revision, body,
  })).toBe(200)
}

export async function seedTableImport(page: Page) {
  const source: EditableBody = JSON.parse(readFileSync(
    new URL('../../../crates/ssdf/tests/fixtures/table-functions.json', import.meta.url), 'utf8'))
  const imported = nodeKey()
  const reader: EditableBody = {
    schema_version: 11,
    'doc-root': { type: 'section', anchor: nodeKey(), heading: { level: 1, title: '成績表' }, children: [
      { type: 'block_reference', key: imported, ref: {
        kind: 'import', document: life.key, export_id: source.metadata!.exports![0].id,
      } },
    ] },
  }
  await replaceBody(page, life.key, source)
  await replaceBody(page, money.key, reader)
  return { source, reader, imported }
}

export async function seedReferences(page: Page, sourceKey = life.key, writeDestination = true) {
  const anchor = nodeKey(), table = nodeKey(), index = nodeKey(), imported = nodeKey(), snippet = nodeKey(), retrieved = nodeKey()
  const section: SectionNode<true> = {
    type: 'section', anchor, heading: { level: 2, title: '北の港' },
    children: [
      { type: 'paragraph', key: nodeKey(), children: [{ type: 'text', key: nodeKey(), text: sourceText }] },
      { type: 'table', header: { metadata: { key: table, display_name: '支度金' }, settings: {} },
        body: { rows: [{ type: 'table_row', key: nodeKey(), cols: [
          { type: 'function_cell', key: nodeKey(), formula: { language_version: 1, source: expression } },
        ] }] } },
    ],
  }
  const source: EditableBody = {
    schema_version: 11,
    'doc-root': { type: 'section', anchor: nodeKey(), heading: { level: 1, title: '人物設定' }, children: [section] },
    metadata: { exports: [{ id: exportId, name: '隊員の資料', target: { kind: 'section', key: anchor } }] },
  }
  const destination: EditableBody = {
    schema_version: 11,
    'doc-root': { type: 'section', anchor: nodeKey(), heading: { level: 1, title: '第一章' }, children: [
      { type: 'block_reference', key: index, ref: { kind: 'index', open: 2 } },
      { type: 'section', anchor, heading: { level: 2, title: '出発' }, children: [
        { type: 'block_reference', key: imported, ref: { kind: 'import', document: sourceKey, export_id: exportId } },
        { type: 'block_reference', key: retrieved, ref: { kind: 'retrieve', document: sourceKey, target: { kind: 'table', key: table } } },
        { type: 'block_reference', key: snippet, ref: { kind: 'snippet', document: sourceKey, mode: 'sections', query: '人物 港' } },
      ] },
    ] },
  }
  await replaceBody(page, sourceKey, source)
  if (writeDestination) await replaceBody(page, money.key, destination)
  return { source, destination, imported, retrieved, snippet, anchor, table, index }
}

export async function seedLinkedInputs(page: Page) {
  const load = (name: string): EditableBody => JSON.parse(readFileSync(
    new URL('../../../crates/ssdf/tests/fixtures/' + name + '.json', import.meta.url), 'utf8'))
  const source = load('table-functions')
  source.schema_version = 13
  source.metadata!.exports![0].target = { kind: 'cell', table: 'report0000A', key: 'totalCell0A' }
  const reader: EditableBody = JSON.parse(JSON.stringify(load('linked-inputs'))
    .replaceAll('01900123-4567-7000-8000-000000000002', life.key))
  await replaceBody(page, life.key, source)
  await replaceBody(page, money.key, reader)
  return { source, reader }
}

export async function seedDirectInputs(page: Page) {
  const source = bodyFunctionFixture()
  source.metadata = { exports: [{
    id: '01900123-4567-7000-8000-000000000003', name: '合計',
    target: { kind: 'result', region: 'region0000A', output: 'output0000A' },
  }] }
  const reader: EditableBody = JSON.parse(readFileSync(
    new URL('../../../crates/ssdf/tests/fixtures/direct-inputs.json', import.meta.url), 'utf8')
    .replaceAll('01900123-4567-7000-8000-000000000002', life.key))
  await replaceBody(page, life.key, source)
  await replaceBody(page, money.key, reader)
  return { source, reader }
}
