// Insert text nodes only. Clipboard/drop HTML is never admitted to the draft DOM.
export function insertPlainText(host: HTMLElement, text: string) {
  const selection = host.ownerDocument.getSelection()
  if (!selection || !text) return
  const range = selection.rangeCount > 0 ? selection.getRangeAt(0) : host.ownerDocument.createRange()
  if (!host.contains(range.commonAncestorContainer)) {
    range.selectNodeContents(host)
    range.collapse(false)
  }
  range.deleteContents()
  const node = host.ownerDocument.createTextNode(text)
  range.insertNode(node)
  range.setStartAfter(node)
  range.collapse(true)
  selection.removeAllRanges()
  selection.addRange(range)
}
