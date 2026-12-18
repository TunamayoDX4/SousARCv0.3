import type { HeaderPosition } from './types.ts'

export interface TableDetails {
  id: string
  displayName: string
  description: string
  headerPosition: HeaderPosition
}

export const tableHeaderLabels: Record<HeaderPosition, string> = {
  none: 'なし', first_row: '先頭行', first_column: '先頭列',
}

export const tableNameLimit = 60
export const tableDescriptionLimit = 300

export function tableDetailsIssue(details: TableDetails, nameUnits: number, descriptionUnits: number, otherIds: ReadonlySet<string>) {
  const { id, displayName, description } = details
  if (id && !/^[A-Za-z0-9_-]{1,32}$/.test(id)) return 'IDは半角英数字、ハイフン、アンダースコア1〜32文字で入力してください。'
  if (id && otherIds.has(id)) return '文書内に同じ表のIDがあります。'
  if (displayName && (/^\p{White_Space}+$/u.test(displayName) || /[\p{Cc}\u2028\u2029]/u.test(displayName))) {
    return '表示名は空白のみや制御文字を含まない1行で入力してください。'
  }
  if (description && (/^\p{White_Space}+$/u.test(description) || /\p{Cc}/u.test(description.replace(/[\t\n\r]/g, '')))) {
    return '説明は空白のみやタブ・改行以外の制御文字を含まないように入力してください。'
  }
  if (nameUnits > tableNameLimit) return '表示名は半角換算60以内で入力してください。'
  if (descriptionUnits > tableDescriptionLimit) return '説明は半角換算300以内で入力してください。'
  return ''
}
