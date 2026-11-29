# Graph Report - v0.3-gui_and_feature-mockup  (2026-11-24)

## Corpus Check
- 71 files · ~26,037 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 17 file(s) not represented in the graph (top: .css 11, (none) 4, .toml 2)

## Summary
- 349 nodes · 702 edges · 13 communities (12 shown, 1 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 29 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `b533563e`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- types.ts
- compilerOptions
- package.json
- compilerOptions
- App.tsx
- document.ts
- SplitLayout
- .oxlintrc.json
- NotificationWidget.tsx
- tsconfig.json
- helpers.ts
- bindTooltipEvents
- ReviewPage.tsx

## God Nodes (most connected - your core abstractions)
1. `compilerOptions` - 19 edges
2. `react` - 17 edges
3. `bindTooltipEvents()` - 15 edges
4. `compilerOptions` - 15 edges
5. `readObject()` - 14 edges
6. `SplitLayout()` - 14 edges
7. `@playwright/test` - 12 edges
8. `loadWorkshop()` - 11 edges
9. `documentKey()` - 11 edges
10. `ReviewPage()` - 11 edges

## Surprising Connections (you probably didn't know these)
- `scheduleUpdate()` --indirect_call--> `update()`  [INFERRED]
  src/static-doc/mock/sousarc-v3-mock/src/app/notifications/NotificationWidget.tsx → src/static-doc/mock/sousarc-v3-mock/src/app/ui/TooltipLayer.tsx
- `DocNavProps` --references--> `WorkshopDocuments`  [EXTRACTED]
  src/static-doc/mock/sousarc-v3-mock/src/app/DocNav.tsx → src/static-doc/mock/sousarc-v3-mock/src/app/documents/types.ts
- `PageMainProps` --references--> `DocumentTarget`  [EXTRACTED]
  src/static-doc/mock/sousarc-v3-mock/src/app/PageMain.tsx → src/static-doc/mock/sousarc-v3-mock/src/app/documents/types.ts
- `DocTreeProps` --references--> `BookDocument`  [EXTRACTED]
  src/static-doc/mock/sousarc-v3-mock/src/app/doc-nav/DocTree.tsx → src/static-doc/mock/sousarc-v3-mock/src/app/documents/types.ts
- `DocumentRow` --inherits--> `DocumentTarget`  [EXTRACTED]
  src/static-doc/mock/sousarc-v3-mock/src/app/doc-nav/tree.ts → src/static-doc/mock/sousarc-v3-mock/src/app/documents/types.ts

## Import Cycles
- None detected.

## Communities (13 total, 1 thin omitted)

### Community 0 - "types.ts"
Cohesion: 0.11
Nodes (28): DocTree(), DocTreeProps, createDocumentTree(), appendPage(), DocNav(), DocNavProps, createDocumentIndex(), appendPage() (+20 more)

### Community 1 - "compilerOptions"
Cohesion: 0.10
Nodes (20): compilerOptions, allowArbitraryExtensions, allowImportingTsExtensions, erasableSyntaxOnly, jsx, lib, module, moduleDetection (+12 more)

### Community 2 - "package.json"
Cohesion: 0.06
Nodes (31): oxlint, react-dom, @types/node, @types/react, @types/react-dom, typescript, vite, @vitejs/plugin-react (+23 more)

### Community 3 - "compilerOptions"
Cohesion: 0.12
Nodes (16): compilerOptions, allowImportingTsExtensions, erasableSyntaxOnly, lib, module, moduleDetection, noEmit, noFallthroughCasesInSwitch (+8 more)

### Community 4 - "App.tsx"
Cohesion: 0.07
Nodes (32): react, App(), DocumentRow, workshopAssetUrls, DocumentContent(), renderBlock(), renderInline(), renderRow() (+24 more)

### Community 5 - "document.ts"
Cohesion: 0.25
Nodes (24): children(), loadDocument(), NodeParser, parseBlock(), parseCell(), parseDocument(), parseInline(), parseItem() (+16 more)

### Community 6 - "SplitLayout"
Cohesion: 0.15
Nodes (17): flexible, ResizeGesture, SplitLayout(), measurePair(), minimum(), moveResize(), paneSize(), resize() (+9 more)

### Community 7 - ".oxlintrc.json"
Cohesion: 0.33
Nodes (5): plugins, rules, react/only-export-components, react/rules-of-hooks, $schema

### Community 8 - "NotificationWidget.tsx"
Cohesion: 0.17
Nodes (8): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PageHeader(), PopoverMode, useHoverClickPopover()

### Community 10 - "helpers.ts"
Cohesion: 0.11
Nodes (19): @playwright/test, port, assets, book, culture, life, mockJson(), openEditor() (+11 more)

### Community 11 - "bindTooltipEvents"
Cohesion: 0.15
Nodes (28): bindTooltipEvents(), cancelTimers(), close(), dismiss(), focusIn(), focusOut(), inBubble(), keyDown() (+20 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.09
Nodes (41): previousAnchors, reviews, FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries() (+33 more)

## Knowledge Gaps
- **101 isolated node(s):** `$schema`, `plugins`, `react/rules-of-hooks`, `react/only-export-components`, `name` (+96 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 120 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **1 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `react` connect `App.tsx` to `types.ts`, `package.json`, `SplitLayout`, `NotificationWidget.tsx`, `bindTooltipEvents`, `ReviewPage.tsx`?**
  _High betweenness centrality (0.375) - this node is a cross-community bridge._
- **Why does `@playwright/test` connect `helpers.ts` to `package.json`?**
  _High betweenness centrality (0.067) - this node is a cross-community bridge._
- **Are the 7 inferred relationships involving `bindTooltipEvents()` (e.g. with `close()` and `focusIn()`) actually correct?**
  _`bindTooltipEvents()` has 7 INFERRED edges - model-reasoned connections that need verification._
- **What connects `$schema`, `plugins`, `react/rules-of-hooks` to the rest of the system?**
  _101 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `types.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.10510510510510511 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.0625 - nodes in this community are weakly interconnected._