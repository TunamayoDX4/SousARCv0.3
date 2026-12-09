# Graph Report - doc-view_improvement  (2026-12-09)

## Corpus Check
- 450 files · ~321,310 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 38 file(s) not represented in the graph (top: .css 30, (none) 4, .toml 3)

## Summary
- 6591 nodes · 17724 edges · 225 communities (207 shown, 9 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 1091 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `12f6fcff`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- doc-nav.test.ts
- compilerOptions
- sousarc-v3-mock/package.json
- compilerOptions
- StartupError
- document.rs
- verify_persisted_move
- .oxlintrc.json
- app/App.tsx
- sousarc-v3-mock/tsconfig.json
- Preview
- reader/types.ts
- ReviewPage.tsx
- adapter.ts
- editorClipboard.ts
- content/src/external/browsing.rs
- reorderRows.test.ts
- choose_task
- auth/src/lib.rs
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
- session.ts
- wasm.cjs
- compilerOptions
- app/editor/DocumentEditor.tsx
- sousarc-authority
- reader/DocumentContent.tsx
- test-smtp.py
- Toolbar
- dev-certs.sh
- sousarc-v3-mock/playwright.config.ts
- wasm.sh script
- Store
- searchSettings.ts
- src/overview.rs
- tableCommands.ts
- Result
- seedSelectionTree
- .new
- Mcp
- editor-library.ts
- Toolbar.tsx
- verify_delegation_management
- mutations.rs
- ReaderMenus.tsx
- ReadingPane.tsx
- String
- ui.spec.ts
- delegations.rs
- parse_key
- Uuid
- postgres/src/lib.rs
- editor/schema.ts
- editorInput.ts
- dependencies
- PausedWrite
- src/search.rs
- startHarness
- tests_move_entries.rs
- auth/src/tests.rs
- member
- AuthorityAccess
- state.ts
- externalApi.ts
- .apply
- Group
- writer_app
- wasm.rs
- catalog.rs
- backends.rs
- SearchRequest
- UserOptions.tsx
- Transfer
- Term
- Result
- verify_transfers
- content/src/external/navigation.rs
- NotificationWidget.tsx
- ContextMenu.tsx
- Batch
- Stored
- external/management.rs
- Menu
- browsing/storage.rs
- Path
- collect_members
- SearchDocument
- tables.rs
- tests/search.rs
- documents/types.ts
- records.rs
- proximity.rs
- content/src/search_dictionary.rs
- loadWorkshop.ts
- TabDragSurface
- xtask.sh script
- AuthConfig
- seed.rs
- document.ts
- asset
- plan.rs
- relevance.rs
- xtask/src/config.rs
- AuthenticatorForms.tsx
- search_cache.rs
- xtask/src/main.rs
- Handler
- content/src/main.rs
- encode
- WindowFrame
- DocumentState
- editor-tag-search.spec.ts
- Node
- tokens.rs
- documents/src/external.rs
- devDependencies
- ssdf/src/external.rs
- projection.rs
- ApiError
- validate.py
- Token
- documents/src/external/browsing/tests.rs
- Rejection
- records
- main
- content/src/external.rs
- visit
- auth/api.ts
- HandleStore
- authority/src/main.rs
- .new
- TableRangeSelection
- tests/external.rs
- tree.rs
- verify_external_api.rs
- external-api.spec.ts
- wasm.ts
- oauth.rs
- ExternalApiVerifier.tsx
- decide
- authority/src/external.rs
- Service
- Upstream
- document/external.rs
- document_key
- RpcError
- dispatch
- browsing.spec.ts
- revoke
- query
- .render
- mutate
- fjall/src/lib.rs
- editor-model.test.ts
- BrowseSession
- account-integrations.spec.ts
- Catalog
- words
- routes_for
- Wizard
- ReadError
- authority/src/mcp/tests.rs
- content/src/external/browsing/tests.rs
- .new
- DocumentHooks
- lindera/src/lib.rs
- DocumentViewHeader.tsx
- Fixture
- .new
- .validate_edit_child
- BodyGate
- document/table.rs
- http_config
- schema.rs
- AuthInputError
- .project
- private-library.spec.ts
- ReadLog
- .search
- represent
- Completed
- Workspace.tsx
- remap_overview_links
- .response
- process.rs
- authority/tests/startup.rs
- external_routes
- startup_runtime
- settings.rs
- HeadingLevel
- .fmt
- BrowseSessionLimits
- mcpCalls
- .list_tools
- render_text
- generate
- cimd.rs
- .table
- model/src/external.rs
- bind_failure

## God Nodes (most connected - your core abstractions)
1. `Batch` - 85 edges
2. `ReadError` - 67 edges
3. `Reader()` - 65 edges
4. `parse_key()` - 58 edges
5. `StartupError` - 54 edges
6. `ExternalAccess` - 50 edges
7. `Entry` - 50 edges
8. `writer_app()` - 46 edges
9. `user()` - 45 edges
10. `AuthorityAccess` - 42 edges

## Surprising Connections (you probably didn't know these)
- `Harness` --implements--> `Drop`  [EXTRACTED]
  crates/auth/src/tests.rs → web/src/reader/TabDragSurface.tsx
- `TestDir` --implements--> `Drop`  [EXTRACTED]
  crates/authority/src/mcp/tests.rs → web/src/reader/TabDragSurface.tsx
- `TestConfig` --implements--> `Drop`  [EXTRACTED]
  crates/authority/tests/startup.rs → web/src/reader/TabDragSurface.tsx
- `Fixture` --implements--> `Drop`  [EXTRACTED]
  crates/content/src/external/tests.rs → web/src/reader/TabDragSurface.tsx
- `create()` --calls--> `random_token()`  [INFERRED]
  crates/documents/src/external/browsing.rs → crates/documents/src/external/browsing/storage.rs

## Import Cycles
- 2-file cycle: `crates/search/src/lib.rs -> crates/search/src/profile.rs -> crates/search/src/lib.rs`
- 2-file cycle: `crates/authority/src/main.rs -> crates/documents/src/external/browsing.rs -> crates/authority/src/main.rs`

## Communities (225 total, 9 thin omitted)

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
Cohesion: 0.14
Nodes (26): BufReader, CertificateDer, ClientConfig, Result, run(), ExitCode, Option, PathBuf (+18 more)

### Community 5 - "document.rs"
Cohesion: 0.14
Nodes (30): Block, Cell, Heading, Inline, internal_address(), internal_link(), KeyWalk, KeyWalk<'a> (+22 more)

### Community 6 - "verify_persisted_move"
Cohesion: 0.15
Nodes (26): a_concurrent_reorder_of_either_group_rejects_the_move_atomically(), a_move_rechecks_descendant_ids_added_by_a_concurrent_create(), a_save_started_before_move_retries_with_effective_parent_and_preserves_a_concurrent_child(), Books, deep_cycle_and_simultaneous_opposite_moves_cannot_detach_a_subtree(), empty_conflict(), key(), legacy_tree_move_preserves_documents_and_restores_tag_assignments_after_reopen() (+18 more)

### Community 7 - ".oxlintrc.json"
Cohesion: 0.33
Nodes (5): plugins, rules, react/only-export-components, react/rules-of-hooks, $schema

### Community 8 - "app/App.tsx"
Cohesion: 0.14
Nodes (11): App(), DocNav(), DocNavProps, WorkshopDocuments, useWorkshopSource(), PageFooter(), PageFooterProps, MainTabId (+3 more)

### Community 10 - "Preview"
Cohesion: 0.13
Nodes (30): io_cause(), acquire_lock(), artifact_failure(), ARTIFACT_REPAIR, check_file(), classified(), Config, Content (+22 more)

### Community 11 - "reader/types.ts"
Cohesion: 0.06
Nodes (55): Decoder, Kind, moveTreeEntry(), PageIdConflict, ReaderPayload, actions, collectionFieldLabels, defaultCollectionDefinitions (+47 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.05
Nodes (57): previousAnchors, reviews, FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries() (+49 more)

### Community 13 - "adapter.ts"
Cohesion: 0.10
Nodes (28): prosemirror-transform, blockNode(), bodyToDoc(), inlineNodes(), readBlock(), readInline(), readRow(), readSection() (+20 more)

### Community 14 - "editorClipboard.ts"
Cohesion: 0.08
Nodes (32): prosemirror-view, AxisClipboardTarget, EditorClipboard, editorClipboardGuard, fallbackHint(), isWrite(), nativeEvent(), Payload (+24 more)

### Community 15 - "content/src/external/browsing.rs"
Cohesion: 0.18
Nodes (39): attach(), bodyless_uri(), close(), create(), current(), current_node(), current_operation(), cursor() (+31 more)

### Community 16 - "reorderRows.test.ts"
Cohesion: 0.06
Nodes (57): Navigation(), renderBranch(), toggle(), scopeLabels, dropTreeMove(), hasOrderGroup(), inBranch(), keyboardTreeMove() (+49 more)

### Community 17 - "choose_task"
Cohesion: 0.21
Nodes (16): BufRead, choose_task(), configure(), Dialog, Dialog<R, W>, displays_help_and_can_exit(), end_of_input_during_required_arguments_cancels(), Operation (+8 more)

### Community 18 - "auth/src/lib.rs"
Cohesion: 0.13
Nodes (20): Auth, Inner, lookup_user(), Arc, FnOnce, HeaderMap, Mutex, Option (+12 more)

### Community 19 - "relations"
Cohesion: 0.11
Nodes (36): authorized_row(), Candidates, Description, ensure_index(), Include, INVALID, Item, json_response() (+28 more)

### Community 20 - "advance"
Cohesion: 0.12
Nodes (36): advance(), owner_key(), User, entry(), entry_row(), id(), get(), hierarchy_and_siblings_follow_tree_order_and_return_lightweight_rows() (+28 more)

### Community 21 - "Result"
Cohesion: 0.12
Nodes (28): normalize_email(), Active, Auth, ensure_flow_live(), issue_session(), IssuedPre, IssuedSession, Limit (+20 more)

### Community 22 - "button"
Cohesion: 0.11
Nodes (44): account(), button(), chooseAccountAction(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness (+36 more)

### Community 23 - "oauth/tests.rs"
Cohesion: 0.08
Nodes (51): check_migrated_family_revocation(), disconnect(), existing_unindexed_grants_get_their_effective_expiry_and_are_pruned(), LIST, manage(), migrated_integration_revocation_wins_over_refresh_and_redeemed_code(), owner_can_reach_every_connection_across_pages(), owner_disconnect_requires_a_live_session_origin_and_csrf() (+43 more)

### Community 24 - "pack"
Cohesion: 0.10
Nodes (43): BodyGate, book_revision(), dictionary_capabilities_and_revisions_use_the_loaded_identity(), external_post_search(), external_search_app(), external_search_at(), external_search_intersects_scope_and_requires_read_permission(), external_search_returns_exact_nodes_and_keeps_the_legacy_representative() (+35 more)

### Community 25 - "Account.tsx"
Cohesion: 0.09
Nodes (44): App(), Account(), addAuthenticator(), captureLink(), enroll(), login(), logout(), navigate() (+36 more)

### Community 26 - "documents/src/external/tests.rs"
Cohesion: 0.16
Nodes (28): ACCOUNT_RECORD, assert_unauthorized(), body(), Fixture, grant_issuance_and_reads_use_current_visibility(), GRANT_RECORD, MAX_BYTES, ORIGIN (+20 more)

### Community 27 - "operations.rs"
Cohesion: 0.13
Nodes (30): PendingSessionRead, authenticate_mcp(), document_query(), DocumentRead, focus_section(), handle_id(), invoke_mcp(), McpGrant (+22 more)

### Community 28 - "Reader.tsx"
Cohesion: 0.05
Nodes (114): releaseClosedEditorTabs(), collectionPreferenceKey(), defaultCollectionDisplay, readCollectionDisplay(), saveCollectionDisplay(), clearReadAddress(), readAddress(), owningBook() (+106 more)

### Community 29 - "crypto.rs"
Cohesion: 0.27
Nodes (15): AsRef, argon2(), decode(), encode(), hash(), hash_secret(), is_token(), random() (+7 more)

### Community 30 - "SplitLayout"
Cohesion: 0.15
Nodes (17): flexible, ResizeGesture, SplitLayout(), measurePair(), minimum(), moveResize(), paneSize(), resize() (+9 more)

### Community 31 - "ExternalAccess"
Cohesion: 0.11
Nodes (46): check_receipt(), Completed, consume(), create_page(), edit(), fingerprint(), invalid(), json_body() (+38 more)

### Community 32 - "ssdf/tests/contract.rs"
Cohesion: 0.07
Nodes (57): decode_named(), encode(), Document, Result, T, Vec, all_seven_documents_match_their_mock_and_keep_every_key(), collection_snippet_preserves_body_order_and_limits() (+49 more)

### Community 33 - "content/src/external/tests.rs"
Cohesion: 0.10
Nodes (47): Authority, cache_requires_current_scope_and_version_on_every_read(), CHILD, children_require_one_hop_and_page_results(), concurrent_issuance_sliding_expiry_reclamation_and_restart(), credential(), data(), denied() (+39 more)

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
Nodes (88): DescriptionInput, database(), deleteOwner(), DraftCandidate, DraftRecord, DraftStore, expired(), forgetOwnerDrafts() (+80 more)

### Community 38 - "wasm.cjs"
Cohesion: 0.06
Nodes (30): { analyze_overview, decode, encode_write, summary_units, upgrade_table_body }, anchors, assert, bad, badLink, batchMove, clearedBody, { createHash } (+22 more)

### Community 39 - "compilerOptions"
Cohesion: 0.17
Nodes (11): compilerOptions, allowImportingTsExtensions, jsx, lib, module, moduleResolution, noEmit, skipLibCheck (+3 more)

### Community 40 - "app/editor/DocumentEditor.tsx"
Cohesion: 0.17
Nodes (13): DocumentRow, DocumentViewer(), DocumentTarget, useDocumentSource(), DocumentEditor(), drop(), paste(), formatGroups (+5 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.40
Nodes (15): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-lindera, sousarc-mcp, sousarc-model (+7 more)

### Community 42 - "reader/DocumentContent.tsx"
Cohesion: 0.15
Nodes (20): DocumentContent(), DocumentNavigation, InlineLink(), renderBlock(), renderBlocks(), renderInline(), renderTable(), renderText() (+12 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 44 - "Toolbar"
Cohesion: 0.16
Nodes (31): selectedLink(), clearTableFeedback(), tableFeedback(), navigateControls(), revealControl(), Toolbar(), abandon(), activateKeytipCommand() (+23 more)

### Community 50 - "Store"
Cohesion: 0.08
Nodes (38): competing_consumers(), Memory, restart(), BTreeMap, Mutex, Option, Record, Result (+30 more)

### Community 51 - "searchSettings.ts"
Cohesion: 0.05
Nodes (72): ReaderHttpError, BookSearchClient, BookSearchReply, BookSearchRequest, LinderaAnalyzer, readRevision(), Revision, search() (+64 more)

### Community 52 - "src/overview.rs"
Cohesion: 0.10
Nodes (35): ChildRendering, code_language(), code_requires_html(), analyze_overview(), analyze_overview_with_links(), DisplayText, export_overview(), image_alt() (+27 more)

### Community 53 - "tableCommands.ts"
Cohesion: 0.08
Nodes (70): prosemirror-model, prosemirror-state, identityPlugin, bandAllowed(), clipboardTable(), copy(), directions, insertTableBand() (+62 more)

### Community 54 - "Result"
Cohesion: 0.09
Nodes (35): AuthenticationResult, Challenge, Auth, CreateProof, creation_purpose(), credential_indexes(), GetProof, mldsa_challenge() (+27 more)

### Community 55 - "seedSelectionTree"
Cohesion: 1.33
Nodes (3): seedSelectionTree(), create(), seedChildren()

### Community 56 - ".new"
Cohesion: 0.23
Nodes (17): a_global_tag_removed_during_save_is_revalidated_before_commit(), changes(), concurrent_tag_and_document_saves_publish_only_the_winning_batch(), edit(), Fixture, key(), Document, EditSnapshot (+9 more)

### Community 57 - "Mcp"
Cohesion: 0.13
Nodes (21): auth_error(), DelegationRequest, issue(), Mcp, no_store(), router(), rpc(), Auth (+13 more)

### Community 58 - "editor-library.ts"
Cohesion: 0.07
Nodes (66): article(), book, confirmPage(), createPath, documentTab(), edit(), editorTitle(), editPath() (+58 more)

### Community 59 - "Toolbar.tsx"
Cohesion: 0.07
Nodes (42): headerPositions, KeytipMode, KeytipOrigin, PickerOption, ToolbarControl, isToolbarCommandId(), ToolbarCommandId, toolbarCommands (+34 more)

### Community 60 - "verify_delegation_management"
Cohesion: 0.26
Nodes (22): body(), browser(), delegation_requires_browser_session_and_rechecks_book_and_logout(), issue_grant(), issue_grant_with_cookie(), legacy_bearer_is_rechecked_after_the_last_body_frame(), mcp_matches_document_search_for_the_delegated_book(), mcp_post() (+14 more)

### Community 61 - "mutations.rs"
Cohesion: 0.11
Nodes (41): Action, base_revision(), Change, create(), editable(), Editor, editor_router(), EntryRow (+33 more)

### Community 62 - "ReaderMenus.tsx"
Cohesion: 0.06
Nodes (51): creationDescriptions(), EditorTagCreation(), create(), write(), documentUrl(), action(), CreateKind, documentMenu() (+43 more)

### Community 63 - "ReadingPane.tsx"
Cohesion: 0.05
Nodes (75): emptyDescriptions, hasSummaryLineBreak(), meterState(), overviewLimit, overviewProblem(), summaryLimit, summaryLineProblem, summaryProblem() (+67 more)

### Community 64 - "String"
Cohesion: 0.09
Nodes (40): Namespace, CollectionItem, CollectionResponse, ConflictingPageId, CreatePage, document_links(), DocumentCrumb, DocumentHeader (+32 more)

### Community 65 - "ui.spec.ts"
Cohesion: 0.13
Nodes (19): beginDrag(), book, box(), confirmRegistrationEmail(), culture, documents, drag(), dropOnPane() (+11 more)

### Community 66 - "delegations.rs"
Cohesion: 0.10
Nodes (26): Auth, Binding, DelegationSession, ExpiredKeys, EXPIRY, expiry_key(), IssuedDelegation, Issuer (+18 more)

### Community 67 - "parse_key"
Cohesion: 0.09
Nodes (53): parse_key(), reindex(), User, add_entry(), add_workshop(), app(), authentication_is_required_and_private_targets_are_indistinguishable(), BOOK (+45 more)

### Community 68 - "Uuid"
Cohesion: 0.13
Nodes (16): Catalog, entry_segment(), EntryRow, Entry, From, HashSet, Item, Iterator (+8 more)

### Community 69 - "postgres/src/lib.rs"
Cohesion: 0.13
Nodes (27): CHECK_CONNECTION, CONNECT, decode_key(), encode_key(), format_failure(), FORMAT_VERSION, GET, initialization_failure() (+19 more)

### Community 70 - "editor/schema.ts"
Cohesion: 0.11
Nodes (23): anchored, cell, domSpans(), heading, key, keyed, linkIssue(), list (+15 more)

### Community 71 - "editorInput.ts"
Cohesion: 0.11
Nodes (21): paragraphCommand(), advanceCell, backspace(), clearEmptyItemText(), dispatchBlockChange(), edit(), editorInputPlugin, EditorKey (+13 more)

### Community 72 - "dependencies"
Cohesion: 0.11
Nodes (19): dependencies, @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight (+11 more)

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
Cohesion: 0.07
Nodes (77): bearer(), BOOK, browser(), browsing_pat_requires_read_and_an_unreserved_name(), create(), external_session_requires_csrf_and_is_revoked_on_logout(), guard_passes(), integration_all_rolls_back_when_one_member_expires_waiting_for_the_writer() (+69 more)

### Community 78 - "member"
Cohesion: 0.23
Nodes (17): concurrent_create_and_other_group_reorder_retry_but_same_group_conflicts(), groups_order_tree_search_and_tag_documents_after_reopen(), ids(), member(), move_entry(), reorder_requires_one_bounded_named_message(), revision(), Entry (+9 more)

### Community 79 - "AuthorityAccess"
Cohesion: 0.21
Nodes (31): AuthorityAccess, close(), create(), credential(), empty_view(), guarded(), invalid_json(), json_response() (+23 more)

### Community 80 - "state.ts"
Cohesion: 0.06
Nodes (42): @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight, lindera-wasm (+34 more)

### Community 81 - "externalApi.ts"
Cohesion: 0.07
Nodes (28): validApiTokenName(), asString(), currentSectionFields, Definition, exportFields, externalApiOperations, externalApiRelations, Field (+20 more)

### Community 82 - ".apply"
Cohesion: 0.17
Nodes (22): command(), Completed, CONFLICT, INVALID, Library, NewDocument, request_id(), revision() (+14 more)

### Community 83 - "Group"
Cohesion: 0.05
Nodes (57): Group, OrderRecord, Position, Projection, BTreeMap, Entry, EntryRow, HashMap (+49 more)

### Community 84 - "writer_app"
Cohesion: 0.16
Nodes (29): assert_writer_contract(), CatalogScanGate, change(), header(), legacy_original_and_working_summaries_stay_plain_and_editable(), legacy_overviews_are_indexed_and_only_one_representative_is_returned(), legacy_table_receipt_replays_and_only_a_body_write_stores_v4(), page_create_replay_reloads_catalog_after_concurrent_commit() (+21 more)

### Community 85 - "wasm.rs"
Cohesion: 0.13
Nodes (24): analyze_overview(), BookSearchSnapshot, decode(), decode_value(), encode_request(), encode_write(), JsAnalyzer, parse_object() (+16 more)

### Community 86 - "catalog.rs"
Cohesion: 0.22
Nodes (14): claim(), decode(), encode(), read_row(), read_rows(), BTreeMap, Fn, FnOnce (+6 more)

### Community 87 - "backends.rs"
Cohesion: 0.52
Nodes (6): fjall_consumers(), fjall_process_restart(), fjall_restart(), fjall_stalled_renewal(), postgres(), Result

### Community 88 - "SearchRequest"
Cohesion: 0.10
Nodes (26): Condition, Evidence, Fragment, NodeHit, RelationWeights, Box, BTreeMap, Default (+18 more)

### Community 89 - "UserOptions.tsx"
Cohesion: 0.17
Nodes (16): User, validateDisplayName(), headingId(), labels, OptionsSelection, pageFor(), SettingsHeading(), SettingsNavigation() (+8 more)

### Community 90 - "Transfer"
Cohesion: 0.11
Nodes (25): Ids, Library<'_>, ApiError, BTreeMap, Entry, EntryRow, Fn, HashSet (+17 more)

### Community 91 - "Term"
Cohesion: 0.14
Nodes (20): Candidate, distance(), Field, Lexicon, BTreeMap, Field, Item, Iterator (+12 more)

### Community 92 - "Result"
Cohesion: 0.16
Nodes (18): Body, deserialize_document_links(), deserialize_metadata(), deserialize_object(), deserialize_present(), Document, Block, D (+10 more)

### Community 93 - "verify_transfers"
Cohesion: 0.20
Nodes (30): seed_sprites(), book_copy_and_cut_on_fjall(), book_copy_and_cut_on_postgres(), COMMAND, confirmed_delete_racing_a_legacy_create_cannot_hide_the_new_subtree(), create_book(), create_book_and_local_tags_validate_and_store_descriptions(), create_checks_namespaces_receipts_and_clicked_targets() (+22 more)

### Community 94 - "content/src/external/navigation.rs"
Cohesion: 0.06
Nodes (65): csv_include(), DEFAULT_LIMIT, Description, DocumentFields, HandleDetails, HandleSummary, Include, include_query() (+57 more)

### Community 95 - "NotificationWidget.tsx"
Cohesion: 0.17
Nodes (8): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PageHeader(), PopoverMode, useHoverClickPopover()

### Community 96 - "ContextMenu.tsx"
Cohesion: 0.07
Nodes (56): bindTooltipEvents(), cancelTimers(), close(), dismiss(), focusIn(), focusOut(), inBubble(), keyDown() (+48 more)

### Community 97 - "Batch"
Cohesion: 0.09
Nodes (39): is_token_id(), change_key(), Integration, Kind, detail(), list(), migrate(), Page (+31 more)

### Community 98 - "Stored"
Cohesion: 0.17
Nodes (21): Auth, cookies(), Grant, grant_key(), Lookup, lookup_key(), migrate_owner(), owned_grant() (+13 more)

### Community 99 - "external/management.rs"
Cohesion: 0.15
Nodes (25): audit(), CreateToken, issue(), list(), list_revision_key(), ListTokens, not_found(), PAGE_SIZE (+17 more)

### Community 100 - "Menu"
Cohesion: 0.16
Nodes (21): Component, config_first_screen_returns_to_management_and_ctrl_c_exits_everything(), editing_build_target_after_review_omits_irrelevant_options(), install_requires_a_new_destination_and_explicit_confirmation(), Job, Menu, Menu<'a>, navigate() (+13 more)

### Community 101 - "browsing/storage.rs"
Cohesion: 0.13
Nodes (28): destination(), last_visible(), move_cursor(), position(), relative(), Catalog, Option, Result (+20 more)

### Community 102 - "Path"
Cohesion: 0.26
Nodes (21): Path, build(), check_dist(), copy_tree(), deploy(), publication_keeps_existing_release_and_removes_failed_stage(), publish_new(), replace_dist() (+13 more)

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

### Community 108 - "documents/types.ts"
Cohesion: 0.17
Nodes (15): workshopAssetUrls, DocumentContent(), renderBlock(), renderInline(), renderRow(), BlockNode, BookTag, DocumentBody (+7 more)

### Community 109 - "records.rs"
Cohesion: 0.11
Nodes (24): Binding, CAS_RETRIES, Challenge, CHALLENGE_TTL, ChallengeState, EMAIL_TTL, Flow, FlowState (+16 more)

### Community 111 - "proximity.rs"
Cohesion: 0.13
Nodes (19): Proximity, Edge, equal_products_choose_fewer_edges_and_propagate_that_distance(), factor(), paths_remain_reachable_when_the_output_strength_underflows(), PRIMES, rank_context(), Fn (+11 more)

### Community 112 - "content/src/search_dictionary.rs"
Cohesion: 0.14
Nodes (20): AUTHORITY, COOKIES, dictionary(), DictionaryMirror, get(), LOCAL, mirror_misses_forward_the_original_get(), mirror_requires_authority_head_for_each_hit() (+12 more)

### Community 113 - "loadWorkshop.ts"
Cohesion: 0.45
Nodes (11): fetchJson(), readArray(), readString(), readText(), loadWorkshop(), register(), visitPage(), parseBook() (+3 more)

### Community 114 - "TabDragSurface"
Cohesion: 0.21
Nodes (13): Edge, Drag, dropAt(), edgeAt(), TabDragSurface(), cancel(), clear(), clearMark() (+5 more)

### Community 117 - "AuthConfig"
Cohesion: 0.12
Nodes (24): AsyncSmtpTransport, ApiVerifierConfig, AuthConfig, AuthConfigInput, email_hint(), Mailer, Default, Error (+16 more)

### Community 118 - "seed.rs"
Cohesion: 0.20
Nodes (18): StoredDescriptions, asset(), BookFixture, PageFixture, BTreeSet, Entry, Option, Record (+10 more)

### Community 119 - "document.ts"
Cohesion: 0.46
Nodes (13): children(), loadDocument(), NodeParser, parseBlock(), parseCell(), parseDocument(), parseInline(), parseItem() (+5 more)

### Community 120 - "asset"
Cohesion: 0.27
Nodes (9): asset(), router(), Arc, Method, Option, Response, Result, State (+1 more)

### Community 121 - "plan.rs"
Cohesion: 0.18
Nodes (16): DEFAULT_LIMIT, Expr, FIELDS, MAX_QUERY_BYTES, MAX_TERMS, Method, methods(), Query (+8 more)

### Community 122 - "relevance.rs"
Cohesion: 0.19
Nodes (18): ASSETS, compare_mode(), compare_rank_and_latency(), ITERATIONS, legacy_top5(), LegacyRow, LIMIT, measure() (+10 more)

### Community 123 - "xtask/src/config.rs"
Cohesion: 0.17
Nodes (21): Certificates, check_output_paths(), Database, DEFAULT_DB_ENV, DEFAULT_DIR, generate(), generates_separate_configs_with_matching_limits(), leaves_existing_config_and_does_not_generate_a_partial_pair() (+13 more)

### Community 124 - "AuthenticatorForms.tsx"
Cohesion: 0.09
Nodes (27): AuthenticationPurpose, CreationPurpose, KeyChallenge, Method, AuthenticateForm(), submit(), Authenticator, AuthenticatorFormProps (+19 more)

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
Cohesion: 0.09
Nodes (30): Config, api_error(), ApiError, Args, Config, DocumentLimits, FileConfig, is_editor_path() (+22 more)

### Community 129 - "encode"
Cohesion: 0.12
Nodes (25): Call, decode(), encode(), Failure, Param<T>, Principal, response(), Bytes (+17 more)

### Community 130 - "WindowFrame"
Cohesion: 0.22
Nodes (12): place(), raise(), removeFloating(), WindowFrame(), activate(), cancel(), dragWindow(), escape() (+4 more)

### Community 131 - "DocumentState"
Cohesion: 0.12
Nodes (36): document(), document_header(), DocumentState, HeaderQuery, list_workshops(), msgpack(), msgpack_bytes(), no_store() (+28 more)

### Community 132 - "editor-tag-search.spec.ts"
Cohesion: 0.17
Nodes (9): book, edited, entries, global, local, otherBook, shared, unassignable (+1 more)

### Community 133 - "Node"
Cohesion: 0.18
Nodes (15): Node, preserve_markdown_link(), multiline(), render(), Renderer, Renderer<'a>, Arena, Block (+7 more)

### Community 134 - "tokens.rs"
Cohesion: 0.09
Nodes (53): matches_hash(), EXPIRY_INDEX, expiry_key(), Grant, grant_key(), GRANT_PREFIX, GrantInfo, index_grant() (+45 more)

### Community 135 - "documents/src/external.rs"
Cohesion: 0.08
Nodes (55): Address, canonical_key(), encode_snapshot(), external_read_router(), external_read_router_with_hop_limit(), external_read_router_with_limits(), Generations, grant_target_visible() (+47 more)

### Community 136 - "devDependencies"
Cohesion: 0.29
Nodes (7): devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom, typescript, vite

### Community 137 - "ssdf/src/external.rs"
Cohesion: 0.09
Nodes (40): ControlFlow, Document, inline_text(), MAX_CHARS, MAX_LINES, row_text(), Block, Inline (+32 more)

### Community 138 - "projection.rs"
Cohesion: 0.17
Nodes (29): AssignedTags, assigned_tags(), browse_rows(), candidates(), collect(), json_space_left(), MAX_BODY_BYTES, MAX_BYTES (+21 more)

### Community 139 - "ApiError"
Cohesion: 0.20
Nodes (10): ApiError, .NOT_FOUND, Error, From, IntoResponse, Parts, Result, S (+2 more)

### Community 140 - "validate.py"
Cohesion: 0.53
Nodes (5): fragments(), descend(), key(), Validate labels against the checked-in sample and the read-only dictionary ZIPs., visit()

### Community 141 - "Token"
Cohesion: 0.19
Nodes (10): Result, Token, labeled_precision_at_one(), Recorded, BTreeMap, Result, Vec, BadAnalyzer (+2 more)

### Community 142 - "documents/src/external/browsing/tests.rs"
Cohesion: 0.12
Nodes (31): expiry_key(), a_session_survives_restart_and_close_removes_both_rows(), authority(), BOOK, call(), CHILD, expiry_and_concurrency(), fjall() (+23 more)

### Community 143 - "Rejection"
Cohesion: 0.18
Nodes (21): bounded_response(), Envelope, present(), Rejection, rpc_error(), Bytes, D, Error (+13 more)

### Community 145 - "records"
Cohesion: 0.06
Nodes (76): body_lead(), encoded_head(), ensure_current(), excerpt(), INDEXED_BYTES, IndexRow, append_records(), Destination (+68 more)

### Community 148 - "content/src/external.rs"
Cohesion: 0.14
Nodes (42): audit_result(), Param, browser_search(), BrowserQuery, create_handle(), export(), export_mime(), ExportQuery (+34 more)

### Community 149 - "visit"
Cohesion: 0.35
Nodes (8): entry(), Item, Renderer<'a>, FnMut, Option, Value, title(), visit()

### Community 150 - "auth/api.ts"
Cohesion: 0.07
Nodes (54): Actions, ApiToken, ApiTokenInput, apiTokenName, apiTokenNamePattern, ApiTokenPage, ApiTokenTarget, AuthError (+46 more)

### Community 151 - "HandleStore"
Cohesion: 0.18
Nodes (16): Binding, forward(), fresh(), Handle, HandleStore, LIFETIME, now(), reverse() (+8 more)

### Community 152 - "authority/src/main.rs"
Cohesion: 0.11
Nodes (27): Args, Authority, authorize(), Command, Config, database_env(), database_url(), dictionary_failure() (+19 more)

### Community 153 - ".new"
Cohesion: 0.16
Nodes (24): external_write_router(), Router, concurrent_edit_and_reservation_replays_keep_keys_and_one_event(), create_and_patch_honor_parent_tag_and_replay_scope(), Fixture, full_body_and_envelope_accept_one_source_of_links(), invalid_intermediate_subtree_cannot_be_masked_by_a_later_operation(), legacy_title_receipts_are_bounded_before_commit_and_on_replay() (+16 more)

### Community 155 - "tests/external.rs"
Cohesion: 0.25
Nodes (17): a_merged_table_in_a_quote_keeps_a_head_and_covered_rows(), complex_document(), DOC, document(), every_listed_node_resolves_to_its_typed_keyed_subtree_and_exports(), inline_breaks_survive_html_and_markdown_exports(), key(), legacy_versions_and_absent_body_render_through_the_same_api() (+9 more)

### Community 156 - "tree.rs"
Cohesion: 0.24
Nodes (19): at(), edit_body(), Identities, identity(), key_field(), locate(), NodeOperation, Position (+11 more)

### Community 157 - "verify_external_api.rs"
Cohesion: 0.05
Nodes (66): Api, bearer(), check_export(), check_inserted_node(), check_status(), CreatedPage, find_node(), HandleResponse (+58 more)

### Community 158 - "external-api.spec.ts"
Cohesion: 0.07
Nodes (35): TableCell, bookTarget, cellSearch, create(), Created, createEmptyBook(), createLibraryEntry(), createPage() (+27 more)

### Community 159 - "wasm.ts"
Cohesion: 0.22
Nodes (15): MeasurementReply, MeasurementRequest, measure(), pending, startWorker(), useMainThread(), editorApi, analyzeOverview() (+7 more)

### Community 160 - "oauth.rs"
Cohesion: 0.08
Nodes (30): audit(), Auth, build(), commit(), Error, form_media(), MCP, metadata() (+22 more)

### Community 161 - "ExternalApiVerifier.tsx"
Cohesion: 0.08
Nodes (57): VerifierProtocol, DocumentContext, externalApiDefinition(), ExternalApiOperation, externalApiRequest(), fieldValue(), FieldValues, verifyExternalApi() (+49 more)

### Community 162 - "decide"
Cohesion: 0.12
Nodes (25): Authorization, authorize(), Browser, CONSENT_TTL, Consents, decide(), Decision, escape() (+17 more)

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
Nodes (22): browsingClient(), json(), Reply, test, ToolResult, childcare, culture, FailedTool (+14 more)

### Community 171 - "revoke"
Cohesion: 0.22
Nodes (16): ensure_owner_index(), GrantPage, INDEX_READY, list(), PAGE_SIZE, revoke(), router(), Auth (+8 more)

### Community 172 - "query"
Cohesion: 0.23
Nodes (14): external_search(), handle(), PublicHit, query(), Results, Bytes, Call, HashMap (+6 more)

### Community 173 - ".render"
Cohesion: 0.19
Nodes (12): Budget, domain_error(), Format, oversized(), prose(), Option, Response, Result (+4 more)

### Community 174 - "mutate"
Cohesion: 0.40
Nodes (12): input(), create(), edit(), mutate(), reserve(), Call, Method, Response (+4 more)

### Community 175 - "fjall/src/lib.rs"
Cohesion: 0.16
Nodes (24): directory_failure(), encode_key(), FjallStore, format_failure(), FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open() (+16 more)

### Community 176 - "editor-model.test.ts"
Cohesion: 0.07
Nodes (50): docToBody(), ancestor(), headingCommand(), inlineCommand(), InlineMark, insertBlock(), insertCode, insertionPoint() (+42 more)

### Community 177 - "BrowseSession"
Cohesion: 0.20
Nodes (15): Vec, ScopedRequest, SessionList, Vec, SessionList, BrowsePosition, BrowseScope, BrowseSession (+7 more)

### Community 178 - "account-integrations.spec.ts"
Cohesion: 0.29
Nodes (4): bookTarget, configured, issue(), sessionHeaders()

### Community 179 - "Catalog"
Cohesion: 0.15
Nodes (13): Catalog, encoded_tool_response_fits_the_response_budget(), independent_posts_use_the_authenticated_grant_and_preserve_ids(), ORIGIN, request(), rpc(), HeaderMap, Map (+5 more)

### Community 180 - "words"
Cohesion: 0.21
Nodes (12): Mapped, normalize(), Item, Iterator, Option, Range, Result, Self (+4 more)

### Community 181 - "routes_for"
Cohesion: 0.60
Nodes (5): Channel, routes(), routes_for(), Router, Upstream

### Community 182 - "Wizard"
Cohesion: 0.05
Nodes (54): Output, Map, bracketed_paste(), control(), draw_choices(), draw_controls(), draw_input(), draw_page() (+46 more)

### Community 183 - "ReadError"
Cohesion: 0.15
Nodes (17): ApiError, BUSY, EMPTY, INVALID, STALE, ReadError, .FORBIDDEN, .INVALID_LOCATOR (+9 more)

### Community 184 - "authority/src/mcp/tests.rs"
Cohesion: 0.18
Nodes (11): ALICE_HASH, ALICE_TOKEN, BOB_HASH, BOB_TOKEN, BOOK, COOKIE, integration_revocation_session_loss_and_restart_end_search_delegations(), ORIGIN (+3 more)

### Community 185 - "content/src/external/browsing/tests.rs"
Cohesion: 0.12
Nodes (20): aliases_read_the_focused_document_and_reject_malformed_selectors_before_renewing(), Authority, CODE, Fixture, KEY, management_and_cursor_bind_to_the_grant_and_translate_document_handles(), mcp_renews_the_session_after_its_selected_format_fits(), OWNER (+12 more)

### Community 186 - ".new"
Cohesion: 0.23
Nodes (8): Cursor, direct_query_round_trips_a_v1_cursor(), Include, Option, Relation, Result, Self, Uuid

### Community 187 - "DocumentHooks"
Cohesion: 0.16
Nodes (13): DocumentEvent, DocumentHooks, EventType, queued_prefix(), BTreeMap, F, Into, JoinHandle (+5 more)

### Community 188 - "lindera/src/lib.rs"
Cohesion: 0.16
Nodes (15): detail(), DICTIONARY_FILES, fingerprint(), fingerprints_binary_contents_and_ignores_unrelated_files(), ipadic_fingerprint(), load_error(), metadata(), open_component() (+7 more)

### Community 189 - "DocumentViewHeader.tsx"
Cohesion: 0.20
Nodes (14): CollectionDisplay, collectionLayouts, collectionSorts, isCollectionLayout(), isCollectionSort(), validCollectionDisplay(), Address(), CollectionViewHeader() (+6 more)

### Community 190 - "Fixture"
Cohesion: 0.29
Nodes (6): Fixture, main(), Box, Error, Result, Vec

### Community 191 - ".new"
Cohesion: 0.29
Nodes (8): Fixture, Auth, Option, PathBuf, Self, SharedStore, User, TestDir

### Community 192 - ".validate_edit_child"
Cohesion: 0.33
Nodes (4): Document, Option, Result, Value

### Community 193 - "BodyGate"
Cohesion: 0.25
Nodes (8): BodyGate, AtomicBool, Notify, Option, Record, Result, SharedStore, Vec

### Community 194 - "document/table.rs"
Cohesion: 0.17
Nodes (18): Block, HeaderPosition, MAX_PADDING_CELLS, padding_key(), release(), BTreeMap, D, Deserialize (+10 more)

### Community 195 - "http_config"
Cohesion: 0.13
Nodes (14): http_config(), Operation, PROTOCOLS, respond(), Cow, Map, Option, Parts (+6 more)

### Community 197 - "schema.rs"
Cohesion: 0.31
Nodes (14): code(), document_tool(), handle(), resolve(), NonZeroU32, Result, Value, search() (+6 more)

### Community 198 - "AuthInputError"
Cohesion: 0.28
Nodes (16): makeCreationProof(), makeProof(), AuthInputError, decodeBase64Url(), encodeBase64Url(), signChallenge(), createPasskey(), creationOptions() (+8 more)

### Community 199 - ".project"
Cohesion: 0.17
Nodes (16): Budget, HopItem, Page, Reach, Catalog, Include, Item, Option (+8 more)

### Community 200 - "private-library.spec.ts"
Cohesion: 0.36
Nodes (8): api(), authenticate(), Challenge, emailToken(), enroll(), Method, proof(), register()

### Community 201 - "ReadLog"
Cohesion: 0.31
Nodes (7): ReadLog, Memory, Mutex, Option, Record, Result, Vec

### Community 202 - ".search"
Cohesion: 0.24
Nodes (9): Block, Document, FnMut, Option, Vec, search_fields(), search_node_fields(), currency_heading_and_table_cell_point_to_the_same_section() (+1 more)

### Community 203 - "represent"
Cohesion: 0.27
Nodes (9): IndexQuery, levels(), PAGE, represent(), Option, RangeInclusive, Response, Result (+1 more)

### Community 204 - "Completed"
Cohesion: 0.25
Nodes (8): Completed, EditRequest, Reservation, ReservedIds, BTreeSet, Vec, NodeKeys, SaveReceipt

### Community 205 - "Workspace.tsx"
Cohesion: 0.33
Nodes (4): narrowScreen, subscribeToWidth(), useNarrowScreen(), Workspace()

### Community 206 - "remap_overview_links"
Cohesion: 0.38
Nodes (6): patch_destinations(), remap_overview_links(), BTreeMap, Option, Uuid, copy_edits_only_resolved_link_destinations_and_retains_markup()

### Community 207 - ".response"
Cohesion: 0.40
Nodes (4): HeaderMap, Option, Uri, is_dictionary_asset()

### Community 208 - "process.rs"
Cohesion: 0.43
Nodes (6): CRASH_AFTER_EFFECT, delivery_worker(), restart(), Result, run_worker(), WORKER

### Community 209 - "authority/tests/startup.rs"
Cohesion: 0.36
Nodes (7): assert_failure(), identifies_conditional_smtp_errors_in_toml(), PathBuf, Self, settings(), TestConfig, validates_browsing_limits_before_opening_storage()

### Community 210 - "external_routes"
Cohesion: 0.67
Nodes (3): external_routes(), routes(), Router

### Community 211 - "startup_runtime"
Cohesion: 0.33
Nodes (5): main(), ExitCode, Result, startup_runtime(), Runtime

### Community 212 - "settings.rs"
Cohesion: 0.13
Nodes (17): document_request_limit(), relative(), PathBuf, Authority, Config, decode(), hint(), located() (+9 more)

### Community 213 - "HeadingLevel"
Cohesion: 0.50
Nodes (4): HeadingLevel, From, TryFrom, u8

### Community 215 - "BrowseSessionLimits"
Cohesion: 0.23
Nodes (11): BrowseSessionLimits, ConfiguredLimits, routes(), Default, Error, NonZeroU64, Option, Router (+3 more)

### Community 217 - ".list_tools"
Cohesion: 0.24
Nodes (9): CallToolRequestParams, CallToolResponse, Result, T, ErrorData, ListToolsResult, PaginatedRequestParams, RequestContext (+1 more)

### Community 218 - "render_text"
Cohesion: 0.36
Nodes (5): render_text(), Option, Result, Value, Text

### Community 221 - "generate"
Cohesion: 0.53
Nodes (8): ca_cert(), generate(), leaf(), openssl(), OUTPUTS, prepare(), restrict_stage(), Result

### Community 222 - "cimd.rs"
Cohesion: 0.06
Nodes (49): absolute_url(), cache_age(), CALLBACK, Client, Clients, DEADLINE, decode_response(), fetch() (+41 more)

### Community 225 - ".table"
Cohesion: 0.25
Nodes (7): markdown_code_html(), Renderer<'a>, HeaderPosition, Option, Result, Row, single_line_html()

### Community 227 - "model/src/external.rs"
Cohesion: 0.19
Nodes (11): DocumentLink, DocumentSnapshot, DocumentVersion, Locator, Relation, D, DocumentHeader, Entry (+3 more)

### Community 228 - "bind_failure"
Cohesion: 0.23
Nodes (8): bind_failure(), escape(), Display, Error, Into, Self, SocketAddr, runtime_failure()

## Knowledge Gaps
- **746 isolated node(s):** `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS`, `PREFIX`, `EXPIRY` (+741 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1677 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **9 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `StartupError`, `document.rs`, `verify_persisted_move`, `Preview`, `content/src/external/browsing.rs`, `choose_task`, `auth/src/lib.rs`, `relations`, `advance`, `Result`, `oauth/tests.rs`, `pack`, `documents/src/external/tests.rs`, `operations.rs`, `crypto.rs`, `ExternalAccess`, `ssdf/tests/contract.rs`, `content/src/external/tests.rs`, `read`, `router.rs`, `Store`, `src/overview.rs`, `Result`, `.new`, `Mcp`, `verify_delegation_management`, `mutations.rs`, `delegations.rs`, `parse_key`, `Uuid`, `postgres/src/lib.rs`, `src/search.rs`, `tests_move_entries.rs`, `auth/src/tests.rs`, `AuthorityAccess`, `.apply`, `Group`, `writer_app`, `wasm.rs`, `catalog.rs`, `SearchRequest`, `Transfer`, `Term`, `Result`, `content/src/external/navigation.rs`, `Batch`, `Stored`, `external/management.rs`, `Menu`, `browsing/storage.rs`, `SearchDocument`, `tests/search.rs`, `records.rs`, `proximity.rs`, `content/src/search_dictionary.rs`, `AuthConfig`, `seed.rs`, `asset`, `plan.rs`, `relevance.rs`, `xtask/src/config.rs`, `search_cache.rs`, `Handler`, `content/src/main.rs`, `encode`, `DocumentState`, `Node`, `tokens.rs`, `documents/src/external.rs`, `ssdf/src/external.rs`, `projection.rs`, `Token`, `documents/src/external/browsing/tests.rs`, `Rejection`, `records`, `content/src/external.rs`, `HandleStore`, `authority/src/main.rs`, `.new`, `tests/external.rs`, `tree.rs`, `verify_external_api.rs`, `oauth.rs`, `decide`, `Service`, `Upstream`, `document_key`, `RpcError`, `revoke`, `query`, `mutate`, `BrowseSession`, `Catalog`, `words`, `Wizard`, `content/src/external/browsing/tests.rs`, `.new`, `DocumentHooks`, `lindera/src/lib.rs`, `BodyGate`, `http_config`, `.project`, `ReadLog`, `.search`, `represent`, `Completed`, `remap_overview_links`, `authority/tests/startup.rs`, `settings.rs`, `HeadingLevel`, `render_text`, `cimd.rs`, `.table`, `model/src/external.rs`, `bind_failure`?**
  _High betweenness centrality (0.691) - this node is a cross-community bridge._
- **Why does `Table` connect `xtask/src/config.rs` to `editor-model.test.ts`, `tableCommands.ts`?**
  _High betweenness centrality (0.286) - this node is a cross-community bridge._
- **Why does `Drop` connect `content/src/external/browsing/tests.rs` to `content/src/external/tests.rs`, `auth/src/tests.rs`, `authority/tests/startup.rs`, `TabDragSurface`, `Wizard`, `.new`?**
  _High betweenness centrality (0.122) - this node is a cross-community bridge._
- **What connects `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS` to the rest of the system?**
  _746 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `doc-nav.test.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.1396011396011396 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._