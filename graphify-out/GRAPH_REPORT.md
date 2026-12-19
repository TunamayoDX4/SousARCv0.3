# Graph Report - 新機能実装に伴うMCP機能の改良  (2026-12-19)

## Corpus Check
- 600 files · ~477,778 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 50 file(s) not represented in the graph (top: .css 42, (none) 4, .toml 3)

## Summary
- 8477 nodes · 23460 edges · 280 communities (256 shown, 14 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 1299 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `d45243bc`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- doc-nav.test.ts
- compilerOptions
- sousarc-v3-mock/package.json
- compilerOptions
- bookSearch.worker.ts
- session.ts
- writer_app
- .oxlintrc.json
- app/App.tsx
- sousarc-v3-mock/tsconfig.json
- Preview
- reader/api.ts
- ReviewPage.tsx
- auth/src/external/tests.rs
- image-block-editor.test.ts
- content/src/external/browsing.rs
- reorderRows.test.ts
- choose_task
- prosemirror-state
- relations
- TableRangeSelection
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
- editor-api.test.ts
- wasm.cjs
- compilerOptions
- documents/DocumentContent.tsx
- sousarc-authority
- src/editor/DocumentEditor.tsx
- test-smtp.py
- auth/src/config.rs
- dev-certs.sh
- sousarc-v3-mock/playwright.config.ts
- wasm.sh script
- Store
- Entry
- src/overview.rs
- tableCommands.ts
- records.rs
- mutations.rs
- .new
- Mcp
- editor-library.ts
- ReaderMenus.tsx
- document.rs
- .save
- ToolbarHint.tsx
- auth/api.ts
- model/src/lib.rs
- AuthConfig
- delegations.rs
- user
- Uuid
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
- AuthorityAccess
- ContextMenu.tsx
- linkOutlineTree.ts
- .apply
- Group
- post
- wasm.rs
- reader-actions.spec.ts
- backends.rs
- Wizard
- ui.spec.ts
- Batch
- Term
- ssdfV9.ts
- verify_transfers
- content/src/external/navigation.rs
- NotificationWidget.tsx
- move_page
- advance
- auth/src/external.rs
- member
- menu.rs
- Toolbar.tsx
- Path
- editorMenuTarget.ts
- SearchDocument
- tables.rs
- tests/search.rs
- words
- ImageUpload.tsx
- context-menu.spec.ts
- proximity.rs
- content/src/search_dictionary.rs
- Record
- WindowFrame
- xtask.sh script
- Harness
- code-block.test.ts
- images/types.ts
- HandleStore
- plan.rs
- relevance.rs
- xtask/src/config.rs
- validate.rs
- search_cache.rs
- xtask/src/main.rs
- pack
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
- seedSelectionTree
- validate.py
- ssdf/src/external/annotated.rs
- documents/src/external/browsing/tests.rs
- envelope.rs
- ImageVariant
- main
- content/src/external.rs
- tests/images.rs
- document-links.spec.ts
- records
- StartupError
- .new
- images/src/api.rs
- tests/external.rs
- tree.rs
- verify_external_api.rs
- external-api.spec.ts
- external/management.rs
- oauth.rs
- ExternalApiVerifier.tsx
- String
- authority/src/external.rs
- Service
- Upstream
- document/external.rs
- .snapshot
- RpcError
- dispatch
- document-resources.spec.ts
- images/tests.rs
- query
- Output
- decode
- fjall/src/lib.rs
- reader/types.ts
- BrowseSession
- Reservation
- Catalog
- externalApi.ts
- seed.rs
- document/table.rs
- viewerMachine.ts
- block-cursor.spec.ts
- loadWorkshop.ts
- v7.rs
- ApiError
- DictionaryAnalyzer
- authority/src/mcp/tests.rs
- decode_named
- DocumentEvent
- .validate_edit_child
- authority/src/main.rs
- Result
- images.spec.ts
- commands.ts
- tests/annotated.rs
- web/package.json
- .project
- imageLibraryApi.ts
- AuthenticatorForms.tsx
- ReadLog
- represent
- ImageReadError
- preview_startup.rs
- .default
- TooltipLayer.tsx
- preview.rs
- TabDragSurface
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
- images/src/catalog.rs
- cimd.rs
- DocumentViewHeader.tsx
- resources.rs
- collect_members
- codeBlockView
- browsing/storage.rs
- linkService.ts
- Fixture
- plain_text.rs
- code-block.spec.ts
- editor-tag-search.spec.ts
- UserOptions.tsx
- project
- ImageLibrary.tsx
- reader/DocumentContent.tsx
- table-v9.spec.ts
- v8.rs
- devDependencies
- .new
- Memory
- inspect
- .response
- Workspace.tsx
- editor
- Handler
- ColorPickerWidget.tsx
- private-library.spec.ts
- inline-image-view.test.ts
- rpc
- schema.rs
- setup
- Drop
- ImageUpload
- BodyGate
- Fixture
- tempdir
- routes_for
- .table
- postgres_store_contract
- Probe
- editor/schema.ts
- scripts
- .fmt
- image-library.test.ts
- external_routes
- Q: WYSIWYG上の表編集・スタイル機能の実装状況、MCP機能についての実装状況と不足しているAPI機能
- remap_overview_links
- ElementStub
- process.rs
- createTableRangeDragGuard
- id
- failure
- BOOK
- distances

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

## Communities (280 total, 14 thin omitted)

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

### Community 4 - "bookSearch.worker.ts"
Cohesion: 0.12
Nodes (24): BookSearchClient, BookSearchReply, BookSearchRequest, LinderaAnalyzer, readRevision(), Revision, search(), detail() (+16 more)

### Community 5 - "session.ts"
Cohesion: 0.04
Nodes (80): database(), deleteOwner(), DraftCandidate, DraftRecord, DraftStore, expired(), forgetOwnerDrafts(), invalidateLocal() (+72 more)

### Community 6 - "writer_app"
Cohesion: 0.16
Nodes (27): writer_app(), a_concurrent_reorder_of_either_group_rejects_the_move_atomically(), a_move_rechecks_descendant_ids_added_by_a_concurrent_create(), a_save_started_before_move_retries_with_effective_parent_and_preserves_a_concurrent_child(), Books, deep_cycle_and_simultaneous_opposite_moves_cannot_detach_a_subtree(), empty_conflict(), key() (+19 more)

### Community 7 - ".oxlintrc.json"
Cohesion: 0.33
Nodes (5): plugins, rules, react/only-export-components, react/rules-of-hooks, $schema

### Community 8 - "app/App.tsx"
Cohesion: 0.13
Nodes (12): App(), DocNav(), DocNavProps, workshopAssetUrls, WorkshopDocuments, useWorkshopSource(), PageFooter(), PageFooterProps (+4 more)

### Community 10 - "Preview"
Cohesion: 0.19
Nodes (16): artifact_failure(), check_file(), classified(), execute(), Preview, report_failure(), Error, Into (+8 more)

### Community 11 - "reader/api.ts"
Cohesion: 0.04
Nodes (88): createEditorApi(), request(), Decode, Encode, createReaderApi(), Decoder, Kind, moveTreeEntry() (+80 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.05
Nodes (57): previousAnchors, reviews, FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries() (+49 more)

### Community 13 - "auth/src/external/tests.rs"
Cohesion: 0.18
Nodes (31): bearer(), BOOK, browser(), browsing_pat_requires_read_and_an_unreserved_name(), create(), external_session_requires_csrf_and_is_revoked_on_logout(), guard_passes(), integration_all_rolls_back_when_one_member_expires_waiting_for_the_writer() (+23 more)

### Community 14 - "image-block-editor.test.ts"
Cohesion: 0.10
Nodes (39): scrollEditorAnchor(), TableSettingsRequest, canInsertImage(), changeImagePlacement(), changeSelectedImage(), ImageAction, imagePlacement, ImageRequest (+31 more)

### Community 15 - "content/src/external/browsing.rs"
Cohesion: 0.17
Nodes (42): attach(), bodyless_uri(), close(), create(), current(), current_node(), current_operation(), cursor() (+34 more)

### Community 16 - "reorderRows.test.ts"
Cohesion: 0.05
Nodes (63): Navigation(), copySelected(), renderBranch(), toggle(), scopeLabels, dropTreeMove(), hasOrderGroup(), inBranch() (+55 more)

### Community 17 - "choose_task"
Cohesion: 0.19
Nodes (19): BufRead, valid_env_name(), choose_task(), configure(), Dialog, Dialog<R, W>, displays_help_and_can_exit(), end_of_input_during_required_arguments_cancels() (+11 more)

### Community 18 - "prosemirror-state"
Cohesion: 0.05
Nodes (72): prosemirror-state, applyFoldState(), atFoldedHeadingEnd(), canFold(), finishEdit(), foldState(), frameAttrs(), frameEdit (+64 more)

### Community 19 - "relations"
Cohesion: 0.11
Nodes (39): authorized_row(), Candidates, Description, ensure_index(), Include, INVALID, Item, json_response() (+31 more)

### Community 21 - "Result"
Cohesion: 0.12
Nodes (27): Active, Auth, ensure_flow_live(), issue_session(), IssuedPre, IssuedSession, Limit, new_email_token() (+19 more)

### Community 22 - "button"
Cohesion: 0.09
Nodes (50): bookTarget, configured, issue(), sessionHeaders(), account(), button(), chooseAccountAction(), downloadKeyFile() (+42 more)

### Community 23 - "oauth/tests.rs"
Cohesion: 0.09
Nodes (53): check_migrated_family_revocation(), disconnect(), LIST, manage(), migrated_integration_revocation_wins_over_refresh_and_redeemed_code(), owner_can_reach_every_connection_across_pages(), owner_disconnect_requires_a_live_session_origin_and_csrf(), owner_list_and_disconnect_follow_the_grant_family_through_rotation() (+45 more)

### Community 24 - "parse_key"
Cohesion: 0.14
Nodes (37): parse_key(), put(), BodyGate, book_revision(), dictionary_capabilities_and_revisions_use_the_loaded_identity(), external_post_search(), external_scoped_search_filters_before_candidate_and_result_limits(), external_scoped_search_uses_visible_page_branches_and_authorizes_root() (+29 more)

### Community 25 - "Account.tsx"
Cohesion: 0.09
Nodes (47): Account(), addAuthenticator(), captureLink(), enroll(), login(), logout(), navigate(), prepareAuthenticator() (+39 more)

### Community 26 - "documents/src/external/tests.rs"
Cohesion: 0.14
Nodes (32): external_read_router(), ACCOUNT_RECORD, assert_unauthorized(), body(), Fixture, grant_issuance_and_reads_use_current_visibility(), GRANT_RECORD, MAX_BYTES (+24 more)

### Community 27 - "operations.rs"
Cohesion: 0.13
Nodes (30): PendingSessionRead, authenticate_mcp(), document_query(), DocumentRead, focus_section(), handle_id(), invoke_mcp(), McpGrant (+22 more)

### Community 28 - "Reader.tsx"
Cohesion: 0.05
Nodes (117): releaseClosedEditorTabs(), collectionPreferenceKey(), defaultCollectionDisplay, readCollectionDisplay(), saveCollectionDisplay(), canDrop(), canSplitPane(), DropTarget (+109 more)

### Community 29 - "crypto.rs"
Cohesion: 0.27
Nodes (15): argon2(), decode(), encode(), hash(), hash_secret(), is_token(), random(), recovery_codes() (+7 more)

### Community 30 - "SplitLayout"
Cohesion: 0.15
Nodes (17): flexible, ResizeGesture, SplitLayout(), measurePair(), minimum(), moveResize(), paneSize(), resize() (+9 more)

### Community 31 - "ExternalAccess"
Cohesion: 0.11
Nodes (46): check_receipt(), Completed, consume(), create_page(), edit(), fingerprint(), invalid(), json_body() (+38 more)

### Community 32 - "ssdf/tests/contract.rs"
Cohesion: 0.09
Nodes (49): encode(), Document, Vec, all_seven_documents_match_their_mock_and_keep_every_key(), collection_snippet_preserves_body_order_and_limits(), copy_redirects_only_internal_document_keys_and_preserves_anchors(), depth_body(), editor_tags_use_boolean_records_and_optional_named_arrays() (+41 more)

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

### Community 37 - "editor-api.test.ts"
Cohesion: 0.29
Nodes (5): entry, receipt, snapshot, tag, wire

### Community 38 - "wasm.cjs"
Cohesion: 0.04
Nodes (43): { analyze_overview, decode, encode_write, summary_units, validate_draft_body }, anchors, assert, bad, badLink, batchMove, clearedBody, crossedHeader (+35 more)

### Community 39 - "compilerOptions"
Cohesion: 0.17
Nodes (11): compilerOptions, allowImportingTsExtensions, jsx, lib, module, moduleResolution, noEmit, skipLibCheck (+3 more)

### Community 40 - "documents/DocumentContent.tsx"
Cohesion: 0.15
Nodes (17): DocumentRow, DocumentContent(), renderBlock(), renderInline(), renderRow(), DocumentViewer(), DocumentTarget, useDocumentSource() (+9 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.38
Nodes (17): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-images, sousarc-lindera, sousarc-mcp (+9 more)

### Community 42 - "src/editor/DocumentEditor.tsx"
Cohesion: 0.05
Nodes (77): creationDescriptions(), DescriptionInput, emptyDescriptions, hasSummaryLineBreak(), meterState(), overviewLimit, overviewProblem(), summaryLimit (+69 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 44 - "auth/src/config.rs"
Cohesion: 0.12
Nodes (22): AsyncSmtpTransport, ApiVerifierConfig, AuthConfigInput, email_hint(), Mailer, normalize_email(), Default, Error (+14 more)

### Community 50 - "Store"
Cohesion: 0.24
Nodes (11): deadline_expired(), Future, Option, Result, Send, SharedStore, Sync, Vec (+3 more)

### Community 51 - "Entry"
Cohesion: 0.06
Nodes (66): LinkOutlineProps, LinkSearchProps, browseLinkCandidates(), kindsList, LinkCandidate, LinkSearch(), linkSearchInput(), linkSearchLimit (+58 more)

### Community 52 - "src/overview.rs"
Cohesion: 0.10
Nodes (35): ChildRendering, code_language(), code_requires_html(), analyze_overview(), analyze_overview_with_links(), DisplayText, export_overview(), image_alt() (+27 more)

### Community 53 - "tableCommands.ts"
Cohesion: 0.05
Nodes (100): prosemirror-model, applyTableDetails(), otherTableIds(), readTableDetails(), bandAllowed(), clipboardTable(), copy(), directions (+92 more)

### Community 54 - "records.rs"
Cohesion: 0.06
Nodes (65): AuthenticationResult, Auth, CreateProof, creation_purpose(), credential_indexes(), GetProof, mldsa_challenge(), mldsa_ids() (+57 more)

### Community 55 - "mutations.rs"
Cohesion: 0.15
Nodes (26): DocumentHooks, BTreeMap, create(), edit_receipt(), Editor, editor_router(), msgpack_body(), prepare() (+18 more)

### Community 56 - ".new"
Cohesion: 0.23
Nodes (17): a_global_tag_removed_during_save_is_revalidated_before_commit(), changes(), concurrent_tag_and_document_saves_publish_only_the_winning_batch(), edit(), Fixture, key(), Document, EditSnapshot (+9 more)

### Community 57 - "Mcp"
Cohesion: 0.13
Nodes (22): auth_error(), DelegationRequest, issue(), Mcp, no_store(), router(), rpc(), Auth (+14 more)

### Community 58 - "editor-library.ts"
Cohesion: 0.06
Nodes (63): row(), article(), book, createPath, documentTab(), edit(), entry(), Harness (+55 more)

### Community 59 - "ReaderMenus.tsx"
Cohesion: 0.09
Nodes (43): copyHeading(), contextMenuAnchor(), action(), CreateKind, documentMenu(), destinations(), kinds, MenuActions (+35 more)

### Community 60 - "document.rs"
Cohesion: 0.12
Nodes (35): BoxKind, Block, Cell, collect_inline_image_keys(), Heading, ImageElement, Inline, internal_address() (+27 more)

### Community 61 - ".save"
Cohesion: 0.15
Nodes (24): Action, base_revision(), Change, Completed, editable(), EntryRow, Operation, patch_body() (+16 more)

### Community 62 - "ToolbarHint.tsx"
Cohesion: 0.12
Nodes (18): HintBubble(), position(), hintTarget(), ToolbarHint(), ToolbarHints(), cancelTimer(), escape(), restoreFocusHint() (+10 more)

### Community 63 - "auth/api.ts"
Cohesion: 0.07
Nodes (57): Actions, ApiToken, ApiTokenInput, apiTokenName, apiTokenNamePattern, ApiTokenPage, ApiTokenTarget, CreateProof (+49 more)

### Community 64 - "model/src/lib.rs"
Cohesion: 0.09
Nodes (45): ReaderPaths, Catalog, HashMap, Option, Self, Uuid, Vec, CollectionItem (+37 more)

### Community 65 - "AuthConfig"
Cohesion: 0.12
Nodes (23): AuthConfig, TryFrom, VerifierProtocol, Auth, Inner, lookup_user(), Arc, FnOnce (+15 more)

### Community 66 - "delegations.rs"
Cohesion: 0.10
Nodes (26): Auth, Binding, DelegationSession, ExpiredKeys, EXPIRY, expiry_key(), IssuedDelegation, Issuer (+18 more)

### Community 67 - "user"
Cohesion: 0.10
Nodes (46): seed_sprites(), add_entry(), add_workshop(), app(), authentication_is_required_and_private_targets_are_indistinguishable(), BOOK, page_collection_uses_moved_path_and_legacy_overview(), CommitGate (+38 more)

### Community 68 - "Uuid"
Cohesion: 0.10
Nodes (32): Catalog, claim(), decode(), encode(), entry_segment(), EntryRow, owner_key(), read_row() (+24 more)

### Community 69 - "postgres/src/lib.rs"
Cohesion: 0.16
Nodes (19): CHECK_CONNECTION, CONNECT, format_failure(), FORMAT_VERSION, GET, initialization_failure(), INITIALIZE, open() (+11 more)

### Community 70 - "server_tls"
Cohesion: 0.19
Nodes (20): BufReader, CertificateDer, ClientConfig, certs(), client_tls(), identity_failure(), key(), protocol_failure() (+12 more)

### Community 71 - "state.ts"
Cohesion: 0.04
Nodes (105): prosemirror-commands, prosemirror-gapcursor, prosemirror-history, prosemirror-schema-list, prosemirror-transform, prosemirror-view, textWithBreaks(), blockAt() (+97 more)

### Community 72 - "dependencies"
Cohesion: 0.10
Nodes (20): dependencies, @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight (+12 more)

### Community 73 - "PausedWrite"
Cohesion: 0.17
Nodes (20): competing_consumers(), document_batch(), event(), PausedWrite, restart(), Arc, Box, F (+12 more)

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
Cohesion: 0.14
Nodes (37): account_key(), assertion_proof(), Client, code_only_registration_and_recovery_keep_their_policy_across_delivery_changes(), concurrent_registration_reserves_the_key_and_keeps_the_user_id_unique(), config(), csrf_media_limits_and_expiry_are_applied_before_verification(), delivery_defaults_off_and_only_enabled_delivery_requires_smtp() (+29 more)

### Community 78 - "Result"
Cohesion: 0.17
Nodes (17): failed_restore_reports_and_keeps_the_backup(), Kind, late_failure_restores_files_and_assets_and_removes_new_entries(), Options, output_dir(), Outputs, publish(), Replacement (+9 more)

### Community 79 - "AuthorityAccess"
Cohesion: 0.20
Nodes (33): AuthorityAccess, BUSY, close(), create(), credential(), EMPTY, empty_view(), guarded() (+25 more)

### Community 80 - "ContextMenu.tsx"
Cohesion: 0.19
Nodes (21): clamp(), ContextMenu(), cancelHover(), dismiss(), hover(), keyDown(), panelView(), position() (+13 more)

### Community 81 - "linkOutlineTree.ts"
Cohesion: 0.19
Nodes (18): LinkOutline(), focusRow(), handleKey(), rowId(), select(), toggle(), collectHeading(), linkOutlineHeadings() (+10 more)

### Community 82 - ".apply"
Cohesion: 0.16
Nodes (23): command(), Completed, CONFLICT, INVALID, Library, NewDocument, request_id(), revision() (+15 more)

### Community 83 - "Group"
Cohesion: 0.07
Nodes (42): Group, OrderRecord, Position, Projection, BTreeMap, Entry, EntryRow, HashMap (+34 more)

### Community 84 - "post"
Cohesion: 0.15
Nodes (27): assert_writer_contract(), CatalogScanGate, change(), header(), legacy_original_and_working_summaries_stay_plain_and_editable(), legacy_overviews_are_indexed_and_only_one_representative_is_returned(), legacy_receipt_is_read_only_and_scoped_to_owner_and_target(), page_create_replay_reloads_catalog_after_concurrent_commit() (+19 more)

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

### Community 89 - "ui.spec.ts"
Cohesion: 0.13
Nodes (18): beginDrag(), book, box(), culture, documents, drag(), dropOnPane(), Harness (+10 more)

### Community 90 - "Batch"
Cohesion: 0.08
Nodes (31): T, Stored<T>, Ids, Library<'_>, ApiError, BTreeMap, Entry, EntryRow (+23 more)

### Community 91 - "Term"
Cohesion: 0.14
Nodes (19): Candidate, distance(), Field, Lexicon, BTreeMap, Field, Item, Iterator (+11 more)

### Community 92 - "ssdfV9.ts"
Cohesion: 0.10
Nodes (44): DraftRecoveryError, prepareStored(), upgrade(), array(), boolean(), canonicalGrid(), covered(), dummy() (+36 more)

### Community 93 - "verify_transfers"
Cohesion: 0.20
Nodes (29): book_copy_and_cut_on_fjall(), book_copy_and_cut_on_postgres(), COMMAND, confirmed_delete_racing_a_legacy_create_cannot_hide_the_new_subtree(), create_book(), create_book_and_local_tags_validate_and_store_descriptions(), create_checks_namespaces_receipts_and_clicked_targets(), create_tag() (+21 more)

### Community 94 - "content/src/external/navigation.rs"
Cohesion: 0.06
Nodes (67): csv_include(), DEFAULT_LIMIT, Description, DocumentFields, HandleDetails, HandleSummary, Include, include_query() (+59 more)

### Community 95 - "NotificationWidget.tsx"
Cohesion: 0.17
Nodes (8): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PageHeader(), PopoverMode, useHoverClickPopover()

### Community 96 - "move_page"
Cohesion: 0.15
Nodes (17): conflicting_ids(), move_page(), ApiResult, Catalog, Fn, HashSet, IntoIterator, Item (+9 more)

### Community 97 - "advance"
Cohesion: 0.17
Nodes (27): advance(), entry(), entry_row(), get(), hierarchy_and_siblings_follow_tree_order_and_return_lightweight_rows(), hierarchy_pages_both_directions_without_turning_at_ancestors(), link_postings_share_a_budget_across_frontiers_even_with_a_full_page(), links_follow_shortest_visible_paths_resolve_reader_urls_and_break_cycles() (+19 more)

### Community 98 - "auth/src/external.rs"
Cohesion: 0.10
Nodes (36): Auth, cookies(), Grant, grant_key(), Lookup, lookup_key(), migrate_owner(), owned_grant() (+28 more)

### Community 99 - "member"
Cohesion: 0.23
Nodes (17): concurrent_create_and_other_group_reorder_retry_but_same_group_conflicts(), groups_order_tree_search_and_tag_documents_after_reopen(), ids(), member(), move_entry(), reorder_requires_one_bounded_named_message(), revision(), Entry (+9 more)

### Community 100 - "menu.rs"
Cohesion: 0.15
Nodes (24): Component, config_first_screen_returns_to_management_and_ctrl_c_exits_everything(), editing_build_target_after_review_omits_irrelevant_options(), install_requires_a_new_destination_and_explicit_confirmation(), Job, Menu, Menu<'a>, navigate() (+16 more)

### Community 101 - "Toolbar.tsx"
Cohesion: 0.07
Nodes (60): linkIssue(), headerPositions, headings, KeytipMode, KeytipOrigin, navigateControls(), PickerOption, revealControl() (+52 more)

### Community 102 - "Path"
Cohesion: 0.15
Nodes (32): Path, relative(), PathBuf, build(), check_dist(), copy_tree(), deploy(), ISOLATED_TARGET (+24 more)

### Community 104 - "editorMenuTarget.ts"
Cohesion: 0.05
Nodes (71): App(), codeMenuContext, editorHeadingAnchor(), editorClipboardGuard, sameClipboardTarget(), ConfirmDeletion(), EditorContextMenu(), copyHeading() (+63 more)

### Community 105 - "SearchDocument"
Cohesion: 0.10
Nodes (36): Clone, boost(), Corpus, Corpus<'a>, excerpt(), Expr, hit_excerpt(), MAX_DOCUMENTS (+28 more)

### Community 106 - "tables.rs"
Cohesion: 0.18
Nodes (23): cell(), DOC, dummy(), empty_tables_and_single_span_defaults(), grid_accepts_contiguous_runs_across_owners_and_releases_intervals(), IMAGE, import(), keyed() (+15 more)

### Community 107 - "tests/search.rs"
Cohesion: 0.18
Nodes (26): doc(), request(), Option, an_expensive_scan_preserves_only_whole_documents(), anchored_regex_can_match_a_preprocessed_token_and_empty_boundaries(), bm25_keeps_inverse_frequency_across_plain_query_leaves(), bm25_uses_filtered_corpus_stats_length_and_token_frequency(), check() (+18 more)

### Community 108 - "words"
Cohesion: 0.20
Nodes (11): Mapped, normalize(), Item, Iterator, Option, Result, Self, Vec (+3 more)

### Community 109 - "ImageUpload.tsx"
Cohesion: 0.16
Nodes (15): ImageMetadata, ImageMetadataFields(), canPreviewImageFile(), decimal, fileMediaTypes, imageDescriptionLimit, imageFileAccept, imageFileProblem() (+7 more)

### Community 111 - "proximity.rs"
Cohesion: 0.13
Nodes (19): Proximity, Edge, equal_products_choose_fewer_edges_and_propagate_that_distance(), factor(), paths_remain_reachable_when_the_output_strength_underflows(), PRIMES, rank_context(), Fn (+11 more)

### Community 112 - "content/src/search_dictionary.rs"
Cohesion: 0.14
Nodes (21): AUTHORITY, COOKIES, dictionary(), DictionaryMirror, get(), LOCAL, mirror_misses_forward_the_original_get(), mirror_requires_authority_head_for_each_hit() (+13 more)

### Community 113 - "Record"
Cohesion: 0.34
Nodes (9): Record, decode_key(), encode_key(), PgStore, prefix_end(), Cow, Option, Result (+1 more)

### Community 114 - "WindowFrame"
Cohesion: 0.22
Nodes (12): place(), raise(), removeFloating(), WindowFrame(), activate(), cancel(), dragWindow(), escape() (+4 more)

### Community 117 - "Harness"
Cohesion: 0.21
Nodes (11): Harness, MemoryStore, Arc, Auth, BTreeMap, JoinHandle, Mutex, Option (+3 more)

### Community 118 - "code-block.test.ts"
Cohesion: 0.15
Nodes (18): @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight, CodeBlock(), codeBlockExtensions(), codeChange() (+10 more)

### Community 119 - "images/types.ts"
Cohesion: 0.14
Nodes (14): imageView(), deleted(), render(), unavailable(), Figure(), deleted(), unavailableImage(), ImageFigure() (+6 more)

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
Cohesion: 0.06
Nodes (68): check_animation(), check_jpeg_end(), check_webp_lossy_size(), decode(), decode_frames(), decode_still(), first_frame(), gif_frames() (+60 more)

### Community 125 - "search_cache.rs"
Cohesion: 0.11
Nodes (27): Authority, CACHE_BYTES, each_cache_hit_requires_current_authority_version(), generation(), Key, MAX_SNAPSHOT, read(), RETENTION (+19 more)

### Community 126 - "xtask/src/main.rs"
Cohesion: 0.19
Nodes (20): Cli, execute(), is_preview_startup(), lock(), main(), PreviewAction, RollbackFailed, Display (+12 more)

### Community 127 - "pack"
Cohesion: 0.31
Nodes (11): collection_wire_uses_current_metadata_and_reads_body_only_for_snippets(), from_mock(), pack(), pack_with_limit(), Document, Result, Vec, unpack() (+3 more)

### Community 128 - "content/src/main.rs"
Cohesion: 0.11
Nodes (26): ApiError, Args, Config, IMAGE_COLLECTION, image_upload_and_authority_response_are_streamed(), image_upload_rejects_declared_and_streamed_overflow(), is_editor_path(), mcp_host() (+18 more)

### Community 129 - "encode"
Cohesion: 0.13
Nodes (26): Call, encode(), Failure, input(), Param<T>, Principal, receive(), request() (+18 more)

### Community 130 - "image"
Cohesion: 0.14
Nodes (29): document_key(), image(), INVALID, links(), read(), ReadError, Request, resolve_nodes() (+21 more)

### Community 131 - "DocumentState"
Cohesion: 0.13
Nodes (34): document(), document_header(), DocumentState, HeaderQuery, list_workshops(), msgpack(), msgpack_bytes(), no_store() (+26 more)

### Community 132 - "document.ts"
Cohesion: 0.20
Nodes (23): children(), loadDocument(), NodeParser, parseBlock(), parseCell(), parseDocument(), parseInline(), parseItem() (+15 more)

### Community 133 - "Node"
Cohesion: 0.18
Nodes (17): Node, preserve_markdown_link(), multiline(), render(), render_options(), Renderer, Renderer<'a, '_>, Arena (+9 more)

### Community 134 - "tokens.rs"
Cohesion: 0.08
Nodes (55): matches_hash(), EXPIRY_INDEX, expiry_key(), Grant, grant_key(), GRANT_PREFIX, GrantInfo, index_grant() (+47 more)

### Community 135 - "documents/src/external.rs"
Cohesion: 0.08
Nodes (61): Address, ApiError, canonical_key(), encode_snapshot(), external_read_router_with_hop_limit(), external_read_router_with_limits(), Generations, grant_target_visible() (+53 more)

### Community 136 - "editor-context-coordinates.spec.ts"
Cohesion: 0.11
Nodes (24): askToDelete(), axisCommand(), clipboardIds, current(), dismiss(), expectDeletedAndUndo(), formatIds, inspect() (+16 more)

### Community 137 - "ssdf/src/external.rs"
Cohesion: 0.15
Nodes (29): heading_id(), heading_index(), heading_page(), heading_uuid(), HeadingEntry, index_markdown(), index_text(), node() (+21 more)

### Community 138 - "projection.rs"
Cohesion: 0.17
Nodes (29): AssignedTags, assigned_tags(), browse_rows(), candidates(), collect(), json_space_left(), MAX_BODY_BYTES, MAX_BYTES (+21 more)

### Community 139 - "seedSelectionTree"
Cohesion: 1.33
Nodes (3): seedSelectionTree(), create(), seedChildren()

### Community 140 - "validate.py"
Cohesion: 0.53
Nodes (5): fragments(), descend(), key(), Validate labels against the checked-in sample and the read-only dictionary ZIPs., visit()

### Community 141 - "ssdf/src/external/annotated.rs"
Cohesion: 0.15
Nodes (19): Annotated, AnnotatedOptions, Image, image_keys_for_nodes(), ImageKind, AsRef, Default, Document (+11 more)

### Community 142 - "documents/src/external/browsing/tests.rs"
Cohesion: 0.13
Nodes (30): expiry_key(), a_session_survives_restart_and_close_removes_both_rows(), authority(), BOOK, call(), CHILD, expiry_and_concurrency(), fjall() (+22 more)

### Community 143 - "envelope.rs"
Cohesion: 0.18
Nodes (25): bounded_response(), Envelope, missing_resource(), Overflow, present(), Rejection, rpc_error(), Bytes (+17 more)

### Community 145 - "ImageVariant"
Cohesion: 0.11
Nodes (24): Call, get(), image_path(), key(), McpGrant, McpImage, resource_parts(), resource_uri() (+16 more)

### Community 148 - "content/src/external.rs"
Cohesion: 0.12
Nodes (47): audit_result(), Param, browser_search(), BrowserQuery, create_handle(), export(), export_mime(), ExportQuery (+39 more)

### Community 149 - "tests/images.rs"
Cohesion: 0.14
Nodes (23): a_move_out_of_scope_invalidates_the_image(), BLOCK, catalog_changes_invalidate_hits_and_misses(), changed_revision_and_revocation_discard_results(), FOREIGN, GIF, image_nodes_serve_only_the_requested_representation(), Images (+15 more)

### Community 150 - "document-links.spec.ts"
Cohesion: 0.14
Nodes (18): activeTab(), checkStoredNodes(), copyHeading(), currentTab(), destination, drag(), dragText(), key() (+10 more)

### Community 151 - "records"
Cohesion: 0.07
Nodes (70): WorkingEntry, body_lead(), encoded_head(), ensure_current(), excerpt(), INDEXED_BYTES, IndexRow, append_records() (+62 more)

### Community 152 - "StartupError"
Cohesion: 0.12
Nodes (26): main(), ExitCode, Result, run(), bind_failure(), diagnostic_without_location_has_no_blank_lines(), escape(), io_cause() (+18 more)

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
Nodes (26): at(), child_depth(), children(), children_mut(), children_pointer(), edit_body(), Identities, identity() (+18 more)

### Community 157 - "verify_external_api.rs"
Cohesion: 0.05
Nodes (68): Api, bearer(), check_annotated(), check_export(), check_inserted_node(), check_status(), CreatedPage, find_node() (+60 more)

### Community 158 - "external-api.spec.ts"
Cohesion: 0.07
Nodes (34): DocumentDescriptions, bookTarget, cellSearch, create(), Created, createEmptyBook(), createLibraryEntry(), createPage() (+26 more)

### Community 159 - "external/management.rs"
Cohesion: 0.06
Nodes (59): audit(), CreateToken, is_token_id(), issue(), list(), list_revision_key(), ListTokens, not_found() (+51 more)

### Community 160 - "oauth.rs"
Cohesion: 0.08
Nodes (28): audit(), Auth, build(), commit(), Error, form_media(), IMAGES, MCP (+20 more)

### Community 161 - "ExternalApiVerifier.tsx"
Cohesion: 0.08
Nodes (55): load(), DocumentContext, ExternalApiOperation, FieldValues, verifyExternalApi(), defaultProtocols, submit(), McpVerifier() (+47 more)

### Community 162 - "String"
Cohesion: 0.06
Nodes (36): Authorization, authorize(), CONSENT_TTL, Consents, decide(), Decision, escape(), page() (+28 more)

### Community 163 - "authority/src/external.rs"
Cohesion: 0.19
Nodes (19): access(), AccessFailure, authorize(), Channel, failure_response(), principal(), router(), Auth (+11 more)

### Community 164 - "Service"
Cohesion: 0.10
Nodes (25): Result, validate(), CompletionError, DispatchError, IMAGE_SIZE_ERROR, MAX_REQUEST_BYTES, MAX_SEARCH_RESPONSE_BYTES, MissingResourceTarget (+17 more)

### Community 165 - "Upstream"
Cohesion: 0.24
Nodes (7): Grant, HeaderMap, Map, Option, Result, Value, Upstream

### Community 166 - "document/external.rs"
Cohesion: 0.14
Nodes (30): heading_page(), HeadingPage, image_keys_for_nodes(), Node<'a>, nodes(), AsRef, Block, Cell (+22 more)

### Community 167 - ".snapshot"
Cohesion: 0.25
Nodes (12): CacheKey, Call, Entry, Arc, Mutex, Option, Result, Snapshot (+4 more)

### Community 168 - "RpcError"
Cohesion: 0.28
Nodes (10): array(), Listing, render(), Result, Value, Vec, RpcError, .INVALID_PARAMS (+2 more)

### Community 169 - "dispatch"
Cohesion: 0.54
Nodes (7): dispatch(), get_and_json_query(), json_query(), S, G, H, MethodRouter

### Community 170 - "document-resources.spec.ts"
Cohesion: 0.04
Nodes (53): browsingClient(), json(), Pat, Permissions, Reply, test, ToolResult, childcare (+45 more)

### Community 171 - "images/tests.rs"
Cohesion: 0.23
Nodes (12): DOC, fixture(), links_are_batched_and_validated_against_the_requested_nodes(), media_reads_validate_grants_versions_and_content(), NODE, OWNER, private(), rest() (+4 more)

### Community 172 - "query"
Cohesion: 0.21
Nodes (15): external_search(), handle(), PublicHit, query(), Results, Bytes, Call, HashMap (+7 more)

### Community 173 - "Output"
Cohesion: 0.17
Nodes (18): annotated(), bounded(), Budget, domain_error(), Format, invalid_response(), Output, oversized() (+10 more)

### Community 174 - "decode"
Cohesion: 0.18
Nodes (22): decode(), response(), T, create(), edit(), mutate(), reserve(), Call (+14 more)

### Community 175 - "fjall/src/lib.rs"
Cohesion: 0.16
Nodes (23): directory_failure(), encode_key(), FjallStore, format_failure(), FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open() (+15 more)

### Community 176 - "reader/types.ts"
Cohesion: 0.02
Nodes (149): blockNode(), bodyToDoc(), docToBody(), inlineNodes(), readBlock(), readInline(), readSection(), readWrapper() (+141 more)

### Community 177 - "BrowseSession"
Cohesion: 0.17
Nodes (25): Vec, SessionList, destination(), last_visible(), move_cursor(), position(), relative(), Catalog (+17 more)

### Community 178 - "Reservation"
Cohesion: 0.40
Nodes (5): EditRequest, Reservation, ReservedIds, BTreeSet, Vec

### Community 179 - "Catalog"
Cohesion: 0.14
Nodes (14): Catalog, encoded_tool_response_fits_the_response_budget(), independent_posts_use_the_authenticated_grant_and_preserve_ids(), ORIGIN, request(), rpc(), HeaderMap, Map (+6 more)

### Community 180 - "externalApi.ts"
Cohesion: 0.07
Nodes (34): asString(), currentSectionFields, Definition, documentFormats, exportFields, externalApiDefinition(), externalApiOperations, externalApiRelations (+26 more)

### Community 181 - "seed.rs"
Cohesion: 0.17
Nodes (20): prepare_search_index(), Result, SharedStore, Uuid, asset(), BookFixture, PageFixture, BTreeSet (+12 more)

### Community 182 - "document/table.rs"
Cohesion: 0.10
Nodes (24): Block, HeaderPosition, release(), BTreeMap, Cell, D, Deserialize, Error (+16 more)

### Community 183 - "viewerMachine.ts"
Cohesion: 0.08
Nodes (43): ImageViewer(), percentage, ViewerProps, capture(), panStep, pointerOffset(), release(), useViewer() (+35 more)

### Community 185 - "loadWorkshop.ts"
Cohesion: 0.45
Nodes (11): fetchJson(), readArray(), readString(), readText(), loadWorkshop(), register(), visitPage(), parseBook() (+3 more)

### Community 186 - "v7.rs"
Cohesion: 0.26
Nodes (16): body(), color(), DOC, each_formatted_type_requires_v9_and_a_unique_key(), example(), import(), paragraph(), Document (+8 more)

### Community 187 - "ApiError"
Cohesion: 0.20
Nodes (10): ApiError, .NOT_FOUND, Error, From, IntoResponse, Parts, Result, S (+2 more)

### Community 188 - "DictionaryAnalyzer"
Cohesion: 0.08
Nodes (30): asset(), router(), Arc, Method, Option, Response, Result, State (+22 more)

### Community 189 - "authority/src/mcp/tests.rs"
Cohesion: 0.20
Nodes (29): ALICE_HASH, ALICE_TOKEN, BOB_HASH, BOB_TOKEN, body(), browser(), COOKIE, delegation_requires_browser_session_and_rechecks_book_and_logout() (+21 more)

### Community 190 - "decode_named"
Cohesion: 0.21
Nodes (11): decode_named(), Result, T, body(), COPY, fresh_and_table_documents_accept_explicit_links_without_rekeying(), READER_URL, rejects_invalid_metadata_and_reference_shapes() (+3 more)

### Community 191 - "DocumentEvent"
Cohesion: 0.15
Nodes (11): DocumentEvent, EventType, queued_prefix(), F, Into, JoinHandle, Kind, Option (+3 more)

### Community 192 - ".validate_edit_child"
Cohesion: 0.33
Nodes (4): Document, Option, Result, Value

### Community 193 - "authority/src/main.rs"
Cohesion: 0.10
Nodes (29): Args, Authority, authorize(), Command, Config, database_env(), database_url(), dictionary_failure() (+21 more)

### Community 194 - "Result"
Cohesion: 0.11
Nodes (28): Body, BoxKind, deserialize_color(), deserialize_document_links(), deserialize_metadata(), deserialize_nested_inlines(), deserialize_nodes(), deserialize_object() (+20 more)

### Community 195 - "images.spec.ts"
Cohesion: 0.29
Nodes (10): dialog(), dimensions, exerciseViewer(), get(), insert(), moonSample(), openManager(), openPicker() (+2 more)

### Community 196 - "commands.ts"
Cohesion: 0.04
Nodes (75): ancestor(), canInsertLinkLabel(), editRangeLinks(), hasInlineImage(), headingCommand(), inlineCommand(), InlineMark, insertBlock() (+67 more)

### Community 197 - "tests/annotated.rs"
Cohesion: 0.13
Nodes (27): Annotated, annotated(), Annotations, Document, Inline, Option, Result, Selection (+19 more)

### Community 198 - "web/package.json"
Cohesion: 0.12
Nodes (16): @codemirror/commands, @codemirror/lang-markdown, lindera-wasm, prosemirror-keymap, @playwright/test, react, react-dom, @types/node (+8 more)

### Community 199 - ".project"
Cohesion: 0.17
Nodes (17): Budget, HopItem, Page, Reach, Catalog, Include, Item, Option (+9 more)

### Community 200 - "imageLibraryApi.ts"
Cohesion: 0.34
Nodes (12): deleteImage(), errorMessages, ImageLibraryError, json(), listImages(), request(), responseError(), saveImageMetadata() (+4 more)

### Community 201 - "AuthenticatorForms.tsx"
Cohesion: 0.09
Nodes (40): makeCreationProof(), makeProof(), AuthenticationPurpose, AuthInputError, CreationPurpose, KeyChallenge, revokeOAuthGrant(), AuthenticateForm() (+32 more)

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
Cohesion: 0.22
Nodes (8): Config, DocumentLimits, FileConfig, ImageLimits, Default, NonZeroU32, Self, default_document_limit()

### Community 207 - "TooltipLayer.tsx"
Cohesion: 0.25
Nodes (14): open(), readTooltipTarget(), TooltipTarget, TooltipLayer(), scheduleUpdate(), update(), clamp(), opposite (+6 more)

### Community 208 - "preview.rs"
Cohesion: 0.18
Nodes (11): ARTIFACT_REPAIR, Config, Content, curl_failure(), journal(), PREFLIGHT, probe_result(), UNIT_QUERY (+3 more)

### Community 209 - "TabDragSurface"
Cohesion: 0.21
Nodes (13): Edge, Drag, dropAt(), edgeAt(), TabDragSurface(), cancel(), clear(), clearMark() (+5 more)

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

### Community 221 - "images/src/catalog.rs"
Cohesion: 0.08
Nodes (36): expired_upload_is_recovered_without_charging_or_reusing_its_bytes(), id(), ImageService, item(), items(), Job, Phase, Receipt (+28 more)

### Community 222 - "cimd.rs"
Cohesion: 0.06
Nodes (49): absolute_url(), cache_age(), CALLBACK, Client, Clients, DEADLINE, decode_response(), fetch() (+41 more)

### Community 223 - "DocumentViewHeader.tsx"
Cohesion: 0.32
Nodes (10): CollectionDisplay, collectionLayouts, collectionSorts, isCollectionLayout(), isCollectionSort(), validCollectionDisplay(), CollectionViewHeader(), DocumentViewHeader() (+2 more)

### Community 224 - "resources.rs"
Cohesion: 0.15
Nodes (21): Authority, bad_params_missing_conflicting_and_oversized_images_are_distinct(), base64_budget_includes_the_restored_unsigned_id_and_wrapper(), expired_session_read_keeps_the_bearer_challenge(), Fixture, KEY, LIMIT, NODE (+13 more)

### Community 225 - "collect_members"
Cohesion: 0.18
Nodes (18): Budget, Context, ASSIGNMENT_BATCH, collect_members(), BTreeMap, Catalog, Entry, FnMut (+10 more)

### Community 227 - "browsing/storage.rs"
Cohesion: 0.15
Nodes (21): cleanup(), CLEANUP_BATCH, EXPIRY_PREFIX, HISTORY, Location, now(), random_token(), record_key() (+13 more)

### Community 228 - "linkService.ts"
Cohesion: 0.16
Nodes (20): clearReadAddress(), documentUrl(), readAddress(), readDocumentAddress(), InlineLink(), documentLink(), internalHref(), readAnchor() (+12 more)

### Community 229 - "Fixture"
Cohesion: 0.29
Nodes (6): Fixture, main(), Box, Error, Result, Vec

### Community 231 - "plain_text.rs"
Cohesion: 0.12
Nodes (22): ControlFlow, render_text(), Option, Result, Value, Text, append_image_text(), cell_text() (+14 more)

### Community 233 - "editor-tag-search.spec.ts"
Cohesion: 0.17
Nodes (9): book, edited, entries, global, local, otherBook, shared, unassignable (+1 more)

### Community 234 - "UserOptions.tsx"
Cohesion: 0.17
Nodes (17): VerifierPanel(), validateDisplayName(), headingId(), labels, OptionsSelection, pageFor(), scrollToHeading(), SettingsHeading() (+9 more)

### Community 235 - "project"
Cohesion: 0.15
Nodes (19): Images, LinkedImage, Parameters, project(), Arc, Call, Handle, Option (+11 more)

### Community 236 - "ImageLibrary.tsx"
Cohesion: 0.14
Nodes (22): measureSummary(), AccountImages(), ImageAction, ImageDetails(), ImageLibrary(), changeAction(), commit(), search() (+14 more)

### Community 238 - "reader/DocumentContent.tsx"
Cohesion: 0.31
Nodes (9): DocumentNavigation, renderBlock(), renderBlocks(), renderInline(), renderTable(), renderText(), headerAt(), inBounds() (+1 more)

### Community 239 - "table-v9.spec.ts"
Cohesion: 0.07
Nodes (55): TableMetadata, bodyEditor(), createPage(), save(), view(), confirmPage(), editorTitle(), editPath() (+47 more)

### Community 240 - "v8.rs"
Cohesion: 0.21
Nodes (16): image(), ALT, body(), DESCRIPTION, DOC, IMAGE, import(), indexes_image_text_and_exports_keyed_subtrees_without_asset_urls() (+8 more)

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

### Community 245 - ".response"
Cohesion: 0.22
Nodes (9): api_error(), Builder, Response, StatusCode, upstream_response(), HeaderMap, Option, Uri (+1 more)

### Community 246 - "Workspace.tsx"
Cohesion: 0.33
Nodes (4): narrowScreen, subscribeToWidth(), useNarrowScreen(), Workspace()

### Community 247 - "editor"
Cohesion: 0.33
Nodes (6): editor(), key(), position(), select(), enterEvent(), txt()

### Community 248 - "Handler"
Cohesion: 0.06
Nodes (48): CallToolRequestParams, CallToolResponse, deliver(), drain(), EFFECT_WINDOW, lane(), LEASE_SECONDS, now_ms() (+40 more)

### Community 249 - "ColorPickerWidget.tsx"
Cohesion: 0.33
Nodes (6): colorCandidate(), standardColorPalette, ColorPalette, ColorPickerProps, ColorPickerWidget(), swatchMoves

### Community 250 - "private-library.spec.ts"
Cohesion: 0.21
Nodes (13): CreateChallenge, GetChallenge, Method, api(), authenticate(), emailToken(), enroll(), proof() (+5 more)

### Community 251 - "inline-image-view.test.ts"
Cohesion: 0.18
Nodes (3): body, images, small

### Community 252 - "rpc"
Cohesion: 0.33
Nodes (5): rpc(), Request, Response, State, Upstream

### Community 253 - "schema.rs"
Cohesion: 0.40
Nodes (12): code(), document_tool(), handle(), resolve(), NonZeroU32, Value, search(), session_tools() (+4 more)

### Community 254 - "setup"
Cohesion: 0.60
Nodes (5): setup(), close(), startTunnel(), stop(), waitForMetadata()

### Community 255 - "Drop"
Cohesion: 0.27
Nodes (8): assert_failure(), identifies_conditional_smtp_errors_in_toml(), PathBuf, Self, settings(), TestConfig, validates_browsing_limits_before_opening_storage(), Drop

### Community 256 - "ImageUpload"
Cohesion: 0.38
Nodes (4): initialImageMetadata(), ImageUpload(), drop(), enqueue()

### Community 257 - "BodyGate"
Cohesion: 0.29
Nodes (7): BodyGate, AtomicBool, Notify, Option, Result, SharedStore, Vec

### Community 258 - "Fixture"
Cohesion: 0.24
Nodes (9): Fixture, postgres_delegation_management_across_issuers(), Auth, Option, PathBuf, Self, SharedStore, User (+1 more)

### Community 259 - "tempdir"
Cohesion: 0.51
Nodes (9): creates_private_directories_and_rejects_broad_permissions(), opens_exclusively(), oversized_key_aborts_batch(), rejects_unknown_or_missing_format(), reopens_committed_records(), Result, satisfies_shared_contract(), tempdir() (+1 more)

### Community 260 - "routes_for"
Cohesion: 0.60
Nodes (5): Channel, routes(), routes_for(), Router, Upstream

### Community 261 - ".table"
Cohesion: 0.17
Nodes (11): markdown_code_html(), header_position(), Renderer<'a, '_>, Cell, IntoIterator, Item, Option, Result (+3 more)

### Community 262 - "postgres_store_contract"
Cohesion: 0.47
Nodes (8): postgres_store_contract(), PgPool, Result, SharedStore, verify_concurrent_commits(), verify_format_version(), verify_prefixes(), verify_rollback()

### Community 263 - "Probe"
Cohesion: 0.31
Nodes (7): Probe, AtomicUsize, Mutex, Option, Result, SharedStore, Vec

### Community 264 - "editor/schema.ts"
Cohesion: 0.06
Nodes (31): createCodeBlockView(), imageSpec, anchored, BlockEndCursor, cell, domSpans(), heading, key (+23 more)

### Community 265 - "scripts"
Cohesion: 0.29
Nodes (7): scripts, build, build:wasm, test, test:book-search-browser, test:e2e, typecheck:test

### Community 267 - "image-library.test.ts"
Cohesion: 0.17
Nodes (5): AccountImage, ImageList, FakeUpload, image, list

### Community 269 - "external_routes"
Cohesion: 0.67
Nodes (3): external_routes(), routes(), Router

### Community 270 - "Q: WYSIWYG上の表編集・スタイル機能の実装状況、MCP機能についての実装状況と不足しているAPI機能"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: WYSIWYG上の表編集・スタイル機能の実装状況、MCP機能についての実装状況と不足しているAPI機能, Source Nodes

### Community 271 - "remap_overview_links"
Cohesion: 0.32
Nodes (7): patch_destinations(), remap_overview_links(), BTreeMap, Option, Options, Uuid, copy_edits_only_resolved_link_destinations_and_retains_markup()

### Community 273 - "process.rs"
Cohesion: 0.43
Nodes (6): CRASH_AFTER_EFFECT, delivery_worker(), restart(), Result, run_worker(), WORKER

### Community 274 - "createTableRangeDragGuard"
Cohesion: 1.00
Nodes (3): createTableRangeDragGuard(), dragstart(), finish()

### Community 277 - "failure"
Cohesion: 0.36
Nodes (8): Asset, failure(), read(), McpGrant, Option, Response, Result, Value

### Community 280 - "BOOK"
Cohesion: 0.67
Nodes (3): BOOK, OTHER_BOOK, Uuid

### Community 284 - "distances"
Cohesion: 0.67
Nodes (3): distances(), Value, Vec

## Knowledge Gaps
- **998 isolated node(s):** `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS`, `PREFIX`, `EXPIRY` (+993 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2198 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **14 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `writer_app`, `Preview`, `auth/src/external/tests.rs`, `content/src/external/browsing.rs`, `choose_task`, `relations`, `Result`, `oauth/tests.rs`, `parse_key`, `documents/src/external/tests.rs`, `operations.rs`, `crypto.rs`, `ExternalAccess`, `ssdf/tests/contract.rs`, `content/src/external/tests.rs`, `read`, `router.rs`, `auth/src/config.rs`, `src/overview.rs`, `records.rs`, `mutations.rs`, `.new`, `Mcp`, `document.rs`, `.save`, `model/src/lib.rs`, `AuthConfig`, `delegations.rs`, `user`, `Uuid`, `server_tls`, `src/search.rs`, `tests_move_entries.rs`, `auth/src/tests.rs`, `Result`, `AuthorityAccess`, `.apply`, `Group`, `post`, `wasm.rs`, `Wizard`, `Batch`, `Term`, `content/src/external/navigation.rs`, `move_page`, `advance`, `auth/src/external.rs`, `menu.rs`, `SearchDocument`, `tests/search.rs`, `words`, `proximity.rs`, `content/src/search_dictionary.rs`, `Record`, `Harness`, `HandleStore`, `plan.rs`, `relevance.rs`, `xtask/src/config.rs`, `validate.rs`, `search_cache.rs`, `content/src/main.rs`, `encode`, `image`, `DocumentState`, `Node`, `tokens.rs`, `documents/src/external.rs`, `ssdf/src/external.rs`, `projection.rs`, `ssdf/src/external/annotated.rs`, `documents/src/external/browsing/tests.rs`, `envelope.rs`, `ImageVariant`, `content/src/external.rs`, `records`, `StartupError`, `.new`, `images/src/api.rs`, `tests/external.rs`, `tree.rs`, `verify_external_api.rs`, `external/management.rs`, `Service`, `Upstream`, `document/external.rs`, `.snapshot`, `RpcError`, `query`, `Output`, `decode`, `BrowseSession`, `Reservation`, `Catalog`, `seed.rs`, `document/table.rs`, `DictionaryAnalyzer`, `authority/src/mcp/tests.rs`, `DocumentEvent`, `authority/src/main.rs`, `Result`, `tests/annotated.rs`, `.project`, `ReadLog`, `represent`, `ImageReadError`, `preview_startup.rs`, `preview.rs`, `SearchRequest`, `settings.rs`, `visit`, `content/src/external/browsing/tests.rs`, `Recorded`, `images/src/catalog.rs`, `cimd.rs`, `resources.rs`, `browsing/storage.rs`, `plain_text.rs`, `project`, `.new`, `Memory`, `Handler`, `Drop`, `BodyGate`, `.table`, `Probe`, `remap_overview_links`, `failure`?**
  _High betweenness centrality (0.708) - this node is a cross-community bridge._
- **Why does `Drop` connect `Drop` to `resources.rs`, `content/src/external/tests.rs`, `Fixture`, `TabDragSurface`, `Harness`, `content/src/external/browsing/tests.rs`, `Wizard`?**
  _High betweenness centrality (0.408) - this node is a cross-community bridge._
- **Why does `Harness` connect `Harness` to `String`, `auth/src/tests.rs`, `Drop`?**
  _High betweenness centrality (0.382) - this node is a cross-community bridge._
- **What connects `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS` to the rest of the system?**
  _998 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `doc-nav.test.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.1396011396011396 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._