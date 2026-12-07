import { baseKeymap, chainCommands, createParagraphNear, exitCode, liftEmptyBlock, newlineInCode, splitBlockKeepMarks } from 'prosemirror-commands'
import { history, redo, undo } from 'prosemirror-history'
import { keymap } from 'prosemirror-keymap'
import { liftListItem, sinkListItem, splitListItemKeepMarks } from 'prosemirror-schema-list'
import { EditorState } from 'prosemirror-state'
import type { EditableBody } from '../reader/types.ts'
import { bodyToDoc } from './adapter.ts'
import { codeBlockArrowKeys } from './codeBlock.ts'
import { inlineCommand, nextCell, paragraphCommand } from './commands.ts'
import { identityPlugin } from './identity.ts'
import { tableFeedbackPlugin } from './tableFeedback.ts'
import { extendCellRange, tableSelectionPlugin } from './tableSelection.ts'
import { schema } from './schema.ts'

export function createEditorState(body: EditableBody) {
  const item = schema.nodes.list_item
  return EditorState.create({ doc: bodyToDoc(body), plugins: [
    identityPlugin, tableFeedbackPlugin, tableSelectionPlugin, history(),
    keymap({
      ...codeBlockArrowKeys,
      'Shift-ArrowUp': extendCellRange(-1, 0), 'Shift-ArrowDown': extendCellRange(1, 0),
      'Shift-ArrowLeft': extendCellRange(0, -1), 'Shift-ArrowRight': extendCellRange(0, 1),
      'Mod-z': undo, 'Shift-Mod-z': redo, 'Mod-y': redo,
      'Mod-b': inlineCommand('strong'), 'Mod-i': inlineCommand('italic'), 'Mod-`': inlineCommand('code'),
      Tab: chainCommands(nextCell(1), sinkListItem(item)), 'Shift-Tab': chainCommands(nextCell(-1), liftListItem(item)),
      Enter: chainCommands(newlineInCode, splitListItemKeepMarks(item), createParagraphNear, liftEmptyBlock, splitBlockKeepMarks),
      'Mod-Enter': chainCommands(exitCode, paragraphCommand),
    }),
    keymap(baseKeymap),
  ] })
}
