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
import { schema } from './schema.ts'

export function createEditorState(body: EditableBody) {
  const item = schema.nodes.list_item
  return EditorState.create({ doc: bodyToDoc(body), plugins: [
    identityPlugin, history(),
    keymap({
      ...codeBlockArrowKeys,
      'Mod-z': undo, 'Shift-Mod-z': redo, 'Mod-y': redo,
      'Mod-b': inlineCommand('strong'), 'Mod-i': inlineCommand('emphasis'), 'Mod-`': inlineCommand('code'),
      Tab: chainCommands(nextCell(1), sinkListItem(item)), 'Shift-Tab': chainCommands(nextCell(-1), liftListItem(item)),
      Enter: chainCommands(newlineInCode, splitListItemKeepMarks(item), createParagraphNear, liftEmptyBlock, splitBlockKeepMarks),
      'Mod-Enter': chainCommands(exitCode, paragraphCommand),
    }),
    keymap(baseKeymap),
  ] })
}
