import { baseKeymap, chainCommands, exitCode } from 'prosemirror-commands'
import { history, redo, undo } from 'prosemirror-history'
import { keymap } from 'prosemirror-keymap'
import { EditorState } from 'prosemirror-state'
import type { EditableBody } from '../reader/types.ts'
import { bodyToDoc } from './adapter.ts'
import { framePlugin } from './blockFrames.ts'
import { inlineFormatPlugin } from './inlineFormats.ts'
import { blockCursorPlugin } from './blockCursor.ts'
import { splitCellParagraph } from './cellParagraph.ts'
import { codeBlockArrowKeys } from './codeBlock.ts'
import { inlineCommand, paragraphCommand } from './commands.ts'
import { editorClipboardGuard } from './editorClipboard.ts'
import { editorInputPlugin } from './editorInput.ts'
import { editorTabPlugin } from './editorTab.ts'
import { identityPlugin } from './identity.ts'
import { inlineDeletionPlugin } from './inlineDeletion.ts'
import { listTreePlugin } from './listTree.ts'
import { tableFeedbackPlugin } from './tableFeedback.ts'
import { tableHoverPlugin } from './tableHover.ts'
import { createTablePointerPlugin } from './tablePointer.ts'
import { createTableRangeDragGuard, extendCellRange, tableSelectionPlugin } from './tableSelection.ts'

export function createEditorState(body: EditableBody) {
  return EditorState.create({ doc: bodyToDoc(body), plugins: [
    editorClipboardGuard, history(), framePlugin, inlineFormatPlugin, listTreePlugin, identityPlugin, tableFeedbackPlugin,
    tableSelectionPlugin, createTableRangeDragGuard(), createTablePointerPlugin(), tableHoverPlugin,
    editorTabPlugin, blockCursorPlugin, inlineDeletionPlugin, editorInputPlugin,
    keymap({
      ...codeBlockArrowKeys,
      'Shift-ArrowUp': extendCellRange(-1, 0), 'Shift-ArrowDown': extendCellRange(1, 0),
      'Shift-ArrowLeft': extendCellRange(0, -1), 'Shift-ArrowRight': extendCellRange(0, 1),
      'Mod-z': undo, 'Shift-Mod-z': redo, 'Mod-y': redo,
      'Mod-b': inlineCommand('strong'), 'Mod-i': inlineCommand('italic'), 'Mod-`': inlineCommand('code'),
      'Mod-Enter': chainCommands(splitCellParagraph, exitCode, paragraphCommand),
    }),
    keymap(baseKeymap),
  ] })
}
