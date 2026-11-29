import gui from '../../../../../../doc/review/gui-ownership.json'
import editing from '../../../../../../doc/review/document-editing.json'
import platform from '../../../../../../doc/review/platform-api.json'
import { parseReviewCorpus } from './schema.ts'

// doc/review is the only source of review content; do not copy it into the mock.
export const reviews = parseReviewCorpus([gui, editing, platform])

// 旧版で共有した固定リンクは、統合先か、原典で解決した内容へ案内する。
export const previousAnchors = new Map([
  ['gui-ownership-terminology-scope', 'review-changes'],
  ['gui-ownership-multiple-tabs', 'gui-ownership-navigation-display'],
  ['gui-ownership-uri-navigation', 'gui-ownership-navigation-display'],
  ['document-editing-heading-hierarchy', 'document-editing-ssdf-contract'],
  ['document-editing-node-identity', 'document-editing-prosemirror-adapter'],
  ['document-editing-codemirror-purpose', 'document-editing-prosemirror-adapter'],
  ['document-editing-revision-semantics', 'document-editing-concurrent-update'],
  ['document-editing-dirty-save-unit', 'document-editing-save-lifecycle'],
  ['document-editing-save-recovery', 'document-editing-concurrent-update'],
  ['document-editing-sarcdoc-transfer-research-2', 'document-editing-sarcdoc-transfer'],
  ['platform-api-native-ipc-authority', 'platform-api-web-native-routing'],
  ['platform-api-handle-lifetime', 'feature-platform-api'],
  ['platform-api-public-access-scope', 'platform-api-layer-and-exposure'],
  ['platform-api-authority-credential-content', 'platform-api-service-boundaries'],
  ['platform-api-transfer-names-and-scope', 'platform-api-transfer-envelope'],
  ['platform-api-c-abi-and-msgpack', 'feature-platform-api'],
  ['platform-api-version-boundaries', 'platform-api-transfer-envelope'],
  ['platform-api-declaration-hash', 'feature-platform-api'],
  ['platform-api-session-lifecycle-research-2', 'platform-api-session-lifecycle'],
])
