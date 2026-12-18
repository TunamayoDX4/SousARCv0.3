# Graph Report - WYSIWYGの機能拡充  (2026-12-18)

## Corpus Check
- 553 files · ~422,555 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 48 file(s) not represented in the graph (top: .css 40, (none) 4, .toml 3)

## Summary
- 7726 nodes · 21277 edges · 258 communities (238 shown, 11 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 1204 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `b6a15dc7`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- documents/types.ts
- compilerOptions
- sousarc-v3-mock/package.json
- compilerOptions
- src/editor/DocumentEditor.tsx
- auth/src/external/tests.rs
- verify_persisted_move
- .oxlintrc.json
- app/App.tsx
- sousarc-v3-mock/tsconfig.json
- Preview
- ReadingPane.tsx
- ReviewPage.tsx
- helpers.ts
- ImageLibrary.tsx
- content/src/external/browsing.rs
- reader/types.ts
- choose_task
- blockFrames.ts
- relations
- related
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
- image-block-editor.test.ts
- dev-certs.sh
- sousarc-v3-mock/playwright.config.ts
- wasm.sh script
- Store
- Entry
- src/overview.rs
- prosemirror-state
- records.rs
- Toolbar.tsx
- .new
- Mcp
- editor-library.ts
- ReaderMenus.tsx
- document.rs
- mutations.rs
- ToolbarHint.tsx
- auth/api.ts
- String
- ui.spec.ts
- delegations.rs
- user
- Uuid
- postgres/src/lib.rs
- server_tls
- state.ts
- dependencies
- DocumentHooks
- src/search.rs
- startHarness
- tests_move_entries.rs
- auth/src/tests.rs
- Result
- AuthorityAccess
- code-block.test.ts
- reader-wysiwyg-v7.test.ts
- .apply
- Group
- writer_app
- wasm.rs
- TableRangeSelection
- backends.rs
- Wizard
- auth-unit.test.ts
- Transfer
- Term
- editor/schema.ts
- verify_transfers
- content/src/external/navigation.rs
- NotificationWidget.tsx
- member
- DictionaryAnalyzer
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
- TabDragSurface
- xtask.sh script
- AuthConfig
- e2e/editor.spec.ts
- private-library.spec.ts
- HandleStore
- plan.rs
- relevance.rs
- xtask/src/config.rs
- validate.rs
- search_cache.rs
- xtask/src/main.rs
- delivery.rs
- content/src/main.rs
- authority.rs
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
- Account.tsx
- documents/src/external/browsing/tests.rs
- Rejection
- auth/src/lib.rs
- main
- content/src/external.rs
- Memory
- document-links.spec.ts
- .incoming_sources
- authority/src/main.rs
- .new
- images/src/api.rs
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
- Hops
- query
- Output
- decode
- fjall/src/lib.rs
- newKey
- MoveCursor
- tempdir
- Catalog
- images/src/catalog.rs
- seed_sprites
- document/table.rs
- ImageViewer.tsx
- block-cursor.spec.ts
- devDependencies
- v7.rs
- DocumentEvent
- lindera/src/lib.rs
- authority/src/mcp/tests.rs
- encode
- search_node_fields
- .validate_edit_child
- web/package.json
- LibraryResult
- Handler
- schema.rs
- revoke
- .project
- ReaderHttpError
- Record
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
- management_tests.rs
- tests/update.rs
- BrowseSessionLimits
- v7-editor.spec.ts
- Token
- render_text
- editor-tab.spec.ts
- bindTooltipEvents
- images/src/lib.rs
- cimd.rs
- GrantTarget
- StartupError
- ReadError
- MemoryStore
- browsing/storage.rs
- reader/api.ts
- Fixture
- plain_text.rs
- code-block.spec.ts
- editor-tag-search.spec.ts
- visit
- Storage
- move_page
- words
- images/src/tests.rs
- v8.rs
- images.spec.ts
- .new
- scripts
- external_routes
- .default
- HeadingLevel
- Q: 現在のWYSIWYG機能について整理して纏めてみてほしい
- owner_key
- ColorPickerWidget.tsx
- BodyGate
- createTableRangeDragGuard
- pack
- account-integrations.spec.ts
- tests/browsing.rs
- Reservation
- storage/tests.rs
- routes

## God Nodes (most connected - your core abstractions)
1. `newKey()` - 97 edges
2. `Batch` - 88 edges
3. `ReadError` - 67 edges
4. `Reader()` - 67 edges
5. `Entry` - 65 edges
6. `parse_key()` - 58 edges
7. `prosemirror-state` - 57 edges
8. `StartupError` - 54 edges
9. `button()` - 54 edges
10. `ExternalAccess` - 50 edges

## Surprising Connections (you probably didn't know these)
- `Harness` --implements--> `Drop`  [EXTRACTED]
  crates/auth/src/tests.rs → web/src/reader/TabDragSurface.tsx
- `TestDir` --implements--> `Drop`  [EXTRACTED]
  crates/authority/src/mcp/tests.rs → web/src/reader/TabDragSurface.tsx
- `Fixture` --implements--> `Drop`  [EXTRACTED]
  crates/content/src/external/tests.rs → web/src/reader/TabDragSurface.tsx
- `create()` --calls--> `random_token()`  [INFERRED]
  crates/documents/src/external/browsing.rs → crates/documents/src/external/browsing/storage.rs
- `storage_config_uses_tagged_filesystem_and_s3_settings()` --calls--> `credential()`  [INFERRED]
  crates/images/src/storage/tests.rs → crates/images/src/storage.rs

## Import Cycles
- 2-file cycle: `crates/search/src/lib.rs -> crates/search/src/profile.rs -> crates/search/src/lib.rs`

## Communities (258 total, 11 thin omitted)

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
Cohesion: 0.06
Nodes (56): emptyDescriptions, hasSummaryLineBreak(), meterState(), overviewLimit, overviewProblem(), summaryLimit, summaryLineProblem, summaryProblem() (+48 more)

### Community 5 - "auth/src/external/tests.rs"
Cohesion: 0.17
Nodes (31): bearer(), BOOK, browser(), browsing_pat_requires_read_and_an_unreserved_name(), create(), external_session_requires_csrf_and_is_revoked_on_logout(), guard_passes(), integration_all_rolls_back_when_one_member_expires_waiting_for_the_writer() (+23 more)

### Community 6 - "verify_persisted_move"
Cohesion: 0.15
Nodes (26): a_concurrent_reorder_of_either_group_rejects_the_move_atomically(), a_move_rechecks_descendant_ids_added_by_a_concurrent_create(), a_save_started_before_move_retries_with_effective_parent_and_preserves_a_concurrent_child(), Books, deep_cycle_and_simultaneous_opposite_moves_cannot_detach_a_subtree(), empty_conflict(), key(), legacy_tree_move_preserves_documents_and_restores_tag_assignments_after_reopen() (+18 more)

### Community 7 - ".oxlintrc.json"
Cohesion: 0.33
Nodes (5): plugins, rules, react/only-export-components, react/rules-of-hooks, $schema

### Community 8 - "app/App.tsx"
Cohesion: 0.16
Nodes (10): App(), DocNav(), DocNavProps, workshopAssetUrls, WorkshopDocuments, useWorkshopSource(), PageFooter(), PageFooterProps (+2 more)

### Community 10 - "Preview"
Cohesion: 0.13
Nodes (29): acquire_lock(), artifact_failure(), ARTIFACT_REPAIR, check_file(), classified(), Config, Content, curl_failure() (+21 more)

### Community 11 - "ReadingPane.tsx"
Cohesion: 0.06
Nodes (60): actions, collectionFieldLabels, defaultCollectionDefinitions, readCollectionDefinition(), readOptions(), collectionDropPosition(), collectionMove(), collectionOrder() (+52 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.09
Nodes (41): previousAnchors, reviews, FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries() (+33 more)

### Community 13 - "helpers.ts"
Cohesion: 0.12
Nodes (16): assets, book, culture, life, mockJson(), openEditor(), ready(), settings (+8 more)

### Community 14 - "ImageLibrary.tsx"
Cohesion: 0.06
Nodes (61): measureSummary(), AccountImages(), Figure(), deleted(), unavailableImage(), ImageAction, ImageDetails(), ImageLibrary() (+53 more)

### Community 15 - "content/src/external/browsing.rs"
Cohesion: 0.14
Nodes (47): encode(), attach(), bodyless_uri(), close(), create(), current(), current_node(), current_operation() (+39 more)

### Community 16 - "reader/types.ts"
Cohesion: 0.05
Nodes (75): Navigation(), copySelected(), renderBranch(), toggle(), scopeLabels, dropTreeMove(), hasOrderGroup(), inBranch() (+67 more)

### Community 17 - "choose_task"
Cohesion: 0.20
Nodes (18): BufRead, choose_task(), configure(), Dialog, Dialog<R, W>, displays_help_and_can_exit(), end_of_input_during_required_arguments_cancels(), Operation (+10 more)

### Community 18 - "blockFrames.ts"
Cohesion: 0.05
Nodes (77): prosemirror-transform, applyFoldState(), canFold(), finishEdit(), foldState(), frameAttrs(), frameEdit, frameKey (+69 more)

### Community 19 - "relations"
Cohesion: 0.11
Nodes (36): authorized_row(), Candidates, Description, ensure_index(), Include, INVALID, Item, json_response() (+28 more)

### Community 20 - "related"
Cohesion: 0.15
Nodes (26): entry(), entry_row(), id(), get(), hierarchy_and_siblings_follow_tree_order_and_return_lightweight_rows(), hierarchy_pages_both_directions_without_turning_at_ancestors(), links_follow_shortest_visible_paths_resolve_reader_urls_and_break_cycles(), incoming_and_outgoing_links_exclude_self_and_return_each_scoped_target_once() (+18 more)

### Community 21 - "Result"
Cohesion: 0.10
Nodes (32): Active, Auth, ensure_flow_live(), IssuedPre, IssuedSession, Limit, new_email_token(), Binding (+24 more)

### Community 22 - "button"
Cohesion: 0.12
Nodes (45): account(), button(), chooseAccountAction(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness (+37 more)

### Community 23 - "oauth/tests.rs"
Cohesion: 0.12
Nodes (36): bearer(), between(), BOOK, BrowserTest, CALLBACK, CHALLENGE, CLIENT, code_pkce_client_resource_once_and_revocation_guards() (+28 more)

### Community 24 - "parse_key"
Cohesion: 0.11
Nodes (50): advance(), parse_key(), add_entry(), add_workshop(), collection_wire_uses_current_metadata_and_reads_body_only_for_snippets(), page_collection_uses_moved_path_and_legacy_overview(), update_replays_a_receipt_written_before_descriptions(), entry() (+42 more)

### Community 25 - "Account"
Cohesion: 0.13
Nodes (31): Account(), addAuthenticator(), enroll(), login(), logout(), navigate(), prepareAuthenticator(), reauthenticate() (+23 more)

### Community 26 - "documents/src/external/tests.rs"
Cohesion: 0.16
Nodes (28): ACCOUNT_RECORD, assert_unauthorized(), body(), Fixture, grant_issuance_and_reads_use_current_visibility(), GRANT_RECORD, MAX_BYTES, ORIGIN (+20 more)

### Community 27 - "operations.rs"
Cohesion: 0.13
Nodes (30): PendingSessionRead, authenticate_mcp(), document_query(), DocumentRead, focus_section(), handle_id(), invoke_mcp(), McpGrant (+22 more)

### Community 28 - "Reader.tsx"
Cohesion: 0.05
Nodes (118): releaseClosedEditorTabs(), collectionPreferenceKey(), defaultCollectionDisplay, readCollectionDisplay(), saveCollectionDisplay(), canDrop(), canSplitPane(), DropTarget (+110 more)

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
Nodes (41): AsHeaderName, Auth, build(), cookie_hash(), CredentialsStart, deserialize_present(), EmailConfirmation, Empty (+33 more)

### Community 36 - "msgpack.rs"
Cohesion: 0.29
Nodes (15): array(), ARRAY_FIELDS, check_value(), is_array(), is_map(), marker(), MAX_DEPTH, object() (+7 more)

### Community 37 - "session.ts"
Cohesion: 0.04
Nodes (80): DescriptionInput, DraftStore, createEditorApi(), request(), Decode, EditorApi, EditorInputError, EditorWrite (+72 more)

### Community 38 - "wasm.cjs"
Cohesion: 0.04
Nodes (44): { analyze_overview, decode, encode_write, summary_units, upgrade_table_body }, anchors, assert, bad, badLink, batchMove, clearedBody, { createHash } (+36 more)

### Community 39 - "compilerOptions"
Cohesion: 0.17
Nodes (11): compilerOptions, allowImportingTsExtensions, jsx, lib, module, moduleResolution, noEmit, skipLibCheck (+3 more)

### Community 40 - "documents/DocumentContent.tsx"
Cohesion: 0.10
Nodes (22): DocumentContent(), renderBlock(), renderInline(), renderRow(), DocumentViewer(), BlockNode, DocumentBody, InlineNode (+14 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.39
Nodes (16): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-images, sousarc-lindera, sousarc-mcp (+8 more)

### Community 42 - "reader/DocumentContent.tsx"
Cohesion: 0.13
Nodes (14): ImageFigure(), DocumentContent(), DocumentNavigation, InlineLink(), renderBlock(), renderBlocks(), renderInline(), renderTable() (+6 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 44 - "image-block-editor.test.ts"
Cohesion: 0.09
Nodes (38): insertBlock(), scrollEditorAnchor(), canInsertImage(), changeSelectedImage(), ImageRequest, insertImage(), replaceSelectedImage(), selectedImage() (+30 more)

### Community 50 - "Store"
Cohesion: 0.25
Nodes (10): Future, Option, Result, Send, SharedStore, Sync, Vec, Store (+2 more)

### Community 51 - "Entry"
Cohesion: 0.06
Nodes (66): LinkOutlineProps, LinkPickerContext, LinkSearchProps, browseLinkCandidates(), kindsList, LinkCandidate, LinkSearch(), linkSearchInput() (+58 more)

### Community 52 - "src/overview.rs"
Cohesion: 0.10
Nodes (33): ChildRendering, analyze_overview(), analyze_overview_with_links(), DisplayText, export_overview(), image_alt(), legacy_literal(), legacy_overview() (+25 more)

### Community 53 - "prosemirror-state"
Cohesion: 0.05
Nodes (110): prosemirror-model, prosemirror-state, prosemirror-view, cellAtPoint(), DomPoint, hitsTextRange(), selectedTextAt(), bandAllowed() (+102 more)

### Community 54 - "records.rs"
Cohesion: 0.06
Nodes (57): AuthenticationResult, Challenge, Auth, CreateProof, creation_purpose(), credential_indexes(), GetProof, mldsa_challenge() (+49 more)

### Community 55 - "Toolbar.tsx"
Cohesion: 0.05
Nodes (86): ancestor(), canInsertLinkLabel(), cellLinkRanges(), editCellLinks(), headingCommand(), inlineCommand(), InlineMark, insertCode (+78 more)

### Community 56 - ".new"
Cohesion: 0.23
Nodes (17): a_global_tag_removed_during_save_is_revalidated_before_commit(), changes(), concurrent_tag_and_document_saves_publish_only_the_winning_batch(), edit(), Fixture, key(), Document, EditSnapshot (+9 more)

### Community 57 - "Mcp"
Cohesion: 0.12
Nodes (22): auth_error(), DelegationRequest, issue(), Mcp, no_store(), router(), rpc(), Auth (+14 more)

### Community 58 - "editor-library.ts"
Cohesion: 0.09
Nodes (47): row(), article(), book, createPath, documentTab(), edit(), entry(), Harness (+39 more)

### Community 59 - "ReaderMenus.tsx"
Cohesion: 0.06
Nodes (58): creationDescriptions(), CreateTagCommand, EditorTagCreation(), create(), write(), EditorTagField(), EditorTagFieldProps, editorTagOptions() (+50 more)

### Community 60 - "document.rs"
Cohesion: 0.13
Nodes (31): BoxKind, Block, Cell, Heading, Inline, internal_address(), internal_link(), KeyWalk (+23 more)

### Community 61 - "mutations.rs"
Cohesion: 0.10
Nodes (44): Action, base_revision(), Change, Completed, create(), editable(), Editor, editor_router() (+36 more)

### Community 62 - "ToolbarHint.tsx"
Cohesion: 0.12
Nodes (18): HintBubble(), position(), hintTarget(), ToolbarHint(), ToolbarHints(), cancelTimer(), escape(), restoreFocusHint() (+10 more)

### Community 63 - "auth/api.ts"
Cohesion: 0.07
Nodes (58): Actions, ApiToken, ApiTokenInput, apiTokenName, apiTokenNamePattern, ApiTokenPage, ApiTokenTarget, AuthError (+50 more)

### Community 64 - "String"
Cohesion: 0.09
Nodes (40): Namespace, CollectionItem, CollectionResponse, ConflictingPageId, CreatePage, document_links(), DocumentCrumb, DocumentHeader (+32 more)

### Community 65 - "ui.spec.ts"
Cohesion: 0.13
Nodes (18): beginDrag(), book, box(), culture, documents, drag(), dropOnPane(), Harness (+10 more)

### Community 66 - "delegations.rs"
Cohesion: 0.10
Nodes (26): Auth, Binding, DelegationSession, ExpiredKeys, EXPIRY, expiry_key(), IssuedDelegation, Issuer (+18 more)

### Community 67 - "user"
Cohesion: 0.12
Nodes (34): app(), authentication_is_required_and_private_targets_are_indistinguishable(), BOOK, CommitGate, concurrent_seed_is_idempotent_and_rejects_other_owners_without_partial_writes(), CULTURE, fresh_keys_allow_independent_samples_for_multiple_owners(), get() (+26 more)

### Community 68 - "Uuid"
Cohesion: 0.11
Nodes (30): Catalog, claim(), decode(), encode(), entry_segment(), EntryRow, read_row(), read_rows() (+22 more)

### Community 69 - "postgres/src/lib.rs"
Cohesion: 0.16
Nodes (18): CHECK_CONNECTION, CONNECT, format_failure(), FORMAT_VERSION, GET, initialization_failure(), INITIALIZE, open() (+10 more)

### Community 70 - "server_tls"
Cohesion: 0.19
Nodes (20): BufReader, CertificateDer, ClientConfig, certs(), client_tls(), identity_failure(), key(), protocol_failure() (+12 more)

### Community 71 - "state.ts"
Cohesion: 0.05
Nodes (80): prosemirror-commands, prosemirror-gapcursor, prosemirror-history, prosemirror-schema-list, blockAt(), BlockBounds, blockBox(), blockCursorPlugin (+72 more)

### Community 72 - "dependencies"
Cohesion: 0.10
Nodes (20): dependencies, @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight (+12 more)

### Community 73 - "DocumentHooks"
Cohesion: 0.15
Nodes (22): DocumentHooks, BTreeMap, competing_consumers(), document_batch(), event(), PausedWrite, restart(), Arc (+14 more)

### Community 74 - "src/search.rs"
Cohesion: 0.14
Nodes (35): book_revision(), book_view(), BrowseQuery, BrowseSelection, Capabilities, compat(), CompatQuery, dictionary_identity() (+27 more)

### Community 75 - "startHarness"
Cohesion: 0.18
Nodes (19): authorityBin, availablePort(), Backend, contentBin, editorTagBinary(), HarnessOptions, imageStorageConfig(), repo (+11 more)

### Community 76 - "tests_move_entries.rs"
Cohesion: 0.16
Nodes (32): assert_empty_conflict(), assert_order(), body_limit_is_configured_independently_of_the_single_move_limit(), cas_retry_rejects_new_branch_conflicts_and_a_competing_source_reorder(), cas_retry_uses_new_ancestor_order_and_preserves_new_child_and_draft(), create_page(), cross_book_branches_persist_with_hidden_descendants_versions_urls_and_tag_assignments(), hidden_and_incoming_branch_id_collisions_are_sorted_and_leave_no_writes() (+24 more)

### Community 77 - "auth/src/tests.rs"
Cohesion: 0.13
Nodes (40): account_key(), assertion_proof(), Client, code_only_registration_and_recovery_keep_their_policy_across_delivery_changes(), concurrent_registration_reserves_the_key_and_keeps_the_user_id_unique(), config(), csrf_media_limits_and_expiry_are_applied_before_verification(), delivery_defaults_off_and_only_enabled_delivery_requires_smtp() (+32 more)

### Community 78 - "Result"
Cohesion: 0.17
Nodes (17): failed_restore_reports_and_keeps_the_backup(), Kind, late_failure_restores_files_and_assets_and_removes_new_entries(), Options, output_dir(), Outputs, publish(), Replacement (+9 more)

### Community 79 - "AuthorityAccess"
Cohesion: 0.21
Nodes (31): AuthorityAccess, close(), create(), credential(), empty_view(), guarded(), invalid_json(), json_response() (+23 more)

### Community 80 - "code-block.test.ts"
Cohesion: 0.15
Nodes (18): @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight, CodeBlock(), codeBlockExtensions(), codeChange() (+10 more)

### Community 81 - "reader-wysiwyg-v7.test.ts"
Cohesion: 0.13
Nodes (22): LinkOutline(), focusRow(), handleKey(), rowId(), select(), toggle(), collectHeading(), linkOutlineHeadings() (+14 more)

### Community 82 - ".apply"
Cohesion: 0.17
Nodes (22): command(), Completed, CONFLICT, INVALID, Library, NewDocument, request_id(), revision() (+14 more)

### Community 83 - "Group"
Cohesion: 0.08
Nodes (41): Group, OrderRecord, Position, Projection, BTreeMap, Entry, EntryRow, HashMap (+33 more)

### Community 84 - "writer_app"
Cohesion: 0.15
Nodes (30): reindex(), User, assert_writer_contract(), CatalogScanGate, change(), header(), legacy_original_and_working_summaries_stay_plain_and_editable(), legacy_overviews_are_indexed_and_only_one_representative_is_returned() (+22 more)

### Community 85 - "wasm.rs"
Cohesion: 0.13
Nodes (24): analyze_overview(), BookSearchSnapshot, decode(), decode_value(), encode_request(), encode_write(), JsAnalyzer, parse_object() (+16 more)

### Community 87 - "backends.rs"
Cohesion: 0.52
Nodes (6): fjall_consumers(), fjall_process_restart(), fjall_restart(), fjall_stalled_renewal(), postgres(), Result

### Community 88 - "Wizard"
Cohesion: 0.07
Nodes (41): bracketed_paste(), control(), draw_choices(), draw_controls(), draw_input(), draw_page(), edit(), Failure (+33 more)

### Community 89 - "auth-unit.test.ts"
Cohesion: 0.17
Nodes (23): captureLink(), makeCreationProof(), makeProof(), AuthInputError, EmailLink, takeEmailLink(), decodeBase64Url(), encodeBase64Url() (+15 more)

### Community 90 - "Transfer"
Cohesion: 0.17
Nodes (16): Ids, Library<'_>, ApiError, BTreeMap, Entry, EntryRow, Fn, HashSet (+8 more)

### Community 91 - "Term"
Cohesion: 0.14
Nodes (19): Candidate, distance(), Field, Lexicon, BTreeMap, Field, Item, Iterator (+11 more)

### Community 92 - "editor/schema.ts"
Cohesion: 0.07
Nodes (29): createCodeBlockView(), imageSpec, anchored, BlockEndCursor, cell, domSpans(), heading, key (+21 more)

### Community 93 - "verify_transfers"
Cohesion: 0.20
Nodes (29): book_copy_and_cut_on_fjall(), book_copy_and_cut_on_postgres(), COMMAND, confirmed_delete_racing_a_legacy_create_cannot_hide_the_new_subtree(), create_book(), create_book_and_local_tags_validate_and_store_descriptions(), create_checks_namespaces_receipts_and_clicked_targets(), create_tag() (+21 more)

### Community 94 - "content/src/external/navigation.rs"
Cohesion: 0.11
Nodes (42): csv_include(), DEFAULT_LIMIT, Description, DocumentFields, HandleDetails, HandleSummary, Include, include_query() (+34 more)

### Community 95 - "NotificationWidget.tsx"
Cohesion: 0.17
Nodes (8): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PageHeader(), PopoverMode, useHoverClickPopover()

### Community 96 - "member"
Cohesion: 0.23
Nodes (17): concurrent_create_and_other_group_reorder_retry_but_same_group_conflicts(), groups_order_tree_search_and_tag_documents_after_reopen(), ids(), member(), move_entry(), reorder_requires_one_bounded_named_message(), revision(), Entry (+9 more)

### Community 97 - "DictionaryAnalyzer"
Cohesion: 0.13
Nodes (20): asset(), router(), Arc, Method, Option, Response, Result, State (+12 more)

### Community 98 - "auth/src/external.rs"
Cohesion: 0.18
Nodes (20): Auth, cookies(), Grant, grant_key(), Lookup, lookup_key(), migrate_owner(), owned_grant() (+12 more)

### Community 99 - "external/management.rs"
Cohesion: 0.15
Nodes (26): audit(), CreateToken, is_token_id(), issue(), list(), list_revision_key(), ListTokens, not_found() (+18 more)

### Community 100 - "menu.rs"
Cohesion: 0.15
Nodes (23): config_first_screen_returns_to_management_and_ctrl_c_exits_everything(), editing_build_target_after_review_omits_irrelevant_options(), install_requires_a_new_destination_and_explicit_confirmation(), Job, Menu, Menu<'a>, navigate(), Page (+15 more)

### Community 101 - "Result"
Cohesion: 0.13
Nodes (24): Body, BoxKind, deserialize_color(), deserialize_document_links(), deserialize_frame_title(), deserialize_metadata(), deserialize_object(), deserialize_present() (+16 more)

### Community 102 - "Path"
Cohesion: 0.15
Nodes (32): Path, relative(), PathBuf, build(), check_dist(), copy_tree(), deploy(), ISOLATED_TARGET (+24 more)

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
Nodes (25): doc(), request(), Option, an_expensive_scan_preserves_only_whole_documents(), anchored_regex_can_match_a_preprocessed_token_and_empty_boundaries(), bm25_keeps_inverse_frequency_across_plain_query_leaves(), bm25_uses_filtered_corpus_stats_length_and_token_frequency(), check() (+17 more)

### Community 108 - "records"
Cohesion: 0.11
Nodes (42): body_lead(), encoded_head(), ensure_current(), excerpt(), INDEXED_BYTES, IndexRow, prefix(), read_excerpt() (+34 more)

### Community 109 - "draftStore.ts"
Cohesion: 0.25
Nodes (15): database(), deleteOwner(), DraftCandidate, DraftRecord, expired(), forgetOwnerDrafts(), invalidateLocal(), localGenerations (+7 more)

### Community 111 - "proximity.rs"
Cohesion: 0.13
Nodes (19): Proximity, Edge, equal_products_choose_fewer_edges_and_propagate_that_distance(), factor(), paths_remain_reachable_when_the_output_strength_underflows(), PRIMES, rank_context(), Fn (+11 more)

### Community 112 - "content/src/search_dictionary.rs"
Cohesion: 0.11
Nodes (24): AUTHORITY, COOKIES, dictionary(), DictionaryMirror, get(), LOCAL, mirror_misses_forward_the_original_get(), mirror_requires_authority_head_for_each_hit() (+16 more)

### Community 113 - "editorMenuTarget.ts"
Cohesion: 0.03
Nodes (104): App(), codeMenuContext, editorHeadingAnchor(), AxisClipboardTarget, clipboards, EditorClipboard, editorClipboardGuard, fallbackHint() (+96 more)

### Community 114 - "TabDragSurface"
Cohesion: 0.06
Nodes (40): assert_failure(), identifies_conditional_smtp_errors_in_toml(), PathBuf, Self, settings(), TestConfig, validates_browsing_limits_before_opening_storage(), aliases_read_the_focused_document_and_reject_malformed_selectors_before_renewing() (+32 more)

### Community 117 - "AuthConfig"
Cohesion: 0.12
Nodes (25): AsyncSmtpTransport, ApiVerifierConfig, AuthConfig, AuthConfigInput, email_hint(), Mailer, normalize_email(), Default (+17 more)

### Community 118 - "e2e/editor.spec.ts"
Cohesion: 0.09
Nodes (25): bodyEditor(), createPage(), view(), confirmPage(), editorTitle(), form(), openChildPageDialog(), pageDialog() (+17 more)

### Community 119 - "private-library.spec.ts"
Cohesion: 0.23
Nodes (12): api(), authenticate(), Challenge, emailToken(), enroll(), Method, proof(), register() (+4 more)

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
Cohesion: 0.18
Nodes (21): Certificates, check_output_paths(), Database, DEFAULT_DB_ENV, DEFAULT_DIR, generate(), generates_separate_configs_with_matching_limits(), leaves_existing_config_and_does_not_generate_a_partial_pair() (+13 more)

### Community 124 - "validate.rs"
Cohesion: 0.09
Nodes (46): check_animation(), check_jpeg_end(), check_webp_lossy_size(), decode_frames(), decode_still(), gif_frames(), limits(), MAX_ANIMATION_PIXELS (+38 more)

### Community 125 - "search_cache.rs"
Cohesion: 0.11
Nodes (27): Authority, CACHE_BYTES, each_cache_hit_requires_current_authority_version(), generation(), Key, MAX_SNAPSHOT, read(), RETENTION (+19 more)

### Community 126 - "xtask/src/main.rs"
Cohesion: 0.19
Nodes (21): Cli, Component, execute(), is_preview_startup(), lock(), main(), PreviewAction, RollbackFailed (+13 more)

### Community 127 - "delivery.rs"
Cohesion: 0.20
Nodes (17): deliver(), drain(), EFFECT_WINDOW, lane(), LEASE_SECONDS, now_ms(), Pending, POLL (+9 more)

### Community 128 - "content/src/main.rs"
Cohesion: 0.10
Nodes (30): api_error(), ApiError, Args, Config, IMAGE_COLLECTION, image_upload_and_authority_response_are_streamed(), image_upload_rejects_declared_and_streamed_overflow(), is_editor_path() (+22 more)

### Community 129 - "authority.rs"
Cohesion: 0.13
Nodes (22): Call, Failure, Param<T>, Principal, response(), Bytes, Error, FromRequestParts (+14 more)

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
Cohesion: 0.19
Nodes (15): Node, preserve_markdown_link(), multiline(), render(), Renderer, Renderer<'a>, Arena, Block (+7 more)

### Community 134 - "tokens.rs"
Cohesion: 0.13
Nodes (35): matches_hash(), ACCESS, access_id(), ACCESS_TTL, Auth, check_auth_params(), code_key(), CODE_TTL (+27 more)

### Community 135 - "documents/src/external.rs"
Cohesion: 0.11
Nodes (41): Address, canonical_key(), encode_snapshot(), Generations, grant_target_visible(), https_read_path(), JsonBuffer, LOCATOR_BYTES (+33 more)

### Community 136 - "editor-context-coordinates.spec.ts"
Cohesion: 0.11
Nodes (23): askToDelete(), axisCommand(), clipboardIds, current(), dismiss(), expectDeletedAndUndo(), formatIds, inspect() (+15 more)

### Community 137 - "ssdf/src/external.rs"
Cohesion: 0.21
Nodes (24): single_line_text(), heading_id(), heading_index(), heading_page(), heading_uuid(), HeadingEntry, index_markdown(), index_text() (+16 more)

### Community 138 - "projection.rs"
Cohesion: 0.17
Nodes (29): AssignedTags, assigned_tags(), browse_rows(), candidates(), collect(), json_space_left(), MAX_BODY_BYTES, MAX_BYTES (+21 more)

### Community 139 - "ApiError"
Cohesion: 0.20
Nodes (10): ApiError, .NOT_FOUND, Error, From, IntoResponse, Parts, Result, S (+2 more)

### Community 140 - "validate.py"
Cohesion: 0.53
Nodes (5): fragments(), descend(), key(), Validate labels against the checked-in sample and the read-only dictionary ZIPs., visit()

### Community 141 - "Account.tsx"
Cohesion: 0.06
Nodes (46): apiMessages, Screen, AuthenticationPurpose, CreateChallenge, CreateProof, CreationPurpose, GetChallenge, GetProof (+38 more)

### Community 142 - "documents/src/external/browsing/tests.rs"
Cohesion: 0.13
Nodes (31): expiry_key(), a_session_survives_restart_and_close_removes_both_rows(), authority(), BOOK, call(), CHILD, expiry_and_concurrency(), fjall() (+23 more)

### Community 143 - "Rejection"
Cohesion: 0.18
Nodes (21): bounded_response(), Envelope, present(), Rejection, rpc_error(), Bytes, D, Error (+13 more)

### Community 145 - "auth/src/lib.rs"
Cohesion: 0.13
Nodes (20): Auth, Inner, lookup_user(), Arc, FnOnce, HeaderMap, Mutex, Option (+12 more)

### Community 148 - "content/src/external.rs"
Cohesion: 0.11
Nodes (49): audit_result(), Channel, Param, browser_search(), BrowserQuery, create_handle(), export(), export_mime() (+41 more)

### Community 149 - "Memory"
Cohesion: 0.25
Nodes (9): competing_consumers(), Memory, restart(), BTreeMap, Mutex, Option, Result, Vec (+1 more)

### Community 150 - "document-links.spec.ts"
Cohesion: 0.11
Nodes (27): activeTab(), checkStoredNodes(), copyHeading(), currentTab(), destination, drag(), dragText(), key() (+19 more)

### Community 151 - ".incoming_sources"
Cohesion: 0.12
Nodes (32): append_records(), Destination, linked_documents(), LinkTraversal, LinkTraversal<'a>, Occurrence, ReaderPaths, Catalog (+24 more)

### Community 152 - "authority/src/main.rs"
Cohesion: 0.10
Nodes (28): Args, Authority, authorize(), Command, Config, database_env(), database_url(), dictionary_failure() (+20 more)

### Community 153 - ".new"
Cohesion: 0.16
Nodes (27): external_write_router(), Router, concurrent_edit_and_reservation_replays_keep_keys_and_one_event(), create_and_patch_honor_parent_tag_and_replay_scope(), Fixture, full_body_and_envelope_accept_one_source_of_links(), invalid_intermediate_subtree_cannot_be_masked_by_a_later_operation(), legacy_title_receipts_are_bounded_before_commit_and_on_replay() (+19 more)

### Community 154 - "images/src/api.rs"
Cohesion: 0.20
Nodes (27): App, Delete, Edit, Error, Filter, list(), metadata(), original() (+19 more)

### Community 155 - "tests/external.rs"
Cohesion: 0.24
Nodes (19): a_merged_table_in_a_quote_keeps_a_head_and_covered_rows(), complex_document(), DOC, document(), every_listed_node_resolves_to_its_typed_keyed_subtree_and_exports(), inline_breaks_survive_html_and_markdown_exports(), key(), legacy_versions_and_absent_body_render_through_the_same_api() (+11 more)

### Community 156 - "tree.rs"
Cohesion: 0.22
Nodes (21): at(), edit_body(), edit_version(), Identities, identity(), image_subtrees_raise_the_schema_version_and_removal_keeps_it(), key_field(), locate() (+13 more)

### Community 157 - "verify_external_api.rs"
Cohesion: 0.05
Nodes (66): Api, bearer(), check_export(), check_inserted_node(), check_status(), CreatedPage, find_node(), HandleResponse (+58 more)

### Community 158 - "external-api.spec.ts"
Cohesion: 0.07
Nodes (34): bookTarget, cellSearch, create(), Created, createEmptyBook(), createLibraryEntry(), createPage(), DisplayFields (+26 more)

### Community 159 - "Batch"
Cohesion: 0.08
Nodes (40): change_key(), Integration, Kind, detail(), list(), migrate(), Page, PAGE_SIZE (+32 more)

### Community 160 - "oauth.rs"
Cohesion: 0.09
Nodes (29): audit(), Auth, build(), commit(), Error, form_media(), MCP, metadata() (+21 more)

### Community 161 - "externalApi.ts"
Cohesion: 0.05
Nodes (80): asString(), currentSectionFields, Definition, DocumentContext, exportFields, externalApiDefinition(), ExternalApiOperation, externalApiOperations (+72 more)

### Community 162 - "decide"
Cohesion: 0.11
Nodes (25): Authorization, authorize(), CONSENT_TTL, Consents, decide(), Decision, escape(), page() (+17 more)

### Community 163 - "authority/src/external.rs"
Cohesion: 0.21
Nodes (18): access(), AccessFailure, authorize(), Channel, failure_response(), principal(), router(), Auth (+10 more)

### Community 164 - "Service"
Cohesion: 0.13
Nodes (15): MAX_REQUEST_BYTES, MAX_SEARCH_RESPONSE_BYTES, Grant, HeaderMap, Map, Option, Response, Result (+7 more)

### Community 165 - "Upstream"
Cohesion: 0.14
Nodes (12): rpc(), Grant, HeaderMap, Map, Option, Response, Result, Service (+4 more)

### Community 166 - "document/external.rs"
Cohesion: 0.11
Nodes (32): code_language(), code_requires_html(), heading_page(), HeadingPage, markdown_code_html(), Node<'a>, nodes(), Renderer<'a> (+24 more)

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

### Community 171 - "Hops"
Cohesion: 0.11
Nodes (23): capabilities_and_target_schemas_follow_the_grant(), domain_failures_and_encoded_output_limit_are_tool_errors(), index_contains_navigable_markdown_and_the_full_machine_page(), mixed_listings_keep_machine_json_and_escape_authored_text(), mixed_prose_has_the_requested_identifiers_and_markdown(), only_an_authority_validated_session_grant_enables_browsing(), output(), public_dispatch_receives_only_the_underlying_format() (+15 more)

### Community 172 - "query"
Cohesion: 0.40
Nodes (9): external_search(), handle(), query(), Bytes, Call, HashMap, Response, Result (+1 more)

### Community 173 - "Output"
Cohesion: 0.18
Nodes (14): Budget, domain_error(), Format, Output, oversized(), prose(), Map, Option (+6 more)

### Community 174 - "decode"
Cohesion: 0.19
Nodes (20): decode(), input(), T, create(), edit(), mutate(), reserve(), Call (+12 more)

### Community 175 - "fjall/src/lib.rs"
Cohesion: 0.16
Nodes (23): directory_failure(), encode_key(), FjallStore, format_failure(), FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open() (+15 more)

### Community 176 - "newKey"
Cohesion: 0.02
Nodes (139): blockNode(), bodyToDoc(), docToBody(), inlineNodes(), readBlock(), readInline(), readRow(), readSection() (+131 more)

### Community 177 - "MoveCursor"
Cohesion: 0.22
Nodes (19): destination(), last_visible(), move_cursor(), position(), relative(), Catalog, Option, Result (+11 more)

### Community 178 - "tempdir"
Cohesion: 0.51
Nodes (9): creates_private_directories_and_rejects_broad_permissions(), opens_exclusively(), oversized_key_aborts_batch(), rejects_unknown_or_missing_format(), reopens_committed_records(), Result, satisfies_shared_contract(), tempdir() (+1 more)

### Community 179 - "Catalog"
Cohesion: 0.14
Nodes (14): Catalog, encoded_tool_response_fits_the_response_budget(), independent_posts_use_the_authenticated_grant_and_preserve_ids(), ORIGIN, request(), rpc(), HeaderMap, Map (+6 more)

### Community 180 - "images/src/catalog.rs"
Cohesion: 0.21
Nodes (17): expired_upload_is_recovered_without_charging_or_reusing_its_bytes(), id(), item(), items(), Job, Phase, Receipt, request() (+9 more)

### Community 181 - "seed_sprites"
Cohesion: 0.21
Nodes (18): StoredDescriptions, asset(), BookFixture, PageFixture, BTreeSet, Entry, Option, Result (+10 more)

### Community 182 - "document/table.rs"
Cohesion: 0.17
Nodes (18): Block, HeaderPosition, MAX_PADDING_CELLS, padding_key(), release(), BTreeMap, D, Deserialize (+10 more)

### Community 183 - "ImageViewer.tsx"
Cohesion: 0.13
Nodes (26): centre, clamp(), constrain(), emptySize, fitZoom(), Gesture, ImageViewer(), panStep (+18 more)

### Community 184 - "block-cursor.spec.ts"
Cohesion: 0.33
Nodes (3): marginPoint(), outside(), cursor()

### Community 185 - "devDependencies"
Cohesion: 0.29
Nodes (7): devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom, typescript, vite

### Community 186 - "v7.rs"
Cohesion: 0.26
Nodes (16): body(), color(), DOC, each_new_type_requires_v7_and_a_unique_key(), example(), import(), paragraph(), Document (+8 more)

### Community 187 - "DocumentEvent"
Cohesion: 0.15
Nodes (11): DocumentEvent, EventType, queued_prefix(), F, Into, JoinHandle, Kind, Option (+3 more)

### Community 188 - "lindera/src/lib.rs"
Cohesion: 0.16
Nodes (15): detail(), DICTIONARY_FILES, fingerprint(), fingerprints_binary_contents_and_ignores_unrelated_files(), ipadic_fingerprint(), load_error(), metadata(), open_component() (+7 more)

### Community 189 - "authority/src/mcp/tests.rs"
Cohesion: 0.12
Nodes (41): ALICE_HASH, ALICE_TOKEN, BOB_HASH, BOB_TOKEN, body(), BOOK, browser(), COOKIE (+33 more)

### Community 190 - "encode"
Cohesion: 0.17
Nodes (14): decode_named(), encode(), Document, Result, T, Vec, body(), COPY (+6 more)

### Community 191 - "search_node_fields"
Cohesion: 0.36
Nodes (9): Document, FnMut, Vec, search_fields(), search_node_fields(), searchable_nodes(), SearchText, currency_heading_and_table_cell_point_to_the_same_section() (+1 more)

### Community 192 - ".validate_edit_child"
Cohesion: 0.33
Nodes (4): Document, Option, Result, Value

### Community 193 - "web/package.json"
Cohesion: 0.12
Nodes (16): @codemirror/commands, @codemirror/lang-markdown, lindera-wasm, prosemirror-keymap, @playwright/test, react, react-dom, @types/node (+8 more)

### Community 194 - "LibraryResult"
Cohesion: 0.33
Nodes (9): DeletedItem, LibraryCommand, LibraryResult, Entry, Option, Vec, Workshop, TransferMode (+1 more)

### Community 195 - "Handler"
Cohesion: 0.08
Nodes (28): CallToolRequestParams, CallToolResponse, Handler, http_config(), Operation, PROTOCOLS, respond(), Cow (+20 more)

### Community 197 - "schema.rs"
Cohesion: 0.31
Nodes (14): code(), document_tool(), handle(), resolve(), NonZeroU32, Result, Value, search() (+6 more)

### Community 198 - "revoke"
Cohesion: 0.22
Nodes (16): ensure_owner_index(), GrantPage, INDEX_READY, list(), PAGE_SIZE, revoke(), router(), Auth (+8 more)

### Community 199 - ".project"
Cohesion: 0.17
Nodes (16): Budget, HopItem, Page, Reach, Catalog, Include, Item, Option (+8 more)

### Community 200 - "ReaderHttpError"
Cohesion: 0.10
Nodes (29): ReaderHttpError, BookSearchClient, BookSearchReply, BookSearchRequest, LinderaAnalyzer, readRevision(), Revision, search() (+21 more)

### Community 201 - "Record"
Cohesion: 0.34
Nodes (9): Record, decode_key(), encode_key(), PgStore, prefix_end(), Cow, Option, Result (+1 more)

### Community 202 - "ReadLog"
Cohesion: 0.36
Nodes (6): ReadLog, Memory, Mutex, Option, Result, Vec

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
Cohesion: 0.08
Nodes (31): PublicHit, Results, SearchHit, T, Vec, Condition, Evidence, Fragment (+23 more)

### Community 212 - "settings.rs"
Cohesion: 0.17
Nodes (14): Authority, Config, decode(), hint(), located(), map_path(), Authority, Error (+6 more)

### Community 213 - "management_tests.rs"
Cohesion: 0.23
Nodes (14): check_migrated_family_revocation(), disconnect(), LIST, manage(), migrated_integration_revocation_wins_over_refresh_and_redeemed_code(), owner_can_reach_every_connection_across_pages(), owner_disconnect_requires_a_live_session_origin_and_csrf(), owner_list_and_disconnect_follow_the_grant_family_through_rotation() (+6 more)

### Community 214 - "tests/update.rs"
Cohesion: 0.62
Nodes (6): creates_outputs_and_defaults_each_empty_or_omitted_path(), rejects_collisions_and_links_before_building(), TempDir, update(), validates_build_before_replacing_only_managed_entries(), workspace()

### Community 215 - "BrowseSessionLimits"
Cohesion: 0.23
Nodes (11): BrowseSessionLimits, ConfiguredLimits, routes(), Default, Error, NonZeroU64, Option, Router (+3 more)

### Community 216 - "v7-editor.spec.ts"
Cohesion: 0.35
Nodes (13): apply(), bodyEditor(), editAndRemoveFormats(), insertCollapse(), insertImportantBox(), openFormat(), openFrameSettings(), save() (+5 more)

### Community 217 - "Token"
Cohesion: 0.19
Nodes (10): Result, Token, labeled_precision_at_one(), Recorded, BTreeMap, Result, Vec, BadAnalyzer (+2 more)

### Community 218 - "render_text"
Cohesion: 0.36
Nodes (5): render_text(), Option, Result, Value, Text

### Community 219 - "editor-tab.spec.ts"
Cohesion: 0.31
Nodes (7): editor(), hoverColors, mount(), previous(), selection(), selectText(), tab()

### Community 220 - "bindTooltipEvents"
Cohesion: 0.33
Nodes (14): bindTooltipEvents(), cancelTimers(), close(), dismiss(), focusIn(), focusOut(), inBubble(), keyDown() (+6 more)

### Community 221 - "images/src/lib.rs"
Cohesion: 0.14
Nodes (18): check_references(), Error, Fields, ImageConfig, Metadata, router(), Arc, BTreeMap (+10 more)

### Community 222 - "cimd.rs"
Cohesion: 0.06
Nodes (49): absolute_url(), cache_age(), CALLBACK, Client, Clients, DEADLINE, decode_response(), fetch() (+41 more)

### Community 223 - "GrantTarget"
Cohesion: 0.16
Nodes (18): EXPIRY_INDEX, expiry_key(), Grant, grant_key(), GRANT_PREFIX, GrantInfo, index_grant(), OWNER_PREFIX (+10 more)

### Community 224 - "StartupError"
Cohesion: 0.11
Nodes (22): main(), ExitCode, Result, run(), bind_failure(), escape(), io_cause(), Display (+14 more)

### Community 225 - "ReadError"
Cohesion: 0.14
Nodes (19): ApiError, BUSY, EMPTY, INVALID, STALE, ReadError, .FORBIDDEN, .INVALID_LOCATOR (+11 more)

### Community 226 - "MemoryStore"
Cohesion: 0.39
Nodes (6): MemoryStore, BTreeMap, Mutex, Option, Result, Vec

### Community 227 - "browsing/storage.rs"
Cohesion: 0.17
Nodes (17): cleanup(), CLEANUP_BATCH, EXPIRY_PREFIX, HISTORY, Location, now(), random_token(), JoinHandle (+9 more)

### Community 228 - "reader/api.ts"
Cohesion: 0.07
Nodes (43): linkIssue(), invalidToolbarLinks(), ToolbarLinkOverlay(), apply(), pick(), createReaderApi(), Decoder, Kind (+35 more)

### Community 229 - "Fixture"
Cohesion: 0.29
Nodes (6): Fixture, main(), Box, Error, Result, Vec

### Community 231 - "plain_text.rs"
Cohesion: 0.20
Nodes (14): ControlFlow, collect_inline_text(), Document, export_inline_text(), inline_text(), MAX_CHARS, MAX_LINES, row_text() (+6 more)

### Community 233 - "editor-tag-search.spec.ts"
Cohesion: 0.17
Nodes (9): book, edited, entries, global, local, otherBook, shared, unassignable (+1 more)

### Community 234 - "visit"
Cohesion: 0.20
Nodes (13): entry(), Item, Renderer<'a>, FnMut, Option, Value, title(), visit() (+5 more)

### Community 235 - "Storage"
Cohesion: 0.22
Nodes (12): credential(), Arc, Bytes, PathBuf, Result, Self, Uuid, Storage (+4 more)

### Community 236 - "move_page"
Cohesion: 0.16
Nodes (16): conflicting_ids(), move_page(), ApiResult, Catalog, Fn, HashSet, IntoIterator, Item (+8 more)

### Community 238 - "words"
Cohesion: 0.20
Nodes (11): Mapped, normalize(), Item, Iterator, Option, Result, Self, Vec (+3 more)

### Community 239 - "images/src/tests.rs"
Cohesion: 0.25
Nodes (14): account(), db_contract(), fields(), fjall_quota_retry_and_delete(), id_and_display_unit_boundaries(), metadata(), png(), postgres_quota_retry_and_delete() (+6 more)

### Community 240 - "v8.rs"
Cohesion: 0.23
Nodes (13): ALT, body(), collects_unique_assets_and_preserves_v8_through_storage_and_replacement(), DESCRIPTION, DOC, IMAGE, import(), indexes_image_text_and_exports_keyed_subtrees_without_asset_urls() (+5 more)

### Community 241 - "images.spec.ts"
Cohesion: 0.27
Nodes (11): dialog(), dimensions, exerciseViewer(), get(), insert(), moonSample(), openManager(), openPicker() (+3 more)

### Community 242 - ".new"
Cohesion: 0.23
Nodes (8): Cursor, direct_query_round_trips_a_v1_cursor(), Include, Option, Relation, Result, Self, Uuid

### Community 243 - "scripts"
Cohesion: 0.33
Nodes (6): scripts, build, build:wasm, test, test:book-search-browser, test:e2e

### Community 244 - "external_routes"
Cohesion: 0.67
Nodes (3): external_routes(), routes(), Router

### Community 245 - ".default"
Cohesion: 0.22
Nodes (8): Config, DocumentLimits, FileConfig, ImageLimits, Default, NonZeroU32, Self, default_document_limit()

### Community 246 - "HeadingLevel"
Cohesion: 0.40
Nodes (4): HeadingLevel, From, TryFrom, u8

### Community 247 - "Q: 現在のWYSIWYG機能について整理して纏めてみてほしい"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: 現在のWYSIWYG機能について整理して纏めてみてほしい, Source Nodes

### Community 248 - "owner_key"
Cohesion: 0.20
Nodes (10): owner_key(), User, distances(), link_postings_share_a_budget_across_frontiers_even_with_a_full_page(), normalized_hops_bind_cursors_and_validate_the_configured_limit(), Value, Vec, shared_tag_budget_counts_assignments_and_probes_before_pagination() (+2 more)

### Community 249 - "ColorPickerWidget.tsx"
Cohesion: 0.33
Nodes (6): colorCandidate(), standardColorPalette, ColorPalette, ColorPickerProps, ColorPickerWidget(), swatchMoves

### Community 250 - "BodyGate"
Cohesion: 0.29
Nodes (7): BodyGate, AtomicBool, Notify, Option, Result, SharedStore, Vec

### Community 251 - "createTableRangeDragGuard"
Cohesion: 1.00
Nodes (3): createTableRangeDragGuard(), dragstart(), finish()

### Community 252 - "pack"
Cohesion: 0.42
Nodes (9): from_mock(), pack(), pack_with_limit(), Document, Result, Vec, unpack(), stored_keys_survive_moves_and_title_edits() (+1 more)

### Community 253 - "account-integrations.spec.ts"
Cohesion: 0.25
Nodes (5): VerifierProtocol, bookTarget, configured, issue(), sessionHeaders()

### Community 254 - "tests/browsing.rs"
Cohesion: 0.33
Nodes (5): BODY, DOCUMENT_KEY, heading_index_follows_stored_hierarchy_and_keeps_document_local_identity(), Uuid, TITLE

### Community 255 - "Reservation"
Cohesion: 0.40
Nodes (5): EditRequest, Reservation, ReservedIds, BTreeSet, Vec

### Community 257 - "routes"
Cohesion: 0.50
Nodes (4): routes(), Arc, Router, Service

## Knowledge Gaps
- **916 isolated node(s):** `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS`, `PREFIX`, `EXPIRY` (+911 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1991 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **11 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `auth/src/external/tests.rs`, `verify_persisted_move`, `Preview`, `content/src/external/browsing.rs`, `choose_task`, `relations`, `related`, `Result`, `oauth/tests.rs`, `parse_key`, `documents/src/external/tests.rs`, `operations.rs`, `crypto.rs`, `ExternalAccess`, `ssdf/tests/contract.rs`, `content/src/external/tests.rs`, `read`, `router.rs`, `src/overview.rs`, `records.rs`, `.new`, `Mcp`, `document.rs`, `mutations.rs`, `delegations.rs`, `user`, `Uuid`, `server_tls`, `DocumentHooks`, `src/search.rs`, `tests_move_entries.rs`, `auth/src/tests.rs`, `Result`, `AuthorityAccess`, `.apply`, `Group`, `writer_app`, `wasm.rs`, `Wizard`, `Transfer`, `Term`, `content/src/external/navigation.rs`, `DictionaryAnalyzer`, `auth/src/external.rs`, `external/management.rs`, `menu.rs`, `Result`, `SearchDocument`, `tests/search.rs`, `records`, `proximity.rs`, `content/src/search_dictionary.rs`, `TabDragSurface`, `AuthConfig`, `HandleStore`, `plan.rs`, `relevance.rs`, `xtask/src/config.rs`, `validate.rs`, `search_cache.rs`, `delivery.rs`, `content/src/main.rs`, `authority.rs`, `DocumentState`, `Node`, `tokens.rs`, `documents/src/external.rs`, `ssdf/src/external.rs`, `projection.rs`, `documents/src/external/browsing/tests.rs`, `Rejection`, `auth/src/lib.rs`, `content/src/external.rs`, `Memory`, `.incoming_sources`, `authority/src/main.rs`, `.new`, `images/src/api.rs`, `tests/external.rs`, `tree.rs`, `verify_external_api.rs`, `Batch`, `decide`, `Service`, `Upstream`, `document/external.rs`, `document_key`, `RpcError`, `query`, `Output`, `decode`, `MoveCursor`, `Catalog`, `images/src/catalog.rs`, `seed_sprites`, `DocumentEvent`, `lindera/src/lib.rs`, `authority/src/mcp/tests.rs`, `search_node_fields`, `LibraryResult`, `Handler`, `revoke`, `.project`, `Record`, `ReadLog`, `represent`, `preview_startup.rs`, `remap_overview_links`, `SearchRequest`, `settings.rs`, `Token`, `render_text`, `images/src/lib.rs`, `cimd.rs`, `GrantTarget`, `StartupError`, `MemoryStore`, `browsing/storage.rs`, `plain_text.rs`, `Storage`, `move_page`, `words`, `.new`, `HeadingLevel`, `BodyGate`, `Reservation`?**
  _High betweenness centrality (0.662) - this node is a cross-community bridge._
- **Why does `Drop` connect `TabDragSurface` to `Wizard`, `content/src/external/tests.rs`, `auth/src/tests.rs`, `authority/src/mcp/tests.rs`?**
  _High betweenness centrality (0.396) - this node is a cross-community bridge._
- **Why does `Harness` connect `auth/src/tests.rs` to `String`, `MemoryStore`, `TabDragSurface`?**
  _High betweenness centrality (0.374) - this node is a cross-community bridge._
- **What connects `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS` to the rest of the system?**
  _916 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `documents/types.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.11260504201680673 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._