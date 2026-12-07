# Graph Report - SousARC-v0.3-Implement  (2026-12-07)

## Corpus Check
- 386 files · ~262,856 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 34 file(s) not represented in the graph (top: .css 26, (none) 4, .toml 3)

## Summary
- 5393 nodes · 14018 edges · 200 communities (183 shown, 7 thin omitted)
- Extraction: 93% EXTRACTED · 7% INFERRED · 0% AMBIGUOUS · INFERRED: 923 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `9b250527`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- doc-nav.test.ts
- compilerOptions
- sousarc-v3-mock/package.json
- compilerOptions
- app/editor/DocumentEditor.tsx
- document.ts
- add_entry
- .oxlintrc.json
- app/App.tsx
- sousarc-v3-mock/tsconfig.json
- Preview
- bindTooltipEvents
- ReviewPage.tsx
- AuthenticatorForms.tsx
- advance
- index.rs
- Entry
- choose_task
- Wizard
- Item
- fjall/src/tests.rs
- Cookies
- button
- oauth/tests.rs
- parse_key
- Account.tsx
- searchSettings.ts
- web/package.json
- Reader.tsx
- crypto.rs
- SplitLayout
- ExternalAccess
- ssdf/tests/contract.rs
- content/src/external/tests.rs
- documents/types.ts
- router.rs
- msgpack.rs
- loadWorkshop.ts
- wasm.cjs
- compilerOptions
- commands.ts
- sousarc-authority
- AuthInputError
- test-smtp.py
- private-library.spec.ts
- dev-certs.sh
- sousarc-v3-mock/playwright.config.ts
- wasm.sh script
- postgres/src/lib.rs
- PaneSearch.tsx
- src/overview.rs
- tableCommands.ts
- Account
- tree-move.spec.ts
- .new
- Mcp
- e2e/editor.spec.ts
- Toolbar.tsx
- mcp/tests.rs
- mutations.rs
- ReadingPane.tsx
- src/editor/DocumentEditor.tsx
- model/src/lib.rs
- ui.spec.ts
- delegations.rs
- user
- Catalog
- adapter.ts
- editor/schema.ts
- editor-model.test.ts
- dependencies
- delivery.rs
- src/search.rs
- startHarness
- tests_move_entries.rs
- auth/src/tests.rs
- DocumentHooks
- GrantTarget
- layout.ts
- Body
- .apply
- Group
- writer_app
- wasm.rs
- document/table.rs
- SearchRequest
- session.ts
- Transfer
- Field
- document.rs
- verify_transfers
- content/src/external/navigation.rs
- NotificationWidget.tsx
- ContextMenu.tsx
- Batch
- devDependencies
- external/management.rs
- Menu
- draftStore.ts
- Path
- tui.rs
- SearchDocument
- Memory
- tests/search.rs
- seed.rs
- auth/src/external.rs
- proximity.rs
- content/src/search_dictionary.rs
- String
- PausedWrite
- xtask.sh script
- AuthConfig
- reader/types.ts
- UserOptions
- DictionaryAnalyzer
- plan.rs
- relevance.rs
- xtask/src/config.rs
- DocumentState
- search_cache.rs
- xtask/src/main.rs
- member
- content/src/main.rs
- Call
- catalog.rs
- Owner
- editor-tag-search.spec.ts
- Node
- tokens.rs
- documents/src/external.rs
- transport/src/lib.rs
- tableModel.ts
- projection.rs
- ApiError
- validate.py
- Recorded
- LibraryResult
- hooks/tests/contract.rs
- .new
- content/src/external.rs
- .search
- auth/api.ts
- HandleStore
- authority/src/main.rs
- .new
- ReadError
- tests/external.rs
- tree.rs
- verify_external_api.rs
- external-api.spec.ts
- cimd.rs
- oauth.rs
- externalApi.ts
- session_key
- authority/src/external.rs
- mcp/src/lib.rs
- postgres_store_contract
- .collect
- .snapshot
- request_for
- dispatch
- Hops
- revoke
- external_search
- content/src/mcp.rs
- mutate
- fjall/src/lib.rs
- Api
- verify_external_api/tests.rs
- Mapped
- routes_for
- .new
- .metadata
- Metadata
- lindera/src/lib.rs
- reader-actions.spec.ts
- Fixture
- .validate_edit_child
- .new
- ReceiptWriter<W>
- backfill_and_reader_resolution_follow_the_current_catalog
- HeadingLevel
- .new
- collect_members
- run
- check_status
- model/src/external.rs
- ReaderPaths
- remap_overview_links
- scripts

## God Nodes (most connected - your core abstractions)
1. `Catalog` - 69 edges
2. `Batch` - 66 edges
3. `Reader()` - 59 edges
4. `parse_key()` - 52 edges
5. `writer_app()` - 46 edges
6. `Entry` - 45 edges
7. `ReadError` - 43 edges
8. `ExternalAccess` - 43 edges
9. `user()` - 41 edges
10. `EditorSession` - 41 edges

## Surprising Connections (you probably didn't know these)
- `Harness` --implements--> `Drop`  [EXTRACTED]
  crates/auth/src/tests.rs → web/src/reader/TabDragSurface.tsx
- `Fixture` --implements--> `Drop`  [EXTRACTED]
  crates/content/src/external/tests.rs → web/src/reader/TabDragSurface.tsx
- `Fixture` --references--> `SearchRequest`  [EXTRACTED]
  web/tests/book-search-native.rs → crates/search/src/lib.rs
- `Fixture` --references--> `SearchDocument`  [EXTRACTED]
  web/tests/book-search-native.rs → crates/search/src/lib.rs
- `tables()` --calls--> `Table`  [EXTRACTED]
  crates/xtask/src/config.rs → web/tests/editor-tables.test.ts

## Import Cycles
- 2-file cycle: `crates/search/src/lib.rs -> crates/search/src/profile.rs -> crates/search/src/lib.rs`

## Communities (200 total, 7 thin omitted)

### Community 0 - "doc-nav.test.ts"
Cohesion: 0.14
Nodes (20): DocTree(), DocTreeProps, createDocumentTree(), appendPage(), createDocumentIndex(), appendPage(), documentKey(), tagKey() (+12 more)

