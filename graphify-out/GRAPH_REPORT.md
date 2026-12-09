# Graph Report - sousarc-v0.3  (2026-12-09)

## Corpus Check
- 437 files · ~315,533 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 36 file(s) not represented in the graph (top: .css 29, .toml 3, (none) 3)

## Summary
- 6468 nodes · 17390 edges · 232 communities (214 shown, 9 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 1069 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `9c6289aa`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- doc-nav.test.ts
- compilerOptions
- sousarc-v3-mock/package.json
- compilerOptions
- StartupError
- document.rs
- add_entry
- .oxlintrc.json
- app/App.tsx
- sousarc-v3-mock/tsconfig.json
- Preview
- TooltipLayer.tsx
- ReviewPage.tsx
- AuthenticatorForms.tsx
- editorClipboard.ts
- content/src/external/browsing.rs
- reorderRows.test.ts
- choose_task
- Wizard
- relations
- advance
- Result
- button
- oauth/tests.rs
- parse_key
- Account.tsx
- Entry
- operations.rs
- Reader.tsx
- crypto.rs
- SplitLayout
- ExternalAccess
- ssdf/tests/contract.rs
- content/src/external/tests.rs
- auth/src/external/tests.rs
- router.rs
- msgpack.rs
- session.ts
- wasm.cjs
- compilerOptions
- documents/src/external/tests.rs
- sousarc-authority
- records
- test-smtp.py
- Toolbar
- dev-certs.sh
- sousarc-v3-mock/playwright.config.ts
- wasm.sh script
- Store
- bookSearch.worker.ts
- src/overview.rs
- tableCommands.ts
- Account
- tree-move.spec.ts
- .new
- Mcp
- editor-library.ts
- Toolbar.tsx
- authority/src/mcp/tests.rs
- mutations.rs
- ReaderMenus.tsx
- src/editor/DocumentEditor.tsx
- model/src/lib.rs
- ui.spec.ts
- delegations.rs
- user
- Uuid
- postgres/src/lib.rs
- editor/schema.ts
- editorInput.ts
- dependencies
- PausedWrite
- DocumentState
- startHarness
- tests_move_entries.rs
- auth/src/tests.rs
- helpers.ts
- AuthorityAccess
- state.ts
- externalApi.ts
- .apply
- Group
- writer_app
- wasm.rs
- String
- backends.rs
- SearchRequest
- editor-session.test.ts
- Transfer
- Field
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
- document.ts
- records.rs
- proximity.rs
- content/src/search_dictionary.rs
- loadWorkshop.ts
- layout.ts
- xtask.sh script
- AuthConfig
- seed.rs
- Harness
- DictionaryAnalyzer
- plan.rs
- relevance.rs
- xtask/src/config.rs
- UserOptions.tsx
- search_cache.rs
- xtask/src/main.rs
- Handler
- content/src/main.rs
- Call
- WindowWidget.tsx
- Owner
- editor-tag-search.spec.ts
- Node
- tokens.rs
- documents/src/external.rs
- .default
- ssdf/src/external.rs
- projection.rs
- ApiError
- validate.py
- Token
- documents/src/external/browsing/tests.rs
- Rejection
- .incoming_sources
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
- backfill_and_reader_resolution_follow_the_current_catalog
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
- Output
- encode
- fjall/src/lib.rs
- editor-model.test.ts
- MoveCursor
- account-integrations.spec.ts
- Catalog
- Mapped
- routes_for
- tui.rs
- ReadError
- move_entries
- content/src/external/browsing/tests.rs
- .new
- DocumentHooks
- lindera/src/lib.rs
- reader-actions.spec.ts
- Fixture
- BodyGate
- .validate_edit_child
- ToolbarHint.tsx
- document/table.rs
- http_config
- schema.rs
- AuthInputError
- .project
- private-library.spec.ts
- reader/DocumentContent.tsx
- query_search
- represent
- Reservation
- preview_startup.rs
- remap_overview_links
- move_page
- process.rs
- GrantTarget
- id
- account_key
- settings.rs
- decode_named
- SnapshotCache
- BrowseSessionLimits
- bindTooltipEvents
- .list_tools
- render_text
- authority/tests/startup.rs
- run
- generate
- cimd.rs
- reader/types.ts
- .new
- .table
- DocumentViewHeader.tsx
- model/src/external.rs
- startup_runtime
- session
- .fmt

## God Nodes (most connected - your core abstractions)
1. `Batch` - 84 edges
2. `ReadError` - 67 edges
3. `Reader()` - 59 edges
4. `parse_key()` - 54 edges
5. `StartupError` - 54 edges
6. `ExternalAccess` - 50 edges
7. `writer_app()` - 46 edges
8. `Entry` - 45 edges
9. `user()` - 43 edges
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

## Communities (232 total, 9 thin omitted)

### Community 0 - "doc-nav.test.ts"
Cohesion: 0.13
Nodes (22): DocTree(), DocTreeProps, createDocumentTree(), appendPage(), DocumentRow, createDocumentIndex(), appendPage(), documentKey() (+14 more)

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
Cohesion: 0.10
Nodes (34): BufReader, CertificateDer, ClientConfig, Result, run(), bind_failure(), escape(), Display (+26 more)

### Community 5 - "document.rs"
Cohesion: 0.15
Nodes (30): Block, Cell, Heading, Inline, internal_address(), internal_link(), KeyWalk, ListItem (+22 more)

### Community 6 - "add_entry"
Cohesion: 0.10
Nodes (47): add_entry(), add_workshop(), a_concurrent_reorder_of_either_group_rejects_the_move_atomically(), a_move_rechecks_descendant_ids_added_by_a_concurrent_create(), a_save_started_before_move_retries_with_effective_parent_and_preserves_a_concurrent_child(), Books, deep_cycle_and_simultaneous_opposite_moves_cannot_detach_a_subtree(), empty_conflict() (+39 more)

### Community 7 - ".oxlintrc.json"
Cohesion: 0.33
Nodes (5): plugins, rules, react/only-export-components, react/rules-of-hooks, $schema

### Community 8 - "app/App.tsx"
Cohesion: 0.10
Nodes (16): App(), DocNav(), DocNavProps, workshopAssetUrls, WorkshopDocuments, useWorkshopSource(), EditorWorkspace(), EditorWorkspaceProps (+8 more)

### Community 10 - "Preview"
Cohesion: 0.13
Nodes (30): io_cause(), acquire_lock(), artifact_failure(), ARTIFACT_REPAIR, check_file(), classified(), Config, Content (+22 more)

### Community 11 - "TooltipLayer.tsx"
Cohesion: 0.25
Nodes (14): open(), readTooltipTarget(), TooltipTarget, TooltipLayer(), scheduleUpdate(), update(), clamp(), opposite (+6 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.09
Nodes (41): previousAnchors, reviews, FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries() (+33 more)

### Community 13 - "AuthenticatorForms.tsx"
Cohesion: 0.09
Nodes (26): AuthenticationPurpose, CreationPurpose, KeyChallenge, Method, AuthenticateForm(), submit(), Authenticator, AuthenticatorFormProps (+18 more)

### Community 14 - "editorClipboard.ts"
Cohesion: 0.08
Nodes (27): prosemirror-view, AxisClipboardTarget, EditorClipboard, editorClipboardGuard, fallbackHint(), isWrite(), nativeEvent(), Payload (+19 more)

### Community 15 - "content/src/external/browsing.rs"
Cohesion: 0.14
Nodes (46): attach(), bodyless_uri(), close(), create(), current(), current_node(), current_operation(), cursor() (+38 more)

### Community 16 - "reorderRows.test.ts"
Cohesion: 0.06
Nodes (54): Navigation(), renderBranch(), toggle(), scopeLabels, dropTreeMove(), hasOrderGroup(), inBranch(), keyboardTreeMove() (+46 more)

### Community 17 - "choose_task"
Cohesion: 0.21
Nodes (16): BufRead, choose_task(), configure(), Dialog, Dialog<R, W>, displays_help_and_can_exit(), end_of_input_during_required_arguments_cancels(), Operation (+8 more)

### Community 18 - "Wizard"
Cohesion: 0.22
Nodes (10): DATABASES, Navigation, Event, Input, Into, KeyEvent, Option, Step (+2 more)

### Community 19 - "relations"
Cohesion: 0.11
Nodes (36): authorized_row(), Candidates, Description, ensure_index(), Include, Item, json_response(), read_key() (+28 more)

### Community 20 - "advance"
Cohesion: 0.13
Nodes (33): advance(), entry(), entry_row(), get(), hierarchy_and_siblings_follow_tree_order_and_return_lightweight_rows(), distances(), hierarchy_pages_both_directions_without_turning_at_ancestors(), link_postings_share_a_budget_across_frontiers_even_with_a_full_page() (+25 more)

### Community 21 - "Result"
Cohesion: 0.12
Nodes (25): Active, Auth, ensure_flow_live(), IssuedPre, IssuedSession, Limit, new_email_token(), Binding (+17 more)

### Community 22 - "button"
Cohesion: 0.12
Nodes (44): account(), button(), chooseAccountAction(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness (+36 more)

### Community 23 - "oauth/tests.rs"
Cohesion: 0.12
Nodes (36): bearer(), between(), BOOK, BrowserTest, CALLBACK, CHALLENGE, CLIENT, code_pkce_client_resource_once_and_revocation_guards() (+28 more)

### Community 24 - "parse_key"
Cohesion: 0.11
Nodes (47): parse_key(), put(), BodyGate, book_revision(), dictionary_capabilities_and_revisions_use_the_loaded_identity(), external_post_search(), external_scoped_search_filters_before_candidate_and_result_limits(), external_scoped_search_uses_visible_page_branches_and_authorizes_root() (+39 more)

### Community 25 - "Account.tsx"
Cohesion: 0.08
Nodes (45): App(), Account(), addAuthenticator(), captureLink(), enroll(), login(), logout(), navigate() (+37 more)

### Community 26 - "Entry"
Cohesion: 0.07
Nodes (50): owningBook(), Client, Results, RunSearch, VisibleHit, parseSearchExpression(), conjunction(), disjunction() (+42 more)

### Community 27 - "operations.rs"
Cohesion: 0.13
Nodes (30): PendingSessionRead, authenticate_mcp(), document_query(), DocumentRead, focus_section(), handle_id(), invoke_mcp(), McpGrant (+22 more)

### Community 28 - "Reader.tsx"
Cohesion: 0.07
Nodes (82): ClosedTabListener, listeners, onEditorTabClosed(), releaseClosedEditorTabs(), clearReadAddress(), readAddress(), paneFor(), followMovedDocuments() (+74 more)

### Community 29 - "crypto.rs"
Cohesion: 0.27
Nodes (15): AsRef, argon2(), decode(), encode(), hash(), hash_secret(), is_token(), random() (+7 more)

### Community 30 - "SplitLayout"
Cohesion: 0.15
Nodes (17): flexible, ResizeGesture, SplitLayout(), measurePair(), minimum(), moveResize(), paneSize(), resize() (+9 more)

### Community 31 - "ExternalAccess"
Cohesion: 0.10
Nodes (49): canonical_key(), check_receipt(), Completed, consume(), create_page(), edit(), fingerprint(), invalid() (+41 more)

### Community 32 - "ssdf/tests/contract.rs"
Cohesion: 0.11
Nodes (42): all_seven_documents_match_their_mock_and_keep_every_key(), copy_redirects_only_internal_document_keys_and_preserves_anchors(), depth_body(), editor_tags_use_boolean_records_and_optional_named_arrays(), expected_seed_render(), import(), internal_links_visit_typed_nodes_at_every_depth(), maximum_v1_depth_can_be_wrapped_without_extending_the_document_limit() (+34 more)

### Community 33 - "content/src/external/tests.rs"
Cohesion: 0.10
Nodes (47): Authority, cache_requires_current_scope_and_version_on_every_read(), CHILD, children_require_one_hop_and_page_results(), concurrent_issuance_sliding_expiry_reclamation_and_restart(), credential(), data(), denied() (+39 more)

### Community 34 - "auth/src/external/tests.rs"
Cohesion: 0.17
Nodes (29): bearer(), BOOK, browser(), browsing_pat_requires_read_and_an_unreserved_name(), create(), external_session_requires_csrf_and_is_revoked_on_logout(), guard_passes(), integration_all_rolls_back_when_one_member_expires_waiting_for_the_writer() (+21 more)

### Community 35 - "router.rs"
Cohesion: 0.06
Nodes (41): AsHeaderName, Auth, build(), cookie_hash(), CredentialsStart, deserialize_present(), EmailConfirmation, Empty (+33 more)

### Community 36 - "msgpack.rs"
Cohesion: 0.29
Nodes (15): array(), ARRAY_FIELDS, check_value(), is_array(), is_map(), marker(), MAX_DEPTH, object() (+7 more)

### Community 37 - "session.ts"
Cohesion: 0.08
Nodes (33): DescriptionInput, EditorInputError, belongsTo(), CachedSession, changed(), containsTable(), CreatedPage, createPageCommand() (+25 more)

### Community 38 - "wasm.cjs"
Cohesion: 0.06
Nodes (30): { analyze_overview, decode, encode_write, summary_units, upgrade_table_body }, anchors, assert, bad, badLink, batchMove, clearedBody, { createHash } (+22 more)

### Community 39 - "compilerOptions"
Cohesion: 0.17
Nodes (11): compilerOptions, allowImportingTsExtensions, jsx, lib, module, moduleResolution, noEmit, skipLibCheck (+3 more)

### Community 40 - "documents/src/external/tests.rs"
Cohesion: 0.16
Nodes (28): ACCOUNT_RECORD, assert_unauthorized(), body(), Fixture, grant_issuance_and_reads_use_current_visibility(), GRANT_RECORD, MAX_BYTES, ORIGIN (+20 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.40
Nodes (15): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-lindera, sousarc-mcp, sousarc-model (+7 more)

### Community 42 - "records"
Cohesion: 0.17
Nodes (29): body_lead(), encoded_head(), ensure_current(), excerpt(), INDEXED_BYTES, IndexRow, prefix(), read_excerpt() (+21 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 44 - "Toolbar"
Cohesion: 0.20
Nodes (26): navigateControls(), revealControl(), Toolbar(), abandon(), activateKeytipCommand(), cancelMergeOnEscape(), changeKeytipMode(), choosePickerOption() (+18 more)

### Community 50 - "Store"
Cohesion: 0.08
Nodes (38): competing_consumers(), Memory, restart(), BTreeMap, Mutex, Option, Record, Result (+30 more)

### Community 51 - "bookSearch.worker.ts"
Cohesion: 0.12
Nodes (24): BookSearchClient, BookSearchReply, BookSearchRequest, LinderaAnalyzer, readRevision(), Revision, search(), detail() (+16 more)

### Community 52 - "src/overview.rs"
Cohesion: 0.10
Nodes (33): ChildRendering, analyze_overview(), analyze_overview_with_links(), DisplayText, export_overview(), image_alt(), legacy_literal(), legacy_overview() (+25 more)

### Community 53 - "tableCommands.ts"
Cohesion: 0.09
Nodes (63): bandAllowed(), clipboardTable(), copy(), directions, insertTableBand(), pad(), remove(), resolveTarget() (+55 more)

### Community 54 - "Account"
Cohesion: 0.09
Nodes (38): AuthenticationResult, Challenge, Auth, CreateProof, creation_purpose(), credential_indexes(), GetProof, mldsa_challenge() (+30 more)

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
Cohesion: 0.09
Nodes (45): article(), confirmPage(), documentTab(), edit(), editorTitle(), editPath(), form(), Harness (+37 more)

### Community 59 - "Toolbar.tsx"
Cohesion: 0.08
Nodes (46): ancestor(), headingCommand(), inlineCommand(), InlineMark, insertBlock(), insertCode, insertionPoint(), insertTable (+38 more)

### Community 60 - "authority/src/mcp/tests.rs"
Cohesion: 0.12
Nodes (41): ALICE_HASH, ALICE_TOKEN, BOB_HASH, BOB_TOKEN, body(), BOOK, browser(), COOKIE (+33 more)

### Community 61 - "mutations.rs"
Cohesion: 0.11
Nodes (41): Action, base_revision(), Change, Completed, create(), editable(), Editor, EntryRow (+33 more)

### Community 62 - "ReaderMenus.tsx"
Cohesion: 0.07
Nodes (52): creationDescriptions(), CreateTagCommand, EditorTagCreation(), create(), write(), EditorTagField(), EditorTagFieldProps, editorTagOptions() (+44 more)

### Community 63 - "src/editor/DocumentEditor.tsx"
Cohesion: 0.08
Nodes (48): emptyDescriptions, hasSummaryLineBreak(), meterState(), overviewLimit, overviewProblem(), summaryLimit, summaryLineProblem, summaryProblem() (+40 more)

### Community 64 - "model/src/lib.rs"
Cohesion: 0.14
Nodes (36): ConflictingPageId, CreatePage, document_links(), DocumentCrumb, DocumentHeader, EditSnapshot, Entry, enum_name() (+28 more)

### Community 65 - "ui.spec.ts"
Cohesion: 0.13
Nodes (18): beginDrag(), book, box(), culture, documents, drag(), dropOnPane(), Harness (+10 more)

### Community 66 - "delegations.rs"
Cohesion: 0.10
Nodes (26): Auth, Binding, DelegationSession, ExpiredKeys, EXPIRY, expiry_key(), IssuedDelegation, Issuer (+18 more)

### Community 67 - "user"
Cohesion: 0.10
Nodes (46): reindex(), User, SharedStore, User, seed_sprites(), seed_sprites_with_fresh_keys(), app(), authentication_is_required_and_private_targets_are_indistinguishable() (+38 more)

### Community 68 - "Uuid"
Cohesion: 0.11
Nodes (28): Catalog, claim(), decode(), encode(), entry_segment(), EntryRow, read_row(), read_rows() (+20 more)

### Community 69 - "postgres/src/lib.rs"
Cohesion: 0.13
Nodes (27): CHECK_CONNECTION, CONNECT, decode_key(), encode_key(), format_failure(), FORMAT_VERSION, GET, initialization_failure() (+19 more)

### Community 70 - "editor/schema.ts"
Cohesion: 0.11
Nodes (24): prosemirror-model, anchored, cell, domSpans(), heading, key, keyed, linkIssue() (+16 more)

### Community 71 - "editorInput.ts"
Cohesion: 0.11
Nodes (20): advanceCell, backspace(), clearEmptyItemText(), dispatchBlockChange(), edit(), editorInputPlugin, EditorKey, enter() (+12 more)

### Community 72 - "dependencies"
Cohesion: 0.11
Nodes (19): dependencies, @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight (+11 more)

### Community 73 - "PausedWrite"
Cohesion: 0.16
Nodes (21): competing_consumers(), document_batch(), event(), PausedWrite, restart(), Arc, Box, F (+13 more)

### Community 74 - "DocumentState"
Cohesion: 0.17
Nodes (28): DocumentState, NonZeroU32, book_revision(), book_view(), Capabilities, compat(), CompatQuery, dictionary_identity() (+20 more)

### Community 75 - "startHarness"
Cohesion: 0.19
Nodes (18): authorityBin, availablePort(), Backend, contentBin, editorTagBinary(), HarnessOptions, repo, startHarness() (+10 more)

### Community 76 - "tests_move_entries.rs"
Cohesion: 0.16
Nodes (32): assert_empty_conflict(), assert_order(), body_limit_is_configured_independently_of_the_single_move_limit(), cas_retry_rejects_new_branch_conflicts_and_a_competing_source_reorder(), cas_retry_uses_new_ancestor_order_and_preserves_new_child_and_draft(), create_page(), cross_book_branches_persist_with_hidden_descendants_versions_urls_and_tag_assignments(), hidden_and_incoming_branch_id_collisions_are_sorted_and_leave_no_writes() (+24 more)

### Community 77 - "auth/src/tests.rs"
Cohesion: 0.15
Nodes (34): assertion_proof(), Client, code_only_registration_and_recovery_keep_their_policy_across_delivery_changes(), concurrent_registration_reserves_the_key_and_keeps_the_user_id_unique(), config(), csrf_media_limits_and_expiry_are_applied_before_verification(), delivery_defaults_off_and_only_enabled_delivery_requires_smtp(), disabling_delivery_preserves_legacy_email_registration_and_recovery() (+26 more)

### Community 78 - "helpers.ts"
Cohesion: 0.12
Nodes (16): assets, book, culture, life, mockJson(), openEditor(), ready(), settings (+8 more)

### Community 79 - "AuthorityAccess"
Cohesion: 0.21
Nodes (31): AuthorityAccess, close(), create(), credential(), empty_view(), guarded(), invalid_json(), json_response() (+23 more)

### Community 80 - "state.ts"
Cohesion: 0.05
Nodes (53): @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight, lindera-wasm (+45 more)

### Community 81 - "externalApi.ts"
Cohesion: 0.08
Nodes (32): asString(), currentSectionFields, Definition, exportFields, externalApiDefinition(), externalApiOperations, externalApiRelations, externalApiRequest() (+24 more)

### Community 82 - ".apply"
Cohesion: 0.17
Nodes (22): command(), Completed, CONFLICT, INVALID, Library, NewDocument, request_id(), revision() (+14 more)

### Community 83 - "Group"
Cohesion: 0.15
Nodes (18): Group, OrderRecord, Position, Projection, BTreeMap, Entry, EntryRow, HashMap (+10 more)

### Community 84 - "writer_app"
Cohesion: 0.14
Nodes (33): editor_router(), Router, SharedStore, assert_writer_contract(), CatalogScanGate, change(), header(), legacy_original_and_working_summaries_stay_plain_and_editable() (+25 more)

### Community 85 - "wasm.rs"
Cohesion: 0.13
Nodes (24): analyze_overview(), BookSearchSnapshot, decode(), decode_value(), encode_request(), encode_write(), JsAnalyzer, parse_object() (+16 more)

### Community 86 - "String"
Cohesion: 0.12
Nodes (9): Namespace, ReaderPaths, Catalog, HashMap, Option, Self, Uuid, Vec (+1 more)

### Community 87 - "backends.rs"
Cohesion: 0.52
Nodes (6): fjall_consumers(), fjall_process_restart(), fjall_restart(), fjall_stalled_renewal(), postgres(), Result

### Community 88 - "SearchRequest"
Cohesion: 0.09
Nodes (29): Results, SearchHit, Vec, Condition, Evidence, Fragment, NodeHit, RelationWeights (+21 more)

### Community 89 - "editor-session.test.ts"
Cohesion: 0.07
Nodes (43): database(), deleteOwner(), DraftCandidate, DraftRecord, DraftStore, expired(), forgetOwnerDrafts(), invalidateLocal() (+35 more)

### Community 90 - "Transfer"
Cohesion: 0.11
Nodes (26): WorkingVersion, Ids, Library<'_>, ApiError, BTreeMap, Entry, EntryRow, Fn (+18 more)

### Community 91 - "Field"
Cohesion: 0.11
Nodes (23): Candidate, distance(), Field, Lexicon, BTreeMap, Field, Item, Iterator (+15 more)

### Community 92 - "Result"
Cohesion: 0.12
Nodes (22): Body, deserialize_document_links(), deserialize_metadata(), deserialize_object(), deserialize_present(), Document, HeadingLevel, KeyWalk<'a> (+14 more)

### Community 93 - "verify_transfers"
Cohesion: 0.20
Nodes (29): book_copy_and_cut_on_fjall(), book_copy_and_cut_on_postgres(), COMMAND, confirmed_delete_racing_a_legacy_create_cannot_hide_the_new_subtree(), create_book(), create_book_and_local_tags_validate_and_store_descriptions(), create_checks_namespaces_receipts_and_clicked_targets(), create_tag() (+21 more)

### Community 94 - "content/src/external/navigation.rs"
Cohesion: 0.06
Nodes (65): csv_include(), DEFAULT_LIMIT, Description, DocumentFields, HandleDetails, HandleSummary, Include, include_query() (+57 more)

### Community 95 - "NotificationWidget.tsx"
Cohesion: 0.17
Nodes (8): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PageHeader(), PopoverMode, useHoverClickPopover()

### Community 96 - "ContextMenu.tsx"
Cohesion: 0.14
Nodes (28): Invocation, TableAxisTarget, clamp(), ContextMenu(), cancelHover(), dismiss(), hover(), keyDown() (+20 more)

### Community 97 - "Batch"
Cohesion: 0.12
Nodes (21): change_key(), Integration, Kind, OwnerRecord, prefix(), record_key(), remove_record(), Auth (+13 more)

### Community 98 - "Stored"
Cohesion: 0.16
Nodes (22): Auth, cookies(), Grant, grant_key(), Lookup, lookup_key(), migrate_owner(), owned_grant() (+14 more)

### Community 99 - "external/management.rs"
Cohesion: 0.08
Nodes (48): audit(), CreateToken, is_token_id(), issue(), list(), list_revision_key(), ListTokens, not_found() (+40 more)

### Community 100 - "Menu"
Cohesion: 0.15
Nodes (22): Component, config_first_screen_returns_to_management_and_ctrl_c_exits_everything(), editing_build_target_after_review_omits_irrelevant_options(), install_requires_a_new_destination_and_explicit_confirmation(), Job, Menu, Menu<'a>, navigate() (+14 more)

### Community 101 - "browsing/storage.rs"
Cohesion: 0.17
Nodes (17): cleanup(), CLEANUP_BATCH, EXPIRY_PREFIX, HISTORY, Location, now(), random_token(), JoinHandle (+9 more)

### Community 102 - "Path"
Cohesion: 0.26
Nodes (21): Path, build(), check_dist(), copy_tree(), deploy(), publication_keeps_existing_release_and_removes_failed_stage(), publish_new(), replace_dist() (+13 more)

### Community 104 - "collect_members"
Cohesion: 0.20
Nodes (16): Budget, ASSIGNMENT_BATCH, collect_members(), BTreeMap, Catalog, Entry, FnMut, HashSet (+8 more)

### Community 105 - "SearchDocument"
Cohesion: 0.10
Nodes (35): Clone, boost(), Corpus, Corpus<'a>, excerpt(), Expr, MAX_DOCUMENTS, MAX_FRAGMENT_BYTES (+27 more)

### Community 106 - "tables.rs"
Cohesion: 0.24
Nodes (15): cell(), DOC, import(), legacy_body(), legacy_tables_infer_headers_after_padding_and_keep_empty_tables(), merged_owners_round_trip_and_appear_once_in_section_search(), mock_table(), padding_keys_match_across_storage_and_drafts_and_resolve_existing_key_collisions() (+7 more)

### Community 107 - "tests/search.rs"
Cohesion: 0.20
Nodes (25): Term, doc(), request(), Option, an_expensive_scan_preserves_only_whole_documents(), anchored_regex_can_match_a_preprocessed_token_and_empty_boundaries(), bm25_keeps_inverse_frequency_across_plain_query_leaves(), bm25_uses_filtered_corpus_stats_length_and_token_frequency() (+17 more)

### Community 108 - "document.ts"
Cohesion: 0.14
Nodes (22): loadDocument(), NodeParser, DocumentContent(), renderBlock(), renderInline(), renderRow(), DocumentViewer(), BlockNode (+14 more)

### Community 109 - "records.rs"
Cohesion: 0.13
Nodes (19): Binding, CAS_RETRIES, Challenge, CHALLENGE_TTL, ChallengeState, EMAIL_TTL, Flow, FlowState (+11 more)

### Community 111 - "proximity.rs"
Cohesion: 0.13
Nodes (19): Proximity, Edge, equal_products_choose_fewer_edges_and_propagate_that_distance(), factor(), paths_remain_reachable_when_the_output_strength_underflows(), PRIMES, rank_context(), Fn (+11 more)

### Community 112 - "content/src/search_dictionary.rs"
Cohesion: 0.11
Nodes (24): AUTHORITY, COOKIES, dictionary(), DictionaryMirror, get(), LOCAL, mirror_misses_forward_the_original_get(), mirror_requires_authority_head_for_each_hit() (+16 more)

### Community 113 - "loadWorkshop.ts"
Cohesion: 0.25
Nodes (23): children(), parseBlock(), parseCell(), parseDocument(), parseInline(), parseItem(), parseRow(), parseSection() (+15 more)

### Community 114 - "layout.ts"
Cohesion: 0.08
Nodes (43): canDrop(), canSplitPane(), DropTarget, Edge, Layout, maxNodeId(), Metrics, minimumSize() (+35 more)

### Community 117 - "AuthConfig"
Cohesion: 0.06
Nodes (45): AsyncSmtpTransport, ApiVerifierConfig, AuthConfig, AuthConfigInput, email_hint(), Mailer, normalize_email(), Default (+37 more)

### Community 118 - "seed.rs"
Cohesion: 0.24
Nodes (15): StoredDescriptions, asset(), BookFixture, PageFixture, BTreeSet, Entry, Option, Record (+7 more)

### Community 119 - "Harness"
Cohesion: 0.17
Nodes (12): Harness, MemoryStore, Arc, Auth, BTreeMap, JoinHandle, Mutex, Option (+4 more)

### Community 120 - "DictionaryAnalyzer"
Cohesion: 0.15
Nodes (15): asset(), router(), Arc, Method, Option, Response, Result, State (+7 more)

### Community 121 - "plan.rs"
Cohesion: 0.18
Nodes (16): DEFAULT_LIMIT, Expr, FIELDS, MAX_QUERY_BYTES, MAX_TERMS, Method, methods(), Query (+8 more)

### Community 122 - "relevance.rs"
Cohesion: 0.19
Nodes (18): ASSETS, compare_mode(), compare_rank_and_latency(), ITERATIONS, legacy_top5(), LegacyRow, LIMIT, measure() (+10 more)

### Community 123 - "xtask/src/config.rs"
Cohesion: 0.17
Nodes (20): Certificates, check_output_paths(), Database, DEFAULT_DB_ENV, DEFAULT_DIR, generate(), generates_separate_configs_with_matching_limits(), leaves_existing_config_and_does_not_generate_a_partial_pair() (+12 more)

### Community 124 - "UserOptions.tsx"
Cohesion: 0.17
Nodes (16): User, validateDisplayName(), headingId(), labels, OptionsSelection, pageFor(), SettingsHeading(), SettingsNavigation() (+8 more)

### Community 125 - "search_cache.rs"
Cohesion: 0.19
Nodes (17): Authority, CACHE_BYTES, each_cache_hit_requires_current_authority_version(), generation(), MAX_SNAPSHOT, read(), RETENTION, AtomicUsize (+9 more)

### Community 126 - "xtask/src/main.rs"
Cohesion: 0.21
Nodes (19): Cli, execute(), is_preview_startup(), lock(), main(), PreviewAction, RollbackFailed, Display (+11 more)

### Community 127 - "Handler"
Cohesion: 0.13
Nodes (23): deliver(), drain(), EFFECT_WINDOW, lane(), LEASE_SECONDS, now_ms(), Pending, POLL (+15 more)

### Community 128 - "content/src/main.rs"
Cohesion: 0.11
Nodes (26): Config, api_error(), ApiError, Args, Config, DocumentLimits, FileConfig, is_editor_path() (+18 more)

### Community 129 - "Call"
Cohesion: 0.16
Nodes (17): Call, Failure, Param<T>, Error, FromRequestParts, HeaderMap, HeaderValue, IntoResponse (+9 more)

### Community 130 - "WindowWidget.tsx"
Cohesion: 0.16
Nodes (16): floatingWindows, moves, place(), Point, raise(), removeFloating(), WindowFrame(), activate() (+8 more)

### Community 131 - "Owner"
Cohesion: 0.14
Nodes (29): document(), document_header(), HeaderQuery, list_workshops(), msgpack(), msgpack_bytes(), no_store(), Owner (+21 more)

### Community 132 - "editor-tag-search.spec.ts"
Cohesion: 0.17
Nodes (9): book, edited, entries, global, local, otherBook, shared, unassignable (+1 more)

### Community 133 - "Node"
Cohesion: 0.18
Nodes (15): Node, preserve_markdown_link(), multiline(), render(), Renderer, Renderer<'a>, Arena, Block (+7 more)

### Community 134 - "tokens.rs"
Cohesion: 0.12
Nodes (38): matches_hash(), ACCESS, access_id(), ACCESS_TTL, Auth, Authorization, check_auth_params(), Code (+30 more)

### Community 135 - "documents/src/external.rs"
Cohesion: 0.10
Nodes (46): Address, encode_snapshot(), external_read_router_with_hop_limit(), external_read_router_with_limits(), Generations, grant_target_visible(), JsonBuffer, LOCATOR_BYTES (+38 more)

### Community 136 - ".default"
Cohesion: 0.25
Nodes (7): proxy_applies_the_larger_limit_only_to_document_writes(), Self, State, default_document_limit(), document_request_limit(), relative(), PathBuf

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

### Community 141 - "Token"
Cohesion: 0.19
Nodes (10): Result, Token, labeled_precision_at_one(), Recorded, BTreeMap, Result, Vec, BadAnalyzer (+2 more)

### Community 142 - "documents/src/external/browsing/tests.rs"
Cohesion: 0.12
Nodes (34): owner_key(), User, expiry_key(), a_session_survives_restart_and_close_removes_both_rows(), authority(), BOOK, call(), CHILD (+26 more)

### Community 143 - "Rejection"
Cohesion: 0.18
Nodes (21): bounded_response(), Envelope, present(), Rejection, rpc_error(), Bytes, D, Error (+13 more)

### Community 145 - ".incoming_sources"
Cohesion: 0.16
Nodes (27): https_read_path(), append_records(), Destination, linked_documents(), LinkTraversal, LinkTraversal<'a>, Occurrence, Posting (+19 more)

### Community 148 - "content/src/external.rs"
Cohesion: 0.14
Nodes (42): audit_result(), Param, BrowserQuery, create_handle(), export(), export_mime(), ExportQuery, handle_ssdf() (+34 more)

### Community 149 - "visit"
Cohesion: 0.13
Nodes (19): entry(), Item, Renderer<'a>, FnMut, Option, Value, title(), visit() (+11 more)

### Community 150 - "auth/api.ts"
Cohesion: 0.07
Nodes (50): Actions, ApiToken, ApiTokenInput, apiTokenName, apiTokenNamePattern, ApiTokenPage, ApiTokenTarget, Flow (+42 more)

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
Cohesion: 0.06
Nodes (37): TableCell, bookTarget, cellSearch, create(), Created, createEmptyBook(), createLibraryEntry(), createPage() (+29 more)

### Community 159 - "backfill_and_reader_resolution_follow_the_current_catalog"
Cohesion: 0.20
Nodes (15): WorkingEntry, backfill_and_reader_resolution_follow_the_current_catalog(), body_with_links(), put(), replacements_preserve_independent_sources_and_occurrences(), row(), Document, EntryRow (+7 more)

### Community 160 - "oauth.rs"
Cohesion: 0.08
Nodes (32): audit(), Auth, build(), commit(), Error, form_media(), MCP, metadata() (+24 more)

### Community 161 - "ExternalApiVerifier.tsx"
Cohesion: 0.09
Nodes (45): DocumentContext, ExternalApiOperation, FieldValues, verifyExternalApi(), defaultProtocols, ExternalApiVerifier(), submit(), McpVerifier() (+37 more)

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
Cohesion: 0.07
Nodes (26): browsingClient(), json(), Reply, test, ToolResult, childcare, culture, FailedTool (+18 more)

### Community 171 - "revoke"
Cohesion: 0.22
Nodes (16): ensure_owner_index(), GrantPage, INDEX_READY, list(), PAGE_SIZE, revoke(), router(), Auth (+8 more)

### Community 172 - "query"
Cohesion: 0.30
Nodes (11): external_search(), handle(), PublicHit, query(), Bytes, Call, HashMap, Response (+3 more)

### Community 173 - "Output"
Cohesion: 0.18
Nodes (14): Budget, domain_error(), Format, Output, oversized(), prose(), Map, Option (+6 more)

### Community 174 - "encode"
Cohesion: 0.21
Nodes (18): decode(), encode(), input(), Principal, response(), Bytes, Response, T (+10 more)

### Community 175 - "fjall/src/lib.rs"
Cohesion: 0.16
Nodes (24): directory_failure(), encode_key(), FjallStore, format_failure(), FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open() (+16 more)

### Community 176 - "editor-model.test.ts"
Cohesion: 0.05
Nodes (71): prosemirror-transform, blockNode(), bodyToDoc(), docToBody(), inlineNodes(), readBlock(), readInline(), readRow() (+63 more)

### Community 177 - "MoveCursor"
Cohesion: 0.22
Nodes (19): destination(), last_visible(), move_cursor(), position(), relative(), Catalog, Option, Result (+11 more)

### Community 178 - "account-integrations.spec.ts"
Cohesion: 0.20
Nodes (7): IntegrationPage, IssuedApiToken, VerifierProtocol, bookTarget, configured, issue(), sessionHeaders()

### Community 179 - "Catalog"
Cohesion: 0.15
Nodes (13): Catalog, encoded_tool_response_fits_the_response_budget(), independent_posts_use_the_authenticated_grant_and_preserve_ids(), ORIGIN, request(), rpc(), HeaderMap, Map (+5 more)

### Community 180 - "Mapped"
Cohesion: 0.27
Nodes (8): Mapped, Item, Iterator, Range, Self, Vec, Scalar, Word

### Community 181 - "routes_for"
Cohesion: 0.38
Nodes (7): Channel, browser_search(), routes(), routes_for(), Router, State, Upstream

### Community 182 - "tui.rs"
Cohesion: 0.15
Nodes (17): control(), draw_choices(), draw_controls(), draw_input(), draw_page(), edit(), Failure, paste() (+9 more)

### Community 183 - "ReadError"
Cohesion: 0.15
Nodes (18): ApiError, BUSY, EMPTY, INVALID, STALE, INVALID, STALE, ReadError (+10 more)

### Community 184 - "move_entries"
Cohesion: 0.15
Nodes (23): EntryMove, INVALID, move_entries(), MovePlan, parent_of(), Root, ApiError, ApiResult (+15 more)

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

### Community 189 - "reader-actions.spec.ts"
Cohesion: 0.18
Nodes (10): book, child, editorTitle(), entries, foreground(), openTitleField(), readerTabs(), result (+2 more)

### Community 190 - "Fixture"
Cohesion: 0.29
Nodes (6): Fixture, main(), Box, Error, Result, Vec

### Community 191 - "BodyGate"
Cohesion: 0.25
Nodes (8): BodyGate, AtomicBool, Notify, Option, Record, Result, SharedStore, Vec

### Community 192 - ".validate_edit_child"
Cohesion: 0.33
Nodes (4): Document, Option, Result, Value

### Community 193 - "ToolbarHint.tsx"
Cohesion: 0.12
Nodes (18): HintBubble(), position(), hintTarget(), ToolbarHint(), ToolbarHints(), cancelTimer(), escape(), restoreFocusHint() (+10 more)

### Community 194 - "document/table.rs"
Cohesion: 0.17
Nodes (18): Block, HeaderPosition, MAX_PADDING_CELLS, padding_key(), release(), BTreeMap, D, Deserialize (+10 more)

### Community 195 - "http_config"
Cohesion: 0.13
Nodes (14): http_config(), Operation, PROTOCOLS, respond(), Cow, Map, Option, Parts (+6 more)

### Community 197 - "schema.rs"
Cohesion: 0.40
Nodes (12): code(), document_tool(), handle(), resolve(), NonZeroU32, Value, search(), session_tools() (+4 more)

### Community 198 - "AuthInputError"
Cohesion: 0.24
Nodes (18): makeCreationProof(), makeProof(), AuthInputError, revokeOAuthGrant(), decodeBase64Url(), encodeBase64Url(), signChallenge(), createPasskey() (+10 more)

### Community 199 - ".project"
Cohesion: 0.17
Nodes (16): Budget, HopItem, Page, Reach, Catalog, Include, Item, Option (+8 more)

### Community 200 - "private-library.spec.ts"
Cohesion: 0.36
Nodes (8): api(), authenticate(), Challenge, emailToken(), enroll(), Method, proof(), register()

### Community 201 - "reader/DocumentContent.tsx"
Cohesion: 0.16
Nodes (19): DocumentContent(), DocumentNavigation, InlineLink(), renderBlock(), renderBlocks(), renderInline(), renderTable(), renderText() (+11 more)

### Community 202 - "query_search"
Cohesion: 0.26
Nodes (12): BrowseQuery, BrowseSelection, GrantScope, query_search(), ApiError, Catalog, Entry, Option (+4 more)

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
Cohesion: 0.38
Nodes (6): patch_destinations(), remap_overview_links(), BTreeMap, Option, Uuid, copy_edits_only_resolved_link_destinations_and_retains_markup()

### Community 207 - "move_page"
Cohesion: 0.15
Nodes (17): Context, conflicting_ids(), move_page(), ApiResult, Catalog, Fn, HashSet, IntoIterator (+9 more)

### Community 208 - "process.rs"
Cohesion: 0.43
Nodes (6): CRASH_AFTER_EFFECT, delivery_worker(), restart(), Result, run_worker(), WORKER

### Community 209 - "GrantTarget"
Cohesion: 0.17
Nodes (16): EXPIRY_INDEX, expiry_key(), Grant, grant_key(), GRANT_PREFIX, GrantInfo, index_grant(), OWNER_PREFIX (+8 more)

### Community 211 - "account_key"
Cohesion: 0.18
Nodes (17): check_migrated_family_revocation(), disconnect(), LIST, manage(), migrated_integration_revocation_wins_over_refresh_and_redeemed_code(), owner_can_reach_every_connection_across_pages(), owner_disconnect_requires_a_live_session_origin_and_csrf(), owner_list_and_disconnect_follow_the_grant_family_through_rotation() (+9 more)

### Community 212 - "settings.rs"
Cohesion: 0.17
Nodes (14): Authority, Config, decode(), hint(), located(), map_path(), Authority, Error (+6 more)

### Community 213 - "decode_named"
Cohesion: 0.17
Nodes (14): decode_named(), encode(), Document, Result, T, Vec, body(), COPY (+6 more)

### Community 214 - "SnapshotCache"
Cohesion: 0.19
Nodes (10): Key, Arc, Bytes, Instant, Mutex, Option, Self, Uuid (+2 more)

### Community 215 - "BrowseSessionLimits"
Cohesion: 0.23
Nodes (11): BrowseSessionLimits, ConfiguredLimits, routes(), Default, Error, NonZeroU64, Option, Router (+3 more)

### Community 216 - "bindTooltipEvents"
Cohesion: 0.33
Nodes (14): bindTooltipEvents(), cancelTimers(), close(), dismiss(), focusIn(), focusOut(), inBubble(), keyDown() (+6 more)

### Community 217 - ".list_tools"
Cohesion: 0.24
Nodes (9): CallToolRequestParams, CallToolResponse, Result, T, ErrorData, ListToolsResult, PaginatedRequestParams, RequestContext (+1 more)

### Community 218 - "render_text"
Cohesion: 0.26
Nodes (8): render_text(), row_text(), Option, Result, Row, Value, Text, single_line_text()

### Community 219 - "authority/tests/startup.rs"
Cohesion: 0.36
Nodes (7): assert_failure(), identifies_conditional_smtp_errors_in_toml(), PathBuf, Self, settings(), TestConfig, validates_browsing_limits_before_opening_storage()

### Community 220 - "run"
Cohesion: 0.38
Nodes (7): bracketed_paste(), RestoreTerminal, FnMut, Result, V, run(), run_job()

### Community 221 - "generate"
Cohesion: 0.53
Nodes (8): ca_cert(), generate(), leaf(), openssl(), OUTPUTS, prepare(), restrict_stage(), Result

### Community 222 - "cimd.rs"
Cohesion: 0.06
Nodes (49): absolute_url(), cache_age(), CALLBACK, Client, Clients, DEADLINE, decode_response(), fetch() (+41 more)

### Community 223 - "reader/types.ts"
Cohesion: 0.06
Nodes (54): createEditorApi(), request(), Decode, Encode, createReaderApi(), Decoder, Kind, moveTreeEntry() (+46 more)

### Community 224 - ".new"
Cohesion: 0.42
Nodes (5): a_failed_save_can_be_retried_without_changing_the_draft(), revisiting_steps_preserves_input_and_saves_only_the_selected_branches(), Result, Self, Vec

### Community 225 - ".table"
Cohesion: 0.33
Nodes (5): Renderer<'a>, HeaderPosition, Option, Result, Row

### Community 226 - "DocumentViewHeader.tsx"
Cohesion: 0.28
Nodes (7): Address(), DocumentViewHeader(), kindLabel(), tagKinds, headerActions(), buttons(), Header()

### Community 227 - "model/src/external.rs"
Cohesion: 0.32
Nodes (7): DocumentLink, DocumentSnapshot, DocumentVersion, Relation, D, DocumentHeader, Option

### Community 228 - "startup_runtime"
Cohesion: 0.33
Nodes (5): main(), ExitCode, Result, startup_runtime(), Runtime

### Community 229 - "session"
Cohesion: 0.67
Nodes (4): fixture(), session(), memory(), handle()

## Knowledge Gaps
- **734 isolated node(s):** `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS`, `PREFIX`, `EXPIRY` (+729 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1649 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **9 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `StartupError`, `document.rs`, `add_entry`, `Preview`, `content/src/external/browsing.rs`, `choose_task`, `Wizard`, `relations`, `advance`, `Result`, `oauth/tests.rs`, `parse_key`, `operations.rs`, `crypto.rs`, `ExternalAccess`, `ssdf/tests/contract.rs`, `content/src/external/tests.rs`, `auth/src/external/tests.rs`, `router.rs`, `documents/src/external/tests.rs`, `records`, `Store`, `src/overview.rs`, `Account`, `.new`, `Mcp`, `authority/src/mcp/tests.rs`, `mutations.rs`, `model/src/lib.rs`, `delegations.rs`, `user`, `Uuid`, `postgres/src/lib.rs`, `DocumentState`, `tests_move_entries.rs`, `auth/src/tests.rs`, `AuthorityAccess`, `.apply`, `Group`, `writer_app`, `wasm.rs`, `SearchRequest`, `Transfer`, `Field`, `Result`, `content/src/external/navigation.rs`, `Batch`, `Stored`, `external/management.rs`, `Menu`, `browsing/storage.rs`, `SearchDocument`, `tests/search.rs`, `records.rs`, `proximity.rs`, `content/src/search_dictionary.rs`, `AuthConfig`, `seed.rs`, `Harness`, `DictionaryAnalyzer`, `plan.rs`, `relevance.rs`, `xtask/src/config.rs`, `search_cache.rs`, `Handler`, `content/src/main.rs`, `Call`, `Owner`, `Node`, `tokens.rs`, `documents/src/external.rs`, `ssdf/src/external.rs`, `projection.rs`, `Token`, `documents/src/external/browsing/tests.rs`, `Rejection`, `.incoming_sources`, `content/src/external.rs`, `visit`, `HandleStore`, `authority/src/main.rs`, `.new`, `tests/external.rs`, `tree.rs`, `verify_external_api.rs`, `oauth.rs`, `decide`, `Service`, `Upstream`, `document/external.rs`, `document_key`, `RpcError`, `revoke`, `query`, `Output`, `encode`, `MoveCursor`, `Catalog`, `Mapped`, `tui.rs`, `move_entries`, `content/src/external/browsing/tests.rs`, `.new`, `DocumentHooks`, `lindera/src/lib.rs`, `BodyGate`, `http_config`, `.project`, `represent`, `Reservation`, `preview_startup.rs`, `remap_overview_links`, `move_page`, `GrantTarget`, `account_key`, `settings.rs`, `render_text`, `authority/tests/startup.rs`, `cimd.rs`, `model/src/external.rs`?**
  _High betweenness centrality (0.701) - this node is a cross-community bridge._
- **Why does `Table` connect `editor-model.test.ts` to `xtask/src/config.rs`, `tableCommands.ts`?**
  _High betweenness centrality (0.338) - this node is a cross-community bridge._
- **Why does `editing()` connect `editor-model.test.ts` to `ReviewPage.tsx`?**
  _High betweenness centrality (0.092) - this node is a cross-community bridge._
- **What connects `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS` to the rest of the system?**
  _734 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `doc-nav.test.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.13054187192118227 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._