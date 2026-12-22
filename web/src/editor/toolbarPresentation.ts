import { toolbarCommands, type ToolbarCommandId } from './toolbarCommands.ts'

const hints = {
  heading: '見出しのレベルを選択',
  paragraph: '段落として編集',
  ruby: '選択文字のルビを設定・解除',
  text_color: '文字色を設定・解除',
  background_color: '文字の背景色を設定・解除',
  collapse: '開閉できる範囲を挿入',
  box: '囲み枠を挿入',
  italic: '斜体を適用',
  bold: '太字を適用',
  small: '小字を適用',
  strike: '打ち消し線を適用',
  emphasis: '傍点を適用',
  'bullet-list': '箇条書きにする',
  'ordered-list': '番号付きリストにする',
  quote: '引用にする',
  'external-link': '外部リンクを設定',
  'internal-link': '文書や見出しを検索して内部リンクを設定',
  'inline-code': '行内コードを適用',
  undo: '直前の本文操作を取り消す',
  redo: '取り消した本文操作をやり直す',
  'insert-table': '表を挿入',
  'code-block': 'コードブロックを挿入',
  'horizontal-rule': '水平線を挿入',
  image: '登録済みの画像を挿入',
  'reference-export': '自文書の範囲に名前を付ける',
  'reference-exports': '輸出の名前や範囲を変更・解除',
  'reference-usages': '保存済みの自文書を輸入・取寄している箇所を確認',
  'reference-import': '別文書の輸出を挿入',
  'reference-retrieve': '別文書の原文から範囲を選んで挿入',
  'reference-index': '自文書または別文書の見出しから目次を作成',
  'reference-snippet': '別文書から出典付きの抜粋を挿入',
  'reference-open': '選択中の参照の元文書を開く',
  'reference-refresh': '参照先を読み直す',
  'reference-edit': '選択中の参照の指定を変更',
  'reference-remove': '選択中の参照を削除',
  'inline-function': '本文の段落内に計算結果を挿入',
  'block-function': '独立した段落や箇条書きとして計算結果を挿入',
  'formula-insert': '選択中のデータセルに式を設定',
  'formula-edit': '選択中の関数または関数セルの式を編集',
  'formula-restore': '式を文字列として通常セルに戻す',
  'row-add': '選択した行の下に行を追加',
  'row-remove': '選択した行を削除',
  'col-add': '選択した列の右に列を追加',
  'col-remove': '選択した列を削除',
  'header-position': '表のヘッダの位置を選択',
  'cell-merge': '選択したセルを結合',
  'cell-split': 'セルの結合を解除',
  caption: '表題を編集',
  'caption-remove': '表題を削除',
} satisfies Record<ToolbarCommandId, string>

type Sample = 'italic' | 'bold' | 'small' | 'strike' | 'emphasis'
type Presentation = { text: string; hint: string; sample?: Sample }

export function getToolbarPresentation(id: ToolbarCommandId, groupLabel?: string): Presentation {
  const hint = hints[id]
  switch (id) {
    case 'italic': case 'bold': case 'small': case 'strike': case 'emphasis':
      return { hint, text: 'A', sample: id }
    case 'undo': case 'redo':
      return { hint, text: toolbarCommands[id].symbol }
    case 'insert-table':
      if (groupLabel === 'テーブル') return { hint, text: '表' }
      break
    case 'row-add': case 'row-remove':
      if (groupLabel === '行') return { hint, text: id === 'row-add' ? '追加' : '削除' }
      break
    case 'col-add': case 'col-remove':
      if (groupLabel === '列') return { hint, text: id === 'col-add' ? '追加' : '削除' }
      break
  }
  return { hint, text: toolbarCommands[id].label }
}
