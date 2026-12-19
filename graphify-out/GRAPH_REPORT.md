# Graph Report - 新機能実装に伴うMCP機能の改良  (2026-12-19)

## Corpus Check
- 599 files · ~476,698 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 50 file(s) not represented in the graph (top: .css 42, (none) 4, .toml 3)

## Summary
- 8466 nodes · 23441 edges · 279 communities (256 shown, 13 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 1298 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `df3fc242`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- documents/types.ts
- compilerOptions
- sousarc-v3-mock/package.json
- compilerOptions
- reader/api.ts
- EditorSession
- verify_persisted_move
- .oxlintrc.json
- app/App.tsx
- sousarc-v3-mock/tsconfig.json
- Preview
- ReadingPane.tsx
- ReviewPage.tsx
- document-resource-fixture.ts
- editor/schema.ts
- content/src/external/browsing.rs
- reorderRows.test.ts
- choose_task
- blockFrames.ts
- relations
- prosemirror-view
- Result
- button
- oauth/tests.rs
- parse_key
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
- documents/DocumentContent.tsx
- sousarc-authority
- ReaderMenus.tsx
- test-smtp.py
- records
- dev-certs.sh
- sousarc-v3-mock/playwright.config.ts
- wasm.sh script
- Store
- Entry
- src/overview.rs
- prosemirror-state
- records.rs
- Namespace
- .new
- Mcp
- editor-library.ts
- documentMenu.ts
- NodeKey
- mutations.rs
- ToolbarHint.tsx
- auth/api.ts
- String
- AuthConfig
- delegations.rs
- documents/src/tests.rs
- Uuid
- postgres/src/lib.rs
- helpers.ts
- editorInput.ts
- dependencies
- PausedWrite
- src/search.rs
- startHarness
- tests_move_entries.rs
- auth/src/tests.rs
- Result
- AuthorityAccess
- ContextMenu.tsx
- linkOutlineTree.ts
- .apply
- Group
- writer_app
- wasm.rs
- reader-actions.spec.ts
- backends.rs
- Wizard
- images/src/catalog.rs
- Transfer
- Analyzer
- ssdfV9.ts
- verify_transfers
- content/src/external/navigation.rs
- NotificationWidget.tsx
- e2e/editor.spec.ts
- advance
- Batch
- external/management.rs
- menu.rs
- Toolbar
- Path
- editorMenuTarget.ts
- SearchDocument
- tables.rs
- tests/search.rs
- ssdf-migration.test.ts
- ImageLibrary.tsx
- context-menu.spec.ts
- proximity.rs
- content/src/search_dictionary.rs
- ReaderPaths
- WindowWidget.tsx
- xtask.sh script
- useViewer.ts
- codeBlock.ts
- Figure
- HandleStore
- plan.rs
- relevance.rs
- xtask/src/config.rs
- validate.rs
- search_cache.rs
- xtask/src/main.rs
- delivery.rs
- content/src/main.rs
- encode
- image
- DocumentState
- document.ts
- Node
- tokens.rs
- documents/src/external.rs
- editor-context-coordinates.spec.ts
- ssdf/src/external.rs
- projection.rs
- inline-images.spec.ts
- validate.py
- ssdf/src/external/annotated.rs
- documents/src/external/browsing/tests.rs
- envelope.rs
- ImageVariant
- main
- content/src/external.rs
- tests/images.rs
- document-links.spec.ts
- .incoming_sources
- StartupError
- .new
- images/src/api.rs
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
- document_key
- RpcError
- dispatch
- document-resources.spec.ts
- images/tests.rs
- query
- Output
- mutate
- Record
- reader/types.ts
- BrowseSession
- Completed
- Catalog
- externalApi.ts
- seed.rs
- document/table.rs
- viewerMachine.ts
- block-cursor.spec.ts
- content/src/mcp/tests.rs
- v7.rs
- image.rs
- lindera/src/lib.rs
- authority/src/mcp/tests.rs
- Hops
- DocumentHooks
- .validate_edit_child
- authority/src/main.rs
- document.rs
- images.spec.ts
- commands.ts
- tests/annotated.rs
- web/package.json
- .project
- imageLibraryApi.ts
- auth-unit.test.ts
- ReadLog
- represent
- ImageReadError
- preview_startup.rs
- .default
- TooltipLayer.tsx
- reading.rs
- layout.ts
- compilerOptions
- SearchRequest
- settings.rs
- visit
- tests/update.rs
- BrowseSessionLimits
- content/src/external/browsing/tests.rs
- Recorded
- images/src/tests.rs
- editor-tab.spec.ts
- bindTooltipEvents
- ImageService
- cimd.rs
- vision.rs
- resources.rs
- collect_members
- codeBlockView
- browsing/storage.rs
- reader.test.ts
- Fixture
- plain_text.rs
- code-block.spec.ts
- editor-tag-search.spec.ts
- UserOptions.tsx
- project
- wasm.ts
- draftStore.ts
- table-v9.spec.ts
- v8.rs
- devDependencies
- .new
- Memory
- inspect
- validate/tests.rs
- backfill_and_reader_resolution_follow_the_current_catalog
- move_cursor
- Handler
- ColorPickerWidget.tsx
- private-library.spec.ts
- inline-image-view.test.ts
- DictionaryAnalyzer
- schema.rs
- BodyGate
- Drop
- ImageUpload
- BodyGate
- Fixture
- tempdir
- account-integrations.spec.ts
- .table
- postgres_store_contract
- Probe
- code-block.ts
- scripts
- Results
- FakeUpload
- releaseEditorSession
- Q: WYSIWYG上の表編集・スタイル機能の実装状況、MCP機能についての実装状況と不足しているAPI機能
- remap_overview_links
- ElementStub
- process.rs
- Config
- failure
- BOOK
- id

## God Nodes (most connected - your core abstractions)
1. `newKey()` - 102 edges
2. `Batch` - 99 edges
3. `button()` - 68 edges
4. `Reader()` - 67 edges
5. `Entry` - 66 edges
6. `prosemirror-state` - 61 edges
7. `parse_key()` - 59 edges
8. `StartupError` - 56 edges
9. `ExternalAccess` - 52 edges
10. `schema` - 49 edges

## Surprising Connections (you probably didn't know these)
- `Harness` --implements--> `Drop`  [EXTRACTED]
  crates/auth/src/tests.rs → web/src/reader/TabDragSurface.tsx
- `TestDir` --implements--> `Drop`  [EXTRACTED]
  crates/authority/src/mcp/tests.rs → web/src/reader/TabDragSurface.tsx
- `Fixture` --implements--> `Drop`  [EXTRACTED]
  crates/content/src/external/browsing/tests.rs → web/src/reader/TabDragSurface.tsx
- `Fixture` --implements--> `Drop`  [EXTRACTED]
  crates/content/src/external/tests.rs → web/src/reader/TabDragSurface.tsx
- `Fixture` --implements--> `Drop`  [EXTRACTED]
  crates/content/src/mcp/tests/resources.rs → web/src/reader/TabDragSurface.tsx

## Import Cycles
- 2-file cycle: `crates/search/src/lib.rs -> crates/search/src/profile.rs -> crates/search/src/lib.rs`

## Communities (279 total, 13 thin omitted)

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

### Community 4 - "reader/api.ts"
Cohesion: 0.09
Nodes (36): Decoder, Kind, moveTreeEntry(), PageIdConflict, ReaderHttpError, ReaderPayload, BookSearchClient, BookSearchReply (+28 more)

### Community 5 - "EditorSession"
Cohesion: 0.12
Nodes (12): changed(), EditorSession, restoreDraft(), equal(), fromSnapshot(), loadError(), mergeTags(), normalizedTags() (+4 more)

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
Nodes (30): io_cause(), acquire_lock(), artifact_failure(), ARTIFACT_REPAIR, check_file(), classified(), Config, Content (+22 more)

### Community 11 - "ReadingPane.tsx"
Cohesion: 0.05
Nodes (66): actions, collectionFieldLabels, defaultCollectionDefinitions, readCollectionDefinition(), readOptions(), collectionDropPosition(), collectionMove(), collectionOrder() (+58 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.09
Nodes (41): previousAnchors, reviews, FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries() (+33 more)

### Community 13 - "document-resource-fixture.ts"
Cohesion: 0.19
Nodes (15): save(), documentBody(), headers(), key(), png(), saveImageDocument(), seedImageDocument(), createPath (+7 more)

### Community 14 - "editor/schema.ts"
Cohesion: 0.06
Nodes (60): insertBlock(), canInsertImage(), changeImagePlacement(), changeSelectedImage(), ImageAction, imagePlacement, ImageRequest, inRuby() (+52 more)

### Community 15 - "content/src/external/browsing.rs"
Cohesion: 0.19
Nodes (39): attach(), bodyless_uri(), close(), create(), current(), current_node(), current_operation(), cursor() (+31 more)

### Community 16 - "reorderRows.test.ts"
Cohesion: 0.05
Nodes (65): Navigation(), copySelected(), renderBranch(), toggle(), scopeLabels, dropTreeMove(), hasOrderGroup(), inBranch() (+57 more)

### Community 17 - "choose_task"
Cohesion: 0.19
Nodes (19): BufRead, valid_env_name(), choose_task(), configure(), Dialog, Dialog<R, W>, displays_help_and_can_exit(), end_of_input_during_required_arguments_cancels() (+11 more)

### Community 18 - "blockFrames.ts"
Cohesion: 0.05
Nodes (71): prosemirror-transform, applyFoldState(), canFold(), finishEdit(), foldState(), frameAttrs(), frameEdit, frameKey (+63 more)

### Community 19 - "relations"
Cohesion: 0.11
Nodes (39): authorized_row(), Candidates, Description, ensure_index(), Include, INVALID, Item, json_response() (+31 more)

### Community 20 - "prosemirror-view"
Cohesion: 0.06
Nodes (30): prosemirror-view, insertRule, cellAtPoint(), DomPoint, hitsTextRange(), pointInCell(), selectedTextAt(), cell (+22 more)

### Community 21 - "Result"
Cohesion: 0.12
Nodes (26): Active, Auth, ensure_flow_live(), IssuedPre, IssuedSession, Limit, new_email_token(), Binding (+18 more)

### Community 22 - "button"
Cohesion: 0.07
Nodes (61): account(), button(), chooseAccountAction(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness (+53 more)

### Community 23 - "oauth/tests.rs"
Cohesion: 0.09
Nodes (52): check_migrated_family_revocation(), disconnect(), LIST, manage(), migrated_integration_revocation_wins_over_refresh_and_redeemed_code(), owner_can_reach_every_connection_across_pages(), owner_list_and_disconnect_follow_the_grant_family_through_rotation(), postgres_migrated_oauth_family_revocation() (+44 more)

### Community 24 - "parse_key"
Cohesion: 0.11
Nodes (60): parse_key(), add_entry(), add_workshop(), collection_wire_uses_current_metadata_and_reads_body_only_for_snippets(), page_collection_uses_moved_path_and_legacy_overview(), legacy_receipt_is_read_only_and_scoped_to_owner_and_target(), entry(), namespace() (+52 more)

### Community 25 - "Account.tsx"
Cohesion: 0.09
Nodes (43): Account(), addAuthenticator(), captureLink(), enroll(), login(), logout(), navigate(), prepareAuthenticator() (+35 more)

### Community 26 - "documents/src/external/tests.rs"
Cohesion: 0.16
Nodes (28): ACCOUNT_RECORD, assert_unauthorized(), body(), Fixture, grant_issuance_and_reads_use_current_visibility(), GRANT_RECORD, MAX_BYTES, ORIGIN (+20 more)

### Community 27 - "operations.rs"
Cohesion: 0.13
Nodes (30): PendingSessionRead, authenticate_mcp(), document_query(), DocumentRead, focus_section(), handle_id(), invoke_mcp(), McpGrant (+22 more)

### Community 28 - "Reader.tsx"
Cohesion: 0.06
Nodes (95): ClosedTabListener, listeners, onEditorTabClosed(), releaseClosedEditorTabs(), collectionPreferenceKey(), defaultCollectionDisplay, readCollectionDisplay(), saveCollectionDisplay() (+87 more)

### Community 29 - "crypto.rs"
Cohesion: 0.27
Nodes (15): argon2(), decode(), encode(), hash(), hash_secret(), is_token(), random(), recovery_codes() (+7 more)

### Community 30 - "SplitLayout"
Cohesion: 0.15
Nodes (17): flexible, ResizeGesture, SplitLayout(), measurePair(), minimum(), moveResize(), paneSize(), resize() (+9 more)

### Community 31 - "ExternalAccess"
Cohesion: 0.11
Nodes (46): check_receipt(), Completed, consume(), create_page(), edit(), fingerprint(), json_body(), json_receipt() (+38 more)

### Community 32 - "ssdf/tests/contract.rs"
Cohesion: 0.08
Nodes (57): encode(), Document, Vec, from_mock(), pack_with_limit(), Document, Result, Vec (+49 more)

### Community 33 - "content/src/external/tests.rs"
Cohesion: 0.08
Nodes (56): annotated_current_reads_focus_and_only_commit_successful_session_reads(), annotated_doc(), annotated_reading_selects_body_and_authorized_image_links_in_both_channels(), annotated_rejects_invalid_arguments_and_checks_revision_only_for_visible_documents(), annotation_key(), Authority, cache_requires_current_scope_and_version_on_every_read(), CHILD (+48 more)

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
Cohesion: 0.08
Nodes (35): createEditorApi(), request(), Decode, EditorApi, EditorInputError, EditorWrite, Encode, PageCreation (+27 more)

### Community 38 - "wasm.cjs"
Cohesion: 0.04
Nodes (43): { analyze_overview, decode, encode_write, summary_units, validate_draft_body }, anchors, assert, bad, badLink, batchMove, clearedBody, crossedHeader (+35 more)

### Community 39 - "compilerOptions"
Cohesion: 0.17
Nodes (11): compilerOptions, allowImportingTsExtensions, jsx, lib, module, moduleResolution, noEmit, skipLibCheck (+3 more)

### Community 40 - "documents/DocumentContent.tsx"
Cohesion: 0.10
Nodes (22): DocumentContent(), renderBlock(), renderInline(), renderRow(), DocumentViewer(), BlockNode, DocumentBody, InlineNode (+14 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.38
Nodes (17): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-images, sousarc-lindera, sousarc-mcp (+9 more)

### Community 42 - "ReaderMenus.tsx"
Cohesion: 0.06
Nodes (56): creationDescriptions(), DescriptionInput, DocumentEditor(), copyHeading(), notify(), save(), EditorProps, histories (+48 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 44 - "records"
Cohesion: 0.18
Nodes (28): body_lead(), encoded_head(), ensure_current(), excerpt(), INDEXED_BYTES, IndexRow, prefix(), read_excerpt() (+20 more)

### Community 50 - "Store"
Cohesion: 0.25
Nodes (10): Future, Option, Result, Send, SharedStore, Sync, Vec, Store (+2 more)

### Community 51 - "Entry"
Cohesion: 0.06
Nodes (66): LinkSearchProps, browseLinkCandidates(), kindsList, LinkCandidate, LinkSearch(), linkSearchInput(), linkSearchLimit, LinkSearchMethod (+58 more)

### Community 52 - "src/overview.rs"
Cohesion: 0.10
Nodes (35): ChildRendering, code_language(), code_requires_html(), analyze_overview(), analyze_overview_with_links(), DisplayText, export_overview(), image_alt() (+27 more)

### Community 53 - "prosemirror-state"
Cohesion: 0.05
Nodes (98): prosemirror-model, prosemirror-state, deleteCellBoundary(), freshSlice(), copy(), fresh(), identityPlugin, Occurrence (+90 more)

### Community 54 - "records.rs"
Cohesion: 0.06
Nodes (61): AuthenticationResult, Auth, CreateProof, creation_purpose(), credential_indexes(), GetProof, mldsa_challenge(), mldsa_ids() (+53 more)

### Community 55 - "Namespace"
Cohesion: 0.09
Nodes (15): claim(), decode(), encode(), Namespace, read_row(), read_rows(), BTreeMap, Fn (+7 more)

### Community 56 - ".new"
Cohesion: 0.23
Nodes (17): a_global_tag_removed_during_save_is_revalidated_before_commit(), changes(), concurrent_tag_and_document_saves_publish_only_the_winning_batch(), edit(), Fixture, key(), Document, EditSnapshot (+9 more)

### Community 57 - "Mcp"
Cohesion: 0.13
Nodes (22): auth_error(), DelegationRequest, issue(), Mcp, no_store(), router(), rpc(), Auth (+14 more)

### Community 58 - "editor-library.ts"
Cohesion: 0.09
Nodes (46): userMenuButton(), row(), article(), book, documentTab(), edit(), entry(), Harness (+38 more)

### Community 59 - "documentMenu.ts"
Cohesion: 0.09
Nodes (36): action(), CreateKind, documentMenu(), destinations(), kinds, LibraryCreateKind, MenuActions, MenuTarget (+28 more)

### Community 60 - "NodeKey"
Cohesion: 0.10
Nodes (35): BoxKind, Block, Cell, collect_inline_image_keys(), Heading, ImageElement, Inline, internal_address() (+27 more)

### Community 61 - "mutations.rs"
Cohesion: 0.10
Nodes (45): Action, base_revision(), Change, create(), edit_receipt(), editable(), Editor, editor_router() (+37 more)

### Community 62 - "ToolbarHint.tsx"
Cohesion: 0.12
Nodes (18): HintBubble(), position(), hintTarget(), ToolbarHint(), ToolbarHints(), cancelTimer(), escape(), restoreFocusHint() (+10 more)

### Community 63 - "auth/api.ts"
Cohesion: 0.05
Nodes (73): Actions, ApiToken, ApiTokenInput, apiTokenName, apiTokenNamePattern, ApiTokenPage, ApiTokenTarget, AuthError (+65 more)

### Community 64 - "String"
Cohesion: 0.14
Nodes (40): email_hint(), CollectionItem, CollectionResponse, ConflictingPageId, CreatePage, document_links(), DocumentCrumb, DocumentHeader (+32 more)

### Community 65 - "AuthConfig"
Cohesion: 0.07
Nodes (44): AsyncSmtpTransport, ApiVerifierConfig, AuthConfig, AuthConfigInput, Mailer, normalize_email(), Default, Error (+36 more)

### Community 66 - "delegations.rs"
Cohesion: 0.10
Nodes (26): Auth, Binding, DelegationSession, ExpiredKeys, EXPIRY, expiry_key(), IssuedDelegation, Issuer (+18 more)

### Community 67 - "documents/src/tests.rs"
Cohesion: 0.11
Nodes (34): seed_sprites(), app(), authentication_is_required_and_private_targets_are_indistinguishable(), BOOK, CommitGate, concurrent_seed_is_idempotent_and_rejects_other_owners_without_partial_writes(), CULTURE, fresh_keys_allow_independent_samples_for_multiple_owners() (+26 more)

### Community 68 - "Uuid"
Cohesion: 0.13
Nodes (16): Catalog, entry_segment(), EntryRow, Entry, From, HashSet, Item, Iterator (+8 more)

### Community 69 - "postgres/src/lib.rs"
Cohesion: 0.13
Nodes (27): CHECK_CONNECTION, CONNECT, decode_key(), encode_key(), format_failure(), FORMAT_VERSION, GET, initialization_failure() (+19 more)

### Community 70 - "helpers.ts"
Cohesion: 0.12
Nodes (16): assets, book, culture, life, mockJson(), openEditor(), ready(), settings (+8 more)

### Community 71 - "editorInput.ts"
Cohesion: 0.05
Nodes (70): prosemirror-gapcursor, prosemirror-history, prosemirror-schema-list, blockAt(), BlockBounds, blockBox(), blockCursorPlugin, exteriorClicks() (+62 more)

### Community 72 - "dependencies"
Cohesion: 0.10
Nodes (20): dependencies, @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight (+12 more)

### Community 73 - "PausedWrite"
Cohesion: 0.17
Nodes (19): competing_consumers(), event(), PausedWrite, restart(), Arc, Box, F, Fn (+11 more)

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
Cohesion: 0.07
Nodes (78): bearer(), BOOK, browser(), browsing_pat_requires_read_and_an_unreserved_name(), create(), external_session_requires_csrf_and_is_revoked_on_logout(), guard_passes(), integration_all_rolls_back_when_one_member_expires_waiting_for_the_writer() (+70 more)

### Community 78 - "Result"
Cohesion: 0.17
Nodes (17): failed_restore_reports_and_keeps_the_backup(), Kind, late_failure_restores_files_and_assets_and_removes_new_entries(), Options, output_dir(), Outputs, publish(), Replacement (+9 more)

### Community 79 - "AuthorityAccess"
Cohesion: 0.24
Nodes (31): AuthorityAccess, BUSY, close(), create(), credential(), EMPTY, empty_view(), guarded() (+23 more)

### Community 80 - "ContextMenu.tsx"
Cohesion: 0.07
Nodes (50): App(), Invocation, contextMenuAt(), Window, clamp(), ContextMenu(), cancelHover(), dismiss() (+42 more)

### Community 81 - "linkOutlineTree.ts"
Cohesion: 0.19
Nodes (18): LinkOutline(), focusRow(), handleKey(), rowId(), select(), toggle(), collectHeading(), linkOutlineHeadings() (+10 more)

### Community 82 - ".apply"
Cohesion: 0.16
Nodes (23): command(), Completed, CONFLICT, INVALID, Library, NewDocument, request_id(), revision() (+15 more)

### Community 83 - "Group"
Cohesion: 0.05
Nodes (59): Group, OrderRecord, Position, Projection, BTreeMap, Entry, EntryRow, HashMap (+51 more)

### Community 84 - "writer_app"
Cohesion: 0.15
Nodes (30): reindex(), User, assert_writer_contract(), CatalogScanGate, change(), header(), legacy_original_and_working_summaries_stay_plain_and_editable(), legacy_overviews_are_indexed_and_only_one_representative_is_returned() (+22 more)

### Community 85 - "wasm.rs"
Cohesion: 0.13
Nodes (24): analyze_overview(), BookSearchSnapshot, decode(), decode_value(), encode_request(), encode_write(), JsAnalyzer, parse_object() (+16 more)

### Community 86 - "reader-actions.spec.ts"
Cohesion: 0.15
Nodes (12): expectRevoked(), book, child, editorTitle(), entries, foreground(), openTitleField(), preview() (+4 more)

### Community 87 - "backends.rs"
Cohesion: 0.52
Nodes (6): fjall_consumers(), fjall_process_restart(), fjall_restart(), fjall_stalled_renewal(), postgres(), Result

### Community 88 - "Wizard"
Cohesion: 0.07
Nodes (41): bracketed_paste(), control(), draw_choices(), draw_controls(), draw_input(), draw_page(), edit(), Failure (+33 more)

### Community 89 - "images/src/catalog.rs"
Cohesion: 0.21
Nodes (17): expired_upload_is_recovered_without_charging_or_reusing_its_bytes(), id(), ImageService, item(), items(), Job, Phase, Receipt (+9 more)

### Community 90 - "Transfer"
Cohesion: 0.11
Nodes (25): Ids, Library<'_>, ApiError, BTreeMap, Entry, EntryRow, Fn, HashSet (+17 more)

### Community 91 - "Analyzer"
Cohesion: 0.08
Nodes (30): Analyzer, Candidate, distance(), Field, Lexicon, BTreeMap, Field, Item (+22 more)

### Community 92 - "ssdfV9.ts"
Cohesion: 0.18
Nodes (26): DraftRecoveryError, prepareStored(), upgrade(), array(), boolean(), canonicalGrid(), covered(), dummy() (+18 more)

### Community 93 - "verify_transfers"
Cohesion: 0.20
Nodes (29): book_copy_and_cut_on_fjall(), book_copy_and_cut_on_postgres(), COMMAND, confirmed_delete_racing_a_legacy_create_cannot_hide_the_new_subtree(), create_book(), create_book_and_local_tags_validate_and_store_descriptions(), create_checks_namespaces_receipts_and_clicked_targets(), create_tag() (+21 more)

### Community 94 - "content/src/external/navigation.rs"
Cohesion: 0.11
Nodes (42): csv_include(), DEFAULT_LIMIT, Description, DocumentFields, HandleDetails, HandleSummary, Include, include_query() (+34 more)

### Community 95 - "NotificationWidget.tsx"
Cohesion: 0.17
Nodes (8): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PageHeader(), PopoverMode, useHoverClickPopover()

### Community 96 - "e2e/editor.spec.ts"
Cohesion: 0.10
Nodes (13): watchMoveFeedback(), checkRibbonLayout(), expectNodeKeys(), KeyedNode, legacyReceipts, MeasurementControl, relatedDocuments(), relatedTitle() (+5 more)

### Community 97 - "advance"
Cohesion: 0.13
Nodes (34): advance(), owner_key(), User, entry(), entry_row(), a_move_out_of_scope_invalidates_the_image(), changed_revision_and_revocation_discard_results(), get() (+26 more)

### Community 98 - "Batch"
Cohesion: 0.07
Nodes (45): Auth, cookies(), Grant, grant_key(), Lookup, lookup_key(), migrate_owner(), owned_grant() (+37 more)

### Community 99 - "external/management.rs"
Cohesion: 0.15
Nodes (25): audit(), CreateToken, issue(), list(), list_revision_key(), ListTokens, not_found(), PAGE_SIZE (+17 more)

### Community 100 - "menu.rs"
Cohesion: 0.15
Nodes (23): config_first_screen_returns_to_management_and_ctrl_c_exits_everything(), editing_build_target_after_review_omits_irrelevant_options(), install_requires_a_new_destination_and_explicit_confirmation(), Job, Menu, Menu<'a>, navigate(), Page (+15 more)

### Community 101 - "Toolbar"
Cohesion: 0.18
Nodes (28): navigateControls(), revealControl(), Toolbar(), abandon(), activateKeytipCommand(), cancelMergeOnEscape(), changeKeytipMode(), choosePickerOption() (+20 more)

### Community 102 - "Path"
Cohesion: 0.18
Nodes (29): Path, build(), check_dist(), copy_tree(), deploy(), ISOLATED_TARGET, publication_keeps_existing_release_and_removes_failed_stage(), publish_new() (+21 more)

### Community 104 - "editorMenuTarget.ts"
Cohesion: 0.04
Nodes (77): deletableBlock(), deleteBlock(), dispatchBlockChange(), codeMenuContext, editorHeadingAnchor(), scrollEditorAnchor(), AxisClipboardTarget, clipboards (+69 more)

### Community 105 - "SearchDocument"
Cohesion: 0.10
Nodes (35): Clone, boost(), Corpus, Corpus<'a>, excerpt(), Expr, hit_excerpt(), MAX_DOCUMENTS (+27 more)

### Community 106 - "tables.rs"
Cohesion: 0.10
Nodes (33): decode_named(), Result, T, body(), COPY, fresh_and_table_documents_accept_explicit_links_without_rekeying(), READER_URL, rejects_invalid_metadata_and_reference_shapes() (+25 more)

### Community 107 - "tests/search.rs"
Cohesion: 0.19
Nodes (27): Term, doc(), request(), Option, an_expensive_scan_preserves_only_whole_documents(), anchored_regex_can_match_a_preprocessed_token_and_empty_boundaries(), bm25_keeps_inverse_frequency_across_plain_query_leaves(), bm25_uses_filtered_corpus_stats_length_and_token_frequency() (+19 more)

### Community 108 - "ssdf-migration.test.ts"
Cohesion: 0.16
Nodes (18): assign(), body(), cell(), findTable(), visit(), image(), inlineImage(), key() (+10 more)

### Community 109 - "ImageLibrary.tsx"
Cohesion: 0.14
Nodes (20): ImageAction, ImageDetails(), ImageUsage(), Props, Usage, ImageMetadata, ImageMetadataFields(), ImagePreview() (+12 more)

### Community 111 - "proximity.rs"
Cohesion: 0.13
Nodes (19): Proximity, Edge, equal_products_choose_fewer_edges_and_propagate_that_distance(), factor(), paths_remain_reachable_when_the_output_strength_underflows(), PRIMES, rank_context(), Fn (+11 more)

### Community 112 - "content/src/search_dictionary.rs"
Cohesion: 0.11
Nodes (25): AUTHORITY, COOKIES, dictionary(), DictionaryMirror, get(), LOCAL, mirror_misses_forward_the_original_get(), mirror_requires_authority_head_for_each_hit() (+17 more)

### Community 113 - "ReaderPaths"
Cohesion: 0.31
Nodes (7): ReaderPaths, Catalog, HashMap, Option, Self, Uuid, Vec

### Community 114 - "WindowWidget.tsx"
Cohesion: 0.16
Nodes (16): floatingWindows, moves, place(), Point, raise(), removeFloating(), WindowFrame(), activate() (+8 more)

### Community 117 - "useViewer.ts"
Cohesion: 0.15
Nodes (13): ImageFigure(), ImageViewer(), percentage, ViewerProps, capture(), panStep, pointerOffset(), release() (+5 more)

### Community 118 - "codeBlock.ts"
Cohesion: 0.14
Nodes (24): @codemirror/commands, @codemirror/language, @codemirror/language-data, @codemirror/state, @lezer/highlight, ClipboardAction, clipboardActions, CodeBlock() (+16 more)

### Community 119 - "Figure"
Cohesion: 0.67
Nodes (3): Figure(), deleted(), unavailableImage()

### Community 120 - "HandleStore"
Cohesion: 0.18
Nodes (16): Binding, forward(), fresh(), Handle, HandleStore, LIFETIME, now(), reverse() (+8 more)

### Community 121 - "plan.rs"
Cohesion: 0.18
Nodes (16): DEFAULT_LIMIT, Expr, FIELDS, MAX_QUERY_BYTES, MAX_TERMS, Method, methods(), Query (+8 more)

### Community 122 - "relevance.rs"
Cohesion: 0.21
Nodes (18): ASSETS, compare_mode(), compare_rank_and_latency(), ITERATIONS, legacy_top5(), LegacyRow, LIMIT, measure() (+10 more)

### Community 123 - "xtask/src/config.rs"
Cohesion: 0.19
Nodes (20): Certificates, check_output_paths(), Database, DEFAULT_DB_ENV, DEFAULT_DIR, generate(), generates_separate_configs_with_matching_limits(), leaves_existing_config_and_does_not_generate_a_partial_pair() (+12 more)

### Community 124 - "validate.rs"
Cohesion: 0.19
Nodes (28): check_animation(), check_jpeg_end(), check_webp_lossy_size(), decode(), decode_frames(), decode_still(), first_frame(), gif_frames() (+20 more)

### Community 125 - "search_cache.rs"
Cohesion: 0.11
Nodes (27): Authority, CACHE_BYTES, each_cache_hit_requires_current_authority_version(), generation(), Key, MAX_SNAPSHOT, read(), RETENTION (+19 more)

### Community 126 - "xtask/src/main.rs"
Cohesion: 0.18
Nodes (22): Cli, Component, execute(), is_preview_startup(), lock(), main(), parent(), PreviewAction (+14 more)

### Community 127 - "delivery.rs"
Cohesion: 0.20
Nodes (17): deliver(), drain(), EFFECT_WINDOW, lane(), LEASE_SECONDS, now_ms(), Pending, POLL (+9 more)

### Community 128 - "content/src/main.rs"
Cohesion: 0.09
Nodes (31): api_error(), ApiError, Args, Config, IMAGE_COLLECTION, image_upload_and_authority_response_are_streamed(), image_upload_rejects_declared_and_streamed_overflow(), is_editor_path() (+23 more)

### Community 129 - "encode"
Cohesion: 0.12
Nodes (29): Call, decode(), encode(), Failure, input(), Param<T>, Principal, receive() (+21 more)

### Community 130 - "image"
Cohesion: 0.12
Nodes (32): document_key(), image(), INVALID, links(), read(), ReadError, Request, resolve_nodes() (+24 more)

### Community 131 - "DocumentState"
Cohesion: 0.08
Nodes (47): ApiError, .NOT_FOUND, document(), document_header(), DocumentState, HeaderQuery, list_workshops(), msgpack() (+39 more)

### Community 132 - "document.ts"
Cohesion: 0.26
Nodes (24): children(), loadDocument(), NodeParser, parseBlock(), parseCell(), parseDocument(), parseInline(), parseItem() (+16 more)

### Community 133 - "Node"
Cohesion: 0.18
Nodes (17): Node, preserve_markdown_link(), multiline(), render(), render_options(), Renderer, Renderer<'a, '_>, Arena (+9 more)

### Community 134 - "tokens.rs"
Cohesion: 0.09
Nodes (54): matches_hash(), EXPIRY_INDEX, expiry_key(), Grant, grant_key(), GRANT_PREFIX, GrantInfo, index_grant() (+46 more)

### Community 135 - "documents/src/external.rs"
Cohesion: 0.08
Nodes (58): Address, ApiError, canonical_key(), encode_snapshot(), Generations, grant_target_visible(), https_read_path(), JsonBuffer (+50 more)

### Community 136 - "editor-context-coordinates.spec.ts"
Cohesion: 0.11
Nodes (24): askToDelete(), axisCommand(), clipboardIds, current(), dismiss(), expectDeletedAndUndo(), formatIds, inspect() (+16 more)

### Community 137 - "ssdf/src/external.rs"
Cohesion: 0.15
Nodes (30): single_line_text(), heading_id(), heading_index(), heading_page(), heading_uuid(), HeadingEntry, index_markdown(), index_text() (+22 more)

### Community 138 - "projection.rs"
Cohesion: 0.17
Nodes (29): AssignedTags, assigned_tags(), browse_rows(), candidates(), collect(), json_space_left(), MAX_BODY_BYTES, MAX_BYTES (+21 more)

### Community 139 - "inline-images.spec.ts"
Cohesion: 0.16
Nodes (15): snapshot(), bodyEditor(), chooseImage(), dialog(), InlineImage, insertSettings(), Paragraph, placement() (+7 more)

### Community 140 - "validate.py"
Cohesion: 0.53
Nodes (5): fragments(), descend(), key(), Validate labels against the checked-in sample and the read-only dictionary ZIPs., visit()

### Community 141 - "ssdf/src/external/annotated.rs"
Cohesion: 0.15
Nodes (19): Annotated, AnnotatedOptions, Image, image_keys_for_nodes(), ImageKind, AsRef, Default, Document (+11 more)

### Community 142 - "documents/src/external/browsing/tests.rs"
Cohesion: 0.13
Nodes (31): expiry_key(), a_session_survives_restart_and_close_removes_both_rows(), authority(), BOOK, call(), CHILD, expiry_and_concurrency(), fjall() (+23 more)

### Community 143 - "envelope.rs"
Cohesion: 0.18
Nodes (25): bounded_response(), Envelope, missing_resource(), Overflow, present(), Rejection, rpc_error(), Bytes (+17 more)

### Community 145 - "ImageVariant"
Cohesion: 0.12
Nodes (22): Call, get(), image_path(), key(), McpGrant, McpImage, resource_parts(), resource_uri() (+14 more)

### Community 148 - "content/src/external.rs"
Cohesion: 0.11
Nodes (51): audit_result(), Channel, Param, browser_search(), BrowserQuery, create_handle(), export(), export_mime() (+43 more)

### Community 149 - "tests/images.rs"
Cohesion: 0.14
Nodes (21): BLOCK, catalog_changes_invalidate_hits_and_misses(), FOREIGN, GIF, image_nodes_serve_only_the_requested_representation(), Images, INLINE, links_share_probes_and_never_load_originals() (+13 more)

### Community 150 - "document-links.spec.ts"
Cohesion: 0.13
Nodes (20): activeTab(), checkStoredNodes(), copyHeading(), currentTab(), destination, drag(), dragText(), key() (+12 more)

### Community 151 - ".incoming_sources"
Cohesion: 0.18
Nodes (25): append_records(), Destination, linked_documents(), LinkTraversal, LinkTraversal<'a>, Occurrence, Posting, Postings (+17 more)

### Community 152 - "StartupError"
Cohesion: 0.07
Nodes (45): BufReader, CertificateDer, ClientConfig, main(), ExitCode, Result, run(), bind_failure() (+37 more)

### Community 153 - ".new"
Cohesion: 0.16
Nodes (29): external_write_router(), Router, concurrent_edit_and_reservation_replays_keep_keys_and_one_event(), create_and_patch_honor_parent_tag_and_replay_scope(), Fixture, format_edits_keep_v9_after_removal(), full_body_and_envelope_accept_one_source_of_links(), invalid_intermediate_subtree_cannot_be_masked_by_a_later_operation() (+21 more)

### Community 154 - "images/src/api.rs"
Cohesion: 0.17
Nodes (31): App, Delete, Edit, Error, Filter, list(), metadata(), original() (+23 more)

### Community 155 - "tests/external.rs"
Cohesion: 0.22
Nodes (21): a_merged_table_in_a_quote_keeps_a_head_and_covered_rows(), complex_document(), DOC, document(), every_listed_node_resolves_to_its_typed_keyed_subtree_and_exports(), inline_breaks_survive_html_and_markdown_exports(), key(), listing_is_preorder_and_an_exact_heading_includes_every_matching_subtree_once() (+13 more)

### Community 156 - "tree.rs"
Cohesion: 0.20
Nodes (27): invalid(), at(), child_depth(), children(), children_mut(), children_pointer(), edit_body(), Identities (+19 more)

### Community 157 - "verify_external_api.rs"
Cohesion: 0.05
Nodes (68): Api, bearer(), check_annotated(), check_export(), check_inserted_node(), check_status(), CreatedPage, find_node() (+60 more)

### Community 158 - "external-api.spec.ts"
Cohesion: 0.07
Nodes (34): DocumentDescriptions, bookTarget, cellSearch, create(), Created, createEmptyBook(), createLibraryEntry(), createPage() (+26 more)

### Community 159 - "integrations.rs"
Cohesion: 0.12
Nodes (32): is_token_id(), change_key(), Integration, Kind, detail(), list(), migrate(), Page (+24 more)

### Community 160 - "oauth.rs"
Cohesion: 0.08
Nodes (31): audit(), Auth, build(), commit(), Error, form_media(), IMAGES, MCP (+23 more)

### Community 161 - "ExternalApiVerifier.tsx"
Cohesion: 0.08
Nodes (55): DocumentContext, ExternalApiOperation, FieldValues, verifyExternalApi(), defaultProtocols, ExternalApiVerifier(), submit(), McpVerifier() (+47 more)

### Community 162 - "decide"
Cohesion: 0.11
Nodes (27): Authorization, authorize(), Browser, CONSENT_TTL, Consents, decide(), Decision, escape() (+19 more)

### Community 163 - "authority/src/external.rs"
Cohesion: 0.19
Nodes (19): access(), AccessFailure, authorize(), Channel, failure_response(), principal(), router(), Auth (+11 more)

### Community 164 - "Service"
Cohesion: 0.12
Nodes (22): CompletionError, DispatchError, IMAGE_SIZE_ERROR, MAX_REQUEST_BYTES, MAX_SEARCH_RESPONSE_BYTES, PreparedCall, Box, Completion (+14 more)

### Community 165 - "Upstream"
Cohesion: 0.14
Nodes (13): rpc(), Grant, HeaderMap, Map, Option, Request, Response, Result (+5 more)

### Community 166 - "document/external.rs"
Cohesion: 0.14
Nodes (30): heading_page(), HeadingPage, image_keys_for_nodes(), Node<'a>, nodes(), AsRef, Block, Cell (+22 more)

### Community 167 - "document_key"
Cohesion: 0.25
Nodes (13): CacheKey, Call, document_key(), Entry, Arc, Mutex, Option, Result (+5 more)

### Community 168 - "RpcError"
Cohesion: 0.26
Nodes (10): array(), Listing, render(), Result, Value, Vec, RpcError, .INVALID_PARAMS (+2 more)

### Community 169 - "dispatch"
Cohesion: 0.54
Nodes (7): dispatch(), get_and_json_query(), json_query(), S, G, H, MethodRouter

### Community 170 - "document-resources.spec.ts"
Cohesion: 0.05
Nodes (45): SaveReceipt, browsingClient(), json(), Pat, Permissions, Reply, test, ToolResult (+37 more)

### Community 171 - "images/tests.rs"
Cohesion: 0.17
Nodes (15): routes(), Router, Upstream, DOC, fixture(), links_are_batched_and_validated_against_the_requested_nodes(), media_reads_validate_grants_versions_and_content(), NODE (+7 more)

### Community 172 - "query"
Cohesion: 0.35
Nodes (10): external_search(), handle(), query(), Bytes, Call, HashMap, Request, Response (+2 more)

### Community 173 - "Output"
Cohesion: 0.17
Nodes (18): annotated(), bounded(), Budget, domain_error(), Format, invalid_response(), Output, oversized() (+10 more)

### Community 174 - "mutate"
Cohesion: 0.21
Nodes (19): create(), edit(), mutate(), reserve(), Call, Method, Request, Response (+11 more)

### Community 175 - "Record"
Cohesion: 0.16
Nodes (24): directory_failure(), encode_key(), FjallStore, format_failure(), FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open() (+16 more)

### Community 176 - "reader/types.ts"
Cohesion: 0.02
Nodes (153): blockNode(), bodyToDoc(), docToBody(), inlineNodes(), readBlock(), readInline(), readSection(), readWrapper() (+145 more)

### Community 177 - "BrowseSession"
Cohesion: 0.24
Nodes (13): Vec, SessionList, Vec, SessionList, BrowsePosition, BrowseSession, BrowseSnippet, CursorAction (+5 more)

### Community 178 - "Completed"
Cohesion: 0.25
Nodes (8): Completed, EditRequest, Reservation, ReservedIds, BTreeSet, Vec, NodeKeys, SaveReceipt

### Community 179 - "Catalog"
Cohesion: 0.14
Nodes (14): Catalog, encoded_tool_response_fits_the_response_budget(), independent_posts_use_the_authenticated_grant_and_preserve_ids(), ORIGIN, request(), rpc(), HeaderMap, Map (+6 more)

### Community 180 - "externalApi.ts"
Cohesion: 0.07
Nodes (35): asString(), currentSectionFields, Definition, documentFormats, exportFields, externalApiDefinition(), externalApiOperations, externalApiRelations (+27 more)

### Community 181 - "seed.rs"
Cohesion: 0.17
Nodes (21): StoredDescriptions, prepare_search_index(), Result, SharedStore, Uuid, asset(), BookFixture, PageFixture (+13 more)

### Community 182 - "document/table.rs"
Cohesion: 0.10
Nodes (24): Block, HeaderPosition, release(), BTreeMap, Cell, D, Deserialize, Error (+16 more)

### Community 183 - "viewerMachine.ts"
Cohesion: 0.11
Nodes (31): centre, clamp(), constrain(), fitZoom(), heldAlone(), pan(), PointerAction, reset() (+23 more)

### Community 185 - "content/src/mcp/tests.rs"
Cohesion: 0.23
Nodes (14): annotated_inputs_are_exclusive_to_body_reads(), annotated_result_preserves_metadata_and_links_each_available_insertion_once(), capabilities_and_target_schemas_follow_the_grant(), domain_failures_and_encoded_output_limit_are_tool_errors(), index_contains_navigable_markdown_and_the_full_machine_page(), mixed_listings_keep_machine_json_and_escape_authored_text(), mixed_prose_has_the_requested_identifiers_and_markdown(), only_an_authority_validated_session_grant_enables_browsing() (+6 more)

### Community 186 - "v7.rs"
Cohesion: 0.26
Nodes (16): body(), color(), DOC, each_formatted_type_requires_v9_and_a_unique_key(), example(), import(), paragraph(), Document (+8 more)

### Community 187 - "image.rs"
Cohesion: 0.36
Nodes (14): deserialize_alt(), deserialize_description(), deserialize_dimension(), deserialize_key(), deserialize_thumbnail(), D, Error, Option (+6 more)

### Community 188 - "lindera/src/lib.rs"
Cohesion: 0.16
Nodes (15): detail(), DICTIONARY_FILES, fingerprint(), fingerprints_binary_contents_and_ignores_unrelated_files(), ipadic_fingerprint(), load_error(), metadata(), open_component() (+7 more)

### Community 189 - "authority/src/mcp/tests.rs"
Cohesion: 0.20
Nodes (29): ALICE_HASH, ALICE_TOKEN, BOB_HASH, BOB_TOKEN, body(), browser(), COOKIE, delegation_requires_browser_session_and_rechecks_book_and_logout() (+21 more)

### Community 190 - "Hops"
Cohesion: 0.20
Nodes (11): HopRange, Hops, parse_and_bound_inclusive_ranges(), Default, Display, Formatter, NonZeroU32, Result (+3 more)

### Community 191 - "DocumentHooks"
Cohesion: 0.15
Nodes (14): DocumentEvent, DocumentHooks, EventType, queued_prefix(), BTreeMap, F, Into, JoinHandle (+6 more)

### Community 192 - ".validate_edit_child"
Cohesion: 0.33
Nodes (4): Document, Option, Result, Value

### Community 193 - "authority/src/main.rs"
Cohesion: 0.11
Nodes (26): Args, Authority, authorize(), Command, database_env(), database_url(), dictionary_failure(), listener_failure() (+18 more)

### Community 194 - "document.rs"
Cohesion: 0.12
Nodes (29): Body, BoxKind, deserialize_color(), deserialize_document_links(), deserialize_metadata(), deserialize_nested_inlines(), deserialize_nodes(), deserialize_object() (+21 more)

### Community 195 - "images.spec.ts"
Cohesion: 0.22
Nodes (12): AccountImage, deletedByWindow, dialog(), dimensions, exerciseViewer(), get(), insert(), moonSample() (+4 more)

### Community 196 - "commands.ts"
Cohesion: 0.04
Nodes (96): prosemirror-commands, ancestor(), canInsertLinkLabel(), editRangeLinks(), hasInlineImage(), headingCommand(), inlineCommand(), InlineMark (+88 more)

### Community 197 - "tests/annotated.rs"
Cohesion: 0.14
Nodes (25): Annotated, annotated(), Annotations, Document, Inline, Option, Result, Selection (+17 more)

### Community 198 - "web/package.json"
Cohesion: 0.12
Nodes (15): @codemirror/lang-markdown, lindera-wasm, prosemirror-keymap, @playwright/test, react, react-dom, @types/node, @types/react (+7 more)

### Community 199 - ".project"
Cohesion: 0.17
Nodes (17): Budget, HopItem, Page, Reach, Catalog, Include, Item, Option (+9 more)

### Community 200 - "imageLibraryApi.ts"
Cohesion: 0.17
Nodes (22): ImageLibrary(), changeAction(), search(), uploadFinished(), deleteImage(), errorMessages, ImageLibraryError, json() (+14 more)

### Community 201 - "auth-unit.test.ts"
Cohesion: 0.12
Nodes (35): makeCreationProof(), makeProof(), AuthenticationPurpose, AuthInputError, CreationPurpose, KeyChallenge, AuthenticateForm(), submit() (+27 more)

### Community 202 - "ReadLog"
Cohesion: 0.36
Nodes (6): ReadLog, Memory, Mutex, Option, Result, Vec

### Community 203 - "represent"
Cohesion: 0.27
Nodes (9): IndexQuery, levels(), PAGE, represent(), Option, RangeInclusive, Response, Result (+1 more)

### Community 204 - "ImageReadError"
Cohesion: 0.16
Nodes (17): Self, ImageReadError, Error, credential(), ensure_size(), Arc, Bytes, PathBuf (+9 more)

### Community 205 - "preview_startup.rs"
Cohesion: 0.25
Nodes (13): AUTHORITY, command_errors_discard_child_output_and_preserve_the_original_failure(), CONTENT, deployment_restores_artifacts_when_https_responds_but_units_are_inactive(), diagnostic(), Fixture, HEADER, preflight_reports_the_missing_input_or_invalid_setting() (+5 more)

### Community 206 - ".default"
Cohesion: 0.16
Nodes (10): Config, DocumentLimits, FileConfig, ImageLimits, Default, NonZeroU32, Self, default_document_limit() (+2 more)

### Community 207 - "TooltipLayer.tsx"
Cohesion: 0.25
Nodes (14): open(), readTooltipTarget(), TooltipTarget, TooltipLayer(), scheduleUpdate(), update(), clamp(), opposite (+6 more)

### Community 208 - "reading.rs"
Cohesion: 0.20
Nodes (11): BufferedImage, ImageData, ImageService, AsRef, Bytes, Formatter, Option, Result (+3 more)

### Community 209 - "layout.ts"
Cohesion: 0.09
Nodes (40): canDrop(), canSplitPane(), DropTarget, Edge, Layout, maxNodeId(), Metrics, minimumSize() (+32 more)

### Community 210 - "compilerOptions"
Cohesion: 0.15
Nodes (12): ./tsconfig.json, compilerOptions, lib, noFallthroughCasesInSwitch, noImplicitOverride, noImplicitReturns, noUnusedLocals, noUnusedParameters (+4 more)

### Community 211 - "SearchRequest"
Cohesion: 0.08
Nodes (31): Condition, Evidence, Fragment, NodeHit, RelationWeights, Box, BTreeMap, Default (+23 more)

### Community 212 - "settings.rs"
Cohesion: 0.17
Nodes (14): Authority, Config, decode(), hint(), located(), map_path(), Authority, Error (+6 more)

### Community 213 - "visit"
Cohesion: 0.13
Nodes (25): entry(), Item, Renderer<'a, '_>, FnMut, Option, Value, title(), visit() (+17 more)

### Community 214 - "tests/update.rs"
Cohesion: 0.62
Nodes (6): creates_outputs_and_defaults_each_empty_or_omitted_path(), rejects_collisions_and_links_before_building(), TempDir, update(), validates_build_before_replacing_only_managed_entries(), workspace()

### Community 215 - "BrowseSessionLimits"
Cohesion: 0.23
Nodes (11): BrowseSessionLimits, ConfiguredLimits, routes(), Default, Error, NonZeroU64, Option, Router (+3 more)

### Community 216 - "content/src/external/browsing/tests.rs"
Cohesion: 0.12
Nodes (20): aliases_read_the_focused_document_and_reject_malformed_selectors_before_renewing(), Authority, CODE, Fixture, KEY, management_and_cursor_bind_to_the_grant_and_translate_document_handles(), mcp_renews_the_session_after_its_selected_format_fits(), OWNER (+12 more)

### Community 217 - "Recorded"
Cohesion: 0.43
Nodes (5): labeled_precision_at_one(), Recorded, BTreeMap, Result, Vec

### Community 218 - "images/src/tests.rs"
Cohesion: 0.22
Nodes (16): account(), db_contract(), document_reads_pin_catalog_and_distinguish_errors(), fields(), fjall_quota_retry_and_delete(), id_and_display_unit_boundaries(), metadata(), png() (+8 more)

### Community 219 - "editor-tab.spec.ts"
Cohesion: 0.31
Nodes (7): editor(), hoverColors, mount(), previous(), selection(), selectText(), tab()

### Community 220 - "bindTooltipEvents"
Cohesion: 0.33
Nodes (14): bindTooltipEvents(), cancelTimers(), close(), dismiss(), focusIn(), focusOut(), inBubble(), keyDown() (+6 more)

### Community 221 - "ImageService"
Cohesion: 0.14
Nodes (19): check_references(), Error, Fields, ImageConfig, ImageService, Metadata, router(), Arc (+11 more)

### Community 222 - "cimd.rs"
Cohesion: 0.06
Nodes (49): absolute_url(), cache_age(), CALLBACK, Client, Clients, DEADLINE, decode_response(), fetch() (+41 more)

### Community 223 - "vision.rs"
Cohesion: 0.20
Nodes (14): convert(), dimensions(), dimensions_and_transparency(), encode(), gif_uses_the_first_frame(), JPEG_QUALITY, LONG_EDGES, noisy_rgba_is_reduced_to_fit_the_byte_limit() (+6 more)

### Community 224 - "resources.rs"
Cohesion: 0.15
Nodes (21): Authority, bad_params_missing_conflicting_and_oversized_images_are_distinct(), base64_budget_includes_the_restored_unsigned_id_and_wrapper(), expired_session_read_keeps_the_bearer_challenge(), Fixture, KEY, LIMIT, NODE (+13 more)

### Community 225 - "collect_members"
Cohesion: 0.20
Nodes (17): Budget, ASSIGNMENT_BATCH, collect_members(), BTreeMap, Catalog, Entry, FnMut, HashSet (+9 more)

### Community 227 - "browsing/storage.rs"
Cohesion: 0.14
Nodes (21): Context, cleanup(), CLEANUP_BATCH, EXPIRY_PREFIX, HISTORY, now(), random_token(), record_key() (+13 more)

### Community 228 - "reader.test.ts"
Cohesion: 0.08
Nodes (39): createReaderApi(), clearReadAddress(), documentUrl(), readAddress(), readDocumentAddress(), updateReadAddress(), DocumentContent(), DocumentNavigation (+31 more)

### Community 229 - "Fixture"
Cohesion: 0.29
Nodes (6): Fixture, main(), Box, Error, Result, Vec

### Community 231 - "plain_text.rs"
Cohesion: 0.12
Nodes (21): ControlFlow, render_text(), Option, Result, Value, Text, append_image_text(), cell_text() (+13 more)

### Community 233 - "editor-tag-search.spec.ts"
Cohesion: 0.17
Nodes (9): book, edited, entries, global, local, otherBook, shared, unassignable (+1 more)

### Community 234 - "UserOptions.tsx"
Cohesion: 0.10
Nodes (22): User, Authenticator, AuthenticatorFormProps, Capabilities, idPattern, KeyDownload(), keyVerificationMessages, NewAuthenticator (+14 more)

### Community 235 - "project"
Cohesion: 0.15
Nodes (19): Images, LinkedImage, Parameters, project(), Arc, Call, Handle, Option (+11 more)

### Community 236 - "wasm.ts"
Cohesion: 0.13
Nodes (29): emptyDescriptions, hasSummaryLineBreak(), meterState(), overviewLimit, overviewProblem(), summaryLimit, summaryLineProblem, summaryProblem() (+21 more)

### Community 238 - "draftStore.ts"
Cohesion: 0.14
Nodes (19): database(), deleteOwner(), DraftCandidate, DraftRecord, DraftStore, expired(), forgetOwnerDrafts(), invalidateLocal() (+11 more)

### Community 239 - "table-v9.spec.ts"
Cohesion: 0.09
Nodes (41): TableMetadata, bodyEditor(), createPage(), view(), confirmPage(), editorTitle(), form(), openChildPageDialog() (+33 more)

### Community 240 - "v8.rs"
Cohesion: 0.18
Nodes (19): image(), Value, table(), ALT, body(), collects_unique_assets_and_preserves_v9_through_storage_and_replacement(), DESCRIPTION, DOC (+11 more)

### Community 241 - "devDependencies"
Cohesion: 0.29
Nodes (7): devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom, typescript, vite

### Community 242 - ".new"
Cohesion: 0.21
Nodes (9): Cursor, direct_query_round_trips_a_v1_cursor(), Include, Option, ReadError, Relation, Result, Self (+1 more)

### Community 243 - "Memory"
Cohesion: 0.25
Nodes (9): competing_consumers(), Memory, restart(), BTreeMap, Mutex, Option, Result, Vec (+1 more)

### Community 244 - "inspect"
Cohesion: 0.13
Nodes (31): Args, convert(), decode(), inspect(), main(), Mode, Plan, PREFIXES (+23 more)

### Community 245 - "validate/tests.rs"
Cohesion: 0.28
Nodes (12): accepted_formats_require_matching_signatures_and_a_complete_decode(), apng(), apng_decodes_later_frames(), apng_vision_uses_animation_frame_instead_of_poster(), dimension_limits_apply_before_decoding(), gif_animation(), gif_checks_frame_count_and_canvas_work(), Vec (+4 more)

### Community 246 - "backfill_and_reader_resolution_follow_the_current_catalog"
Cohesion: 0.24
Nodes (14): backfill_and_reader_resolution_follow_the_current_catalog(), body_with_links(), put(), replacements_preserve_independent_sources_and_occurrences(), row(), Document, EntryRow, IntoIterator (+6 more)

### Community 247 - "move_cursor"
Cohesion: 0.40
Nodes (13): destination(), last_visible(), move_cursor(), position(), relative(), Catalog, Option, ReadError (+5 more)

### Community 248 - "Handler"
Cohesion: 0.08
Nodes (31): CallToolRequestParams, CallToolResponse, Handler, http_config(), Operation, PROTOCOLS, respond(), Cow (+23 more)

### Community 249 - "ColorPickerWidget.tsx"
Cohesion: 0.33
Nodes (6): colorCandidate(), standardColorPalette, ColorPalette, ColorPickerProps, ColorPickerWidget(), swatchMoves

### Community 250 - "private-library.spec.ts"
Cohesion: 0.21
Nodes (13): CreateChallenge, GetChallenge, Method, api(), authenticate(), emailToken(), enroll(), proof() (+5 more)

### Community 251 - "inline-image-view.test.ts"
Cohesion: 0.11
Nodes (6): imageDeletedEvent, body, image, body, images, small

### Community 252 - "DictionaryAnalyzer"
Cohesion: 0.13
Nodes (20): asset(), router(), Arc, Method, Option, Response, Result, State (+12 more)

### Community 253 - "schema.rs"
Cohesion: 0.31
Nodes (14): code(), document_tool(), handle(), resolve(), NonZeroU32, Result, Value, search() (+6 more)

### Community 254 - "BodyGate"
Cohesion: 0.22
Nodes (8): BodyGate, AtomicBool, Memory, Mutex, Notify, Result, Vec, Snapshot

### Community 255 - "Drop"
Cohesion: 0.27
Nodes (8): assert_failure(), identifies_conditional_smtp_errors_in_toml(), PathBuf, Self, settings(), TestConfig, validates_browsing_limits_before_opening_storage(), Drop

### Community 256 - "ImageUpload"
Cohesion: 0.21
Nodes (12): commit(), imageErrorMessage(), canPreviewImageFile(), imageFileProblem(), imageMetadataProblem(), initialImageMetadata(), ImageUpload(), change() (+4 more)

### Community 257 - "BodyGate"
Cohesion: 0.29
Nodes (7): BodyGate, AtomicBool, Notify, Option, Result, SharedStore, Vec

### Community 258 - "Fixture"
Cohesion: 0.24
Nodes (9): Fixture, postgres_delegation_management_across_issuers(), Auth, Option, PathBuf, Self, SharedStore, User (+1 more)

### Community 259 - "tempdir"
Cohesion: 0.51
Nodes (9): creates_private_directories_and_rejects_broad_permissions(), opens_exclusively(), oversized_key_aborts_batch(), rejects_unknown_or_missing_format(), reopens_committed_records(), Result, satisfies_shared_contract(), tempdir() (+1 more)

### Community 260 - "account-integrations.spec.ts"
Cohesion: 0.25
Nodes (5): VerifierProtocol, bookTarget, configured, issue(), sessionHeaders()

### Community 261 - ".table"
Cohesion: 0.17
Nodes (11): markdown_code_html(), header_position(), Renderer<'a, '_>, Cell, IntoIterator, Item, Option, Result (+3 more)

### Community 262 - "postgres_store_contract"
Cohesion: 0.47
Nodes (8): postgres_store_contract(), PgPool, Result, SharedStore, verify_concurrent_commits(), verify_format_version(), verify_prefixes(), verify_rollback()

### Community 263 - "Probe"
Cohesion: 0.31
Nodes (7): Probe, AtomicUsize, Mutex, Option, Result, SharedStore, Vec

### Community 264 - "code-block.ts"
Cohesion: 0.25
Nodes (6): @codemirror/view, createCodeBlockView(), fixture, input, view, Window

### Community 265 - "scripts"
Cohesion: 0.29
Nodes (7): scripts, build, build:wasm, test, test:book-search-browser, test:e2e, typecheck:test

### Community 266 - "Results"
Cohesion: 0.40
Nodes (5): PublicHit, Results, SearchHit, T, Vec

### Community 270 - "Q: WYSIWYG上の表編集・スタイル機能の実装状況、MCP機能についての実装状況と不足しているAPI機能"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: WYSIWYG上の表編集・スタイル機能の実装状況、MCP機能についての実装状況と不足しているAPI機能, Source Nodes

### Community 271 - "remap_overview_links"
Cohesion: 0.32
Nodes (7): patch_destinations(), remap_overview_links(), BTreeMap, Option, Options, Uuid, copy_edits_only_resolved_link_destinations_and_retains_markup()

### Community 273 - "process.rs"
Cohesion: 0.43
Nodes (6): CRASH_AFTER_EFFECT, delivery_worker(), restart(), Result, run_worker(), WORKER

### Community 274 - "Config"
Cohesion: 0.67
Nodes (3): Config, Authority, Storage

### Community 277 - "failure"
Cohesion: 0.43
Nodes (7): failure(), read(), McpGrant, Option, Response, Result, Value

### Community 280 - "BOOK"
Cohesion: 0.67
Nodes (3): BOOK, OTHER_BOOK, Uuid

### Community 284 - "id"
Cohesion: 0.30
Nodes (5): id(), distances(), Value, Vec, Uuid

## Knowledge Gaps
- **997 isolated node(s):** `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS`, `PREFIX`, `EXPIRY` (+992 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2196 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **13 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `verify_persisted_move`, `Preview`, `content/src/external/browsing.rs`, `choose_task`, `relations`, `Result`, `oauth/tests.rs`, `parse_key`, `documents/src/external/tests.rs`, `operations.rs`, `crypto.rs`, `ExternalAccess`, `ssdf/tests/contract.rs`, `content/src/external/tests.rs`, `read`, `router.rs`, `records`, `src/overview.rs`, `records.rs`, `Namespace`, `.new`, `Mcp`, `NodeKey`, `mutations.rs`, `AuthConfig`, `delegations.rs`, `documents/src/tests.rs`, `Uuid`, `postgres/src/lib.rs`, `src/search.rs`, `tests_move_entries.rs`, `auth/src/tests.rs`, `Result`, `AuthorityAccess`, `.apply`, `Group`, `writer_app`, `wasm.rs`, `Wizard`, `images/src/catalog.rs`, `Transfer`, `Analyzer`, `content/src/external/navigation.rs`, `advance`, `Batch`, `external/management.rs`, `menu.rs`, `SearchDocument`, `tests/search.rs`, `proximity.rs`, `content/src/search_dictionary.rs`, `ReaderPaths`, `HandleStore`, `plan.rs`, `relevance.rs`, `xtask/src/config.rs`, `validate.rs`, `search_cache.rs`, `delivery.rs`, `content/src/main.rs`, `encode`, `image`, `DocumentState`, `Node`, `tokens.rs`, `documents/src/external.rs`, `ssdf/src/external.rs`, `projection.rs`, `ssdf/src/external/annotated.rs`, `documents/src/external/browsing/tests.rs`, `envelope.rs`, `ImageVariant`, `content/src/external.rs`, `.incoming_sources`, `StartupError`, `.new`, `images/src/api.rs`, `tests/external.rs`, `tree.rs`, `verify_external_api.rs`, `integrations.rs`, `oauth.rs`, `decide`, `Service`, `Upstream`, `document/external.rs`, `document_key`, `RpcError`, `query`, `Output`, `mutate`, `Record`, `BrowseSession`, `Completed`, `Catalog`, `seed.rs`, `document/table.rs`, `image.rs`, `lindera/src/lib.rs`, `authority/src/mcp/tests.rs`, `DocumentHooks`, `authority/src/main.rs`, `document.rs`, `tests/annotated.rs`, `.project`, `ReadLog`, `represent`, `ImageReadError`, `preview_startup.rs`, `reading.rs`, `SearchRequest`, `settings.rs`, `visit`, `content/src/external/browsing/tests.rs`, `Recorded`, `ImageService`, `cimd.rs`, `resources.rs`, `browsing/storage.rs`, `plain_text.rs`, `project`, `.new`, `Memory`, `move_cursor`, `Handler`, `DictionaryAnalyzer`, `BodyGate`, `Drop`, `BodyGate`, `.table`, `Probe`, `Results`, `remap_overview_links`?**
  _High betweenness centrality (0.708) - this node is a cross-community bridge._
- **Why does `Drop` connect `Drop` to `resources.rs`, `content/src/external/tests.rs`, `Fixture`, `auth/src/tests.rs`, `layout.ts`, `content/src/external/browsing/tests.rs`, `Wizard`?**
  _High betweenness centrality (0.408) - this node is a cross-community bridge._
- **Why does `Harness` connect `auth/src/tests.rs` to `String`, `Drop`?**
  _High betweenness centrality (0.382) - this node is a cross-community bridge._
- **What connects `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS` to the rest of the system?**
  _997 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `documents/types.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.11260504201680673 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._