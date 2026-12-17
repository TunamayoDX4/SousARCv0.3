# Graph Report - WYSIWYGの機能拡充  (2026-12-17)

## Corpus Check
- 524 files · ~390,887 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 45 file(s) not represented in the graph (top: .css 37, (none) 4, .toml 3)

## Summary
- 7342 nodes · 20187 edges · 252 communities (232 shown, 11 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 1166 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `65160712`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- documents/types.ts
- compilerOptions
- sousarc-v3-mock/package.json
- compilerOptions
- wasm.ts
- auth/src/external/tests.rs
- writer_app
- .oxlintrc.json
- app/App.tsx
- sousarc-v3-mock/tsconfig.json
- Preview
- ReadingPane.tsx
- ReviewPage.tsx
- helpers.ts
- editorClipboard.ts
- content/src/external/browsing.rs
- reorderRows.test.ts
- choose_task
- blockFrames.ts
- relations
- advance
- Result
- button
- oauth/tests.rs
- pack
- Account.tsx
- documents/src/external/tests.rs
- operations.rs
- Reader.tsx
- crypto.rs
- SplitLayout
- ExternalAccess
- ssdf/tests/contract.rs
- content/src/external/tests.rs
- read
- router.rs
- msgpack.rs
- EditorSession
- wasm.cjs
- compilerOptions
- documents/DocumentContent.tsx
- sousarc-authority
- reader/DocumentContent.tsx
- test-smtp.py
- Toolbar
- dev-certs.sh
- sousarc-v3-mock/playwright.config.ts
- wasm.sh script
- Store
- Entry
- src/overview.rs
- commands.ts
- Account
- Toolbar.tsx
- .new
- Mcp
- editor-library.ts
- src/editor/DocumentEditor.tsx
- document.rs
- mutations.rs
- ToolbarHint.tsx
- auth/api.ts
- String
- ui.spec.ts
- delegations.rs
- parse_key
- Catalog
- postgres/src/lib.rs
- server_tls
- state.ts
- dependencies
- PausedWrite
- src/search.rs
- startHarness
- tests_move_entries.rs
- auth/src/tests.rs
- Result
- ReadError
- codeBlock.ts
- linkOutlineTree.ts
- .apply
- Group
- post
- wasm.rs
- TableRangeSelection
- backends.rs
- Wizard
- auth-unit.test.ts
- Transfer
- Field
- editor/schema.ts
- verify_transfers
- content/src/external/navigation.rs
- NotificationWidget.tsx
- member
- asset
- auth/src/external.rs
- external/management.rs
- menu.rs
- Result
- Path
- collect_members
- SearchDocument
- tables.rs
- tests/search.rs
- records
- draftStore.ts
- context-menu.spec.ts
- proximity.rs
- content/src/search_dictionary.rs
- editorMenuTarget.ts
- layout.ts
- xtask.sh script
- AuthConfig
- e2e/editor.spec.ts
- editor-session.test.ts
- HandleStore
- plan.rs
- relevance.rs
- xtask/src/config.rs
- records.rs
- search_cache.rs
- xtask/src/main.rs
- Handler
- content/src/main.rs
- encode
- WindowWidget.tsx
- DocumentState
- document.ts
- Node
- tokens.rs
- documents/src/external.rs
- editor-context-coordinates.spec.ts
- ssdf/src/external.rs
- projection.rs
- ApiError
- validate.py
- UserOptions.tsx
- documents/src/external/browsing/tests.rs
- Rejection
- auth/src/lib.rs
- main
- content/src/external.rs
- Memory
- document-links.spec.ts
- session.ts
- authority/src/main.rs
- .new
- tui.rs
- tests/external.rs
- tree.rs
- verify_external_api.rs
- external-api.spec.ts
- Batch
- oauth.rs
- externalApi.ts
- decide
- authority/src/external.rs
- Service
- Upstream
- document/external.rs
- document_key
- RpcError
- dispatch
- browsing.spec.ts
- Namespace
- query
- .render
- mutate
- fjall/src/lib.rs
- reader/types.ts
- browsing/storage.rs
- tempdir
- Catalog
- catalog.rs
- seed.rs
- document/table.rs
- documentMenu.ts
- IntegrationOptions
- devDependencies
- v7.rs
- DocumentHooks
- lindera/src/lib.rs
- authority/src/mcp/tests.rs
- encode
- search_node_fields
- .validate_edit_child
- web/package.json
- LibraryResult
- http_config
- schema.rs
- revoke
- .project
- reader/api.ts
- .scan_range
- ReadLog
- represent
- codeBlockView
- preview_startup.rs
- remap_overview_links
- TooltipLayer.tsx
- process.rs
- reader-actions.spec.ts
- postgres_store_contract
- SearchRequest
- settings.rs
- account_key
- tests/update.rs
- BrowseSessionLimits
- v7-editor.spec.ts
- Recorded
- render_text
- editor-tab.spec.ts
- bindTooltipEvents
- .list_tools
- cimd.rs
- Output
- StartupError
- authority/tests/startup.rs
- Harness
- tableNavigation.ts
- reader.test.ts
- Fixture
- routes_for
- code-block.spec.ts
- editor-tag-search.spec.ts
- visit
- model/src/external.rs
- mcp_host
- DictionaryAnalyzer
- code-block.ts
- .table
- editor-api.test.ts
- DraftStore
- scripts
- external_routes
- Workspace.tsx
- HeadingLevel
- Q: 現在のWYSIWYG機能について整理して纏めてみてほしい
- .analyze
- EditorTarget
- releaseEditorSession
- createTableRangeDragGuard

## God Nodes (most connected - your core abstractions)
1. `newKey()` - 97 edges
2. `Batch` - 85 edges
3. `ReadError` - 67 edges
4. `Reader()` - 67 edges
5. `Entry` - 65 edges
6. `parse_key()` - 58 edges
7. `StartupError` - 54 edges
8. `prosemirror-state` - 54 edges
9. `ExternalAccess` - 50 edges
10. `button()` - 49 edges

## Surprising Connections (you probably didn't know these)
- `Harness` --implements--> `Drop`  [EXTRACTED]
  crates/auth/src/tests.rs → web/src/reader/TabDragSurface.tsx
- `TestConfig` --implements--> `Drop`  [EXTRACTED]
  crates/authority/tests/startup.rs → web/src/reader/TabDragSurface.tsx
- `Fixture` --implements--> `Drop`  [EXTRACTED]
  crates/content/src/external/tests.rs → web/src/reader/TabDragSurface.tsx
- `create()` --calls--> `random_token()`  [INFERRED]
  crates/documents/src/external/browsing.rs → crates/documents/src/external/browsing/storage.rs
- `Fixture` --references--> `SearchRequest`  [EXTRACTED]
  web/tests/book-search-native.rs → crates/search/src/lib.rs

## Import Cycles
- 2-file cycle: `crates/search/src/lib.rs -> crates/search/src/profile.rs -> crates/search/src/lib.rs`
- 2-file cycle: `crates/authority/src/main.rs -> crates/documents/src/external/browsing.rs -> crates/authority/src/main.rs`

## Communities (252 total, 11 thin omitted)

### Community 0 - "documents/types.ts"
Cohesion: 0.11
Nodes (27): DocTree(), DocTreeProps, createDocumentTree(), appendPage(), DocumentRow, createDocumentIndex(), appendPage(), documentKey() (+19 more)

### Community 1 - "compilerOptions"
Cohesion: 0.10
Nodes (20): compilerOptions, allowArbitraryExtensions, allowImportingTsExtensions, erasableSyntaxOnly, jsx, lib, module, moduleDetection (+12 more)

### Community 2 - "sousarc-v3-mock/package.json"
Cohesion: 0.06
Nodes (33): oxlint, @vitejs/plugin-react, dependencies, react, react-dom, devDependencies, oxlint, @playwright/test (+25 more)

### Community 3 - "compilerOptions"
Cohesion: 0.12
Nodes (16): compilerOptions, allowImportingTsExtensions, erasableSyntaxOnly, lib, module, moduleDetection, noEmit, noFallthroughCasesInSwitch (+8 more)

### Community 4 - "wasm.ts"
Cohesion: 0.10
Nodes (37): emptyDescriptions, hasSummaryLineBreak(), meterState(), overviewLimit, overviewProblem(), summaryLimit, summaryLineProblem, summaryProblem() (+29 more)

### Community 5 - "auth/src/external/tests.rs"
Cohesion: 0.17
Nodes (29): bearer(), BOOK, browser(), browsing_pat_requires_read_and_an_unreserved_name(), create(), external_session_requires_csrf_and_is_revoked_on_logout(), guard_passes(), integration_all_rolls_back_when_one_member_expires_waiting_for_the_writer() (+21 more)

### Community 6 - "writer_app"
Cohesion: 0.16
Nodes (27): writer_app(), a_concurrent_reorder_of_either_group_rejects_the_move_atomically(), a_move_rechecks_descendant_ids_added_by_a_concurrent_create(), a_save_started_before_move_retries_with_effective_parent_and_preserves_a_concurrent_child(), Books, deep_cycle_and_simultaneous_opposite_moves_cannot_detach_a_subtree(), empty_conflict(), key() (+19 more)

### Community 7 - ".oxlintrc.json"
Cohesion: 0.33
Nodes (5): plugins, rules, react/only-export-components, react/rules-of-hooks, $schema

### Community 8 - "app/App.tsx"
Cohesion: 0.16
Nodes (10): App(), DocNav(), DocNavProps, workshopAssetUrls, WorkshopDocuments, useWorkshopSource(), PageFooter(), PageFooterProps (+2 more)

### Community 10 - "Preview"
Cohesion: 0.13
Nodes (30): io_cause(), acquire_lock(), artifact_failure(), ARTIFACT_REPAIR, check_file(), classified(), Config, Content (+22 more)

### Community 11 - "ReadingPane.tsx"
Cohesion: 0.08
Nodes (44): actions, collectionFieldLabels, defaultCollectionDefinitions, readCollectionDefinition(), readOptions(), collectionDropPosition(), collectionMove(), collectionOrder() (+36 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.09
Nodes (41): previousAnchors, reviews, FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries() (+33 more)

### Community 13 - "helpers.ts"
Cohesion: 0.12
Nodes (16): assets, book, culture, life, mockJson(), openEditor(), ready(), settings (+8 more)

### Community 14 - "editorClipboard.ts"
Cohesion: 0.10
Nodes (26): canInsertLinkLabel(), insertLinkLabel(), linkCommand(), selectedLink(), AxisClipboardTarget, clipboards, EditorClipboard, fallbackHint() (+18 more)

### Community 15 - "content/src/external/browsing.rs"
Cohesion: 0.17
Nodes (41): attach(), bodyless_uri(), close(), create(), current(), current_node(), current_operation(), cursor() (+33 more)

### Community 16 - "reorderRows.test.ts"
Cohesion: 0.05
Nodes (62): Navigation(), copySelected(), renderBranch(), toggle(), scopeLabels, dropTreeMove(), hasOrderGroup(), inBranch() (+54 more)

### Community 17 - "choose_task"
Cohesion: 0.19
Nodes (19): BufRead, valid_env_name(), choose_task(), configure(), Dialog, Dialog<R, W>, displays_help_and_can_exit(), end_of_input_during_required_arguments_cancels() (+11 more)

### Community 18 - "blockFrames.ts"
Cohesion: 0.05
Nodes (70): applyFoldState(), canFold(), finishEdit(), foldState(), frameAttrs(), frameEdit, frameKey, framePlugin (+62 more)

### Community 19 - "relations"
Cohesion: 0.11
Nodes (37): authorized_row(), Candidates, Description, ensure_index(), Include, Item, json_response(), read_key() (+29 more)

### Community 20 - "advance"
Cohesion: 0.10
Nodes (35): advance(), Cursor, direct_query_round_trips_a_v1_cursor(), Include, Option, Relation, Result, Self (+27 more)

### Community 21 - "Result"
Cohesion: 0.13
Nodes (22): Active, Auth, ensure_flow_live(), IssuedPre, IssuedSession, Limit, new_email_token(), Binding (+14 more)

### Community 22 - "button"
Cohesion: 0.11
Nodes (45): account(), button(), chooseAccountAction(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness (+37 more)

### Community 23 - "oauth/tests.rs"
Cohesion: 0.12
Nodes (36): bearer(), between(), BOOK, BrowserTest, CALLBACK, CHALLENGE, CLIENT, code_pkce_client_resource_once_and_revocation_guards() (+28 more)

### Community 24 - "pack"
Cohesion: 0.10
Nodes (44): BodyGate, book_revision(), dictionary_capabilities_and_revisions_use_the_loaded_identity(), external_post_search(), external_scoped_search_filters_before_candidate_and_result_limits(), external_search_app(), external_search_at(), external_search_intersects_scope_and_requires_read_permission() (+36 more)

### Community 25 - "Account.tsx"
Cohesion: 0.09
Nodes (39): Account(), addAuthenticator(), captureLink(), enroll(), login(), logout(), navigate(), prepareAuthenticator() (+31 more)

### Community 26 - "documents/src/external/tests.rs"
Cohesion: 0.09
Nodes (44): ACCOUNT_RECORD, assert_unauthorized(), body(), BodyGate, entry(), entry_row(), Fixture, grant_issuance_and_reads_use_current_visibility() (+36 more)

### Community 27 - "operations.rs"
Cohesion: 0.13
Nodes (30): PendingSessionRead, authenticate_mcp(), document_query(), DocumentRead, focus_section(), handle_id(), invoke_mcp(), McpGrant (+22 more)

### Community 28 - "Reader.tsx"
Cohesion: 0.06
Nodes (94): ClosedTabListener, listeners, releaseClosedEditorTabs(), CollectionDisplay, collectionLayouts, collectionPreferenceKey(), collectionSorts, defaultCollectionDisplay (+86 more)

### Community 29 - "crypto.rs"
Cohesion: 0.27
Nodes (15): AsRef, argon2(), decode(), encode(), hash(), hash_secret(), is_token(), random() (+7 more)

### Community 30 - "SplitLayout"
Cohesion: 0.15
Nodes (17): flexible, ResizeGesture, SplitLayout(), measurePair(), minimum(), moveResize(), paneSize(), resize() (+9 more)

### Community 31 - "ExternalAccess"
Cohesion: 0.09
Nodes (53): check_receipt(), Completed, consume(), create_page(), edit(), EditRequest, external_response(), fingerprint() (+45 more)

### Community 32 - "ssdf/tests/contract.rs"
Cohesion: 0.10
Nodes (44): all_seven_documents_match_their_mock_and_keep_every_key(), collection_snippet_preserves_body_order_and_limits(), copy_redirects_only_internal_document_keys_and_preserves_anchors(), depth_body(), editor_tags_use_boolean_records_and_optional_named_arrays(), expected_seed_render(), horizontal_rules_are_keyed_v6_leaves_without_search_text(), import() (+36 more)

### Community 33 - "content/src/external/tests.rs"
Cohesion: 0.10
Nodes (47): Authority, cache_requires_current_scope_and_version_on_every_read(), CHILD, children_require_one_hop_and_page_results(), concurrent_issuance_sliding_expiry_reclamation_and_restart(), credential(), data(), denied() (+39 more)

### Community 34 - "read"
Cohesion: 0.16
Nodes (20): assigned_tags(), CollectionQuery, Include, read(), read_snippet(), ApiError, ApiResult, Catalog (+12 more)

### Community 35 - "router.rs"
Cohesion: 0.06
Nodes (43): AsHeaderName, Auth, build(), cookie_hash(), CredentialsStart, deserialize_present(), EmailConfirmation, Empty (+35 more)

### Community 36 - "msgpack.rs"
Cohesion: 0.29
Nodes (15): array(), ARRAY_FIELDS, check_value(), is_array(), is_map(), marker(), MAX_DEPTH, object() (+7 more)

### Community 37 - "EditorSession"
Cohesion: 0.12
Nodes (13): changed(), EditorSession, restoreDraft(), equal(), fromSnapshot(), loadError(), mergeTags(), normalizedTags() (+5 more)

### Community 38 - "wasm.cjs"
Cohesion: 0.05
Nodes (39): { analyze_overview, decode, encode_write, summary_units, upgrade_table_body }, anchors, assert, bad, badLink, batchMove, clearedBody, { createHash } (+31 more)

### Community 39 - "compilerOptions"
Cohesion: 0.17
Nodes (11): compilerOptions, allowImportingTsExtensions, jsx, lib, module, moduleResolution, noEmit, skipLibCheck (+3 more)

### Community 40 - "documents/DocumentContent.tsx"
Cohesion: 0.10
Nodes (22): DocumentContent(), renderBlock(), renderInline(), renderRow(), DocumentViewer(), BlockNode, DocumentBody, InlineNode (+14 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.40
Nodes (15): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-lindera, sousarc-mcp, sousarc-model (+7 more)

### Community 42 - "reader/DocumentContent.tsx"
Cohesion: 0.19
Nodes (17): DocumentContent(), DocumentNavigation, InlineLink(), renderBlock(), renderBlocks(), renderInline(), renderTable(), renderText() (+9 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 44 - "Toolbar"
Cohesion: 0.14
Nodes (34): cellLinkRanges(), editCellLinks(), linkMarks(), linkSelectionState(), EnterIntent, isTableCellSelection(), navigateControls(), revealControl() (+26 more)

### Community 50 - "Store"
Cohesion: 0.24
Nodes (11): Future, Option, Record, Result, Send, SharedStore, Sync, Vec (+3 more)

### Community 51 - "Entry"
Cohesion: 0.06
Nodes (64): LinkSearchProps, browseLinkCandidates(), kindsList, LinkCandidate, LinkSearch(), linkSearchInput(), linkSearchLimit, LinkSearchMethod (+56 more)

### Community 52 - "src/overview.rs"
Cohesion: 0.10
Nodes (35): ChildRendering, code_language(), code_requires_html(), analyze_overview(), analyze_overview_with_links(), DisplayText, export_overview(), image_alt() (+27 more)

### Community 53 - "commands.ts"
Cohesion: 0.05
Nodes (93): prosemirror-schema-list, InlineMark, clearExit(), editorTabPlugin, followingCell, inputs, isModified(), outdent (+85 more)

### Community 54 - "Account"
Cohesion: 0.10
Nodes (38): AuthenticationResult, Challenge, Auth, CreateProof, creation_purpose(), credential_indexes(), GetProof, mldsa_challenge() (+30 more)

### Community 55 - "Toolbar.tsx"
Cohesion: 0.06
Nodes (48): ancestor(), headingCommand(), inlineCommand(), insertCode, insertionPoint(), insertRule, insertTable, listCommand() (+40 more)

### Community 56 - ".new"
Cohesion: 0.23
Nodes (17): a_global_tag_removed_during_save_is_revalidated_before_commit(), changes(), concurrent_tag_and_document_saves_publish_only_the_winning_batch(), edit(), Fixture, key(), Document, EditSnapshot (+9 more)

### Community 57 - "Mcp"
Cohesion: 0.13
Nodes (21): auth_error(), DelegationRequest, issue(), Mcp, no_store(), router(), rpc(), Auth (+13 more)

### Community 58 - "editor-library.ts"
Cohesion: 0.10
Nodes (44): article(), book, createPath, documentTab(), edit(), entry(), Harness, header() (+36 more)

### Community 59 - "src/editor/DocumentEditor.tsx"
Cohesion: 0.05
Nodes (65): creationDescriptions(), DocumentEditor(), copyHeading(), notify(), save(), EditorProps, histories, EditorTab() (+57 more)

### Community 60 - "document.rs"
Cohesion: 0.13
Nodes (31): BoxKind, Block, Cell, Heading, Inline, internal_address(), internal_link(), KeyWalk (+23 more)

### Community 61 - "mutations.rs"
Cohesion: 0.11
Nodes (41): Action, base_revision(), Change, Completed, create(), editable(), Editor, EntryRow (+33 more)

### Community 62 - "ToolbarHint.tsx"
Cohesion: 0.12
Nodes (18): HintBubble(), position(), hintTarget(), ToolbarHint(), ToolbarHints(), cancelTimer(), escape(), restoreFocusHint() (+10 more)

### Community 63 - "auth/api.ts"
Cohesion: 0.06
Nodes (56): Actions, ApiToken, ApiTokenInput, apiTokenName, apiTokenNamePattern, ApiTokenPage, ApiTokenTarget, AuthError (+48 more)

### Community 64 - "String"
Cohesion: 0.15
Nodes (39): CollectionItem, CollectionResponse, ConflictingPageId, CreatePage, document_links(), DocumentCrumb, DocumentHeader, EditSnapshot (+31 more)

### Community 65 - "ui.spec.ts"
Cohesion: 0.13
Nodes (18): beginDrag(), book, box(), culture, documents, drag(), dropOnPane(), Harness (+10 more)

### Community 66 - "delegations.rs"
Cohesion: 0.10
Nodes (26): Auth, Binding, DelegationSession, ExpiredKeys, EXPIRY, expiry_key(), IssuedDelegation, Issuer (+18 more)

### Community 67 - "parse_key"
Cohesion: 0.09
Nodes (55): parse_key(), reindex(), User, add_entry(), add_workshop(), app(), authentication_is_required_and_private_targets_are_indistinguishable(), BOOK (+47 more)

### Community 68 - "Catalog"
Cohesion: 0.18
Nodes (11): Catalog, entry_segment(), EntryRow, Entry, From, HashSet, Item, Iterator (+3 more)

### Community 69 - "postgres/src/lib.rs"
Cohesion: 0.16
Nodes (18): CHECK_CONNECTION, CONNECT, format_failure(), FORMAT_VERSION, GET, initialization_failure(), INITIALIZE, open() (+10 more)

### Community 70 - "server_tls"
Cohesion: 0.17
Nodes (22): BufReader, CertificateDer, ClientConfig, Result, run(), certs(), client_tls(), identity_failure() (+14 more)

### Community 71 - "state.ts"
Cohesion: 0.05
Nodes (76): prosemirror-commands, prosemirror-gapcursor, prosemirror-history, prosemirror-model, prosemirror-state, prosemirror-transform, prosemirror-view, textWithBreaks() (+68 more)

### Community 72 - "dependencies"
Cohesion: 0.10
Nodes (20): dependencies, @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight (+12 more)

### Community 73 - "PausedWrite"
Cohesion: 0.16
Nodes (21): competing_consumers(), document_batch(), event(), PausedWrite, restart(), Arc, Box, F (+13 more)

### Community 74 - "src/search.rs"
Cohesion: 0.14
Nodes (35): book_revision(), book_view(), BrowseQuery, BrowseSelection, Capabilities, compat(), CompatQuery, dictionary_identity() (+27 more)

### Community 75 - "startHarness"
Cohesion: 0.12
Nodes (26): authorityBin, availablePort(), Backend, contentBin, editorTagBinary(), HarnessOptions, repo, startHarness() (+18 more)

### Community 76 - "tests_move_entries.rs"
Cohesion: 0.16
Nodes (32): assert_empty_conflict(), assert_order(), body_limit_is_configured_independently_of_the_single_move_limit(), cas_retry_rejects_new_branch_conflicts_and_a_competing_source_reorder(), cas_retry_uses_new_ancestor_order_and_preserves_new_child_and_draft(), create_page(), cross_book_branches_persist_with_hidden_descendants_versions_urls_and_tag_assignments(), hidden_and_incoming_branch_id_collisions_are_sorted_and_leave_no_writes() (+24 more)

### Community 77 - "auth/src/tests.rs"
Cohesion: 0.15
Nodes (34): assertion_proof(), Client, code_only_registration_and_recovery_keep_their_policy_across_delivery_changes(), concurrent_registration_reserves_the_key_and_keeps_the_user_id_unique(), config(), csrf_media_limits_and_expiry_are_applied_before_verification(), delivery_defaults_off_and_only_enabled_delivery_requires_smtp(), disabling_delivery_preserves_legacy_email_registration_and_recovery() (+26 more)

### Community 78 - "Result"
Cohesion: 0.17
Nodes (17): failed_restore_reports_and_keeps_the_backup(), Kind, late_failure_restores_files_and_assets_and_removes_new_entries(), Options, output_dir(), Outputs, publish(), Replacement (+9 more)

### Community 79 - "ReadError"
Cohesion: 0.12
Nodes (48): ApiError, AuthorityAccess, BUSY, close(), create(), credential(), EMPTY, empty_view() (+40 more)

### Community 80 - "codeBlock.ts"
Cohesion: 0.13
Nodes (24): @codemirror/commands, @codemirror/language, @codemirror/language-data, @codemirror/state, @lezer/highlight, ClipboardAction, clipboardActions, CodeBlock() (+16 more)

### Community 81 - "linkOutlineTree.ts"
Cohesion: 0.16
Nodes (20): LinkOutline(), focusRow(), handleKey(), rowId(), select(), toggle(), collectHeading(), linkOutlineHeadings() (+12 more)

### Community 82 - ".apply"
Cohesion: 0.17
Nodes (22): command(), Completed, CONFLICT, INVALID, Library, NewDocument, request_id(), revision() (+14 more)

### Community 83 - "Group"
Cohesion: 0.05
Nodes (57): Group, OrderRecord, Position, Projection, BTreeMap, Entry, EntryRow, HashMap (+49 more)

### Community 84 - "post"
Cohesion: 0.11
Nodes (32): editor_router(), Router, SharedStore, SharedStore, User, seed_sprites(), seed_sprites_with_fresh_keys(), assert_writer_contract() (+24 more)

### Community 85 - "wasm.rs"
Cohesion: 0.13
Nodes (24): analyze_overview(), BookSearchSnapshot, decode(), decode_value(), encode_request(), encode_write(), JsAnalyzer, parse_object() (+16 more)

### Community 86 - "TableRangeSelection"
Cohesion: 0.10
Nodes (17): cellAtPoint(), DomPoint, hitsTextRange(), pointInCell(), selectedTextAt(), createTablePointerPlugin(), click(), finish() (+9 more)

### Community 87 - "backends.rs"
Cohesion: 0.52
Nodes (6): fjall_consumers(), fjall_process_restart(), fjall_restart(), fjall_stalled_renewal(), postgres(), Result

### Community 88 - "Wizard"
Cohesion: 0.16
Nodes (17): a_failed_save_can_be_retried_without_changing_the_draft(), ConfigForm, DATABASES, Navigation, revisiting_steps_preserves_input_and_saves_only_the_selected_branches(), Event, Input, Into (+9 more)

### Community 89 - "auth-unit.test.ts"
Cohesion: 0.13
Nodes (34): makeCreationProof(), makeProof(), AuthenticationPurpose, AuthInputError, CreationPurpose, KeyChallenge, AuthenticateForm(), submit() (+26 more)

### Community 90 - "Transfer"
Cohesion: 0.17
Nodes (16): Ids, Library<'_>, ApiError, BTreeMap, Entry, EntryRow, Fn, HashSet (+8 more)

### Community 91 - "Field"
Cohesion: 0.08
Nodes (29): Candidate, distance(), Field, Lexicon, BTreeMap, Field, Item, Iterator (+21 more)

### Community 92 - "editor/schema.ts"
Cohesion: 0.10
Nodes (21): anchored, BlockEndCursor, cell, domSpans(), heading, key, keyed, list (+13 more)

### Community 93 - "verify_transfers"
Cohesion: 0.20
Nodes (29): book_copy_and_cut_on_fjall(), book_copy_and_cut_on_postgres(), COMMAND, confirmed_delete_racing_a_legacy_create_cannot_hide_the_new_subtree(), create_book(), create_book_and_local_tags_validate_and_store_descriptions(), create_checks_namespaces_receipts_and_clicked_targets(), create_tag() (+21 more)

### Community 94 - "content/src/external/navigation.rs"
Cohesion: 0.06
Nodes (65): csv_include(), DEFAULT_LIMIT, Description, DocumentFields, HandleDetails, HandleSummary, Include, include_query() (+57 more)

### Community 95 - "NotificationWidget.tsx"
Cohesion: 0.17
Nodes (8): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PageHeader(), PopoverMode, useHoverClickPopover()

### Community 96 - "member"
Cohesion: 0.23
Nodes (17): concurrent_create_and_other_group_reorder_retry_but_same_group_conflicts(), groups_order_tree_search_and_tag_documents_after_reopen(), ids(), member(), move_entry(), reorder_requires_one_bounded_named_message(), revision(), Entry (+9 more)

### Community 97 - "asset"
Cohesion: 0.27
Nodes (9): asset(), router(), Arc, Method, Option, Response, Result, State (+1 more)

### Community 98 - "auth/src/external.rs"
Cohesion: 0.18
Nodes (20): Auth, cookies(), Grant, grant_key(), Lookup, lookup_key(), migrate_owner(), owned_grant() (+12 more)

### Community 99 - "external/management.rs"
Cohesion: 0.15
Nodes (25): audit(), CreateToken, issue(), list(), list_revision_key(), ListTokens, not_found(), PAGE_SIZE (+17 more)

### Community 100 - "menu.rs"
Cohesion: 0.15
Nodes (23): Component, config_first_screen_returns_to_management_and_ctrl_c_exits_everything(), editing_build_target_after_review_omits_irrelevant_options(), install_requires_a_new_destination_and_explicit_confirmation(), Job, Menu, Menu<'a>, navigate() (+15 more)

### Community 101 - "Result"
Cohesion: 0.13
Nodes (23): Body, BoxKind, deserialize_color(), deserialize_document_links(), deserialize_frame_title(), deserialize_metadata(), deserialize_object(), deserialize_present() (+15 more)

### Community 102 - "Path"
Cohesion: 0.17
Nodes (30): Path, build(), check_dist(), copy_tree(), deploy(), ISOLATED_TARGET, publication_keeps_existing_release_and_removes_failed_stage(), publish_new() (+22 more)

### Community 104 - "collect_members"
Cohesion: 0.19
Nodes (17): Budget, Context, ASSIGNMENT_BATCH, collect_members(), BTreeMap, Catalog, Entry, FnMut (+9 more)

### Community 105 - "SearchDocument"
Cohesion: 0.10
Nodes (36): Clone, boost(), Corpus, Corpus<'a>, excerpt(), Expr, hit_excerpt(), MAX_DOCUMENTS (+28 more)

### Community 106 - "tables.rs"
Cohesion: 0.24
Nodes (15): cell(), DOC, import(), legacy_body(), legacy_tables_infer_headers_after_padding_and_keep_empty_tables(), merged_owners_round_trip_and_appear_once_in_section_search(), mock_table(), padding_keys_match_across_storage_and_drafts_and_resolve_existing_key_collisions() (+7 more)

### Community 107 - "tests/search.rs"
Cohesion: 0.19
Nodes (26): Term, doc(), request(), Option, an_expensive_scan_preserves_only_whole_documents(), anchored_regex_can_match_a_preprocessed_token_and_empty_boundaries(), bm25_keeps_inverse_frequency_across_plain_query_leaves(), bm25_uses_filtered_corpus_stats_length_and_token_frequency() (+18 more)

### Community 108 - "records"
Cohesion: 0.05
Nodes (78): https_read_path(), body_lead(), encoded_head(), ensure_current(), excerpt(), INDEXED_BYTES, IndexRow, append_records() (+70 more)

### Community 109 - "draftStore.ts"
Cohesion: 0.25
Nodes (15): database(), deleteOwner(), DraftRecord, expired(), forgetOwnerDrafts(), invalidateLocal(), localGenerations, openDraftStore() (+7 more)

### Community 111 - "proximity.rs"
Cohesion: 0.14
Nodes (18): Edge, equal_products_choose_fewer_edges_and_propagate_that_distance(), factor(), paths_remain_reachable_when_the_output_strength_underflows(), PRIMES, rank_context(), Fn, HashMap (+10 more)

### Community 112 - "content/src/search_dictionary.rs"
Cohesion: 0.11
Nodes (24): AUTHORITY, COOKIES, dictionary(), DictionaryMirror, get(), LOCAL, mirror_misses_forward_the_original_get(), mirror_requires_authority_head_for_each_hit() (+16 more)

### Community 113 - "editorMenuTarget.ts"
Cohesion: 0.04
Nodes (91): App(), codeMenuContext, editorHeadingAnchor(), editorClipboardGuard, sameClipboardTarget(), ConfirmDeletion(), EditorContextMenu(), open() (+83 more)

### Community 114 - "layout.ts"
Cohesion: 0.08
Nodes (43): canDrop(), canSplitPane(), DropTarget, Edge, Layout, maxNodeId(), Metrics, minimumSize() (+35 more)

### Community 117 - "AuthConfig"
Cohesion: 0.13
Nodes (22): ApiVerifierConfig, AuthConfig, AuthConfigInput, email_hint(), normalize_email(), Default, Error, Map (+14 more)

### Community 118 - "e2e/editor.spec.ts"
Cohesion: 0.09
Nodes (27): bodyEditor(), createPage(), row(), view(), confirmPage(), editorTitle(), form(), openChildPageDialog() (+19 more)

### Community 119 - "editor-session.test.ts"
Cohesion: 0.11
Nodes (28): DraftCandidate, EditorInputError, creationKey(), forgetPageCreation(), PageCreationStorageError, preparePageCreation(), readPageCreation(), submitPageCreation() (+20 more)

### Community 120 - "HandleStore"
Cohesion: 0.18
Nodes (16): Binding, forward(), fresh(), Handle, HandleStore, LIFETIME, now(), reverse() (+8 more)

### Community 121 - "plan.rs"
Cohesion: 0.18
Nodes (16): DEFAULT_LIMIT, Expr, FIELDS, MAX_QUERY_BYTES, MAX_TERMS, Method, methods(), Query (+8 more)

### Community 122 - "relevance.rs"
Cohesion: 0.19
Nodes (18): ASSETS, compare_mode(), compare_rank_and_latency(), ITERATIONS, legacy_top5(), LegacyRow, LIMIT, measure() (+10 more)

### Community 123 - "xtask/src/config.rs"
Cohesion: 0.19
Nodes (20): Certificates, check_output_paths(), Database, DEFAULT_DB_ENV, DEFAULT_DIR, generate(), generates_separate_configs_with_matching_limits(), leaves_existing_config_and_does_not_generate_a_partial_pair() (+12 more)

### Community 124 - "records.rs"
Cohesion: 0.09
Nodes (29): READ, T, Binding, CAS_RETRIES, Challenge, CHALLENGE_TTL, ChallengeState, EMAIL_TTL (+21 more)

### Community 125 - "search_cache.rs"
Cohesion: 0.11
Nodes (27): Authority, CACHE_BYTES, each_cache_hit_requires_current_authority_version(), generation(), Key, MAX_SNAPSHOT, read(), RETENTION (+19 more)

### Community 126 - "xtask/src/main.rs"
Cohesion: 0.19
Nodes (20): Cli, execute(), is_preview_startup(), lock(), main(), PreviewAction, RollbackFailed, Display (+12 more)

### Community 127 - "Handler"
Cohesion: 0.13
Nodes (23): deliver(), drain(), EFFECT_WINDOW, lane(), LEASE_SECONDS, now_ms(), Pending, POLL (+15 more)

### Community 128 - "content/src/main.rs"
Cohesion: 0.11
Nodes (24): Config, api_error(), ApiError, DocumentLimits, FileConfig, is_editor_path(), PROGRAM, proxy() (+16 more)

### Community 129 - "encode"
Cohesion: 0.12
Nodes (25): Call, decode(), encode(), Failure, Param<T>, Principal, response(), Bytes (+17 more)

### Community 130 - "WindowWidget.tsx"
Cohesion: 0.11
Nodes (22): colorCandidate(), standardColorPalette, ColorPalette, ColorPickerProps, ColorPickerWidget(), swatchMoves, floatingWindows, moves (+14 more)

### Community 131 - "DocumentState"
Cohesion: 0.14
Nodes (32): document(), document_header(), DocumentState, HeaderQuery, list_workshops(), msgpack(), msgpack_bytes(), no_store() (+24 more)

### Community 132 - "document.ts"
Cohesion: 0.26
Nodes (24): children(), loadDocument(), NodeParser, parseBlock(), parseCell(), parseDocument(), parseInline(), parseItem() (+16 more)

### Community 133 - "Node"
Cohesion: 0.19
Nodes (15): Node, preserve_markdown_link(), multiline(), render(), Renderer, Renderer<'a>, Arena, Block (+7 more)

### Community 134 - "tokens.rs"
Cohesion: 0.08
Nodes (55): matches_hash(), EXPIRY_INDEX, expiry_key(), Grant, grant_key(), GRANT_PREFIX, GrantInfo, index_grant() (+47 more)

### Community 135 - "documents/src/external.rs"
Cohesion: 0.10
Nodes (48): Address, canonical_key(), encode_snapshot(), external_read_router(), external_read_router_with_hop_limit(), external_read_router_with_limits(), Generations, grant_target_visible() (+40 more)

### Community 136 - "editor-context-coordinates.spec.ts"
Cohesion: 0.11
Nodes (23): askToDelete(), axisCommand(), clipboardIds, current(), dismiss(), expectDeletedAndUndo(), formatIds, inspect() (+15 more)

### Community 137 - "ssdf/src/external.rs"
Cohesion: 0.09
Nodes (43): ControlFlow, collect_inline_text(), Document, export_inline_text(), inline_text(), MAX_CHARS, MAX_LINES, row_text() (+35 more)

### Community 138 - "projection.rs"
Cohesion: 0.17
Nodes (29): AssignedTags, assigned_tags(), browse_rows(), candidates(), collect(), json_space_left(), MAX_BODY_BYTES, MAX_BYTES (+21 more)

### Community 139 - "ApiError"
Cohesion: 0.20
Nodes (10): ApiError, .NOT_FOUND, Error, From, IntoResponse, Parts, Result, S (+2 more)

### Community 140 - "validate.py"
Cohesion: 0.53
Nodes (5): fragments(), descend(), key(), Validate labels against the checked-in sample and the read-only dictionary ZIPs., visit()

### Community 141 - "UserOptions.tsx"
Cohesion: 0.10
Nodes (25): Method, Authenticator, AuthenticatorFormProps, Capabilities, idPattern, KeyDownload(), keyVerificationMessages, NewAuthenticator (+17 more)

### Community 142 - "documents/src/external/browsing/tests.rs"
Cohesion: 0.12
Nodes (33): owner_key(), User, expiry_key(), a_session_survives_restart_and_close_removes_both_rows(), authority(), BOOK, call(), CHILD (+25 more)

### Community 143 - "Rejection"
Cohesion: 0.18
Nodes (21): bounded_response(), Envelope, present(), Rejection, rpc_error(), Bytes, D, Error (+13 more)

### Community 145 - "auth/src/lib.rs"
Cohesion: 0.11
Nodes (23): AsyncSmtpTransport, Mailer, Auth, Inner, lookup_user(), Arc, FnOnce, HeaderMap (+15 more)

### Community 148 - "content/src/external.rs"
Cohesion: 0.13
Nodes (44): audit_result(), Param, browser_search(), BrowserQuery, create_handle(), export(), export_mime(), ExportQuery (+36 more)

### Community 149 - "Memory"
Cohesion: 0.23
Nodes (10): competing_consumers(), Memory, restart(), BTreeMap, Mutex, Option, Record, Result (+2 more)

### Community 150 - "document-links.spec.ts"
Cohesion: 0.10
Nodes (28): activeTab(), checkStoredNodes(), copyHeading(), currentTab(), destination, drag(), dragText(), key() (+20 more)

### Community 151 - "session.ts"
Cohesion: 0.12
Nodes (22): DescriptionInput, Decode, EditorApi, EditorWrite, Encode, PageCreation, CachedSession, containsTable() (+14 more)

### Community 152 - "authority/src/main.rs"
Cohesion: 0.11
Nodes (27): Args, Authority, authorize(), Command, Config, database_env(), database_url(), dictionary_failure() (+19 more)

### Community 153 - ".new"
Cohesion: 0.16
Nodes (26): external_write_router(), Router, concurrent_edit_and_reservation_replays_keep_keys_and_one_event(), create_and_patch_honor_parent_tag_and_replay_scope(), Fixture, full_body_and_envelope_accept_one_source_of_links(), invalid_intermediate_subtree_cannot_be_masked_by_a_later_operation(), legacy_title_receipts_are_bounded_before_commit_and_on_replay() (+18 more)

### Community 154 - "tui.rs"
Cohesion: 0.15
Nodes (16): control(), draw_choices(), draw_controls(), draw_input(), draw_page(), edit(), Failure, paste() (+8 more)

### Community 155 - "tests/external.rs"
Cohesion: 0.24
Nodes (19): a_merged_table_in_a_quote_keeps_a_head_and_covered_rows(), complex_document(), DOC, document(), every_listed_node_resolves_to_its_typed_keyed_subtree_and_exports(), inline_breaks_survive_html_and_markdown_exports(), key(), legacy_versions_and_absent_body_render_through_the_same_api() (+11 more)

### Community 156 - "tree.rs"
Cohesion: 0.23
Nodes (20): at(), edit_body(), edit_version(), Identities, identity(), key_field(), locate(), NodeOperation (+12 more)

### Community 157 - "verify_external_api.rs"
Cohesion: 0.05
Nodes (66): Api, bearer(), check_export(), check_inserted_node(), check_status(), CreatedPage, find_node(), HandleResponse (+58 more)

### Community 158 - "external-api.spec.ts"
Cohesion: 0.07
Nodes (35): DocumentDescriptions, bookTarget, cellSearch, create(), Created, createEmptyBook(), createLibraryEntry(), createPage() (+27 more)

### Community 159 - "Batch"
Cohesion: 0.09
Nodes (37): is_token_id(), change_key(), Integration, Kind, detail(), list(), migrate(), Page (+29 more)

### Community 160 - "oauth.rs"
Cohesion: 0.09
Nodes (27): audit(), Auth, build(), commit(), Error, form_media(), MCP, metadata() (+19 more)

### Community 161 - "externalApi.ts"
Cohesion: 0.05
Nodes (80): asString(), currentSectionFields, Definition, DocumentContext, exportFields, externalApiDefinition(), ExternalApiOperation, externalApiOperations (+72 more)

### Community 162 - "decide"
Cohesion: 0.11
Nodes (27): Authorization, authorize(), Browser, CONSENT_TTL, Consents, decide(), Decision, escape() (+19 more)

### Community 163 - "authority/src/external.rs"
Cohesion: 0.21
Nodes (18): access(), AccessFailure, authorize(), Channel, failure_response(), principal(), router(), Auth (+10 more)

### Community 164 - "Service"
Cohesion: 0.13
Nodes (15): MAX_REQUEST_BYTES, MAX_SEARCH_RESPONSE_BYTES, Grant, HeaderMap, Map, Option, Response, Result (+7 more)

### Community 165 - "Upstream"
Cohesion: 0.15
Nodes (11): rpc(), Grant, HeaderMap, Map, Option, Response, Result, State (+3 more)

### Community 166 - "document/external.rs"
Cohesion: 0.17
Nodes (23): heading_page(), HeadingPage, Node<'a>, nodes(), Block, Cell, Document, FnMut (+15 more)

### Community 167 - "document_key"
Cohesion: 0.25
Nodes (13): CacheKey, Call, document_key(), Entry, Arc, Mutex, Option, Result (+5 more)

### Community 168 - "RpcError"
Cohesion: 0.28
Nodes (11): array(), Listing, render(), Result, Value, Vec, invalid_response(), RpcError (+3 more)

### Community 169 - "dispatch"
Cohesion: 0.54
Nodes (7): dispatch(), get_and_json_query(), json_query(), S, G, H, MethodRouter

### Community 170 - "browsing.spec.ts"
Cohesion: 0.08
Nodes (21): browsingClient(), json(), Reply, test, ToolResult, childcare, culture, FailedTool (+13 more)

### Community 172 - "query"
Cohesion: 0.23
Nodes (14): external_search(), handle(), PublicHit, query(), Results, Bytes, Call, HashMap (+6 more)

### Community 173 - ".render"
Cohesion: 0.19
Nodes (12): Budget, domain_error(), Format, oversized(), prose(), Option, Response, Result (+4 more)

### Community 174 - "mutate"
Cohesion: 0.47
Nodes (10): input(), create(), edit(), mutate(), reserve(), Call, Method, Response (+2 more)

### Community 175 - "fjall/src/lib.rs"
Cohesion: 0.16
Nodes (24): directory_failure(), encode_key(), FjallStore, format_failure(), FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open() (+16 more)

### Community 176 - "reader/types.ts"
Cohesion: 0.02
Nodes (149): blockNode(), bodyToDoc(), docToBody(), inlineNodes(), readBlock(), readInline(), readRow(), readSection() (+141 more)

### Community 177 - "browsing/storage.rs"
Cohesion: 0.09
Nodes (41): Vec, SessionList, destination(), last_visible(), move_cursor(), position(), relative(), Catalog (+33 more)

### Community 178 - "tempdir"
Cohesion: 0.51
Nodes (9): creates_private_directories_and_rejects_broad_permissions(), opens_exclusively(), oversized_key_aborts_batch(), rejects_unknown_or_missing_format(), reopens_committed_records(), Result, satisfies_shared_contract(), tempdir() (+1 more)

### Community 179 - "Catalog"
Cohesion: 0.15
Nodes (13): Catalog, encoded_tool_response_fits_the_response_budget(), independent_posts_use_the_authenticated_grant_and_preserve_ids(), ORIGIN, request(), rpc(), HeaderMap, Map (+5 more)

### Community 180 - "catalog.rs"
Cohesion: 0.16
Nodes (18): claim(), decode(), encode(), read_row(), read_rows(), BTreeMap, Fn, FnOnce (+10 more)

### Community 181 - "seed.rs"
Cohesion: 0.24
Nodes (15): StoredDescriptions, asset(), BookFixture, PageFixture, BTreeSet, Entry, Option, Record (+7 more)

### Community 182 - "document/table.rs"
Cohesion: 0.17
Nodes (18): Block, HeaderPosition, MAX_PADDING_CELLS, padding_key(), release(), BTreeMap, D, Deserialize (+10 more)

### Community 183 - "documentMenu.ts"
Cohesion: 0.16
Nodes (18): action(), CreateKind, documentMenu(), destinations(), kinds, MenuActions, MenuTarget, submenu() (+10 more)

### Community 184 - "IntegrationOptions"
Cohesion: 0.20
Nodes (10): permissions(), IntegrationOptions(), disconnect(), refresh(), revoke(), toggle(), refKey(), marginPoint() (+2 more)

### Community 185 - "devDependencies"
Cohesion: 0.29
Nodes (7): devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom, typescript, vite

### Community 186 - "v7.rs"
Cohesion: 0.26
Nodes (16): body(), color(), DOC, each_new_type_requires_v7_and_a_unique_key(), example(), import(), paragraph(), Document (+8 more)

### Community 187 - "DocumentHooks"
Cohesion: 0.16
Nodes (13): DocumentEvent, DocumentHooks, EventType, queued_prefix(), BTreeMap, F, Into, JoinHandle (+5 more)

### Community 188 - "lindera/src/lib.rs"
Cohesion: 0.16
Nodes (15): detail(), DICTIONARY_FILES, fingerprint(), fingerprints_binary_contents_and_ignores_unrelated_files(), ipadic_fingerprint(), load_error(), metadata(), open_component() (+7 more)

### Community 189 - "authority/src/mcp/tests.rs"
Cohesion: 0.06
Nodes (61): ALICE_HASH, ALICE_TOKEN, BOB_HASH, BOB_TOKEN, body(), BOOK, browser(), COOKIE (+53 more)

### Community 190 - "encode"
Cohesion: 0.17
Nodes (14): decode_named(), encode(), Document, Result, T, Vec, body(), COPY (+6 more)

### Community 191 - "search_node_fields"
Cohesion: 0.20
Nodes (14): Block, Document, FnMut, Inline, Option, Vec, search_fields(), search_inline() (+6 more)

### Community 192 - ".validate_edit_child"
Cohesion: 0.33
Nodes (4): Document, Option, Result, Value

### Community 193 - "web/package.json"
Cohesion: 0.12
Nodes (15): @codemirror/lang-markdown, lindera-wasm, prosemirror-keymap, @playwright/test, react, react-dom, @types/node, @types/react (+7 more)

### Community 194 - "LibraryResult"
Cohesion: 0.33
Nodes (9): DeletedItem, LibraryCommand, LibraryResult, Entry, Option, Vec, Workshop, TransferMode (+1 more)

### Community 195 - "http_config"
Cohesion: 0.13
Nodes (14): http_config(), Operation, PROTOCOLS, respond(), Cow, Map, Option, Parts (+6 more)

### Community 197 - "schema.rs"
Cohesion: 0.31
Nodes (14): code(), document_tool(), handle(), resolve(), NonZeroU32, Result, Value, search() (+6 more)

### Community 198 - "revoke"
Cohesion: 0.22
Nodes (16): ensure_owner_index(), GrantPage, INDEX_READY, list(), PAGE_SIZE, revoke(), router(), Auth (+8 more)

### Community 199 - ".project"
Cohesion: 0.17
Nodes (16): Budget, HopItem, Page, Reach, Catalog, Include, Item, Option (+8 more)

### Community 200 - "reader/api.ts"
Cohesion: 0.07
Nodes (44): request(), Decoder, Kind, moveTreeEntry(), PageIdConflict, ReaderHttpError, BookSearchClient, BookSearchReply (+36 more)

### Community 201 - ".scan_range"
Cohesion: 0.34
Nodes (9): decode_key(), encode_key(), PgStore, prefix_end(), Cow, Option, Record, Result (+1 more)

### Community 202 - "ReadLog"
Cohesion: 0.31
Nodes (7): ReadLog, Memory, Mutex, Option, Record, Result, Vec

### Community 203 - "represent"
Cohesion: 0.27
Nodes (9): IndexQuery, levels(), PAGE, represent(), Option, RangeInclusive, Response, Result (+1 more)

### Community 205 - "preview_startup.rs"
Cohesion: 0.25
Nodes (13): AUTHORITY, command_errors_discard_child_output_and_preserve_the_original_failure(), CONTENT, deployment_restores_artifacts_when_https_responds_but_units_are_inactive(), diagnostic(), Fixture, HEADER, preflight_reports_the_missing_input_or_invalid_setting() (+5 more)

### Community 206 - "remap_overview_links"
Cohesion: 0.32
Nodes (7): patch_destinations(), remap_overview_links(), BTreeMap, Option, Options, Uuid, copy_edits_only_resolved_link_destinations_and_retains_markup()

### Community 207 - "TooltipLayer.tsx"
Cohesion: 0.25
Nodes (14): open(), readTooltipTarget(), TooltipTarget, TooltipLayer(), scheduleUpdate(), update(), clamp(), opposite (+6 more)

### Community 208 - "process.rs"
Cohesion: 0.43
Nodes (6): CRASH_AFTER_EFFECT, delivery_worker(), restart(), Result, run_worker(), WORKER

### Community 209 - "reader-actions.spec.ts"
Cohesion: 0.16
Nodes (11): book, child, editorTitle(), entries, foreground(), openTitleField(), preview(), readerTabs() (+3 more)

### Community 210 - "postgres_store_contract"
Cohesion: 0.47
Nodes (8): postgres_store_contract(), PgPool, Result, SharedStore, verify_concurrent_commits(), verify_format_version(), verify_prefixes(), verify_rollback()

### Community 211 - "SearchRequest"
Cohesion: 0.09
Nodes (29): Condition, Evidence, Fragment, NodeHit, Proximity, RelationWeights, Box, BTreeMap (+21 more)

### Community 212 - "settings.rs"
Cohesion: 0.17
Nodes (14): Authority, Config, decode(), hint(), located(), map_path(), Authority, Error (+6 more)

### Community 213 - "account_key"
Cohesion: 0.18
Nodes (17): check_migrated_family_revocation(), disconnect(), LIST, manage(), migrated_integration_revocation_wins_over_refresh_and_redeemed_code(), owner_can_reach_every_connection_across_pages(), owner_disconnect_requires_a_live_session_origin_and_csrf(), owner_list_and_disconnect_follow_the_grant_family_through_rotation() (+9 more)

### Community 214 - "tests/update.rs"
Cohesion: 0.62
Nodes (6): creates_outputs_and_defaults_each_empty_or_omitted_path(), rejects_collisions_and_links_before_building(), TempDir, update(), validates_build_before_replacing_only_managed_entries(), workspace()

### Community 215 - "BrowseSessionLimits"
Cohesion: 0.23
Nodes (11): BrowseSessionLimits, ConfiguredLimits, routes(), Default, Error, NonZeroU64, Option, Router (+3 more)

### Community 216 - "v7-editor.spec.ts"
Cohesion: 0.35
Nodes (13): apply(), bodyEditor(), editAndRemoveFormats(), insertCollapse(), insertImportantBox(), openFormat(), openFrameSettings(), save() (+5 more)

### Community 217 - "Recorded"
Cohesion: 0.43
Nodes (5): labeled_precision_at_one(), Recorded, BTreeMap, Result, Vec

### Community 218 - "render_text"
Cohesion: 0.36
Nodes (5): render_text(), Option, Result, Value, Text

### Community 219 - "editor-tab.spec.ts"
Cohesion: 0.31
Nodes (7): editor(), hoverColors, mount(), previous(), selection(), selectText(), tab()

### Community 220 - "bindTooltipEvents"
Cohesion: 0.33
Nodes (14): bindTooltipEvents(), cancelTimers(), close(), dismiss(), focusIn(), focusOut(), inBubble(), keyDown() (+6 more)

### Community 221 - ".list_tools"
Cohesion: 0.24
Nodes (9): CallToolRequestParams, CallToolResponse, Result, T, ErrorData, ListToolsResult, PaginatedRequestParams, RequestContext (+1 more)

### Community 222 - "cimd.rs"
Cohesion: 0.06
Nodes (49): absolute_url(), cache_age(), CALLBACK, Client, Clients, DEADLINE, decode_response(), fetch() (+41 more)

### Community 223 - "Output"
Cohesion: 0.30
Nodes (9): Output, Map, bracketed_paste(), RestoreTerminal, FnMut, Result, V, run() (+1 more)

### Community 224 - "StartupError"
Cohesion: 0.11
Nodes (19): main(), ExitCode, bind_failure(), escape(), Display, Error, ExitCode, Formatter (+11 more)

### Community 225 - "authority/tests/startup.rs"
Cohesion: 0.36
Nodes (7): assert_failure(), identifies_conditional_smtp_errors_in_toml(), PathBuf, Self, settings(), TestConfig, validates_browsing_limits_before_opening_storage()

### Community 226 - "Harness"
Cohesion: 0.17
Nodes (12): Harness, MemoryStore, Arc, Auth, BTreeMap, JoinHandle, Mutex, Option (+4 more)

### Community 227 - "tableNavigation.ts"
Cohesion: 0.29
Nodes (11): adjacentSelection(), arrowDirections, cellStart(), Direction, moveTableArrow(), moveTableRow(), select(), Step (+3 more)

### Community 228 - "reader.test.ts"
Cohesion: 0.11
Nodes (26): createReaderApi(), readerRoutes, clearReadAddress(), documentUrl(), readAddress(), readDocumentAddress(), updateReadAddress(), documentLink() (+18 more)

### Community 229 - "Fixture"
Cohesion: 0.29
Nodes (6): Fixture, main(), Box, Error, Result, Vec

### Community 231 - "routes_for"
Cohesion: 0.60
Nodes (5): Channel, routes(), routes_for(), Router, Upstream

### Community 233 - "editor-tag-search.spec.ts"
Cohesion: 0.17
Nodes (9): book, edited, entries, global, local, otherBook, shared, unassignable (+1 more)

### Community 234 - "visit"
Cohesion: 0.35
Nodes (8): entry(), Item, Renderer<'a>, FnMut, Option, Value, title(), visit()

### Community 235 - "model/src/external.rs"
Cohesion: 0.27
Nodes (9): created_page_receipt_limit(), DocumentLink, DocumentSnapshot, DocumentVersion, mutation_receipt_limit(), Relation, D, DocumentHeader (+1 more)

### Community 236 - "mcp_host"
Cohesion: 0.22
Nodes (9): Args, Config, mcp_host(), HeaderMap, HeaderValue, Option, PathBuf, SocketAddr (+1 more)

### Community 238 - "DictionaryAnalyzer"
Cohesion: 0.32
Nodes (6): DictionaryAnalyzer, PathBuf, open_dictionary(), Result, TempDir, Tokenizer

### Community 239 - "code-block.ts"
Cohesion: 0.25
Nodes (6): @codemirror/view, createCodeBlockView(), fixture, input, view, Window

### Community 240 - ".table"
Cohesion: 0.25
Nodes (7): markdown_code_html(), Renderer<'a>, HeaderPosition, Option, Result, Row, single_line_html()

### Community 241 - "editor-api.test.ts"
Cohesion: 0.25
Nodes (6): createEditorApi(), entry, receipt, snapshot, tag, wire

### Community 242 - "DraftStore"
Cohesion: 0.33
Nodes (3): DraftStore, module, Window

### Community 243 - "scripts"
Cohesion: 0.33
Nodes (6): scripts, build, build:wasm, test, test:book-search-browser, test:e2e

### Community 244 - "external_routes"
Cohesion: 0.67
Nodes (3): external_routes(), routes(), Router

### Community 245 - "Workspace.tsx"
Cohesion: 0.33
Nodes (4): narrowScreen, subscribeToWidth(), useNarrowScreen(), Workspace()

### Community 246 - "HeadingLevel"
Cohesion: 0.50
Nodes (4): HeadingLevel, From, TryFrom, u8

### Community 247 - "Q: 現在のWYSIWYG機能について整理して纏めてみてほしい"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: 現在のWYSIWYG機能について整理して纏めてみてほしい, Source Nodes

### Community 248 - ".analyze"
Cohesion: 0.50
Nodes (3): BadAnalyzer, Result, Vec

### Community 249 - "EditorTarget"
Cohesion: 0.50
Nodes (4): belongsTo(), draftCandidates(), targetKey(), EditorTarget

### Community 251 - "createTableRangeDragGuard"
Cohesion: 1.00
Nodes (3): createTableRangeDragGuard(), dragstart(), finish()

## Knowledge Gaps
- **869 isolated node(s):** `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS`, `PREFIX`, `EXPIRY` (+864 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1891 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **11 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `auth/src/external/tests.rs`, `writer_app`, `Preview`, `content/src/external/browsing.rs`, `choose_task`, `relations`, `advance`, `Result`, `oauth/tests.rs`, `pack`, `documents/src/external/tests.rs`, `operations.rs`, `crypto.rs`, `ExternalAccess`, `ssdf/tests/contract.rs`, `content/src/external/tests.rs`, `read`, `router.rs`, `src/overview.rs`, `Account`, `.new`, `Mcp`, `document.rs`, `mutations.rs`, `delegations.rs`, `parse_key`, `Catalog`, `server_tls`, `src/search.rs`, `tests_move_entries.rs`, `auth/src/tests.rs`, `Result`, `ReadError`, `.apply`, `Group`, `post`, `wasm.rs`, `Wizard`, `Transfer`, `Field`, `content/src/external/navigation.rs`, `asset`, `auth/src/external.rs`, `external/management.rs`, `menu.rs`, `Result`, `SearchDocument`, `tests/search.rs`, `records`, `proximity.rs`, `content/src/search_dictionary.rs`, `AuthConfig`, `HandleStore`, `plan.rs`, `relevance.rs`, `xtask/src/config.rs`, `records.rs`, `search_cache.rs`, `Handler`, `content/src/main.rs`, `encode`, `DocumentState`, `Node`, `tokens.rs`, `documents/src/external.rs`, `ssdf/src/external.rs`, `projection.rs`, `documents/src/external/browsing/tests.rs`, `Rejection`, `auth/src/lib.rs`, `content/src/external.rs`, `Memory`, `authority/src/main.rs`, `.new`, `tui.rs`, `tests/external.rs`, `tree.rs`, `verify_external_api.rs`, `Batch`, `decide`, `Service`, `Upstream`, `document_key`, `RpcError`, `Namespace`, `query`, `mutate`, `browsing/storage.rs`, `Catalog`, `catalog.rs`, `seed.rs`, `DocumentHooks`, `lindera/src/lib.rs`, `authority/src/mcp/tests.rs`, `search_node_fields`, `LibraryResult`, `http_config`, `revoke`, `.project`, `.scan_range`, `ReadLog`, `represent`, `preview_startup.rs`, `remap_overview_links`, `SearchRequest`, `settings.rs`, `account_key`, `Recorded`, `render_text`, `cimd.rs`, `Output`, `StartupError`, `authority/tests/startup.rs`, `Harness`, `model/src/external.rs`, `mcp_host`, `DictionaryAnalyzer`, `.table`, `HeadingLevel`, `.analyze`?**
  _High betweenness centrality (0.669) - this node is a cross-community bridge._
- **Why does `Drop` connect `authority/src/mcp/tests.rs` to `authority/tests/startup.rs`, `Harness`, `content/src/external/tests.rs`, `layout.ts`, `Output`?**
  _High betweenness centrality (0.405) - this node is a cross-community bridge._
- **Why does `Harness` connect `Harness` to `String`, `auth/src/external/tests.rs`, `auth/src/tests.rs`, `authority/src/mcp/tests.rs`?**
  _High betweenness centrality (0.392) - this node is a cross-community bridge._
- **What connects `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS` to the rest of the system?**
  _869 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `documents/types.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.11260504201680673 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._