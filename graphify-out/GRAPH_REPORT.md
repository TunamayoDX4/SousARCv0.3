# Graph Report - WYSIWYGの機能拡充  (2026-12-17)

## Corpus Check
- 506 files · ~377,074 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 41 file(s) not represented in the graph (top: .css 33, (none) 4, .toml 3)

## Summary
- 7172 nodes · 19592 edges · 243 communities (223 shown, 11 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 1142 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `d550e60a`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- documents/types.ts
- compilerOptions
- sousarc-v3-mock/package.json
- compilerOptions
- src/editor/DocumentEditor.tsx
- auth/src/external/tests.rs
- add_entry
- .oxlintrc.json
- app/App.tsx
- sousarc-v3-mock/tsconfig.json
- Preview
- DocumentCollection.tsx
- ReviewPage.tsx
- helpers.ts
- editorClipboard.ts
- content/src/external/browsing.rs
- reorderRows.test.ts
- choose_task
- externalApi.ts
- relations
- advance
- Result
- button
- oauth/tests.rs
- parse_key
- Account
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
- session.ts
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
- Batch
- Entry
- src/overview.rs
- tableCommands.ts
- Cookies
- commands.ts
- .new
- Mcp
- editor-library.ts
- ReaderMenus.tsx
- document.rs
- mutations.rs
- ToolbarHint.tsx
- auth/api.ts
- model/src/lib.rs
- ui.spec.ts
- .issue_search_delegation
- user
- Catalog
- postgres/src/lib.rs
- StartupError
- state.ts
- dependencies
- PausedWrite
- src/search.rs
- startHarness
- tests_move_entries.rs
- auth/src/tests.rs
- Result
- AuthorityAccess
- codeBlock.ts
- linkOutlineTree.ts
- .apply
- Group
- writer_app
- wasm.rs
- TableRangeSelection
- backends.rs
- Wizard
- Account.tsx
- Transfer
- Term
- editor/schema.ts
- verify_transfers
- content/src/external/navigation.rs
- NotificationWidget.tsx
- add_workshop
- DictionaryAnalyzer
- auth/src/external.rs
- external/management.rs
- menu.rs
- browsing/storage.rs
- Path
- collect_members
- SearchDocument
- tables.rs
- tests/search.rs
- .incoming_sources
- draftStore.ts
- context-menu.spec.ts
- proximity.rs
- content/src/search_dictionary.rs
- EditorContextMenu.tsx
- layout.ts
- xtask.sh script
- AuthConfig
- records
- delegations.rs
- HandleStore
- plan.rs
- relevance.rs
- xtask/src/config.rs
- records.rs
- search_cache.rs
- xtask/src/main.rs
- delivery.rs
- content/src/main.rs
- encode
- WindowFrame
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
- passkey.ts
- authority/src/main.rs
- .new
- tree
- tests/external.rs
- tree.rs
- verify_external_api.rs
- external-api.spec.ts
- integrations.rs
- oauth.rs
- ExternalApiVerifier.tsx
- decide
- authority/src/external.rs
- Service
- Upstream
- document/external.rs
- .snapshot
- RpcError
- dispatch
- browsing.spec.ts
- String
- query
- Output
- mutate
- fjall/src/lib.rs
- reader/types.ts
- BrowseSession
- tempdir
- Catalog
- words
- seed.rs
- row_text
- ReadError
- IntegrationOptions
- devDependencies
- .new
- DocumentHooks
- lindera/src/lib.rs
- authority/src/mcp/tests.rs
- account-integrations.spec.ts
- visit
- .validate_edit_child
- BodyGate
- LibraryResult
- Handler
- schema.rs
- revoke
- .project
- reader/api.ts
- Issuer
- pack
- represent
- editor
- preview_startup.rs
- tests/overview.rs
- TooltipLayer.tsx
- process.rs
- reader-actions.spec.ts
- postgres_store_contract
- SearchRequest
- settings.rs
- account_key
- tests/update.rs
- BrowseSessionLimits
- Reservation
- Recorded
- render_text
- editor-tab.spec.ts
- bindTooltipEvents
- id
- cimd.rs
- backfill_and_reader_resolution_follow_the_current_catalog
- startup_runtime
- authority/tests/startup.rs
- Harness
- ReaderPaths
- ReadingPane.tsx
- Fixture
- routes_for
- code-block.spec.ts
- editor-tag-search.spec.ts
- .secret_work
- .fmt
- mcpCalls
- .table
- scripts
- external_routes
- Q: 現在のWYSIWYG機能について整理して纏めてみてほしい
- .analyze

## God Nodes (most connected - your core abstractions)
1. `newKey()` - 88 edges
2. `Batch` - 85 edges
3. `ReadError` - 67 edges
4. `Reader()` - 67 edges
5. `Entry` - 64 edges
6. `parse_key()` - 58 edges
7. `StartupError` - 54 edges
8. `ExternalAccess` - 50 edges
9. `prosemirror-state` - 47 edges
10. `writer_app()` - 46 edges

## Surprising Connections (you probably didn't know these)
- `Harness` --implements--> `Drop`  [EXTRACTED]
  crates/auth/src/tests.rs → web/src/reader/TabDragSurface.tsx
- `TestDir` --implements--> `Drop`  [EXTRACTED]
  crates/authority/src/mcp/tests.rs → web/src/reader/TabDragSurface.tsx
- `TestConfig` --implements--> `Drop`  [EXTRACTED]
  crates/authority/tests/startup.rs → web/src/reader/TabDragSurface.tsx
- `create()` --calls--> `random_token()`  [INFERRED]
  crates/documents/src/external/browsing.rs → crates/documents/src/external/browsing/storage.rs
- `Fixture` --references--> `SearchRequest`  [EXTRACTED]
  web/tests/book-search-native.rs → crates/search/src/lib.rs

## Import Cycles
- 2-file cycle: `crates/search/src/lib.rs -> crates/search/src/profile.rs -> crates/search/src/lib.rs`
- 2-file cycle: `crates/authority/src/main.rs -> crates/documents/src/external/browsing.rs -> crates/authority/src/main.rs`

## Communities (243 total, 11 thin omitted)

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

### Community 4 - "src/editor/DocumentEditor.tsx"
Cohesion: 0.07
Nodes (52): DescriptionInput, emptyDescriptions, hasSummaryLineBreak(), meterState(), overviewLimit, overviewProblem(), summaryLimit, summaryLineProblem (+44 more)

### Community 5 - "auth/src/external/tests.rs"
Cohesion: 0.17
Nodes (29): bearer(), BOOK, browser(), browsing_pat_requires_read_and_an_unreserved_name(), create(), external_session_requires_csrf_and_is_revoked_on_logout(), guard_passes(), integration_all_rolls_back_when_one_member_expires_waiting_for_the_writer() (+21 more)

### Community 6 - "add_entry"
Cohesion: 0.15
Nodes (28): add_entry(), a_concurrent_reorder_of_either_group_rejects_the_move_atomically(), a_move_rechecks_descendant_ids_added_by_a_concurrent_create(), a_save_started_before_move_retries_with_effective_parent_and_preserves_a_concurrent_child(), Books, deep_cycle_and_simultaneous_opposite_moves_cannot_detach_a_subtree(), empty_conflict(), key() (+20 more)

### Community 7 - ".oxlintrc.json"
Cohesion: 0.33
Nodes (5): plugins, rules, react/only-export-components, react/rules-of-hooks, $schema

### Community 8 - "app/App.tsx"
Cohesion: 0.16
Nodes (10): App(), DocNav(), DocNavProps, workshopAssetUrls, WorkshopDocuments, useWorkshopSource(), PageFooter(), PageFooterProps (+2 more)

### Community 10 - "Preview"
Cohesion: 0.13
Nodes (30): io_cause(), acquire_lock(), artifact_failure(), ARTIFACT_REPAIR, check_file(), classified(), Config, Content (+22 more)

### Community 11 - "DocumentCollection.tsx"
Cohesion: 0.09
Nodes (40): actions, collectionFieldLabels, defaultCollectionDefinitions, readCollectionDefinition(), readOptions(), collectionDropPosition(), collectionMove(), collectionOrder() (+32 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.09
Nodes (41): previousAnchors, reviews, FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries() (+33 more)

### Community 13 - "helpers.ts"
Cohesion: 0.12
Nodes (16): assets, book, culture, life, mockJson(), openEditor(), ready(), settings (+8 more)

### Community 14 - "editorClipboard.ts"
Cohesion: 0.05
Nodes (47): scrollEditorAnchor(), AxisClipboardTarget, clipboards, EditorClipboard, editorClipboardGuard, fallbackHint(), isWrite(), nativeEvent() (+39 more)

### Community 15 - "content/src/external/browsing.rs"
Cohesion: 0.15
Nodes (43): attach(), bodyless_uri(), close(), create(), current(), current_node(), current_operation(), cursor() (+35 more)

### Community 16 - "reorderRows.test.ts"
Cohesion: 0.05
Nodes (63): Navigation(), copySelected(), renderBranch(), toggle(), scopeLabels, dropTreeMove(), hasOrderGroup(), inBranch() (+55 more)

### Community 17 - "choose_task"
Cohesion: 0.19
Nodes (19): BufRead, valid_env_name(), choose_task(), configure(), Dialog, Dialog<R, W>, displays_help_and_can_exit(), end_of_input_during_required_arguments_cancels() (+11 more)

### Community 18 - "externalApi.ts"
Cohesion: 0.08
Nodes (26): asString(), currentSectionFields, Definition, exportFields, externalApiOperations, externalApiRelations, Field, handle (+18 more)

### Community 19 - "relations"
Cohesion: 0.11
Nodes (36): authorized_row(), Candidates, Description, ensure_index(), Include, INVALID, Item, json_response() (+28 more)

### Community 20 - "advance"
Cohesion: 0.13
Nodes (33): advance(), entry(), entry_row(), get(), hierarchy_and_siblings_follow_tree_order_and_return_lightweight_rows(), distances(), hierarchy_pages_both_directions_without_turning_at_ancestors(), link_postings_share_a_budget_across_frontiers_even_with_a_full_page() (+25 more)

### Community 21 - "Result"
Cohesion: 0.12
Nodes (25): normalize_email(), Active, Auth, ensure_flow_live(), issue_session(), IssuedPre, IssuedSession, Limit (+17 more)

### Community 22 - "button"
Cohesion: 0.11
Nodes (46): account(), button(), chooseAccountAction(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness (+38 more)

### Community 23 - "oauth/tests.rs"
Cohesion: 0.12
Nodes (36): bearer(), between(), BOOK, BrowserTest, CALLBACK, CHALLENGE, CLIENT, code_pkce_client_resource_once_and_revocation_guards() (+28 more)

### Community 24 - "parse_key"
Cohesion: 0.14
Nodes (38): parse_key(), put(), BodyGate, book_revision(), dictionary_capabilities_and_revisions_use_the_loaded_identity(), external_post_search(), external_scoped_search_filters_before_candidate_and_result_limits(), external_scoped_search_uses_visible_page_branches_and_authorizes_root() (+30 more)

### Community 25 - "Account"
Cohesion: 0.10
Nodes (38): Account(), addAuthenticator(), captureLink(), enroll(), login(), logout(), navigate(), prepareAuthenticator() (+30 more)

### Community 26 - "documents/src/external/tests.rs"
Cohesion: 0.16
Nodes (28): ACCOUNT_RECORD, assert_unauthorized(), body(), Fixture, grant_issuance_and_reads_use_current_visibility(), GRANT_RECORD, MAX_BYTES, ORIGIN (+20 more)

### Community 27 - "operations.rs"
Cohesion: 0.13
Nodes (30): PendingSessionRead, authenticate_mcp(), document_query(), DocumentRead, focus_section(), handle_id(), invoke_mcp(), McpGrant (+22 more)

### Community 28 - "Reader.tsx"
Cohesion: 0.07
Nodes (83): releaseClosedEditorTabs(), collectionPreferenceKey(), defaultCollectionDisplay, readCollectionDisplay(), saveCollectionDisplay(), paneFor(), resizeLayout(), followMovedDocuments() (+75 more)

### Community 29 - "crypto.rs"
Cohesion: 0.27
Nodes (15): AsRef, argon2(), decode(), encode(), hash(), hash_secret(), is_token(), random() (+7 more)

### Community 30 - "SplitLayout"
Cohesion: 0.15
Nodes (17): flexible, ResizeGesture, SplitLayout(), measurePair(), minimum(), moveResize(), paneSize(), resize() (+9 more)

### Community 31 - "ExternalAccess"
Cohesion: 0.11
Nodes (47): Editor, check_receipt(), Completed, consume(), create_page(), edit(), fingerprint(), invalid() (+39 more)

### Community 32 - "ssdf/tests/contract.rs"
Cohesion: 0.07
Nodes (58): decode_named(), encode(), Document, Result, T, Vec, all_seven_documents_match_their_mock_and_keep_every_key(), collection_snippet_preserves_body_order_and_limits() (+50 more)

### Community 33 - "content/src/external/tests.rs"
Cohesion: 0.06
Nodes (67): aliases_read_the_focused_document_and_reject_malformed_selectors_before_renewing(), Authority, CODE, Fixture, KEY, management_and_cursor_bind_to_the_grant_and_translate_document_handles(), mcp_renews_the_session_after_its_selected_format_fits(), OWNER (+59 more)

### Community 34 - "read"
Cohesion: 0.16
Nodes (20): assigned_tags(), CollectionQuery, Include, read(), read_snippet(), ApiError, ApiResult, Catalog (+12 more)

### Community 35 - "router.rs"
Cohesion: 0.06
Nodes (42): AsHeaderName, Auth, build(), cookie_hash(), CredentialsStart, deserialize_present(), EmailConfirmation, Empty (+34 more)

### Community 36 - "msgpack.rs"
Cohesion: 0.29
Nodes (15): array(), ARRAY_FIELDS, check_value(), is_array(), is_map(), marker(), MAX_DEPTH, object() (+7 more)

### Community 37 - "session.ts"
Cohesion: 0.04
Nodes (72): DraftStore, createEditorApi(), request(), Decode, EditorApi, EditorInputError, EditorWrite, Encode (+64 more)

### Community 38 - "wasm.cjs"
Cohesion: 0.05
Nodes (35): { analyze_overview, decode, encode_write, summary_units, upgrade_table_body }, anchors, assert, bad, badLink, batchMove, clearedBody, { createHash } (+27 more)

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
Cohesion: 0.26
Nodes (11): DocumentContent(), DocumentNavigation, InlineLink(), renderBlock(), renderBlocks(), renderInline(), renderTable(), renderText() (+3 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 44 - "Toolbar"
Cohesion: 0.16
Nodes (30): EnterIntent, isTableCellSelection(), navigateControls(), revealControl(), Toolbar(), abandon(), activateKeytipCommand(), cancelMergeOnEscape() (+22 more)

### Community 50 - "Batch"
Cohesion: 0.17
Nodes (15): T, Stored<T>, Batch, Future, Option, Record, Result, Send (+7 more)

### Community 51 - "Entry"
Cohesion: 0.05
Nodes (76): EditorTagFieldProps, LinkOutlineProps, LinkSearchProps, browseLinkCandidates(), kindsList, LinkCandidate, LinkSearch(), linkSearchInput() (+68 more)

### Community 52 - "src/overview.rs"
Cohesion: 0.17
Nodes (25): ChildRendering, analyze_overview(), analyze_overview_with_links(), DisplayText, export_overview(), image_alt(), legacy_literal(), literal_overview() (+17 more)

### Community 53 - "tableCommands.ts"
Cohesion: 0.05
Nodes (92): bandAllowed(), clipboardTable(), copy(), directions, insertTableBand(), remove(), resolveTarget(), tableAxisActions (+84 more)

### Community 54 - "Cookies"
Cohesion: 0.09
Nodes (37): AuthenticationResult, Challenge, Auth, CreateProof, creation_purpose(), credential_indexes(), GetProof, mldsa_challenge() (+29 more)

### Community 55 - "commands.ts"
Cohesion: 0.04
Nodes (85): ancestor(), canInsertLinkLabel(), cellLinkRanges(), editCellLinks(), headingCommand(), inlineCommand(), InlineMark, insertBlock() (+77 more)

### Community 56 - ".new"
Cohesion: 0.23
Nodes (17): a_global_tag_removed_during_save_is_revalidated_before_commit(), changes(), concurrent_tag_and_document_saves_publish_only_the_winning_batch(), edit(), Fixture, key(), Document, EditSnapshot (+9 more)

### Community 57 - "Mcp"
Cohesion: 0.13
Nodes (21): auth_error(), DelegationRequest, issue(), Mcp, no_store(), router(), rpc(), Auth (+13 more)

### Community 58 - "editor-library.ts"
Cohesion: 0.07
Nodes (59): bodyEditor(), replaceStoredBody(), save(), article(), book, confirmPage(), createPath, documentTab() (+51 more)

### Community 59 - "ReaderMenus.tsx"
Cohesion: 0.06
Nodes (64): creationDescriptions(), CreateTagCommand, EditorTagCreation(), create(), write(), EditorTagField(), editorTagOptions(), scopeLabels (+56 more)

### Community 60 - "document.rs"
Cohesion: 0.06
Nodes (70): Block, Body, Cell, deserialize_document_links(), deserialize_metadata(), deserialize_object(), deserialize_present(), Document (+62 more)

### Community 61 - "mutations.rs"
Cohesion: 0.10
Nodes (43): Action, base_revision(), Change, Completed, create(), editable(), editor_router(), EntryRow (+35 more)

### Community 62 - "ToolbarHint.tsx"
Cohesion: 0.12
Nodes (18): HintBubble(), position(), hintTarget(), ToolbarHint(), ToolbarHints(), cancelTimer(), escape(), restoreFocusHint() (+10 more)

### Community 63 - "auth/api.ts"
Cohesion: 0.07
Nodes (54): Actions, ApiToken, ApiTokenInput, apiTokenName, apiTokenNamePattern, ApiTokenPage, ApiTokenTarget, authOptions() (+46 more)

### Community 64 - "model/src/lib.rs"
Cohesion: 0.13
Nodes (38): CollectionItem, CollectionResponse, ConflictingPageId, CreatePage, document_links(), DocumentCrumb, DocumentHeader, EditSnapshot (+30 more)

### Community 65 - "ui.spec.ts"
Cohesion: 0.13
Nodes (18): beginDrag(), book, box(), culture, documents, drag(), dropOnPane(), Harness (+10 more)

### Community 66 - ".issue_search_delegation"
Cohesion: 0.25
Nodes (10): Auth, DelegationSession, lookup_prefix(), prune(), Auth, HeaderMap, Result, StatusCode (+2 more)

### Community 67 - "user"
Cohesion: 0.11
Nodes (42): reindex(), User, seed_sprites(), app(), authentication_is_required_and_private_targets_are_indistinguishable(), BOOK, CommitGate, concurrent_seed_is_idempotent_and_rejects_other_owners_without_partial_writes() (+34 more)

### Community 68 - "Catalog"
Cohesion: 0.11
Nodes (28): Catalog, decode(), encode(), entry_segment(), EntryRow, read_row(), read_rows(), BTreeMap (+20 more)

### Community 69 - "postgres/src/lib.rs"
Cohesion: 0.13
Nodes (27): CHECK_CONNECTION, CONNECT, decode_key(), encode_key(), format_failure(), FORMAT_VERSION, GET, initialization_failure() (+19 more)

### Community 70 - "StartupError"
Cohesion: 0.10
Nodes (34): BufReader, CertificateDer, ClientConfig, Result, run(), bind_failure(), escape(), Display (+26 more)

### Community 71 - "state.ts"
Cohesion: 0.05
Nodes (89): prosemirror-gapcursor, prosemirror-history, prosemirror-model, prosemirror-schema-list, prosemirror-state, prosemirror-transform, prosemirror-view, textWithBreaks() (+81 more)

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
Cohesion: 0.15
Nodes (33): assert_empty_conflict(), assert_order(), body_limit_is_configured_independently_of_the_single_move_limit(), cas_retry_rejects_new_branch_conflicts_and_a_competing_source_reorder(), cas_retry_uses_new_ancestor_order_and_preserves_new_child_and_draft(), create_page(), cross_book_branches_persist_with_hidden_descendants_versions_urls_and_tag_assignments(), hidden_and_incoming_branch_id_collisions_are_sorted_and_leave_no_writes() (+25 more)

### Community 77 - "auth/src/tests.rs"
Cohesion: 0.15
Nodes (34): assertion_proof(), Client, code_only_registration_and_recovery_keep_their_policy_across_delivery_changes(), concurrent_registration_reserves_the_key_and_keeps_the_user_id_unique(), config(), csrf_media_limits_and_expiry_are_applied_before_verification(), delivery_defaults_off_and_only_enabled_delivery_requires_smtp(), disabling_delivery_preserves_legacy_email_registration_and_recovery() (+26 more)

### Community 78 - "Result"
Cohesion: 0.17
Nodes (17): failed_restore_reports_and_keeps_the_backup(), Kind, late_failure_restores_files_and_assets_and_removes_new_entries(), Options, output_dir(), Outputs, publish(), Replacement (+9 more)

### Community 79 - "AuthorityAccess"
Cohesion: 0.23
Nodes (28): AuthorityAccess, close(), create(), credential(), empty_view(), guarded(), invalid_json(), json_response() (+20 more)

### Community 80 - "codeBlock.ts"
Cohesion: 0.05
Nodes (46): @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight, prosemirror-commands (+38 more)

### Community 81 - "linkOutlineTree.ts"
Cohesion: 0.19
Nodes (18): LinkOutline(), focusRow(), handleKey(), rowId(), select(), toggle(), collectHeading(), linkOutlineHeadings() (+10 more)

### Community 82 - ".apply"
Cohesion: 0.17
Nodes (22): command(), Completed, CONFLICT, INVALID, Library, NewDocument, request_id(), revision() (+14 more)

### Community 83 - "Group"
Cohesion: 0.05
Nodes (57): Group, OrderRecord, Position, Projection, BTreeMap, Entry, EntryRow, HashMap (+49 more)

### Community 84 - "writer_app"
Cohesion: 0.15
Nodes (30): assert_writer_contract(), CatalogScanGate, change(), header(), legacy_original_and_working_summaries_stay_plain_and_editable(), legacy_overviews_are_indexed_and_only_one_representative_is_returned(), legacy_table_receipt_replays_and_only_a_body_write_stores_v4(), page_create_replay_reloads_catalog_after_concurrent_commit() (+22 more)

### Community 85 - "wasm.rs"
Cohesion: 0.13
Nodes (24): analyze_overview(), BookSearchSnapshot, decode(), decode_value(), encode_request(), encode_write(), JsAnalyzer, parse_object() (+16 more)

### Community 86 - "TableRangeSelection"
Cohesion: 0.11
Nodes (13): adjacentSelection(), arrowDirections, cellStart(), Direction, moveTableArrow(), moveTableRow(), select(), Step (+5 more)

### Community 87 - "backends.rs"
Cohesion: 0.52
Nodes (6): fjall_consumers(), fjall_process_restart(), fjall_restart(), fjall_stalled_renewal(), postgres(), Result

### Community 88 - "Wizard"
Cohesion: 0.07
Nodes (40): bracketed_paste(), control(), draw_choices(), draw_controls(), draw_input(), draw_page(), edit(), Failure (+32 more)

### Community 89 - "Account.tsx"
Cohesion: 0.08
Nodes (34): apiMessages, makeCreationProof(), makeProof(), Screen, AuthenticationPurpose, AuthInputError, CreationPurpose, Method (+26 more)

### Community 90 - "Transfer"
Cohesion: 0.17
Nodes (16): Ids, Library<'_>, ApiError, BTreeMap, Entry, EntryRow, Fn, HashSet (+8 more)

### Community 91 - "Term"
Cohesion: 0.14
Nodes (20): Candidate, distance(), Field, Lexicon, BTreeMap, Field, Item, Iterator (+12 more)

### Community 92 - "editor/schema.ts"
Cohesion: 0.09
Nodes (23): anchored, BlockEndCursor, cell, domSpans(), heading, key, keyed, list (+15 more)

### Community 93 - "verify_transfers"
Cohesion: 0.20
Nodes (29): book_copy_and_cut_on_fjall(), book_copy_and_cut_on_postgres(), COMMAND, confirmed_delete_racing_a_legacy_create_cannot_hide_the_new_subtree(), create_book(), create_book_and_local_tags_validate_and_store_descriptions(), create_checks_namespaces_receipts_and_clicked_targets(), create_tag() (+21 more)

### Community 94 - "content/src/external/navigation.rs"
Cohesion: 0.06
Nodes (65): csv_include(), DEFAULT_LIMIT, Description, DocumentFields, HandleDetails, HandleSummary, Include, include_query() (+57 more)

### Community 95 - "NotificationWidget.tsx"
Cohesion: 0.17
Nodes (8): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PageHeader(), PopoverMode, useHoverClickPopover()

### Community 96 - "add_workshop"
Cohesion: 0.22
Nodes (19): add_workshop(), concurrent_create_and_other_group_reorder_retry_but_same_group_conflicts(), deeply_nested_pages_project_once_in_preorder(), groups_order_tree_search_and_tag_documents_after_reopen(), ids(), member(), move_entry(), reorder_requires_one_bounded_named_message() (+11 more)

### Community 97 - "DictionaryAnalyzer"
Cohesion: 0.15
Nodes (15): asset(), router(), Arc, Method, Option, Response, Result, State (+7 more)

### Community 98 - "auth/src/external.rs"
Cohesion: 0.18
Nodes (20): Auth, cookies(), Grant, grant_key(), Lookup, lookup_key(), migrate_owner(), owned_grant() (+12 more)

### Community 99 - "external/management.rs"
Cohesion: 0.15
Nodes (25): audit(), CreateToken, issue(), list(), list_revision_key(), ListTokens, not_found(), PAGE_SIZE (+17 more)

### Community 100 - "menu.rs"
Cohesion: 0.15
Nodes (23): Component, config_first_screen_returns_to_management_and_ctrl_c_exits_everything(), editing_build_target_after_review_omits_irrelevant_options(), install_requires_a_new_destination_and_explicit_confirmation(), Job, Menu, Menu<'a>, navigate() (+15 more)

### Community 101 - "browsing/storage.rs"
Cohesion: 0.16
Nodes (20): cleanup(), CLEANUP_BATCH, EXPIRY_PREFIX, HISTORY, Location, now(), random_token(), record_key() (+12 more)

### Community 102 - "Path"
Cohesion: 0.17
Nodes (30): Path, build(), check_dist(), copy_tree(), deploy(), ISOLATED_TARGET, publication_keeps_existing_release_and_removes_failed_stage(), publish_new() (+22 more)

### Community 104 - "collect_members"
Cohesion: 0.19
Nodes (17): Budget, Context, ASSIGNMENT_BATCH, collect_members(), BTreeMap, Catalog, Entry, FnMut (+9 more)

### Community 105 - "SearchDocument"
Cohesion: 0.10
Nodes (35): Clone, boost(), Corpus, Corpus<'a>, excerpt(), Expr, MAX_DOCUMENTS, MAX_FRAGMENT_BYTES (+27 more)

### Community 106 - "tables.rs"
Cohesion: 0.24
Nodes (15): cell(), DOC, import(), legacy_body(), legacy_tables_infer_headers_after_padding_and_keep_empty_tables(), merged_owners_round_trip_and_appear_once_in_section_search(), mock_table(), padding_keys_match_across_storage_and_drafts_and_resolve_existing_key_collisions() (+7 more)

### Community 107 - "tests/search.rs"
Cohesion: 0.20
Nodes (24): doc(), request(), Option, an_expensive_scan_preserves_only_whole_documents(), anchored_regex_can_match_a_preprocessed_token_and_empty_boundaries(), bm25_keeps_inverse_frequency_across_plain_query_leaves(), bm25_uses_filtered_corpus_stats_length_and_token_frequency(), check() (+16 more)

### Community 108 - ".incoming_sources"
Cohesion: 0.17
Nodes (26): append_records(), Destination, linked_documents(), LinkTraversal, LinkTraversal<'a>, Occurrence, Posting, Postings (+18 more)

### Community 109 - "draftStore.ts"
Cohesion: 0.25
Nodes (15): database(), deleteOwner(), DraftCandidate, DraftRecord, expired(), forgetOwnerDrafts(), invalidateLocal(), localGenerations (+7 more)

### Community 111 - "proximity.rs"
Cohesion: 0.14
Nodes (18): Edge, equal_products_choose_fewer_edges_and_propagate_that_distance(), factor(), paths_remain_reachable_when_the_output_strength_underflows(), PRIMES, rank_context(), Fn, HashMap (+10 more)

### Community 112 - "content/src/search_dictionary.rs"
Cohesion: 0.14
Nodes (19): AUTHORITY, COOKIES, dictionary(), get(), LOCAL, mirror_misses_forward_the_original_get(), mirror_requires_authority_head_for_each_hit(), ROUTE (+11 more)

### Community 113 - "EditorContextMenu.tsx"
Cohesion: 0.07
Nodes (51): App(), ConfirmDeletion(), Invocation, BlockTarget, contextMenuAt(), Window, clamp(), ContextMenu() (+43 more)

### Community 114 - "layout.ts"
Cohesion: 0.08
Nodes (42): canDrop(), canSplitPane(), DropTarget, Edge, Layout, maxNodeId(), Metrics, minimumSize() (+34 more)

### Community 117 - "AuthConfig"
Cohesion: 0.12
Nodes (24): AsyncSmtpTransport, ApiVerifierConfig, AuthConfig, AuthConfigInput, email_hint(), Mailer, Default, Error (+16 more)

### Community 118 - "records"
Cohesion: 0.17
Nodes (29): body_lead(), encoded_head(), ensure_current(), excerpt(), INDEXED_BYTES, IndexRow, prefix(), read_excerpt() (+21 more)

### Community 119 - "delegations.rs"
Cohesion: 0.18
Nodes (12): Binding, ExpiredKeys, EXPIRY, expiry_key(), IssuedDelegation, Lookup, MAX_GRANTS, MAX_SESSION_GRANTS (+4 more)

### Community 120 - "HandleStore"
Cohesion: 0.18
Nodes (16): Binding, forward(), fresh(), Handle, HandleStore, LIFETIME, now(), reverse() (+8 more)

### Community 121 - "plan.rs"
Cohesion: 0.18
Nodes (16): DEFAULT_LIMIT, Expr, FIELDS, MAX_QUERY_BYTES, MAX_TERMS, Method, methods(), Query (+8 more)

### Community 122 - "relevance.rs"
Cohesion: 0.18
Nodes (19): ASSETS, compare_mode(), compare_rank_and_latency(), ITERATIONS, legacy_top5(), LegacyRow, LIMIT, measure() (+11 more)

### Community 123 - "xtask/src/config.rs"
Cohesion: 0.19
Nodes (20): Certificates, check_output_paths(), Database, DEFAULT_DB_ENV, DEFAULT_DIR, generate(), generates_separate_configs_with_matching_limits(), leaves_existing_config_and_does_not_generate_a_partial_pair() (+12 more)

### Community 124 - "records.rs"
Cohesion: 0.10
Nodes (30): Browser, Session, READ, T, Account, Binding, CAS_RETRIES, Challenge (+22 more)

### Community 125 - "search_cache.rs"
Cohesion: 0.11
Nodes (27): Authority, CACHE_BYTES, each_cache_hit_requires_current_authority_version(), generation(), Key, MAX_SNAPSHOT, read(), RETENTION (+19 more)

### Community 126 - "xtask/src/main.rs"
Cohesion: 0.19
Nodes (20): Cli, execute(), is_preview_startup(), lock(), main(), PreviewAction, RollbackFailed, Display (+12 more)

### Community 127 - "delivery.rs"
Cohesion: 0.19
Nodes (18): deliver(), drain(), EFFECT_WINDOW, lane(), LEASE_SECONDS, now_ms(), Pending, POLL (+10 more)

### Community 128 - "content/src/main.rs"
Cohesion: 0.07
Nodes (38): Config, api_error(), ApiError, Args, Config, DocumentLimits, FileConfig, is_editor_path() (+30 more)

### Community 129 - "encode"
Cohesion: 0.12
Nodes (25): Call, decode(), encode(), Failure, Param<T>, Principal, response(), Bytes (+17 more)

### Community 130 - "WindowFrame"
Cohesion: 0.22
Nodes (12): place(), raise(), removeFloating(), WindowFrame(), activate(), cancel(), dragWindow(), escape() (+4 more)

### Community 131 - "DocumentState"
Cohesion: 0.12
Nodes (36): document(), document_header(), DocumentState, HeaderQuery, list_workshops(), msgpack(), msgpack_bytes(), no_store() (+28 more)

### Community 132 - "document.ts"
Cohesion: 0.26
Nodes (24): children(), loadDocument(), NodeParser, parseBlock(), parseCell(), parseDocument(), parseInline(), parseItem() (+16 more)

### Community 133 - "Node"
Cohesion: 0.18
Nodes (15): Node, preserve_markdown_link(), multiline(), render(), Renderer, Renderer<'a>, Arena, Block (+7 more)

### Community 134 - "tokens.rs"
Cohesion: 0.08
Nodes (55): matches_hash(), EXPIRY_INDEX, expiry_key(), Grant, grant_key(), GRANT_PREFIX, GrantInfo, index_grant() (+47 more)

### Community 135 - "documents/src/external.rs"
Cohesion: 0.10
Nodes (49): Address, canonical_key(), encode_snapshot(), external_read_router_with_hop_limit(), external_read_router_with_limits(), Generations, grant_target_visible(), https_read_path() (+41 more)

### Community 136 - "editor-context-coordinates.spec.ts"
Cohesion: 0.11
Nodes (25): askToDelete(), axisCommand(), clipboardIds, current(), dismiss(), expectDeletedAndUndo(), formatIds, inspect() (+17 more)

### Community 137 - "ssdf/src/external.rs"
Cohesion: 0.15
Nodes (29): single_line_text(), heading_id(), heading_index(), heading_page(), heading_uuid(), HeadingEntry, index_markdown(), index_text() (+21 more)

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
Cohesion: 0.18
Nodes (15): User, headingId(), labels, OptionsSelection, pageFor(), SettingsHeading(), SettingsNavigation(), item() (+7 more)

### Community 142 - "documents/src/external/browsing/tests.rs"
Cohesion: 0.12
Nodes (34): owner_key(), User, expiry_key(), a_session_survives_restart_and_close_removes_both_rows(), authority(), BOOK, call(), CHILD (+26 more)

### Community 143 - "Rejection"
Cohesion: 0.18
Nodes (21): bounded_response(), Envelope, present(), Rejection, rpc_error(), Bytes, D, Error (+13 more)

### Community 145 - "auth/src/lib.rs"
Cohesion: 0.16
Nodes (17): Auth, Inner, lookup_user(), Arc, HeaderMap, Mutex, Option, Result (+9 more)

### Community 148 - "content/src/external.rs"
Cohesion: 0.13
Nodes (45): audit_result(), Param, browser_search(), BrowserQuery, create_handle(), export(), export_mime(), ExportQuery (+37 more)

### Community 149 - "Memory"
Cohesion: 0.23
Nodes (10): competing_consumers(), Memory, restart(), BTreeMap, Mutex, Option, Record, Result (+2 more)

### Community 150 - "document-links.spec.ts"
Cohesion: 0.12
Nodes (25): activeTab(), checkStoredNodes(), copyHeading(), createPage(), currentTab(), destination, drag(), dragText() (+17 more)

### Community 151 - "passkey.ts"
Cohesion: 0.36
Nodes (12): decodeBase64Url(), encodeBase64Url(), createPasskey(), creationOptions(), credentialJSON(), decodeDescriptor(), decodeExtensions(), encodeExtensionResult() (+4 more)

### Community 152 - "authority/src/main.rs"
Cohesion: 0.11
Nodes (27): Args, Authority, authorize(), Command, Config, database_env(), database_url(), dictionary_failure() (+19 more)

### Community 153 - ".new"
Cohesion: 0.16
Nodes (25): external_write_router(), Router, concurrent_edit_and_reservation_replays_keep_keys_and_one_event(), create_and_patch_honor_parent_tag_and_replay_scope(), Fixture, full_body_and_envelope_accept_one_source_of_links(), invalid_intermediate_subtree_cannot_be_masked_by_a_later_operation(), legacy_title_receipts_are_bounded_before_commit_and_on_replay() (+17 more)

### Community 154 - "tree"
Cohesion: 0.24
Nodes (13): entry(), tree(), splitLifeAndBook(), branch(), children(), drop(), expectTree(), grip() (+5 more)

### Community 155 - "tests/external.rs"
Cohesion: 0.24
Nodes (19): a_merged_table_in_a_quote_keeps_a_head_and_covered_rows(), complex_document(), DOC, document(), every_listed_node_resolves_to_its_typed_keyed_subtree_and_exports(), inline_breaks_survive_html_and_markdown_exports(), key(), legacy_versions_and_absent_body_render_through_the_same_api() (+11 more)

### Community 156 - "tree.rs"
Cohesion: 0.23
Nodes (20): at(), edit_body(), edit_version(), Identities, identity(), key_field(), locate(), NodeOperation (+12 more)

### Community 157 - "verify_external_api.rs"
Cohesion: 0.05
Nodes (67): Api, bearer(), check_export(), check_inserted_node(), check_status(), CreatedPage, find_node(), HandleResponse (+59 more)

### Community 158 - "external-api.spec.ts"
Cohesion: 0.07
Nodes (35): DocumentDescriptions, bookTarget, cellSearch, create(), Created, createEmptyBook(), createLibraryEntry(), createPage() (+27 more)

### Community 159 - "integrations.rs"
Cohesion: 0.11
Nodes (34): is_token_id(), change_key(), Integration, Kind, detail(), list(), migrate(), Page (+26 more)

### Community 160 - "oauth.rs"
Cohesion: 0.09
Nodes (27): audit(), Auth, build(), commit(), Error, form_media(), MCP, metadata() (+19 more)

### Community 161 - "ExternalApiVerifier.tsx"
Cohesion: 0.08
Nodes (55): DocumentContext, externalApiDefinition(), ExternalApiOperation, externalApiRequest(), fieldValue(), FieldValues, verifyExternalApi(), visibleFields() (+47 more)

### Community 162 - "decide"
Cohesion: 0.11
Nodes (25): Authorization, authorize(), CONSENT_TTL, Consents, decide(), Decision, escape(), page() (+17 more)

### Community 163 - "authority/src/external.rs"
Cohesion: 0.21
Nodes (18): access(), AccessFailure, authorize(), Channel, failure_response(), principal(), router(), Auth (+10 more)

### Community 164 - "Service"
Cohesion: 0.11
Nodes (17): Result, validate(), MAX_REQUEST_BYTES, MAX_SEARCH_RESPONSE_BYTES, Grant, HeaderMap, Map, Option (+9 more)

### Community 165 - "Upstream"
Cohesion: 0.15
Nodes (11): rpc(), Grant, HeaderMap, Map, Option, Response, Result, State (+3 more)

### Community 166 - "document/external.rs"
Cohesion: 0.14
Nodes (27): code_language(), code_requires_html(), heading_page(), HeadingPage, markdown_code_html(), Node<'a>, nodes(), Block (+19 more)

### Community 167 - ".snapshot"
Cohesion: 0.25
Nodes (12): CacheKey, Call, Entry, Arc, Mutex, Option, Result, Snapshot (+4 more)

### Community 168 - "RpcError"
Cohesion: 0.28
Nodes (11): array(), Listing, render(), Result, Value, Vec, invalid_response(), RpcError (+3 more)

### Community 169 - "dispatch"
Cohesion: 0.54
Nodes (7): dispatch(), get_and_json_query(), json_query(), S, G, H, MethodRouter

### Community 170 - "browsing.spec.ts"
Cohesion: 0.08
Nodes (21): browsingClient(), json(), Reply, test, ToolResult, childcare, culture, FailedTool (+13 more)

### Community 171 - "String"
Cohesion: 0.17
Nodes (4): claim(), Namespace, Uuid, String

### Community 172 - "query"
Cohesion: 0.30
Nodes (11): external_search(), handle(), PublicHit, query(), Bytes, Call, HashMap, Response (+3 more)

### Community 173 - "Output"
Cohesion: 0.18
Nodes (14): Budget, domain_error(), Format, Output, oversized(), prose(), Map, Option (+6 more)

### Community 174 - "mutate"
Cohesion: 0.21
Nodes (18): input(), create(), edit(), mutate(), reserve(), Call, Method, Response (+10 more)

### Community 175 - "fjall/src/lib.rs"
Cohesion: 0.16
Nodes (24): directory_failure(), encode_key(), FjallStore, format_failure(), FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open() (+16 more)

### Community 176 - "reader/types.ts"
Cohesion: 0.03
Nodes (134): blockNode(), bodyToDoc(), docToBody(), inlineNodes(), readBlock(), readInline(), readRow(), readSection() (+126 more)

### Community 177 - "BrowseSession"
Cohesion: 0.18
Nodes (22): destination(), last_visible(), move_cursor(), position(), relative(), Catalog, Option, Result (+14 more)

### Community 178 - "tempdir"
Cohesion: 0.51
Nodes (9): creates_private_directories_and_rejects_broad_permissions(), opens_exclusively(), oversized_key_aborts_batch(), rejects_unknown_or_missing_format(), reopens_committed_records(), Result, satisfies_shared_contract(), tempdir() (+1 more)

### Community 179 - "Catalog"
Cohesion: 0.15
Nodes (13): Catalog, encoded_tool_response_fits_the_response_budget(), independent_posts_use_the_authenticated_grant_and_preserve_ids(), ORIGIN, request(), rpc(), HeaderMap, Map (+5 more)

### Community 180 - "words"
Cohesion: 0.23
Nodes (11): Mapped, Item, Iterator, Option, Range, Result, Self, Vec (+3 more)

### Community 181 - "seed.rs"
Cohesion: 0.20
Nodes (18): StoredDescriptions, asset(), BookFixture, PageFixture, BTreeSet, Entry, Option, Record (+10 more)

### Community 182 - "row_text"
Cohesion: 0.21
Nodes (11): ControlFlow, Document, inline_text(), MAX_CHARS, MAX_LINES, row_text(), Block, Inline (+3 more)

### Community 183 - "ReadError"
Cohesion: 0.17
Nodes (16): ApiError, BUSY, EMPTY, INVALID, STALE, ReadError, .FORBIDDEN, .INVALID_LOCATOR (+8 more)

### Community 184 - "IntegrationOptions"
Cohesion: 0.21
Nodes (9): IntegrationOptions(), disconnect(), refresh(), revoke(), toggle(), refKey(), marginPoint(), outside() (+1 more)

### Community 185 - "devDependencies"
Cohesion: 0.29
Nodes (7): devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom, typescript, vite

### Community 186 - ".new"
Cohesion: 0.23
Nodes (8): Cursor, direct_query_round_trips_a_v1_cursor(), Include, Option, Relation, Result, Self, Uuid

### Community 187 - "DocumentHooks"
Cohesion: 0.16
Nodes (13): DocumentEvent, DocumentHooks, EventType, queued_prefix(), BTreeMap, F, Into, JoinHandle (+5 more)

### Community 188 - "lindera/src/lib.rs"
Cohesion: 0.16
Nodes (15): detail(), DICTIONARY_FILES, fingerprint(), fingerprints_binary_contents_and_ignores_unrelated_files(), ipadic_fingerprint(), load_error(), metadata(), open_component() (+7 more)

### Community 189 - "authority/src/mcp/tests.rs"
Cohesion: 0.12
Nodes (41): ALICE_HASH, ALICE_TOKEN, BOB_HASH, BOB_TOKEN, body(), BOOK, browser(), COOKIE (+33 more)

### Community 190 - "account-integrations.spec.ts"
Cohesion: 0.25
Nodes (5): VerifierProtocol, bookTarget, configured, issue(), sessionHeaders()

### Community 191 - "visit"
Cohesion: 0.15
Nodes (17): entry(), Item, Renderer<'a>, FnMut, Option, Value, title(), visit() (+9 more)

### Community 192 - ".validate_edit_child"
Cohesion: 0.33
Nodes (4): Document, Option, Result, Value

### Community 193 - "BodyGate"
Cohesion: 0.25
Nodes (8): BodyGate, AtomicBool, Notify, Option, Record, Result, SharedStore, Vec

### Community 194 - "LibraryResult"
Cohesion: 0.33
Nodes (9): DeletedItem, LibraryCommand, LibraryResult, Entry, Option, Vec, Workshop, TransferMode (+1 more)

### Community 195 - "Handler"
Cohesion: 0.08
Nodes (28): CallToolRequestParams, CallToolResponse, Handler, http_config(), Operation, PROTOCOLS, respond(), Cow (+20 more)

### Community 197 - "schema.rs"
Cohesion: 0.40
Nodes (12): code(), document_tool(), handle(), resolve(), NonZeroU32, Value, search(), session_tools() (+4 more)

### Community 198 - "revoke"
Cohesion: 0.22
Nodes (16): ensure_owner_index(), GrantPage, INDEX_READY, list(), PAGE_SIZE, revoke(), router(), Auth (+8 more)

### Community 199 - ".project"
Cohesion: 0.17
Nodes (16): Budget, HopItem, Page, Reach, Catalog, Include, Item, Option (+8 more)

### Community 200 - "reader/api.ts"
Cohesion: 0.07
Nodes (42): lindera-wasm, Decoder, Kind, moveTreeEntry(), PageIdConflict, ReaderHttpError, BookSearchClient, BookSearchReply (+34 more)

### Community 201 - "Issuer"
Cohesion: 0.38
Nodes (4): Issuer, Option, Self, SharedStore

### Community 202 - "pack"
Cohesion: 0.17
Nodes (17): collection_wire_uses_current_metadata_and_reads_body_only_for_snippets(), page_collection_uses_moved_path_and_legacy_overview(), ReadLog, Memory, Mutex, Option, Record, Result (+9 more)

### Community 203 - "represent"
Cohesion: 0.27
Nodes (9): IndexQuery, levels(), PAGE, represent(), Option, RangeInclusive, Response, Result (+1 more)

### Community 204 - "editor"
Cohesion: 0.33
Nodes (6): editor(), key(), position(), select(), enterEvent(), txt()

### Community 205 - "preview_startup.rs"
Cohesion: 0.25
Nodes (13): AUTHORITY, command_errors_discard_child_output_and_preserve_the_original_failure(), CONTENT, deployment_restores_artifacts_when_https_responds_but_units_are_inactive(), diagnostic(), Fixture, HEADER, preflight_reports_the_missing_input_or_invalid_setting() (+5 more)

### Community 206 - "tests/overview.rs"
Cohesion: 0.11
Nodes (15): patch_destinations(), remap_overview_links(), BTreeMap, Option, Options, Uuid, legacy_overview(), copy_edits_only_resolved_link_destinations_and_retains_markup() (+7 more)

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
Cohesion: 0.08
Nodes (32): Results, SearchHit, Vec, Condition, Evidence, Fragment, NodeHit, Proximity (+24 more)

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

### Community 216 - "Reservation"
Cohesion: 0.40
Nodes (5): EditRequest, Reservation, ReservedIds, BTreeSet, Vec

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

### Community 222 - "cimd.rs"
Cohesion: 0.06
Nodes (49): absolute_url(), cache_age(), CALLBACK, Client, Clients, DEADLINE, decode_response(), fetch() (+41 more)

### Community 223 - "backfill_and_reader_resolution_follow_the_current_catalog"
Cohesion: 0.22
Nodes (14): backfill_and_reader_resolution_follow_the_current_catalog(), body_with_links(), put(), replacements_preserve_independent_sources_and_occurrences(), row(), Document, EntryRow, IntoIterator (+6 more)

### Community 224 - "startup_runtime"
Cohesion: 0.33
Nodes (5): main(), ExitCode, Result, startup_runtime(), Runtime

### Community 225 - "authority/tests/startup.rs"
Cohesion: 0.36
Nodes (7): assert_failure(), identifies_conditional_smtp_errors_in_toml(), PathBuf, Self, settings(), TestConfig, validates_browsing_limits_before_opening_storage()

### Community 226 - "Harness"
Cohesion: 0.17
Nodes (12): Harness, MemoryStore, Arc, Auth, BTreeMap, JoinHandle, Mutex, Option (+4 more)

### Community 227 - "ReaderPaths"
Cohesion: 0.31
Nodes (7): ReaderPaths, Catalog, HashMap, Option, Self, Uuid, Vec

### Community 228 - "ReadingPane.tsx"
Cohesion: 0.08
Nodes (42): createReaderApi(), readerRoutes, CollectionDisplay, collectionLayouts, collectionSorts, isCollectionLayout(), isCollectionSort(), validCollectionDisplay() (+34 more)

### Community 229 - "Fixture"
Cohesion: 0.29
Nodes (6): Fixture, main(), Box, Error, Result, Vec

### Community 231 - "routes_for"
Cohesion: 0.60
Nodes (5): Channel, routes(), routes_for(), Router, Upstream

### Community 233 - "editor-tag-search.spec.ts"
Cohesion: 0.17
Nodes (9): book, edited, entries, global, local, otherBook, shared, unassignable (+1 more)

### Community 234 - ".secret_work"
Cohesion: 0.50
Nodes (3): FnOnce, Send, T

### Community 240 - ".table"
Cohesion: 0.33
Nodes (5): Renderer<'a>, HeaderPosition, Option, Result, Row

### Community 243 - "scripts"
Cohesion: 0.33
Nodes (6): scripts, build, build:wasm, test, test:book-search-browser, test:e2e

### Community 244 - "external_routes"
Cohesion: 0.67
Nodes (3): external_routes(), routes(), Router

### Community 247 - "Q: 現在のWYSIWYG機能について整理して纏めてみてほしい"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: 現在のWYSIWYG機能について整理して纏めてみてほしい, Source Nodes

### Community 248 - ".analyze"
Cohesion: 0.50
Nodes (3): BadAnalyzer, Result, Vec

## Knowledge Gaps
- **848 isolated node(s):** `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS`, `PREFIX`, `EXPIRY` (+843 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1852 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **11 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `auth/src/external/tests.rs`, `add_entry`, `Preview`, `content/src/external/browsing.rs`, `choose_task`, `relations`, `advance`, `Result`, `oauth/tests.rs`, `parse_key`, `documents/src/external/tests.rs`, `operations.rs`, `crypto.rs`, `ExternalAccess`, `ssdf/tests/contract.rs`, `content/src/external/tests.rs`, `read`, `router.rs`, `Batch`, `src/overview.rs`, `Cookies`, `.new`, `Mcp`, `document.rs`, `mutations.rs`, `model/src/lib.rs`, `.issue_search_delegation`, `user`, `Catalog`, `postgres/src/lib.rs`, `StartupError`, `src/search.rs`, `tests_move_entries.rs`, `auth/src/tests.rs`, `Result`, `AuthorityAccess`, `.apply`, `Group`, `writer_app`, `wasm.rs`, `Wizard`, `Transfer`, `Term`, `content/src/external/navigation.rs`, `add_workshop`, `DictionaryAnalyzer`, `auth/src/external.rs`, `external/management.rs`, `menu.rs`, `browsing/storage.rs`, `SearchDocument`, `tests/search.rs`, `.incoming_sources`, `proximity.rs`, `content/src/search_dictionary.rs`, `AuthConfig`, `records`, `delegations.rs`, `HandleStore`, `plan.rs`, `relevance.rs`, `xtask/src/config.rs`, `records.rs`, `search_cache.rs`, `delivery.rs`, `content/src/main.rs`, `encode`, `DocumentState`, `Node`, `tokens.rs`, `documents/src/external.rs`, `ssdf/src/external.rs`, `projection.rs`, `documents/src/external/browsing/tests.rs`, `Rejection`, `auth/src/lib.rs`, `content/src/external.rs`, `Memory`, `authority/src/main.rs`, `.new`, `tests/external.rs`, `tree.rs`, `verify_external_api.rs`, `integrations.rs`, `decide`, `Service`, `Upstream`, `document/external.rs`, `.snapshot`, `RpcError`, `query`, `Output`, `mutate`, `BrowseSession`, `Catalog`, `words`, `seed.rs`, `row_text`, `.new`, `DocumentHooks`, `lindera/src/lib.rs`, `authority/src/mcp/tests.rs`, `visit`, `BodyGate`, `LibraryResult`, `Handler`, `revoke`, `.project`, `Issuer`, `pack`, `represent`, `preview_startup.rs`, `tests/overview.rs`, `SearchRequest`, `settings.rs`, `account_key`, `Reservation`, `Recorded`, `render_text`, `cimd.rs`, `authority/tests/startup.rs`, `Harness`, `ReaderPaths`, `.analyze`?**
  _High betweenness centrality (0.662) - this node is a cross-community bridge._
- **Why does `Drop` connect `content/src/external/tests.rs` to `authority/tests/startup.rs`, `Harness`, `layout.ts`, `Wizard`, `authority/src/mcp/tests.rs`?**
  _High betweenness centrality (0.402) - this node is a cross-community bridge._
- **Why does `Harness` connect `Harness` to `content/src/external/tests.rs`, `auth/src/external/tests.rs`, `String`, `auth/src/tests.rs`?**
  _High betweenness centrality (0.383) - this node is a cross-community bridge._
- **What connects `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS` to the rest of the system?**
  _848 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `documents/types.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.11260504201680673 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._