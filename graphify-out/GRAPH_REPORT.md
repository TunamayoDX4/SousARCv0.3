# Graph Report - sousarc-v0.3  (2026-12-14)

## Corpus Check
- 475 files · ~343,627 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 37 file(s) not represented in the graph (top: .css 30, .toml 3, (none) 3)

## Summary
- 6863 nodes · 18480 edges · 243 communities (222 shown, 11 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 1114 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `77483c81`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- doc-nav.test.ts
- compilerOptions
- sousarc-v3-mock/package.json
- compilerOptions
- StartupError
- auth/src/external/tests.rs
- user
- .oxlintrc.json
- app/App.tsx
- sousarc-v3-mock/tsconfig.json
- Preview
- Entry
- ReviewPage.tsx
- adapter.ts
- editorMenuTarget.ts
- content/src/external/browsing.rs
- reorderRows.test.ts
- choose_task
- searchSettings.ts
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
- EditorSession
- wasm.cjs
- compilerOptions
- documents/DocumentContent.tsx
- sousarc-authority
- ReadingPane.tsx
- test-smtp.py
- Toolbar
- dev-certs.sh
- sousarc-v3-mock/playwright.config.ts
- wasm.sh script
- Store
- ReaderHttpError
- src/overview.rs
- commands.ts
- Account
- tree-move.spec.ts
- .new
- Mcp
- editor-library.ts
- Toolbar.tsx
- Result
- mutations.rs
- editor-model.test.ts
- reader/types.ts
- model/src/lib.rs
- ui.spec.ts
- delegations.rs
- documents/src/tests.rs
- Uuid
- postgres/src/lib.rs
- editor/schema.ts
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
- document.rs
- .apply
- Group
- writer_app
- wasm.rs
- auth/src/lib.rs
- backends.rs
- editor-session.test.ts
- UserOptions.tsx
- Transfer
- Term
- externalApi.ts
- verify_transfers
- content/src/external/navigation.rs
- NotificationWidget.tsx
- menuTabs.test.ts
- Batch
- auth/src/external.rs
- external/management.rs
- menu.rs
- browsing/storage.rs
- Path
- collect_members
- SearchDocument
- tables.rs
- tests/search.rs
- records
- records.rs
- context-menu.spec.ts
- proximity.rs
- content/src/search_dictionary.rs
- editor-context-coordinates.spec.ts
- layout.ts
- xtask.sh script
- AuthConfig
- Hops
- document.ts
- GrantTarget
- plan.rs
- relevance.rs
- xtask/src/config.rs
- Account.tsx
- search_cache.rs
- xtask/src/main.rs
- Handler
- content/src/main.rs
- authority.rs
- WindowFrame
- DocumentState
- server_tls
- Node
- tokens.rs
- documents/src/external.rs
- ReaderMenus.tsx
- ssdf/src/external.rs
- projection.rs
- ApiError
- validate.py
- draftStore.ts
- documents/src/external/browsing/tests.rs
- Rejection
- .incoming_sources
- main
- content/src/external.rs
- session.ts
- auth/api.ts
- HandleStore
- authority/src/main.rs
- .new
- document/table.rs
- tests/external.rs
- tree.rs
- verify_external_api.rs
- external-api.spec.ts
- src/editor/DocumentEditor.tsx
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
- decode
- fjall/src/lib.rs
- newKey
- BrowseSession
- account-integrations.spec.ts
- Catalog
- words
- seed.rs
- Wizard
- ReadError
- DictionaryAnalyzer
- authority/src/mcp/tests.rs
- .new
- DocumentHooks
- lindera/src/lib.rs
- decode_named
- editor-tag-search.spec.ts
- visit
- .validate_edit_child
- BodyGate
- backfill_and_reader_resolution_follow_the_current_catalog
- http_config
- schema.rs
- revoke
- .project
- editorApi.ts
- ReadLog
- .list_tools
- represent
- Reservation
- preview_startup.rs
- remap_overview_links
- TooltipLayer.tsx
- process.rs
- reader-actions.spec.ts
- LibraryResult
- ReaderPaths
- settings.rs
- management_tests.rs
- tests/update.rs
- BrowseSessionLimits
- private-library.spec.ts
- SearchRequest
- render_text
- SnapshotCache
- bindTooltipEvents
- id
- cimd.rs
- .table
- row_text
- write_wasm_fixtures
- MemoryStore
- Recorded
- loadWorkshop.ts
- Fixture
- authority/tests/startup.rs
- code-block.spec.ts
- from_mock
- DraftStore
- external_routes
- TableRangeSelection
- .default
- EditorTarget
- devDependencies
- releaseEditorSession

## God Nodes (most connected - your core abstractions)
1. `Batch` - 85 edges
2. `ReadError` - 67 edges
3. `Reader()` - 65 edges
4. `parse_key()` - 58 edges
5. `newKey()` - 58 edges
6. `StartupError` - 54 edges
7. `Entry` - 51 edges
8. `ExternalAccess` - 50 edges
9. `writer_app()` - 46 edges
10. `user()` - 45 edges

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

## Communities (243 total, 11 thin omitted)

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

### Community 4 - "StartupError"
Cohesion: 0.13
Nodes (17): bind_failure(), escape(), Display, Error, ExitCode, Formatter, Into, Option (+9 more)

### Community 5 - "auth/src/external/tests.rs"
Cohesion: 0.16
Nodes (32): bearer(), BOOK, browser(), browsing_pat_requires_read_and_an_unreserved_name(), create(), external_session_requires_csrf_and_is_revoked_on_logout(), guard_passes(), integration_all_rolls_back_when_one_member_expires_waiting_for_the_writer() (+24 more)

### Community 6 - "user"
Cohesion: 0.09
Nodes (53): add_entry(), add_workshop(), entry(), a_concurrent_reorder_of_either_group_rejects_the_move_atomically(), a_move_rechecks_descendant_ids_added_by_a_concurrent_create(), a_save_started_before_move_retries_with_effective_parent_and_preserves_a_concurrent_child(), Books, deep_cycle_and_simultaneous_opposite_moves_cannot_detach_a_subtree() (+45 more)

### Community 7 - ".oxlintrc.json"
Cohesion: 0.33
Nodes (5): plugins, rules, react/only-export-components, react/rules-of-hooks, $schema

### Community 8 - "app/App.tsx"
Cohesion: 0.13
Nodes (12): App(), DocNav(), DocNavProps, workshopAssetUrls, WorkshopDocuments, useWorkshopSource(), PageFooter(), PageFooterProps (+4 more)

### Community 10 - "Preview"
Cohesion: 0.13
Nodes (30): io_cause(), acquire_lock(), artifact_failure(), ARTIFACT_REPAIR, check_file(), classified(), Config, Content (+22 more)

### Community 11 - "Entry"
Cohesion: 0.09
Nodes (39): actions, collectionFieldLabels, defaultCollectionDefinitions, readCollectionDefinition(), readOptions(), collectionDropPosition(), collectionMove(), collectionOrder() (+31 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.05
Nodes (57): previousAnchors, reviews, FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries() (+49 more)

### Community 13 - "adapter.ts"
Cohesion: 0.08
Nodes (32): prosemirror-transform, blockNode(), bodyToDoc(), inlineNodes(), readBlock(), readInline(), readRow(), readSection() (+24 more)

### Community 14 - "editorMenuTarget.ts"
Cohesion: 0.08
Nodes (36): AxisClipboardTarget, EditorClipboard, editorClipboardGuard, fallbackHint(), isWrite(), nativeEvent(), Payload, readClipboard() (+28 more)

### Community 15 - "content/src/external/browsing.rs"
Cohesion: 0.15
Nodes (44): encode(), attach(), bodyless_uri(), close(), create(), current(), current_node(), current_operation() (+36 more)

### Community 16 - "reorderRows.test.ts"
Cohesion: 0.05
Nodes (60): Navigation(), renderBranch(), toggle(), scopeLabels, dropTreeMove(), hasOrderGroup(), inBranch(), keyboardTreeMove() (+52 more)

### Community 17 - "choose_task"
Cohesion: 0.21
Nodes (17): BufRead, choose_task(), configure(), Dialog, Dialog<R, W>, displays_help_and_can_exit(), end_of_input_during_required_arguments_cancels(), Operation (+9 more)

### Community 18 - "searchSettings.ts"
Cohesion: 0.10
Nodes (34): VisibleHit, parseSearchExpression(), conjunction(), disjunction(), operand(), scopes, SearchForm(), update() (+26 more)

### Community 19 - "relations"
Cohesion: 0.11
Nodes (36): authorized_row(), Candidates, Description, ensure_index(), Include, INVALID, Item, json_response() (+28 more)

### Community 20 - "advance"
Cohesion: 0.13
Nodes (33): advance(), entry(), entry_row(), get(), hierarchy_and_siblings_follow_tree_order_and_return_lightweight_rows(), distances(), hierarchy_pages_both_directions_without_turning_at_ancestors(), link_postings_share_a_budget_across_frontiers_even_with_a_full_page() (+25 more)

### Community 21 - "Result"
Cohesion: 0.10
Nodes (33): normalize_email(), Active, Auth, ensure_flow_live(), IssuedPre, IssuedSession, Limit, new_email_token() (+25 more)

### Community 22 - "button"
Cohesion: 0.12
Nodes (43): account(), button(), chooseAccountAction(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness (+35 more)

### Community 23 - "oauth/tests.rs"
Cohesion: 0.12
Nodes (36): bearer(), between(), BOOK, BrowserTest, CALLBACK, CHALLENGE, CLIENT, code_pkce_client_resource_once_and_revocation_guards() (+28 more)

### Community 24 - "parse_key"
Cohesion: 0.12
Nodes (41): parse_key(), collection_wire_uses_current_metadata_and_reads_body_only_for_snippets(), page_collection_uses_moved_path_and_legacy_overview(), put(), BodyGate, book_revision(), dictionary_capabilities_and_revisions_use_the_loaded_identity(), external_post_search() (+33 more)

### Community 25 - "Account"
Cohesion: 0.12
Nodes (37): Account(), addAuthenticator(), captureLink(), enroll(), login(), logout(), navigate(), prepareAuthenticator() (+29 more)

### Community 26 - "documents/src/external/tests.rs"
Cohesion: 0.16
Nodes (28): ACCOUNT_RECORD, assert_unauthorized(), body(), Fixture, grant_issuance_and_reads_use_current_visibility(), GRANT_RECORD, MAX_BYTES, ORIGIN (+20 more)

### Community 27 - "operations.rs"
Cohesion: 0.13
Nodes (30): PendingSessionRead, authenticate_mcp(), document_query(), DocumentRead, focus_section(), handle_id(), invoke_mcp(), McpGrant (+22 more)

### Community 28 - "Reader.tsx"
Cohesion: 0.07
Nodes (85): ClosedTabListener, listeners, releaseClosedEditorTabs(), collectionPreferenceKey(), defaultCollectionDisplay, readCollectionDisplay(), saveCollectionDisplay(), clearReadAddress() (+77 more)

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
Cohesion: 0.14
Nodes (29): collection_snippet_preserves_body_order_and_limits(), copy_redirects_only_internal_document_keys_and_preserves_anchors(), currency_heading_and_table_cell_point_to_the_same_section(), depth_body(), editor_tags_use_boolean_records_and_optional_named_arrays(), horizontal_rules_are_keyed_v6_leaves_without_search_text(), import(), internal_links_visit_typed_nodes_at_every_depth() (+21 more)

### Community 33 - "content/src/external/tests.rs"
Cohesion: 0.10
Nodes (47): Authority, cache_requires_current_scope_and_version_on_every_read(), CHILD, children_require_one_hop_and_page_results(), concurrent_issuance_sliding_expiry_reclamation_and_restart(), credential(), data(), denied() (+39 more)

### Community 34 - "read"
Cohesion: 0.16
Nodes (20): assigned_tags(), CollectionQuery, Include, read(), read_snippet(), ApiError, ApiResult, Catalog (+12 more)

### Community 35 - "router.rs"
Cohesion: 0.06
Nodes (41): AsHeaderName, Auth, build(), cookie_hash(), CredentialsStart, deserialize_present(), EmailConfirmation, Empty (+33 more)

### Community 36 - "msgpack.rs"
Cohesion: 0.29
Nodes (15): array(), ARRAY_FIELDS, check_value(), is_array(), is_map(), marker(), MAX_DEPTH, object() (+7 more)

### Community 37 - "EditorSession"
Cohesion: 0.17
Nodes (4): EditorSession, loadError(), upgradeStoredTables(), editing()

### Community 38 - "wasm.cjs"
Cohesion: 0.05
Nodes (35): { analyze_overview, decode, encode_write, summary_units, upgrade_table_body }, anchors, assert, bad, badLink, batchMove, clearedBody, { createHash } (+27 more)

### Community 39 - "compilerOptions"
Cohesion: 0.17
Nodes (11): compilerOptions, allowImportingTsExtensions, jsx, lib, module, moduleResolution, noEmit, skipLibCheck (+3 more)

### Community 40 - "documents/DocumentContent.tsx"
Cohesion: 0.15
Nodes (17): DocumentRow, DocumentContent(), renderBlock(), renderInline(), renderRow(), DocumentViewer(), DocumentTarget, useDocumentSource() (+9 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.40
Nodes (15): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-lindera, sousarc-mcp, sousarc-model (+7 more)

### Community 42 - "ReadingPane.tsx"
Cohesion: 0.09
Nodes (36): CollectionDisplay, collectionLayouts, collectionSorts, isCollectionLayout(), isCollectionSort(), validCollectionDisplay(), updateReadAddress(), CollectionOverview() (+28 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 44 - "Toolbar"
Cohesion: 0.16
Nodes (30): linkCommand(), selectedLink(), navigateControls(), revealControl(), Toolbar(), abandon(), activateKeytipCommand(), cancelMergeOnEscape() (+22 more)

### Community 50 - "Store"
Cohesion: 0.08
Nodes (38): competing_consumers(), Memory, restart(), BTreeMap, Mutex, Option, Record, Result (+30 more)

### Community 51 - "ReaderHttpError"
Cohesion: 0.08
Nodes (40): request(), ReaderHttpError, BookSearchClient, BookSearchReply, BookSearchRequest, LinderaAnalyzer, readRevision(), Revision (+32 more)

### Community 52 - "src/overview.rs"
Cohesion: 0.10
Nodes (33): ChildRendering, analyze_overview(), analyze_overview_with_links(), DisplayText, export_overview(), image_alt(), legacy_literal(), legacy_overview() (+25 more)

### Community 53 - "commands.ts"
Cohesion: 0.06
Nodes (83): prosemirror-model, InlineMark, bandAllowed(), clipboardTable(), copy(), directions, insertTableBand(), pad() (+75 more)

### Community 54 - "Account"
Cohesion: 0.10
Nodes (37): AuthenticationResult, Challenge, Auth, CreateProof, creation_purpose(), credential_indexes(), GetProof, mldsa_challenge() (+29 more)

### Community 55 - "tree-move.spec.ts"
Cohesion: 0.18
Nodes (19): createPath, entry(), tree(), watchMoveFeedback(), splitLifeAndBook(), branch(), children(), drop() (+11 more)

### Community 56 - ".new"
Cohesion: 0.23
Nodes (17): a_global_tag_removed_during_save_is_revalidated_before_commit(), changes(), concurrent_tag_and_document_saves_publish_only_the_winning_batch(), edit(), Fixture, key(), Document, EditSnapshot (+9 more)

### Community 57 - "Mcp"
Cohesion: 0.13
Nodes (21): auth_error(), DelegationRequest, issue(), Mcp, no_store(), router(), rpc(), Auth (+13 more)

### Community 58 - "editor-library.ts"
Cohesion: 0.08
Nodes (50): article(), confirmPage(), documentTab(), edit(), editorTitle(), editPath(), form(), Harness (+42 more)

### Community 59 - "Toolbar.tsx"
Cohesion: 0.06
Nodes (50): inlineCommand(), markActive(), headerPositions, KeytipMode, KeytipOrigin, PickerOption, ToolbarControl, button() (+42 more)

### Community 60 - "Result"
Cohesion: 0.13
Nodes (22): Body, deserialize_document_links(), deserialize_metadata(), deserialize_object(), deserialize_present(), Document, HeadingLevel, Block (+14 more)

### Community 61 - "mutations.rs"
Cohesion: 0.10
Nodes (43): Action, base_revision(), Change, Completed, create(), editable(), editor_router(), EntryRow (+35 more)

### Community 62 - "editor-model.test.ts"
Cohesion: 0.07
Nodes (39): docToBody(), ancestor(), headingCommand(), insertBlock(), insertCode, insertionPoint(), insertTable, listCommand() (+31 more)

### Community 63 - "reader/types.ts"
Cohesion: 0.09
Nodes (34): createReaderApi(), Decoder, Kind, moveTreeEntry(), PageIdConflict, ReaderPayload, readerRoutes, onReorder() (+26 more)

### Community 64 - "model/src/lib.rs"
Cohesion: 0.13
Nodes (38): CollectionItem, CollectionResponse, ConflictingPageId, CreatePage, document_links(), DocumentCrumb, DocumentHeader, EditSnapshot (+30 more)

### Community 65 - "ui.spec.ts"
Cohesion: 0.13
Nodes (18): beginDrag(), book, box(), culture, documents, drag(), dropOnPane(), Harness (+10 more)

### Community 66 - "delegations.rs"
Cohesion: 0.10
Nodes (26): Auth, Binding, DelegationSession, ExpiredKeys, EXPIRY, expiry_key(), IssuedDelegation, Issuer (+18 more)

### Community 67 - "documents/src/tests.rs"
Cohesion: 0.09
Nodes (40): reindex(), User, SharedStore, User, seed_sprites(), seed_sprites_with_fresh_keys(), app(), authentication_is_required_and_private_targets_are_indistinguishable() (+32 more)

### Community 68 - "Uuid"
Cohesion: 0.11
Nodes (27): Catalog, decode(), encode(), entry_segment(), EntryRow, read_row(), read_rows(), BTreeMap (+19 more)

### Community 69 - "postgres/src/lib.rs"
Cohesion: 0.13
Nodes (27): CHECK_CONNECTION, CONNECT, decode_key(), encode_key(), format_failure(), FORMAT_VERSION, GET, initialization_failure() (+19 more)

### Community 70 - "editor/schema.ts"
Cohesion: 0.07
Nodes (36): prosemirror-schema-list, clearExit(), editorTabPlugin, followingCell, indent, inputs, isModified(), outdent (+28 more)

### Community 71 - "state.ts"
Cohesion: 0.07
Nodes (50): prosemirror-gapcursor, prosemirror-history, prosemirror-state, prosemirror-view, blockAt(), blockCursorPlugin, exteriorClicks(), click() (+42 more)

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
Cohesion: 0.19
Nodes (18): authorityBin, availablePort(), Backend, contentBin, editorTagBinary(), HarnessOptions, repo, startHarness() (+10 more)

### Community 76 - "tests_move_entries.rs"
Cohesion: 0.16
Nodes (32): assert_empty_conflict(), assert_order(), body_limit_is_configured_independently_of_the_single_move_limit(), cas_retry_rejects_new_branch_conflicts_and_a_competing_source_reorder(), cas_retry_uses_new_ancestor_order_and_preserves_new_child_and_draft(), create_page(), cross_book_branches_persist_with_hidden_descendants_versions_urls_and_tag_assignments(), hidden_and_incoming_branch_id_collisions_are_sorted_and_leave_no_writes() (+24 more)

### Community 77 - "auth/src/tests.rs"
Cohesion: 0.13
Nodes (39): assertion_proof(), Client, code_only_registration_and_recovery_keep_their_policy_across_delivery_changes(), concurrent_registration_reserves_the_key_and_keeps_the_user_id_unique(), config(), csrf_media_limits_and_expiry_are_applied_before_verification(), delivery_defaults_off_and_only_enabled_delivery_requires_smtp(), disabling_delivery_preserves_legacy_email_registration_and_recovery() (+31 more)

### Community 78 - "Result"
Cohesion: 0.17
Nodes (17): failed_restore_reports_and_keeps_the_backup(), Kind, late_failure_restores_files_and_assets_and_removes_new_entries(), Options, output_dir(), Outputs, publish(), Replacement (+9 more)

### Community 79 - "AuthorityAccess"
Cohesion: 0.23
Nodes (28): AuthorityAccess, close(), create(), credential(), empty_view(), guarded(), invalid_json(), json_response() (+20 more)

### Community 80 - "codeBlock.ts"
Cohesion: 0.05
Nodes (54): @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight, lindera-wasm (+46 more)

### Community 81 - "document.rs"
Cohesion: 0.14
Nodes (30): Block, Cell, Heading, Inline, internal_address(), internal_link(), KeyWalk, KeyWalk<'a> (+22 more)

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

### Community 86 - "auth/src/lib.rs"
Cohesion: 0.13
Nodes (20): Auth, Inner, lookup_user(), Arc, FnOnce, HeaderMap, Mutex, Option (+12 more)

### Community 87 - "backends.rs"
Cohesion: 0.52
Nodes (6): fjall_consumers(), fjall_process_restart(), fjall_restart(), fjall_stalled_renewal(), postgres(), Result

### Community 88 - "editor-session.test.ts"
Cohesion: 0.14
Nodes (23): creationKey(), forgetPageCreation(), PageCreation, PageCreationStorageError, preparePageCreation(), readPageCreation(), submitPageCreation(), createPageCommand() (+15 more)

### Community 89 - "UserOptions.tsx"
Cohesion: 0.17
Nodes (16): User, validateDisplayName(), headingId(), labels, OptionsSelection, pageFor(), SettingsHeading(), SettingsNavigation() (+8 more)

### Community 90 - "Transfer"
Cohesion: 0.16
Nodes (17): WorkingVersion, Ids, Library<'_>, ApiError, BTreeMap, Entry, EntryRow, Fn (+9 more)

### Community 91 - "Term"
Cohesion: 0.14
Nodes (20): Candidate, distance(), Field, Lexicon, BTreeMap, Field, Item, Iterator (+12 more)

### Community 92 - "externalApi.ts"
Cohesion: 0.07
Nodes (29): validApiTokenName(), asString(), currentSectionFields, Definition, exportFields, externalApiOperations, externalApiRelations, Field (+21 more)

### Community 93 - "verify_transfers"
Cohesion: 0.20
Nodes (29): book_copy_and_cut_on_fjall(), book_copy_and_cut_on_postgres(), COMMAND, confirmed_delete_racing_a_legacy_create_cannot_hide_the_new_subtree(), create_book(), create_book_and_local_tags_validate_and_store_descriptions(), create_checks_namespaces_receipts_and_clicked_targets(), create_tag() (+21 more)

### Community 94 - "content/src/external/navigation.rs"
Cohesion: 0.11
Nodes (42): csv_include(), DEFAULT_LIMIT, Description, DocumentFields, HandleDetails, HandleSummary, Include, include_query() (+34 more)

### Community 95 - "NotificationWidget.tsx"
Cohesion: 0.17
Nodes (8): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PageHeader(), PopoverMode, useHoverClickPopover()

### Community 96 - "menuTabs.test.ts"
Cohesion: 0.11
Nodes (26): documentUrl(), action(), CreateKind, documentMenu(), destinations(), kinds, LibraryCreateKind, MenuActions (+18 more)

### Community 97 - "Batch"
Cohesion: 0.08
Nodes (41): is_token_id(), change_key(), Integration, Kind, detail(), list(), migrate(), Page (+33 more)

### Community 98 - "auth/src/external.rs"
Cohesion: 0.18
Nodes (20): Auth, cookies(), Grant, grant_key(), Lookup, lookup_key(), migrate_owner(), owned_grant() (+12 more)

### Community 99 - "external/management.rs"
Cohesion: 0.15
Nodes (25): audit(), CreateToken, issue(), list(), list_revision_key(), ListTokens, not_found(), PAGE_SIZE (+17 more)

### Community 100 - "menu.rs"
Cohesion: 0.16
Nodes (22): config_first_screen_returns_to_management_and_ctrl_c_exits_everything(), editing_build_target_after_review_omits_irrelevant_options(), install_requires_a_new_destination_and_explicit_confirmation(), Job, Menu, Menu<'a>, navigate(), Page (+14 more)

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

### Community 108 - "records"
Cohesion: 0.17
Nodes (29): body_lead(), encoded_head(), ensure_current(), excerpt(), INDEXED_BYTES, IndexRow, prefix(), read_excerpt() (+21 more)

### Community 109 - "records.rs"
Cohesion: 0.12
Nodes (20): Binding, CAS_RETRIES, Challenge, CHALLENGE_TTL, ChallengeState, EMAIL_TTL, Flow, FlowState (+12 more)

### Community 111 - "proximity.rs"
Cohesion: 0.14
Nodes (18): Edge, equal_products_choose_fewer_edges_and_propagate_that_distance(), factor(), paths_remain_reachable_when_the_output_strength_underflows(), PRIMES, rank_context(), Fn, HashMap (+10 more)

### Community 112 - "content/src/search_dictionary.rs"
Cohesion: 0.11
Nodes (24): AUTHORITY, COOKIES, dictionary(), DictionaryMirror, get(), LOCAL, mirror_misses_forward_the_original_get(), mirror_requires_authority_head_for_each_hit() (+16 more)

### Community 113 - "editor-context-coordinates.spec.ts"
Cohesion: 0.16
Nodes (13): askToDelete(), center(), clipboardIds, current(), dismiss(), expectDeletedAndUndo(), formatIds, inspect() (+5 more)

### Community 114 - "layout.ts"
Cohesion: 0.07
Nodes (47): canDrop(), canSplitPane(), DropTarget, Edge, Layout, maxNodeId(), Metrics, minimumSize() (+39 more)

### Community 117 - "AuthConfig"
Cohesion: 0.12
Nodes (24): AsyncSmtpTransport, ApiVerifierConfig, AuthConfig, AuthConfigInput, email_hint(), Mailer, Default, Error (+16 more)

### Community 118 - "Hops"
Cohesion: 0.11
Nodes (23): capabilities_and_target_schemas_follow_the_grant(), domain_failures_and_encoded_output_limit_are_tool_errors(), index_contains_navigable_markdown_and_the_full_machine_page(), mixed_listings_keep_machine_json_and_escape_authored_text(), mixed_prose_has_the_requested_identifiers_and_markdown(), only_an_authority_validated_session_grant_enables_browsing(), output(), public_dispatch_receives_only_the_underlying_format() (+15 more)

### Community 119 - "document.ts"
Cohesion: 0.20
Nodes (23): children(), loadDocument(), NodeParser, parseBlock(), parseCell(), parseDocument(), parseInline(), parseItem() (+15 more)

### Community 120 - "GrantTarget"
Cohesion: 0.17
Nodes (16): EXPIRY_INDEX, expiry_key(), Grant, grant_key(), GRANT_PREFIX, GrantInfo, index_grant(), OWNER_PREFIX (+8 more)

### Community 121 - "plan.rs"
Cohesion: 0.18
Nodes (16): DEFAULT_LIMIT, Expr, FIELDS, MAX_QUERY_BYTES, MAX_TERMS, Method, methods(), Query (+8 more)

### Community 122 - "relevance.rs"
Cohesion: 0.19
Nodes (18): ASSETS, compare_mode(), compare_rank_and_latency(), ITERATIONS, legacy_top5(), LegacyRow, LIMIT, measure() (+10 more)

### Community 123 - "xtask/src/config.rs"
Cohesion: 0.17
Nodes (20): Certificates, check_output_paths(), Database, DEFAULT_DB_ENV, DEFAULT_DIR, generate(), generates_separate_configs_with_matching_limits(), leaves_existing_config_and_does_not_generate_a_partial_pair() (+12 more)

### Community 124 - "Account.tsx"
Cohesion: 0.07
Nodes (46): apiMessages, errorMessage(), makeCreationProof(), makeProof(), Screen, AuthenticationPurpose, AuthInputError, CreationPurpose (+38 more)

### Community 125 - "search_cache.rs"
Cohesion: 0.19
Nodes (17): Authority, CACHE_BYTES, each_cache_hit_requires_current_authority_version(), generation(), MAX_SNAPSHOT, read(), RETENTION, AtomicUsize (+9 more)

### Community 126 - "xtask/src/main.rs"
Cohesion: 0.19
Nodes (21): Cli, Component, execute(), is_preview_startup(), lock(), main(), PreviewAction, RollbackFailed (+13 more)

### Community 127 - "Handler"
Cohesion: 0.13
Nodes (23): deliver(), drain(), EFFECT_WINDOW, lane(), LEASE_SECONDS, now_ms(), Pending, POLL (+15 more)

### Community 128 - "content/src/main.rs"
Cohesion: 0.11
Nodes (26): Config, api_error(), ApiError, Args, Config, DocumentLimits, FileConfig, is_editor_path() (+18 more)

### Community 129 - "authority.rs"
Cohesion: 0.13
Nodes (22): Call, Failure, Param<T>, Principal, response(), Bytes, Error, FromRequestParts (+14 more)

### Community 130 - "WindowFrame"
Cohesion: 0.22
Nodes (12): place(), raise(), removeFloating(), WindowFrame(), activate(), cancel(), dragWindow(), escape() (+4 more)

### Community 131 - "DocumentState"
Cohesion: 0.12
Nodes (36): document(), document_header(), DocumentState, HeaderQuery, list_workshops(), msgpack(), msgpack_bytes(), no_store() (+28 more)

### Community 132 - "server_tls"
Cohesion: 0.15
Nodes (24): BufReader, CertificateDer, ClientConfig, main(), ExitCode, Result, run(), certs() (+16 more)

### Community 133 - "Node"
Cohesion: 0.18
Nodes (15): Node, preserve_markdown_link(), multiline(), render(), Renderer, Renderer<'a>, Arena, Block (+7 more)

### Community 134 - "tokens.rs"
Cohesion: 0.12
Nodes (38): matches_hash(), ACCESS, access_id(), ACCESS_TTL, Auth, Authorization, check_auth_params(), Code (+30 more)

### Community 135 - "documents/src/external.rs"
Cohesion: 0.10
Nodes (49): Address, canonical_key(), encode_snapshot(), external_read_router_with_hop_limit(), external_read_router_with_limits(), Generations, grant_target_visible(), https_read_path() (+41 more)

### Community 136 - "ReaderMenus.tsx"
Cohesion: 0.06
Nodes (58): App(), Invocation, contextMenuAt(), Window, clamp(), ContextMenu(), cancelHover(), dismiss() (+50 more)

### Community 137 - "ssdf/src/external.rs"
Cohesion: 0.15
Nodes (28): heading_id(), heading_index(), heading_page(), heading_uuid(), HeadingEntry, index_markdown(), index_text(), node() (+20 more)

### Community 138 - "projection.rs"
Cohesion: 0.17
Nodes (29): AssignedTags, assigned_tags(), browse_rows(), candidates(), collect(), json_space_left(), MAX_BODY_BYTES, MAX_BYTES (+21 more)

### Community 139 - "ApiError"
Cohesion: 0.20
Nodes (10): ApiError, .NOT_FOUND, Error, From, IntoResponse, Parts, Result, S (+2 more)

### Community 140 - "validate.py"
Cohesion: 0.53
Nodes (5): fragments(), descend(), key(), Validate labels against the checked-in sample and the read-only dictionary ZIPs., visit()

### Community 141 - "draftStore.ts"
Cohesion: 0.23
Nodes (16): database(), deleteOwner(), DraftCandidate, DraftRecord, expired(), forgetOwnerDrafts(), invalidateLocal(), localGenerations (+8 more)

### Community 142 - "documents/src/external/browsing/tests.rs"
Cohesion: 0.12
Nodes (34): owner_key(), User, expiry_key(), a_session_survives_restart_and_close_removes_both_rows(), authority(), BOOK, call(), CHILD (+26 more)

### Community 143 - "Rejection"
Cohesion: 0.18
Nodes (21): bounded_response(), Envelope, present(), Rejection, rpc_error(), Bytes, D, Error (+13 more)

### Community 145 - ".incoming_sources"
Cohesion: 0.17
Nodes (26): append_records(), Destination, linked_documents(), LinkTraversal, LinkTraversal<'a>, Occurrence, Posting, Postings (+18 more)

### Community 148 - "content/src/external.rs"
Cohesion: 0.11
Nodes (50): audit_result(), Channel, Param, browser_search(), BrowserQuery, create_handle(), export(), export_mime() (+42 more)

### Community 149 - "session.ts"
Cohesion: 0.13
Nodes (21): EditorWrite, CachedSession, changed(), containsTable(), CreatedPage, editorApi, restoreDraft(), equal() (+13 more)

### Community 150 - "auth/api.ts"
Cohesion: 0.07
Nodes (55): Actions, ApiToken, ApiTokenInput, apiTokenName, apiTokenNamePattern, ApiTokenPage, ApiTokenTarget, AuthError (+47 more)

### Community 151 - "HandleStore"
Cohesion: 0.18
Nodes (16): Binding, forward(), fresh(), Handle, HandleStore, LIFETIME, now(), reverse() (+8 more)

### Community 152 - "authority/src/main.rs"
Cohesion: 0.11
Nodes (27): Args, Authority, authorize(), Command, Config, database_env(), database_url(), dictionary_failure() (+19 more)

### Community 153 - ".new"
Cohesion: 0.16
Nodes (25): external_write_router(), Router, concurrent_edit_and_reservation_replays_keep_keys_and_one_event(), create_and_patch_honor_parent_tag_and_replay_scope(), Fixture, full_body_and_envelope_accept_one_source_of_links(), invalid_intermediate_subtree_cannot_be_masked_by_a_later_operation(), legacy_title_receipts_are_bounded_before_commit_and_on_replay() (+17 more)

### Community 154 - "document/table.rs"
Cohesion: 0.17
Nodes (18): Block, HeaderPosition, MAX_PADDING_CELLS, padding_key(), release(), BTreeMap, D, Deserialize (+10 more)

### Community 155 - "tests/external.rs"
Cohesion: 0.25
Nodes (18): a_merged_table_in_a_quote_keeps_a_head_and_covered_rows(), complex_document(), DOC, document(), every_listed_node_resolves_to_its_typed_keyed_subtree_and_exports(), inline_breaks_survive_html_and_markdown_exports(), key(), legacy_versions_and_absent_body_render_through_the_same_api() (+10 more)

### Community 156 - "tree.rs"
Cohesion: 0.23
Nodes (20): at(), edit_body(), edit_version(), Identities, identity(), key_field(), locate(), NodeOperation (+12 more)

### Community 157 - "verify_external_api.rs"
Cohesion: 0.05
Nodes (66): Api, bearer(), check_export(), check_inserted_node(), check_status(), CreatedPage, find_node(), HandleResponse (+58 more)

### Community 158 - "external-api.spec.ts"
Cohesion: 0.07
Nodes (34): bookTarget, cellSearch, create(), Created, createEmptyBook(), createLibraryEntry(), createPage(), DisplayFields (+26 more)

### Community 159 - "src/editor/DocumentEditor.tsx"
Cohesion: 0.05
Nodes (71): creationDescriptions(), emptyDescriptions, hasSummaryLineBreak(), meterState(), overviewLimit, overviewProblem(), summaryLimit, summaryLineProblem (+63 more)

### Community 160 - "oauth.rs"
Cohesion: 0.08
Nodes (30): audit(), Auth, build(), commit(), Error, form_media(), MCP, metadata() (+22 more)

### Community 161 - "ExternalApiVerifier.tsx"
Cohesion: 0.08
Nodes (57): DocumentContext, externalApiDefinition(), ExternalApiOperation, externalApiRequest(), fieldValue(), FieldValues, verifyExternalApi(), visibleFields() (+49 more)

### Community 162 - "decide"
Cohesion: 0.13
Nodes (23): Authorization, authorize(), CONSENT_TTL, Consents, decide(), Decision, escape(), page() (+15 more)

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
Cohesion: 0.07
Nodes (24): browsingClient(), json(), Reply, test, ToolResult, childcare, culture, FailedTool (+16 more)

### Community 171 - "String"
Cohesion: 0.18
Nodes (3): claim(), Namespace, String

### Community 172 - "query"
Cohesion: 0.23
Nodes (14): external_search(), handle(), PublicHit, query(), Results, Bytes, Call, HashMap (+6 more)

### Community 173 - "Output"
Cohesion: 0.18
Nodes (14): Budget, domain_error(), Format, Output, oversized(), prose(), Map, Option (+6 more)

### Community 174 - "decode"
Cohesion: 0.19
Nodes (20): decode(), input(), T, create(), edit(), mutate(), reserve(), Call (+12 more)

### Community 175 - "fjall/src/lib.rs"
Cohesion: 0.16
Nodes (24): directory_failure(), encode_key(), FjallStore, format_failure(), FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open() (+16 more)

### Community 176 - "newKey"
Cohesion: 0.06
Nodes (46): newKey(), BlockNode, Block, code(), examples, list(), p(), quote() (+38 more)

### Community 177 - "BrowseSession"
Cohesion: 0.18
Nodes (22): destination(), last_visible(), move_cursor(), position(), relative(), Catalog, Option, Result (+14 more)

### Community 178 - "account-integrations.spec.ts"
Cohesion: 0.22
Nodes (6): IntegrationPage, IssuedApiToken, bookTarget, configured, issue(), sessionHeaders()

### Community 179 - "Catalog"
Cohesion: 0.15
Nodes (13): Catalog, encoded_tool_response_fits_the_response_budget(), independent_posts_use_the_authenticated_grant_and_preserve_ids(), ORIGIN, request(), rpc(), HeaderMap, Map (+5 more)

### Community 180 - "words"
Cohesion: 0.21
Nodes (12): Mapped, normalize(), Item, Iterator, Option, Range, Result, Self (+4 more)

### Community 181 - "seed.rs"
Cohesion: 0.24
Nodes (15): StoredDescriptions, asset(), BookFixture, PageFixture, BTreeSet, Entry, Option, Record (+7 more)

### Community 182 - "Wizard"
Cohesion: 0.07
Nodes (39): bracketed_paste(), control(), draw_choices(), draw_controls(), draw_input(), draw_page(), edit(), Failure (+31 more)

### Community 183 - "ReadError"
Cohesion: 0.17
Nodes (16): ApiError, BUSY, EMPTY, INVALID, STALE, ReadError, .FORBIDDEN, .INVALID_LOCATOR (+8 more)

### Community 184 - "DictionaryAnalyzer"
Cohesion: 0.15
Nodes (15): asset(), router(), Arc, Method, Option, Response, Result, State (+7 more)

### Community 185 - "authority/src/mcp/tests.rs"
Cohesion: 0.06
Nodes (61): ALICE_HASH, ALICE_TOKEN, BOB_HASH, BOB_TOKEN, body(), BOOK, browser(), COOKIE (+53 more)

### Community 186 - ".new"
Cohesion: 0.23
Nodes (8): Cursor, direct_query_round_trips_a_v1_cursor(), Include, Option, Relation, Result, Self, Uuid

### Community 187 - "DocumentHooks"
Cohesion: 0.16
Nodes (13): DocumentEvent, DocumentHooks, EventType, queued_prefix(), BTreeMap, F, Into, JoinHandle (+5 more)

### Community 188 - "lindera/src/lib.rs"
Cohesion: 0.16
Nodes (15): detail(), DICTIONARY_FILES, fingerprint(), fingerprints_binary_contents_and_ignores_unrelated_files(), ipadic_fingerprint(), load_error(), metadata(), open_component() (+7 more)

### Community 189 - "decode_named"
Cohesion: 0.16
Nodes (15): decode_named(), encode(), Document, Result, T, Vec, rejects_bad_ssdf_keys_and_messagepack(), body() (+7 more)

### Community 190 - "editor-tag-search.spec.ts"
Cohesion: 0.17
Nodes (9): book, edited, entries, global, local, otherBook, shared, unassignable (+1 more)

### Community 191 - "visit"
Cohesion: 0.16
Nodes (16): entry(), Item, Renderer<'a>, FnMut, Option, Value, title(), visit() (+8 more)

### Community 192 - ".validate_edit_child"
Cohesion: 0.33
Nodes (4): Document, Option, Result, Value

### Community 193 - "BodyGate"
Cohesion: 0.25
Nodes (8): BodyGate, AtomicBool, Notify, Option, Record, Result, SharedStore, Vec

### Community 194 - "backfill_and_reader_resolution_follow_the_current_catalog"
Cohesion: 0.20
Nodes (15): WorkingEntry, backfill_and_reader_resolution_follow_the_current_catalog(), body_with_links(), put(), replacements_preserve_independent_sources_and_occurrences(), row(), Document, EntryRow (+7 more)

### Community 195 - "http_config"
Cohesion: 0.13
Nodes (14): http_config(), Operation, PROTOCOLS, respond(), Cow, Map, Option, Parts (+6 more)

### Community 197 - "schema.rs"
Cohesion: 0.40
Nodes (12): code(), document_tool(), handle(), resolve(), NonZeroU32, Value, search(), session_tools() (+4 more)

### Community 198 - "revoke"
Cohesion: 0.23
Nodes (15): ensure_owner_index(), GrantPage, INDEX_READY, list(), PAGE_SIZE, revoke(), router(), Auth (+7 more)

### Community 199 - ".project"
Cohesion: 0.17
Nodes (16): Budget, HopItem, Page, Reach, Catalog, Include, Item, Option (+8 more)

### Community 200 - "editorApi.ts"
Cohesion: 0.15
Nodes (11): createEditorApi(), Decode, EditorInputError, Encode, EditorState, EditSnapshot, entry, receipt (+3 more)

### Community 201 - "ReadLog"
Cohesion: 0.31
Nodes (7): ReadLog, Memory, Mutex, Option, Record, Result, Vec

### Community 202 - ".list_tools"
Cohesion: 0.24
Nodes (9): CallToolRequestParams, CallToolResponse, Result, T, ErrorData, ListToolsResult, PaginatedRequestParams, RequestContext (+1 more)

### Community 203 - "represent"
Cohesion: 0.27
Nodes (9): IndexQuery, levels(), PAGE, represent(), Option, RangeInclusive, Response, Result (+1 more)

### Community 204 - "Reservation"
Cohesion: 0.40
Nodes (5): EditRequest, Reservation, ReservedIds, BTreeSet, Vec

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

### Community 210 - "LibraryResult"
Cohesion: 0.33
Nodes (9): DeletedItem, LibraryCommand, LibraryResult, Entry, Option, Vec, Workshop, TransferMode (+1 more)

### Community 211 - "ReaderPaths"
Cohesion: 0.31
Nodes (7): ReaderPaths, Catalog, HashMap, Option, Self, Uuid, Vec

### Community 212 - "settings.rs"
Cohesion: 0.17
Nodes (14): Authority, Config, decode(), hint(), located(), map_path(), Authority, Error (+6 more)

### Community 213 - "management_tests.rs"
Cohesion: 0.21
Nodes (15): check_migrated_family_revocation(), disconnect(), existing_unindexed_grants_get_their_effective_expiry_and_are_pruned(), LIST, manage(), migrated_integration_revocation_wins_over_refresh_and_redeemed_code(), owner_can_reach_every_connection_across_pages(), owner_disconnect_requires_a_live_session_origin_and_csrf() (+7 more)

### Community 214 - "tests/update.rs"
Cohesion: 0.62
Nodes (6): creates_outputs_and_defaults_each_empty_or_omitted_path(), rejects_collisions_and_links_before_building(), TempDir, update(), validates_build_before_replacing_only_managed_entries(), workspace()

### Community 215 - "BrowseSessionLimits"
Cohesion: 0.23
Nodes (11): BrowseSessionLimits, ConfiguredLimits, routes(), Default, Error, NonZeroU64, Option, Router (+3 more)

### Community 216 - "private-library.spec.ts"
Cohesion: 0.36
Nodes (8): api(), authenticate(), Challenge, emailToken(), enroll(), Method, proof(), register()

### Community 217 - "SearchRequest"
Cohesion: 0.08
Nodes (32): Analyzer, Condition, Evidence, Fragment, NodeHit, Proximity, RelationWeights, Box (+24 more)

### Community 218 - "render_text"
Cohesion: 0.36
Nodes (5): render_text(), Option, Result, Value, Text

### Community 219 - "SnapshotCache"
Cohesion: 0.19
Nodes (10): Key, Arc, Bytes, Instant, Mutex, Option, Self, Uuid (+2 more)

### Community 220 - "bindTooltipEvents"
Cohesion: 0.33
Nodes (14): bindTooltipEvents(), cancelTimers(), close(), dismiss(), focusIn(), focusOut(), inBubble(), keyDown() (+6 more)

### Community 222 - "cimd.rs"
Cohesion: 0.06
Nodes (49): absolute_url(), cache_age(), CALLBACK, Client, Clients, DEADLINE, decode_response(), fetch() (+41 more)

### Community 223 - ".table"
Cohesion: 0.33
Nodes (5): Renderer<'a>, HeaderPosition, Option, Result, Row

### Community 224 - "row_text"
Cohesion: 0.20
Nodes (12): ControlFlow, Document, inline_text(), MAX_CHARS, MAX_LINES, row_text(), Block, Inline (+4 more)

### Community 225 - "write_wasm_fixtures"
Cohesion: 0.15
Nodes (14): expected_seed_render(), MOCK, mock_documents(), move_entries_request(), move_entries_requires_named_fields_at_both_levels(), D, EditSnapshot, Entry (+6 more)

### Community 226 - "MemoryStore"
Cohesion: 0.33
Nodes (7): MemoryStore, BTreeMap, Mutex, Option, Record, Result, Vec

### Community 227 - "Recorded"
Cohesion: 0.43
Nodes (5): labeled_precision_at_one(), Recorded, BTreeMap, Result, Vec

### Community 228 - "loadWorkshop.ts"
Cohesion: 0.45
Nodes (11): fetchJson(), readArray(), readString(), readText(), loadWorkshop(), register(), visitPage(), parseBook() (+3 more)

### Community 229 - "Fixture"
Cohesion: 0.29
Nodes (6): Fixture, main(), Box, Error, Result, Vec

### Community 231 - "authority/tests/startup.rs"
Cohesion: 0.36
Nodes (7): assert_failure(), identifies_conditional_smtp_errors_in_toml(), PathBuf, Self, settings(), TestConfig, validates_browsing_limits_before_opening_storage()

### Community 233 - "from_mock"
Cohesion: 0.33
Nodes (9): from_mock(), pack_with_limit(), Document, Result, Vec, unpack(), all_seven_documents_match_their_mock_and_keep_every_key(), stored_keys_survive_moves_and_title_edits() (+1 more)

### Community 234 - "DraftStore"
Cohesion: 0.22
Nodes (5): DraftStore, EditorApi, Dependencies, module, Window

### Community 235 - "external_routes"
Cohesion: 0.67
Nodes (3): external_routes(), routes(), Router

### Community 238 - ".default"
Cohesion: 0.25
Nodes (7): proxy_applies_the_larger_limit_only_to_document_writes(), Self, State, default_document_limit(), document_request_limit(), relative(), PathBuf

### Community 239 - "EditorTarget"
Cohesion: 0.28
Nodes (7): DescriptionInput, belongsTo(), draftCandidates(), EditorDraft, reopenCreateDraft(), targetKey(), EditorTarget

### Community 240 - "devDependencies"
Cohesion: 0.29
Nodes (7): devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom, typescript, vite

## Knowledge Gaps
- **802 isolated node(s):** `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS`, `PREFIX`, `EXPIRY` (+797 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1775 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **11 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `StartupError`, `auth/src/external/tests.rs`, `user`, `Preview`, `content/src/external/browsing.rs`, `choose_task`, `relations`, `advance`, `Result`, `oauth/tests.rs`, `parse_key`, `documents/src/external/tests.rs`, `operations.rs`, `crypto.rs`, `ExternalAccess`, `ssdf/tests/contract.rs`, `content/src/external/tests.rs`, `read`, `router.rs`, `Store`, `src/overview.rs`, `Account`, `.new`, `Mcp`, `Result`, `mutations.rs`, `model/src/lib.rs`, `delegations.rs`, `documents/src/tests.rs`, `Uuid`, `postgres/src/lib.rs`, `src/search.rs`, `tests_move_entries.rs`, `auth/src/tests.rs`, `Result`, `AuthorityAccess`, `document.rs`, `.apply`, `Group`, `writer_app`, `wasm.rs`, `auth/src/lib.rs`, `Transfer`, `Term`, `content/src/external/navigation.rs`, `Batch`, `auth/src/external.rs`, `external/management.rs`, `menu.rs`, `browsing/storage.rs`, `SearchDocument`, `tests/search.rs`, `records`, `records.rs`, `proximity.rs`, `content/src/search_dictionary.rs`, `AuthConfig`, `GrantTarget`, `plan.rs`, `relevance.rs`, `xtask/src/config.rs`, `search_cache.rs`, `Handler`, `content/src/main.rs`, `authority.rs`, `DocumentState`, `server_tls`, `Node`, `tokens.rs`, `documents/src/external.rs`, `ssdf/src/external.rs`, `projection.rs`, `documents/src/external/browsing/tests.rs`, `Rejection`, `.incoming_sources`, `content/src/external.rs`, `HandleStore`, `authority/src/main.rs`, `.new`, `tests/external.rs`, `tree.rs`, `verify_external_api.rs`, `decide`, `Service`, `Upstream`, `document/external.rs`, `.snapshot`, `RpcError`, `query`, `Output`, `decode`, `BrowseSession`, `Catalog`, `words`, `seed.rs`, `Wizard`, `DictionaryAnalyzer`, `authority/src/mcp/tests.rs`, `.new`, `DocumentHooks`, `lindera/src/lib.rs`, `visit`, `BodyGate`, `http_config`, `revoke`, `.project`, `ReadLog`, `represent`, `Reservation`, `preview_startup.rs`, `remap_overview_links`, `LibraryResult`, `ReaderPaths`, `settings.rs`, `SearchRequest`, `render_text`, `cimd.rs`, `row_text`, `write_wasm_fixtures`, `MemoryStore`, `Recorded`, `authority/tests/startup.rs`?**
  _High betweenness centrality (0.649) - this node is a cross-community bridge._
- **Why does `Table` connect `newKey` to `xtask/src/config.rs`, `commands.ts`?**
  _High betweenness centrality (0.305) - this node is a cross-community bridge._
- **Why does `newKey()` connect `newKey` to `editor/schema.ts`, `state.ts`, `Toolbar`, `adapter.ts`, `codeBlock.ts`, `commands.ts`, `Account.tsx`, `editor-model.test.ts`?**
  _High betweenness centrality (0.090) - this node is a cross-community bridge._
- **Are the 5 inferred relationships involving `Reader()` (e.g. with `canSplit()` and `libraryApplied()`) actually correct?**
  _`Reader()` has 5 INFERRED edges - model-reasoned connections that need verification._
- **What connects `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS` to the rest of the system?**
  _802 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `doc-nav.test.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.1396011396011396 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._