### Community 1 - "compilerOptions"
Cohesion: 0.10
Nodes (20): compilerOptions, allowArbitraryExtensions, allowImportingTsExtensions, erasableSyntaxOnly, jsx, lib, module, moduleDetection (+12 more)

### Community 2 - "sousarc-v3-mock/package.json"
Cohesion: 0.06
Nodes (33): oxlint, @vitejs/plugin-react, dependencies, react, react-dom, devDependencies, oxlint, @playwright/test (+25 more)

### Community 3 - "compilerOptions"
Cohesion: 0.12
Nodes (16): compilerOptions, allowImportingTsExtensions, erasableSyntaxOnly, lib, module, moduleDetection, noEmit, noFallthroughCasesInSwitch (+8 more)

### Community 4 - "app/editor/DocumentEditor.tsx"
Cohesion: 0.17
Nodes (13): DocumentRow, DocumentViewer(), DocumentTarget, useDocumentSource(), DocumentEditor(), drop(), paste(), formatGroups (+5 more)

### Community 5 - "document.ts"
Cohesion: 0.46
Nodes (13): children(), loadDocument(), NodeParser, parseBlock(), parseCell(), parseDocument(), parseInline(), parseItem() (+5 more)

### Community 6 - "add_entry"
Cohesion: 0.15
Nodes (28): add_entry(), a_concurrent_reorder_of_either_group_rejects_the_move_atomically(), a_move_rechecks_descendant_ids_added_by_a_concurrent_create(), a_save_started_before_move_retries_with_effective_parent_and_preserves_a_concurrent_child(), Books, deep_cycle_and_simultaneous_opposite_moves_cannot_detach_a_subtree(), empty_conflict(), key() (+20 more)

### Community 7 - ".oxlintrc.json"
Cohesion: 0.33
Nodes (5): plugins, rules, react/only-export-components, react/rules-of-hooks, $schema

### Community 8 - "app/App.tsx"
Cohesion: 0.14
Nodes (11): App(), DocNav(), DocNavProps, WorkshopDocuments, useWorkshopSource(), PageFooter(), PageFooterProps, MainTabId (+3 more)

### Community 10 - "Preview"
Cohesion: 0.17
Nodes (9): Config, Content, execute(), Preview, Error, PathBuf, TempDir, Unit (+1 more)

### Community 11 - "bindTooltipEvents"
Cohesion: 0.15
Nodes (28): bindTooltipEvents(), cancelTimers(), close(), dismiss(), focusIn(), focusOut(), inBubble(), keyDown() (+20 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.05
Nodes (57): previousAnchors, reviews, FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries() (+49 more)

### Community 13 - "AuthenticatorForms.tsx"
Cohesion: 0.07
Nodes (34): AuthenticationPurpose, CreationPurpose, KeyChallenge, Method, User, AuthenticateForm(), submit(), Authenticator (+26 more)

### Community 14 - "advance"
Cohesion: 0.06
Nodes (77): advance(), owner_key(), User, external_read_router(), external_read_router_with_hop_limit(), Arc, NonZeroU32, Router (+69 more)

### Community 15 - "index.rs"
Cohesion: 0.16
Nodes (29): body_lead(), encoded_head(), ensure_current(), excerpt(), INDEXED_BYTES, IndexRow, prefix(), read_excerpt() (+21 more)

### Community 16 - "Entry"
Cohesion: 0.06
Nodes (60): EditorTagFieldProps, Navigation(), renderBranch(), toggle(), scopeLabels, dropTreeMove(), hasOrderGroup(), inBranch() (+52 more)

### Community 17 - "choose_task"
Cohesion: 0.16
Nodes (15): BufRead, Config, valid_env_name(), choose_task(), configure(), Dialog, Dialog<R, W>, Operation (+7 more)

### Community 18 - "Wizard"
Cohesion: 0.20
Nodes (11): DATABASES, Navigation, revisiting_steps_preserves_input_and_saves_only_the_selected_branches(), Event, Input, Into, KeyEvent, Option (+3 more)

### Community 19 - "Item"
Cohesion: 0.10
Nodes (35): authorized_row(), Candidates, Description, ensure_index(), Include, INVALID, Item, json_response() (+27 more)

### Community 20 - "fjall/src/tests.rs"
Cohesion: 0.22
Nodes (13): creates_private_directories_and_rejects_broad_permissions(), opens_exclusively(), oversized_key_aborts_batch(), rejects_unknown_or_missing_format(), reopens_committed_records(), satisfies_shared_contract(), tempdir(), writer_wait_checks_expiry() (+5 more)

### Community 21 - "Cookies"
Cohesion: 0.12
Nodes (25): Binding, Active, Auth, ensure_flow_live(), IssuedPre, IssuedSession, Limit, new_email_token() (+17 more)

### Community 22 - "button"
Cohesion: 0.12
Nodes (43): account(), button(), chooseAccountAction(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness (+35 more)

### Community 23 - "oauth/tests.rs"
Cohesion: 0.09
Nodes (45): disconnect(), LIST, manage(), owner_can_reach_every_connection_across_pages(), owner_disconnect_requires_a_live_session_origin_and_csrf(), owner_list_and_disconnect_follow_the_grant_family_through_rotation(), Builder, Option (+37 more)

### Community 24 - "parse_key"
Cohesion: 0.14
Nodes (34): parse_key(), put(), BodyGate, book_revision(), dictionary_capabilities_and_revisions_use_the_loaded_identity(), external_post_search(), external_search_app(), external_search_intersects_scope_and_requires_read_permission() (+26 more)

### Community 25 - "Account.tsx"
Cohesion: 0.10
Nodes (41): App(), Account(), addAuthenticator(), captureLink(), enroll(), login(), logout(), navigate() (+33 more)

### Community 26 - "searchSettings.ts"
Cohesion: 0.11
Nodes (31): VisibleHit, parseSearchExpression(), conjunction(), disjunction(), operand(), scopes, SearchForm(), update() (+23 more)

### Community 27 - "web/package.json"
Cohesion: 0.06
Nodes (42): @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight, prosemirror-commands (+34 more)

### Community 28 - "Reader.tsx"
Cohesion: 0.07
Nodes (83): releaseClosedEditorTabs(), clearReadAddress(), readAddress(), MenuActions, paneFor(), resizeLayout(), Destination, DocumentAction (+75 more)

### Community 29 - "crypto.rs"
Cohesion: 0.25
Nodes (13): AsRef, argon2(), decode(), encode(), hash(), hash_secret(), is_token(), recovery_codes() (+5 more)

### Community 30 - "SplitLayout"
Cohesion: 0.15
Nodes (17): flexible, ResizeGesture, SplitLayout(), measurePair(), minimum(), moveResize(), paneSize(), resize() (+9 more)

### Community 31 - "ExternalAccess"
Cohesion: 0.10
Nodes (49): Editor, check_receipt(), Completed, consume(), create_page(), edit(), EditRequest, fingerprint() (+41 more)

### Community 32 - "ssdf/tests/contract.rs"
Cohesion: 0.05
Nodes (76): decode_named(), encode(), Document, T, Vec, from_mock(), pack(), pack_with_limit() (+68 more)

### Community 33 - "content/src/external/tests.rs"
Cohesion: 0.09
Nodes (47): Authority, cache_requires_current_scope_and_version_on_every_read(), CHILD, concurrent_issuance_sliding_expiry_reclamation_and_restart(), credential(), data(), denied(), doc() (+39 more)

### Community 34 - "documents/types.ts"
Cohesion: 0.17
Nodes (15): workshopAssetUrls, DocumentContent(), renderBlock(), renderInline(), renderRow(), BlockNode, BookTag, DocumentBody (+7 more)

### Community 35 - "router.rs"
Cohesion: 0.06
Nodes (41): AsHeaderName, Auth, build(), cookie_hash(), CredentialsStart, deserialize_present(), EmailConfirmation, Empty (+33 more)

### Community 36 - "msgpack.rs"
Cohesion: 0.26
Nodes (14): array(), ARRAY_FIELDS, check_value(), is_array(), is_map(), marker(), MAX_DEPTH, object() (+6 more)

### Community 37 - "loadWorkshop.ts"
Cohesion: 0.45
Nodes (11): fetchJson(), readArray(), readString(), readText(), loadWorkshop(), register(), visitPage(), parseBook() (+3 more)

### Community 38 - "wasm.cjs"
Cohesion: 0.06
Nodes (30): { analyze_overview, decode, encode_write, summary_units, upgrade_table_body }, anchors, assert, bad, badLink, batchMove, clearedBody, { createHash } (+22 more)

### Community 39 - "compilerOptions"
Cohesion: 0.17
Nodes (11): compilerOptions, allowImportingTsExtensions, jsx, lib, module, moduleResolution, noEmit, skipLibCheck (+3 more)

### Community 40 - "commands.ts"
Cohesion: 0.18
Nodes (18): ancestor(), headingCommand(), inlineCommand(), InlineMark, insertBlock(), insertCode, insertionPoint(), insertTable (+10 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.38
Nodes (14): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-lindera, sousarc-mcp, sousarc-model (+6 more)

### Community 42 - "AuthInputError"
Cohesion: 0.28
Nodes (16): makeCreationProof(), makeProof(), AuthInputError, decodeBase64Url(), encodeBase64Url(), signChallenge(), createPasskey(), creationOptions() (+8 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 44 - "private-library.spec.ts"
Cohesion: 0.36
Nodes (8): api(), authenticate(), Challenge, emailToken(), enroll(), Method, proof(), register()

### Community 50 - "postgres/src/lib.rs"
Cohesion: 0.16
Nodes (18): Cow, decode_key(), encode_key(), FORMAT_VERSION, GET, initialize(), open(), PgStore (+10 more)

### Community 51 - "PaneSearch.tsx"
Cohesion: 0.08
Nodes (39): lindera-wasm, BookSearchClient, BookSearchReply, BookSearchRequest, LinderaAnalyzer, readRevision(), Revision, search() (+31 more)

### Community 52 - "src/overview.rs"
Cohesion: 0.10
Nodes (32): ChildRendering, analyze_overview(), analyze_overview_with_links(), DisplayText, export_overview(), image_alt(), legacy_literal(), legacy_overview() (+24 more)

### Community 53 - "tableCommands.ts"
Cohesion: 0.11
Nodes (31): Axis, blankSlot(), buildRows(), Dispatch, merge(), nextCell(), replaceTable(), resizeLine() (+23 more)

### Community 54 - "Account"
Cohesion: 0.09
Nodes (33): AuthenticationResult, Challenge, Auth, CreateProof, creation_purpose(), GetProof, mldsa_challenge(), mldsa_ids() (+25 more)

### Community 55 - "tree-move.spec.ts"
Cohesion: 0.21
Nodes (17): entry(), tree(), splitLifeAndBook(), branch(), children(), drop(), dropResponse(), expectTree() (+9 more)

### Community 56 - ".new"
Cohesion: 0.23
Nodes (17): a_global_tag_removed_during_save_is_revalidated_before_commit(), changes(), concurrent_tag_and_document_saves_publish_only_the_winning_batch(), edit(), Fixture, key(), Document, EditSnapshot (+9 more)

### Community 57 - "Mcp"
Cohesion: 0.13
Nodes (21): auth_error(), DelegationRequest, issue(), Mcp, no_store(), router(), rpc(), Auth (+13 more)

### Community 58 - "e2e/editor.spec.ts"
Cohesion: 0.08
Nodes (52): dispatch(), repair(), article(), book, confirmPage(), createPath, documentTab(), edit() (+44 more)

### Community 59 - "Toolbar.tsx"
Cohesion: 0.08
Nodes (37): linkCommand(), selectedLink(), clearTableFeedback(), tableFeedback(), headings, navigateControls(), revealControl(), Toolbar() (+29 more)

### Community 60 - "mcp/tests.rs"
Cohesion: 0.07
Nodes (48): ALICE_HASH, ALICE_TOKEN, BOB_HASH, BOB_TOKEN, body(), BOOK, browser(), COOKIE (+40 more)

### Community 61 - "mutations.rs"
Cohesion: 0.10
Nodes (39): Action, base_revision(), Change, Completed, create(), editable(), EntryRow, msgpack_body() (+31 more)

### Community 62 - "ReadingPane.tsx"
Cohesion: 0.05
Nodes (64): creationDescriptions(), CreateTagCommand, EditorTagCreation(), create(), write(), EditorTagField(), editorTagOptions(), scopeLabels (+56 more)

### Community 63 - "src/editor/DocumentEditor.tsx"
Cohesion: 0.08
Nodes (48): emptyDescriptions, hasSummaryLineBreak(), meterState(), overviewLimit, overviewProblem(), summaryLimit, summaryLineProblem, summaryProblem() (+40 more)

### Community 64 - "model/src/lib.rs"
Cohesion: 0.14
Nodes (35): ConflictingPageId, CreatePage, document_links(), DocumentCrumb, DocumentHeader, EditSnapshot, Entry, enum_name() (+27 more)

### Community 65 - "ui.spec.ts"
Cohesion: 0.13
Nodes (18): beginDrag(), book, box(), culture, documents, drag(), dropOnPane(), Harness (+10 more)

### Community 66 - "delegations.rs"
Cohesion: 0.15
Nodes (15): Auth, DelegationSession, Grant, Grants, IssuedDelegation, MAX_GRANTS, MAX_SESSION_GRANTS, PREFIX (+7 more)

### Community 67 - "user"
Cohesion: 0.10
Nodes (43): SharedStore, User, seed_sprites(), seed_sprites_with_fresh_keys(), app(), authentication_is_required_and_private_targets_are_indistinguishable(), BOOK, CommitGate (+35 more)

### Community 68 - "Catalog"
Cohesion: 0.16
Nodes (11): Catalog, entry_segment(), EntryRow, Entry, From, HashSet, Iterator, Option (+3 more)

### Community 69 - "adapter.ts"
Cohesion: 0.12
Nodes (21): blockNode(), bodyToDoc(), inlineNodes(), readBlock(), readInline(), readRow(), readSection(), sectionNode() (+13 more)

### Community 70 - "editor/schema.ts"
Cohesion: 0.08
Nodes (36): prosemirror-model, prosemirror-transform, identityPlugin, Occurrence, occurrences(), repair(), anchored, cell (+28 more)

### Community 71 - "editor-model.test.ts"
Cohesion: 0.09
Nodes (36): docToBody(), freshSlice(), copy(), fresh(), separateInlineCopies(), Props, RichTextEditor(), sessions (+28 more)

### Community 72 - "dependencies"
Cohesion: 0.11
Nodes (19): dependencies, @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight (+11 more)

### Community 73 - "delivery.rs"
Cohesion: 0.19
Nodes (18): deliver(), drain(), EFFECT_WINDOW, lane(), LEASE_SECONDS, now_ms(), Pending, POLL (+10 more)

### Community 74 - "src/search.rs"
Cohesion: 0.22
Nodes (16): book_revision(), Capabilities, CompatQuery, dictionary_identity(), DictionaryIdentity, GrantScope, MAX_REQUEST_BYTES, query_search() (+8 more)

### Community 75 - "startHarness"
Cohesion: 0.20
Nodes (17): authorityBin, availablePort(), Backend, contentBin, editorTagBinary(), repo, startHarness(), close() (+9 more)

### Community 76 - "tests_move_entries.rs"
Cohesion: 0.16
Nodes (32): assert_empty_conflict(), assert_order(), body_limit_is_configured_independently_of_the_single_move_limit(), cas_retry_rejects_new_branch_conflicts_and_a_competing_source_reorder(), cas_retry_uses_new_ancestor_order_and_preserves_new_child_and_draft(), create_page(), cross_book_branches_persist_with_hidden_descendants_versions_urls_and_tag_assignments(), hidden_and_incoming_branch_id_collisions_are_sorted_and_leave_no_writes() (+24 more)

### Community 77 - "auth/src/tests.rs"
Cohesion: 0.07
Nodes (70): bearer(), BOOK, browser(), create(), external_session_requires_csrf_and_is_revoked_on_logout(), guard_passes(), list_after(), login() (+62 more)

### Community 78 - "DocumentHooks"
Cohesion: 0.14
Nodes (15): DocumentEvent, DocumentHooks, EventType, queued_prefix(), BTreeMap, F, Handler, Into (+7 more)

### Community 79 - "GrantTarget"
Cohesion: 0.26
Nodes (12): EXPIRY_INDEX, expiry_key(), Grant, grant_key(), GRANT_PREFIX, GrantInfo, index_grant(), OWNER_PREFIX (+4 more)

### Community 80 - "layout.ts"
Cohesion: 0.13
Nodes (29): canDrop(), canSplitPane(), DropTarget, Layout, maxNodeId(), Metrics, minimumSize(), moveLayout() (+21 more)

### Community 81 - "Body"
Cohesion: 0.13
Nodes (19): Body, deserialize_document_links(), deserialize_metadata(), deserialize_object(), deserialize_present(), Document, KeyWalk<'a>, Block (+11 more)

### Community 82 - ".apply"
Cohesion: 0.16
Nodes (21): command(), Completed, CONFLICT, INVALID, Library, NewDocument, request_id(), revision() (+13 more)

### Community 83 - "Group"
Cohesion: 0.06
Nodes (53): Group, OrderRecord, Position, Projection, BTreeMap, Entry, EntryRow, HashMap (+45 more)

### Community 84 - "writer_app"
Cohesion: 0.14
Nodes (32): editor_router(), Router, SharedStore, assert_writer_contract(), CatalogScanGate, change(), header(), legacy_original_and_working_summaries_stay_plain_and_editable() (+24 more)

### Community 85 - "wasm.rs"
Cohesion: 0.11
Nodes (23): analyze_overview(), BookSearchSnapshot, decode(), decode_value(), encode_request(), encode_write(), JsAnalyzer, parse_object() (+15 more)

### Community 86 - "document/table.rs"
Cohesion: 0.16
Nodes (17): Block, HeaderPosition, MAX_PADDING_CELLS, padding_key(), release(), BTreeMap, D, Deserialize (+9 more)

### Community 88 - "SearchRequest"
Cohesion: 0.09
Nodes (29): Condition, Evidence, Fragment, NodeHit, Proximity, RelationWeights, Box, BTreeMap (+21 more)

### Community 89 - "session.ts"
Cohesion: 0.04
Nodes (67): DescriptionInput, DraftStore, EditorApi, EditorWrite, creationKey(), forgetPageCreation(), PageCreation, PageCreationStorageError (+59 more)

### Community 90 - "Transfer"
Cohesion: 0.16
Nodes (15): Ids, Library<'_>, ApiError, BTreeMap, Entry, EntryRow, Fn, HashSet (+7 more)

### Community 91 - "Field"
Cohesion: 0.14
Nodes (17): Self, Candidate, distance(), Field, Lexicon, BTreeMap, Iterator, Method (+9 more)

### Community 92 - "document.rs"
Cohesion: 0.16
Nodes (28): Block, Cell, Heading, Inline, internal_address(), internal_link(), KeyWalk, ListItem (+20 more)

### Community 93 - "verify_transfers"
Cohesion: 0.20
Nodes (29): book_copy_and_cut_on_fjall(), book_copy_and_cut_on_postgres(), COMMAND, confirmed_delete_racing_a_legacy_create_cannot_hide_the_new_subtree(), create_book(), create_book_and_local_tags_validate_and_store_descriptions(), create_checks_namespaces_receipts_and_clicked_targets(), create_tag() (+21 more)

### Community 94 - "content/src/external/navigation.rs"
Cohesion: 0.11
Nodes (39): csv_include(), DEFAULT_LIMIT, Description, DocumentFields, HandleDetails, HandleSummary, Include, include_query() (+31 more)

### Community 95 - "NotificationWidget.tsx"
Cohesion: 0.17
Nodes (8): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PageHeader(), PopoverMode, useHoverClickPopover()

### Community 96 - "ContextMenu.tsx"
Cohesion: 0.08
Nodes (42): clamp(), ContextMenu(), cancelHover(), dismiss(), hover(), keyDown(), panelView(), position() (+34 more)

### Community 97 - "Batch"
Cohesion: 0.18
Nodes (10): T, Stored<T>, Batch, Option, Record, Send, Sync, Vec (+2 more)

### Community 98 - "devDependencies"
Cohesion: 0.29
Nodes (7): devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom, typescript, vite

### Community 99 - "external/management.rs"
Cohesion: 0.14
Nodes (25): lookup_key(), audit(), CreateToken, is_token_id(), issue(), list(), list_revision_key(), ListTokens (+17 more)

### Community 100 - "Menu"
Cohesion: 0.15
Nodes (22): Component, config_first_screen_returns_to_management_and_ctrl_c_exits_everything(), editing_build_target_after_review_omits_irrelevant_options(), install_requires_a_new_destination_and_explicit_confirmation(), Job, Menu, Menu<'a>, navigate() (+14 more)

### Community 101 - "draftStore.ts"
Cohesion: 0.25
Nodes (15): database(), deleteOwner(), DraftCandidate, DraftRecord, expired(), forgetOwnerDrafts(), invalidateLocal(), localGenerations (+7 more)

### Community 102 - "Path"
Cohesion: 0.17
Nodes (26): Path, build(), check_dist(), copy_tree(), deploy(), publication_keeps_existing_release_and_removes_failed_stage(), publish_new(), replace_dist() (+18 more)

### Community 104 - "tui.rs"
Cohesion: 0.17
Nodes (14): control(), draw_controls(), draw_input(), draw_page(), edit(), Failure, paste(), Recovery (+6 more)

### Community 105 - "SearchDocument"
Cohesion: 0.10
Nodes (32): Clone, boost(), Corpus, Corpus<'a>, excerpt(), Expr, MAX_DOCUMENTS, MAX_FRAGMENT_BYTES (+24 more)

### Community 106 - "Memory"
Cohesion: 0.19
Nodes (6): Memory, BTreeMap, Mutex, Option, Record, Vec

### Community 107 - "tests/search.rs"
Cohesion: 0.20
Nodes (25): Term, doc(), request(), Option, an_expensive_scan_preserves_only_whole_documents(), anchored_regex_can_match_a_preprocessed_token_and_empty_boundaries(), bm25_keeps_inverse_frequency_across_plain_query_leaves(), bm25_uses_filtered_corpus_stats_length_and_token_frequency() (+17 more)

### Community 108 - "seed.rs"
Cohesion: 0.24
Nodes (14): StoredDescriptions, asset(), BookFixture, PageFixture, BTreeSet, Entry, Option, Record (+6 more)

### Community 109 - "auth/src/external.rs"
Cohesion: 0.21
Nodes (12): Auth, cookies(), Grant, grant_key(), Lookup, owner_prefix(), PREFIX, HeaderMap (+4 more)

### Community 111 - "proximity.rs"
Cohesion: 0.15
Nodes (17): Edge, equal_products_choose_fewer_edges_and_propagate_that_distance(), factor(), paths_remain_reachable_when_the_output_strength_underflows(), PRIMES, rank_context(), Fn, HashMap (+9 more)

### Community 112 - "content/src/search_dictionary.rs"
Cohesion: 0.14
Nodes (19): AUTHORITY, COOKIES, dictionary(), get(), LOCAL, mirror_misses_forward_the_original_get(), mirror_requires_authority_head_for_each_hit(), ROUTE (+11 more)

### Community 113 - "String"
Cohesion: 0.07
Nodes (32): credential_indexes(), READ, T, Binding, CAS_RETRIES, Challenge, CHALLENGE_TTL, ChallengeState (+24 more)

### Community 114 - "PausedWrite"
Cohesion: 0.20
Nodes (9): PausedWrite, Arc, Box, Notify, Option, Record, Send, Sync (+1 more)

### Community 117 - "AuthConfig"
Cohesion: 0.08
Nodes (31): AsyncSmtpTransport, AuthConfig, AuthConfigInput, email_hint(), Mailer, normalize_email(), Error, Map (+23 more)

### Community 118 - "reader/types.ts"
Cohesion: 0.06
Nodes (43): DocumentInformation(), createEditorApi(), request(), Decode, EditorInputError, Encode, createReaderApi(), Decoder (+35 more)

### Community 119 - "UserOptions"
Cohesion: 0.32
Nodes (4): validateDisplayName(), UserOptions(), run(), saveProfile()

### Community 120 - "DictionaryAnalyzer"
Cohesion: 0.17
Nodes (13): asset(), router(), Arc, Method, Option, Response, State, StatusCode (+5 more)

### Community 121 - "plan.rs"
Cohesion: 0.16
Nodes (15): DEFAULT_LIMIT, Expr, FIELDS, MAX_QUERY_BYTES, MAX_TERMS, Method, methods(), Query (+7 more)

### Community 122 - "relevance.rs"
Cohesion: 0.20
Nodes (18): ASSETS, compare_mode(), compare_rank_and_latency(), ITERATIONS, legacy_top5(), LegacyRow, LIMIT, measure() (+10 more)

### Community 123 - "xtask/src/config.rs"
Cohesion: 0.16
Nodes (18): Certificates, check_output_paths(), Database, DEFAULT_DB_ENV, DEFAULT_DIR, generate(), generates_separate_configs_with_matching_limits(), leaves_existing_config_and_does_not_generate_a_partial_pair() (+10 more)

### Community 124 - "DocumentState"
Cohesion: 0.20
Nodes (20): DocumentState, NonZeroU32, book_view(), compat(), external_routes(), external_search(), json_error(), search_bytes() (+12 more)

### Community 125 - "search_cache.rs"
Cohesion: 0.12
Nodes (26): Authority, CACHE_BYTES, each_cache_hit_requires_current_authority_version(), generation(), Key, MAX_SNAPSHOT, read(), RETENTION (+18 more)

### Community 126 - "xtask/src/main.rs"
Cohesion: 0.21
Nodes (14): Cli, execute(), lock(), main(), PreviewAction, RollbackFailed, Display, File (+6 more)

### Community 127 - "member"
Cohesion: 0.22
Nodes (19): add_workshop(), concurrent_create_and_other_group_reorder_retry_but_same_group_conflicts(), deeply_nested_pages_project_once_in_preorder(), groups_order_tree_search_and_tag_documents_after_reopen(), ids(), member(), move_entry(), reorder_requires_one_bounded_named_message() (+11 more)

### Community 128 - "content/src/main.rs"
Cohesion: 0.09
Nodes (31): api_error(), ApiError, Args, Config, DocumentLimits, FileConfig, is_editor_path(), proxy() (+23 more)

### Community 129 - "Call"
Cohesion: 0.11
Nodes (24): Call, decode(), encode(), Failure, Param<T>, Principal, response(), Bytes (+16 more)

### Community 130 - "catalog.rs"
Cohesion: 0.16
Nodes (15): claim(), decode(), encode(), read_row(), read_rows(), BTreeMap, Fn, FnOnce (+7 more)

### Community 131 - "Owner"
Cohesion: 0.14
Nodes (29): document(), document_header(), HeaderQuery, list_workshops(), msgpack(), msgpack_bytes(), no_store(), Owner (+21 more)

### Community 132 - "editor-tag-search.spec.ts"
Cohesion: 0.17
Nodes (9): book, edited, entries, global, local, otherBook, shared, unassignable (+1 more)

### Community 133 - "Node"
Cohesion: 0.11
Nodes (24): code_language(), code_requires_html(), markdown_code_html(), Node, preserve_markdown_link(), render(), Renderer, Renderer<'a> (+16 more)

### Community 134 - "tokens.rs"
Cohesion: 0.11
Nodes (38): matches_hash(), ACCESS, access_id(), ACCESS_TTL, Auth, Authorization, check_auth_params(), Code (+30 more)

### Community 135 - "documents/src/external.rs"
Cohesion: 0.11
Nodes (40): Address, AuthorityAccess, canonical_key(), encode_snapshot(), Generations, grant_target_visible(), https_read_path(), JsonBuffer (+32 more)

### Community 136 - "transport/src/lib.rs"
Cohesion: 0.13
Nodes (23): CertificateDer, ClientConfig, main(), main(), proxy_applies_the_larger_limit_only_to_document_writes(), Self, State, certs() (+15 more)

### Community 137 - "tableModel.ts"
Cohesion: 0.12
Nodes (25): checked, checkTableStructure(), index, indexTable(), rowLayout(), tableParts(), DocumentContent(), DocumentNavigation (+17 more)

### Community 138 - "projection.rs"
Cohesion: 0.15
Nodes (21): AssignedTags, assigned_tags(), collect(), json_space_left(), MAX_BODY_BYTES, MAX_BYTES, MAX_DOCUMENTS, MAX_FRAGMENTS (+13 more)

### Community 139 - "ApiError"
Cohesion: 0.20
Nodes (10): ApiError, .NOT_FOUND, Error, From, IntoResponse, Parts, Rejection, S (+2 more)

### Community 140 - "validate.py"
Cohesion: 0.53
Nodes (5): fragments(), descend(), key(), Validate labels against the checked-in sample and the read-only dictionary ZIPs., visit()

### Community 141 - "Recorded"
Cohesion: 0.53
Nodes (4): labeled_precision_at_one(), Recorded, BTreeMap, Vec

### Community 142 - "LibraryResult"
Cohesion: 0.33
Nodes (9): DeletedItem, LibraryCommand, LibraryResult, Entry, Option, Vec, Workshop, TransferMode (+1 more)

### Community 143 - "hooks/tests/contract.rs"
Cohesion: 0.22
Nodes (14): competing_consumers(), document_batch(), event(), restart(), F, Fn, SharedStore, stalled_renewal() (+6 more)

### Community 145 - ".new"
Cohesion: 0.17
Nodes (24): append_records(), Destination, linked_documents(), LinkTraversal, LinkTraversal<'a>, Occurrence, Posting, Postings (+16 more)

### Community 148 - "content/src/external.rs"
Cohesion: 0.15
Nodes (36): audit_result(), Param, browser_search(), BrowserQuery, create_handle(), export(), ExportQuery, handle_ssdf() (+28 more)

### Community 149 - ".search"
Cohesion: 0.23
Nodes (10): Block, inline_text(), Document, FnMut, Inline, Option, Vec, search_fields() (+2 more)

### Community 150 - "auth/api.ts"
Cohesion: 0.09
Nodes (36): Actions, ApiToken, ApiTokenInput, ApiTokenPage, ApiTokenTarget, AuthError, authResponse(), CreateChallenge (+28 more)

### Community 151 - "HandleStore"
Cohesion: 0.17
Nodes (15): Binding, forward(), fresh(), Handle, HandleStore, LIFETIME, now(), reverse() (+7 more)

### Community 152 - "authority/src/main.rs"
Cohesion: 0.13
Nodes (18): Authority, Args, Authority, authorize(), Config, database_env(), Auth, Next (+10 more)

### Community 153 - ".new"
Cohesion: 0.16
Nodes (24): external_write_router(), Router, concurrent_edit_and_reservation_replays_keep_keys_and_one_event(), create_and_patch_honor_parent_tag_and_replay_scope(), Fixture, full_body_and_envelope_accept_one_source_of_links(), invalid_intermediate_subtree_cannot_be_masked_by_a_later_operation(), legacy_title_receipts_are_bounded_before_commit_and_on_replay() (+16 more)

### Community 154 - "ReadError"
Cohesion: 0.15
Nodes (16): ApiError, ReadError, .FORBIDDEN, .INVALID_LOCATOR, .NOT_FOUND, .TOO_LARGE, .UNAUTHORIZED, Error (+8 more)

### Community 155 - "tests/external.rs"
Cohesion: 0.15
Nodes (25): node(), nodes(), render(), Document, NonZeroUsize, Option, Value, Vec (+17 more)

### Community 156 - "tree.rs"
Cohesion: 0.24
Nodes (18): at(), edit_body(), Identities, identity(), key_field(), locate(), NodeOperation, Position (+10 more)

### Community 157 - "verify_external_api.rs"
Cohesion: 0.10
Nodes (20): CreatedPage, INSERTED_TEXT, JSON, MAX_RESPONSE_BYTES, MAX_TOKEN_BYTES, MSGPACK, NodeEdit, Nodes (+12 more)

### Community 158 - "external-api.spec.ts"
Cohesion: 0.06
Nodes (38): TableCell, bearer(), bookTarget, cellSearch, create(), Created, createEmptyBook(), createLibraryEntry() (+30 more)

### Community 159 - "cimd.rs"
Cohesion: 0.06
Nodes (48): absolute_url(), cache_age(), CALLBACK, Client, Clients, DEADLINE, decode_response(), fetch() (+40 more)

### Community 160 - "oauth.rs"
Cohesion: 0.08
Nodes (29): audit(), Auth, build(), commit(), Error, form_media(), MCP, metadata() (+21 more)

### Community 161 - "externalApi.ts"
Cohesion: 0.19
Nodes (17): ExternalApiOperation, externalApiOperations, externalApiRelations, externalApiRequest(), isObject(), parseJson(), RequestFields, segment() (+9 more)

### Community 162 - "session_key"
Cohesion: 0.12
Nodes (24): Authorization, authorize(), Browser, CONSENT_TTL, Consents, decide(), Decision, escape() (+16 more)

### Community 163 - "authority/src/external.rs"
Cohesion: 0.21
Nodes (17): access(), authorize(), challenge(), Channel, principal(), router(), Auth, Extension (+9 more)

### Community 164 - "mcp/src/lib.rs"
Cohesion: 0.11
Nodes (27): initialize(), MAX_REQUEST_BYTES, MAX_SEARCH_RESPONSE_BYTES, present(), respond(), rpc_error(), RpcId, RpcMessage (+19 more)

### Community 165 - "postgres_store_contract"
Cohesion: 0.54
Nodes (7): postgres_store_contract(), PgPool, SharedStore, verify_concurrent_commits(), verify_format_version(), verify_prefixes(), verify_rollback()

### Community 166 - ".collect"
Cohesion: 0.23
Nodes (12): Node<'a>, nodes(), Block, Document, FnMut, Iterator, NonZeroUsize, Option (+4 more)

### Community 167 - ".snapshot"
Cohesion: 0.28
Nodes (11): CacheKey, Call, Entry, Arc, Mutex, Option, Snapshot, Uuid (+3 more)

### Community 168 - "request_for"
Cohesion: 0.17
Nodes (17): advertised_node_tools_address_the_same_document_api(), args(), request(), request_for(), HeaderMap, Map, Method, NonZeroU32 (+9 more)

### Community 169 - "dispatch"
Cohesion: 0.54
Nodes (7): dispatch(), get_and_json_query(), json_query(), S, G, H, MethodRouter

### Community 170 - "Hops"
Cohesion: 0.18
Nodes (12): navigation_tools_require_typed_includes_and_bounded_limits(), default_max_relation_hops(), HopRange, Hops, parse_and_bound_inclusive_ranges(), Default, Display, Formatter (+4 more)

### Community 171 - "revoke"
Cohesion: 0.23
Nodes (14): ensure_owner_index(), GrantPage, INDEX_READY, list(), PAGE_SIZE, revoke(), router(), Auth (+6 more)

### Community 172 - "external_search"
Cohesion: 0.22
Nodes (12): external_search(), handle(), PublicHit, Results, Call, HashMap, Request, Response (+4 more)

### Community 173 - "content/src/mcp.rs"
Cohesion: 0.19
Nodes (13): ListRelations, object_tool(), Principal, ReadDocument, ReadHandle, ReadNode, ReadNodes, ReadSection (+5 more)

### Community 174 - "mutate"
Cohesion: 0.35
Nodes (13): input(), Request, create(), edit(), mutate(), reserve(), Call, Method (+5 more)

### Community 175 - "fjall/src/lib.rs"
Cohesion: 0.17
Nodes (18): encode_key(), FjallStore, FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open(), prepare_directory(), RECORD_PREFIX (+10 more)

### Community 178 - "Api"
Cohesion: 0.27
Nodes (9): Api, check_inserted_node(), HandleResponse, json_response(), Client, Method, T, Value (+1 more)

### Community 179 - "verify_external_api/tests.rs"
Cohesion: 0.22
Nodes (10): body(), checks_named_ssdf_and_compares_exports_to_the_document(), DOCUMENT_KEY, entry(), matches_the_selected_subtree_and_requires_one_persisted_insert(), metadata(), OTHER_KEY, PARAGRAPH (+2 more)

### Community 180 - "Mapped"
Cohesion: 0.35
Nodes (8): Mapped, Option, Range, Self, Vec, Scalar, Word, words()

### Community 181 - "routes_for"
Cohesion: 0.60
Nodes (5): Channel, routes(), routes_for(), Router, Upstream

### Community 182 - ".new"
Cohesion: 0.17
Nodes (15): bearer(), find_node(), Options, public_base(), read_token(), HeaderValue, Option, PathBuf (+7 more)

### Community 186 - ".metadata"
Cohesion: 0.46
Nodes (5): entry(), Renderer<'a>, Option, Value, title()

### Community 187 - "Metadata"
Cohesion: 0.22
Nodes (10): check_export(), JsonExport, Metadata, Document, DocumentHeader, Error, safe_argument_error(), ssdf_response() (+2 more)

### Community 188 - "lindera/src/lib.rs"
Cohesion: 0.20
Nodes (11): DICTIONARY_FILES, fingerprint(), fingerprints_binary_contents_and_ignores_unrelated_files(), ipadic_fingerprint(), load_error(), metadata(), open_component(), read_metadata() (+3 more)

### Community 189 - "reader-actions.spec.ts"
Cohesion: 0.18
Nodes (10): book, child, editorTitle(), entries, foreground(), openTitleField(), readerTabs(), result (+2 more)

### Community 190 - "Fixture"
Cohesion: 0.33
Nodes (5): Fixture, main(), Box, Error, Vec

### Community 192 - ".validate_edit_child"
Cohesion: 0.40
Nodes (3): Document, Option, Value

### Community 193 - ".new"
Cohesion: 0.27
Nodes (6): draw_choices(), a_failed_save_can_be_retried_without_changing_the_draft(), ConfigForm, Frame, Self, Vec

### Community 195 - "backfill_and_reader_resolution_follow_the_current_catalog"
Cohesion: 0.19
Nodes (14): WorkingEntry, WorkingVersion, backfill_and_reader_resolution_follow_the_current_catalog(), body_with_links(), put(), replacements_preserve_independent_sources_and_occurrences(), row(), Document (+6 more)

### Community 197 - "HeadingLevel"
Cohesion: 0.40
Nodes (4): HeadingLevel, From, TryFrom, u8

### Community 198 - ".new"
Cohesion: 0.24
Nodes (7): Cursor, direct_query_round_trips_a_v1_cursor(), Include, Option, Relation, Self, Uuid

### Community 199 - "collect_members"
Cohesion: 0.11
Nodes (27): Context, ASSIGNMENT_BATCH, collect_members(), BTreeMap, Entry, FnMut, HashSet, Option (+19 more)

### Community 200 - "run"
Cohesion: 0.31
Nodes (8): Command, bracketed_paste(), RestoreTerminal, FnMut, Output, V, run(), run_job()

### Community 204 - "model/src/external.rs"
Cohesion: 0.19
Nodes (11): DocumentLink, DocumentSnapshot, DocumentVersion, Locator, Relation, D, DocumentHeader, Entry (+3 more)

### Community 209 - "ReaderPaths"
Cohesion: 0.46
Nodes (5): ReaderPaths, HashMap, Option, Uuid, Vec

### Community 210 - "remap_overview_links"
Cohesion: 0.38
Nodes (6): patch_destinations(), remap_overview_links(), BTreeMap, Option, Uuid, copy_edits_only_resolved_link_destinations_and_retains_markup()

### Community 213 - "scripts"
Cohesion: 0.33
Nodes (6): scripts, build, build:wasm, test, test:book-search-browser, test:e2e

## Knowledge Gaps
- **624 isolated node(s):** `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS`, `PREFIX`, `PREFIX` (+619 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1402 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **7 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `add_entry`, `Preview`, `advance`, `index.rs`, `choose_task`, `Wizard`, `Item`, `Cookies`, `oauth/tests.rs`, `parse_key`, `crypto.rs`, `ExternalAccess`, `ssdf/tests/contract.rs`, `content/src/external/tests.rs`, `router.rs`, `postgres/src/lib.rs`, `src/overview.rs`, `Account`, `.new`, `Mcp`, `mcp/tests.rs`, `mutations.rs`, `model/src/lib.rs`, `delegations.rs`, `user`, `Catalog`, `delivery.rs`, `src/search.rs`, `tests_move_entries.rs`, `auth/src/tests.rs`, `DocumentHooks`, `GrantTarget`, `Body`, `.apply`, `Group`, `writer_app`, `wasm.rs`, `SearchRequest`, `Transfer`, `Field`, `document.rs`, `content/src/external/navigation.rs`, `Batch`, `external/management.rs`, `Menu`, `tui.rs`, `SearchDocument`, `Memory`, `tests/search.rs`, `seed.rs`, `auth/src/external.rs`, `proximity.rs`, `content/src/search_dictionary.rs`, `AuthConfig`, `DictionaryAnalyzer`, `plan.rs`, `relevance.rs`, `xtask/src/config.rs`, `DocumentState`, `search_cache.rs`, `member`, `content/src/main.rs`, `Call`, `catalog.rs`, `Owner`, `Node`, `tokens.rs`, `documents/src/external.rs`, `projection.rs`, `Recorded`, `LibraryResult`, `.new`, `content/src/external.rs`, `.search`, `HandleStore`, `authority/src/main.rs`, `.new`, `tests/external.rs`, `tree.rs`, `verify_external_api.rs`, `cimd.rs`, `session_key`, `mcp/src/lib.rs`, `.snapshot`, `request_for`, `revoke`, `external_search`, `content/src/mcp.rs`, `mutate`, `Api`, `Mapped`, `.new`, `Metadata`, `lindera/src/lib.rs`, `HeadingLevel`, `.new`, `collect_members`, `run`, `model/src/external.rs`, `ReaderPaths`, `remap_overview_links`?**
  _High betweenness centrality (0.723) - this node is a cross-community bridge._
- **Why does `Table` connect `editor-model.test.ts` to `xtask/src/config.rs`?**
  _High betweenness centrality (0.308) - this node is a cross-community bridge._
- **Why does `Drop` connect `mcp/tests.rs` to `run`, `content/src/external/tests.rs`, `auth/src/tests.rs`?**
  _High betweenness centrality (0.096) - this node is a cross-community bridge._
- **What connects `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS` to the rest of the system?**
  _624 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `doc-nav.test.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.1396011396011396 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._