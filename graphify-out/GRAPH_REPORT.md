# Graph Report - editor-ux-integration  (2026-12-08)

## Corpus Check
- 428 files · ~305,927 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 37 file(s) not represented in the graph (top: .css 29, (none) 4, .toml 3)

## Summary
- 6312 nodes · 16958 edges · 216 communities (197 shown, 11 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 1051 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `79a5575c`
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
- Account.tsx
- prosemirror-state
- content/src/external/browsing.rs
- reorderRows.test.ts
- choose_task
- Wizard
- relations
- documents/src/external/tests.rs
- Result
- button
- oauth/tests.rs
- parse_key
- Account
- searchSettings.ts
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
- layout.ts
- wasm.cjs
- compilerOptions
- editorInput.ts
- sousarc-authority
- auth-unit.test.ts
- test-smtp.py
- Toolbar
- dev-certs.sh
- sousarc-v3-mock/playwright.config.ts
- wasm.sh script
- Store
- bookSearch.worker.ts
- src/overview.rs
- tableCommands.ts
- Result
- tree-move.spec.ts
- .new
- Mcp
- editor-library.ts
- Toolbar.tsx
- authority/src/mcp/tests.rs
- mutations.rs
- reader/types.ts
- wasm.ts
- String
- ui.spec.ts
- delegations.rs
- user
- Namespace
- adapter.ts
- editor/schema.ts
- editor-model.test.ts
- dependencies
- PausedWrite
- DocumentState
- startHarness
- tests_move_entries.rs
- auth/src/tests.rs
- Mailer
- AuthorityAccess
- web/package.json
- Result
- .apply
- Group
- writer_app
- wasm.rs
- document/table.rs
- backends.rs
- SearchRequest
- session.ts
- Transfer
- Term
- document.rs
- verify_transfers
- content/src/external/navigation.rs
- NotificationWidget.tsx
- ContextMenu.tsx
- Batch
- member
- external/management.rs
- Menu
- draftStore.ts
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
- content/src/external/browsing/tests.rs
- MemoryStore
- DictionaryAnalyzer
- plan.rs
- relevance.rs
- xtask/src/config.rs
- Client
- search_cache.rs
- xtask/src/main.rs
- Handler
- content/src/main.rs
- encode
- WindowFrame
- Owner
- editor-tag-search.spec.ts
- Node
- tokens.rs
- documents/src/external.rs
- server_tls
- ssdf/src/external.rs
- projection.rs
- ApiError
- validate.py
- Recorded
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
- Scopes
- tests/external.rs
- tree.rs
- verify_external_api.rs
- external-api.spec.ts
- cimd.rs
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
- revoke
- query
- Output
- decode
- fjall/src/lib.rs
- editor-tables.test.ts
- browsing/storage.rs
- account-integrations.spec.ts
- Catalog
- words
- routes_for
- tui.rs
- ReadError
- useWorkshopTrees
- .analyze
- session
- DocumentHooks
- lindera/src/lib.rs
- reader-actions.spec.ts
- Fixture
- src/App.tsx
- .validate_edit_child
- mcpCalls
- http_config
- schema.rs
- .project
- tableModel.ts
- .list_tools
- represent
- pack
- tests/overview.rs
- process.rs
- model/src/external.rs
- move_page
- Editor
- render_text
- decode_named
- treeMove.ts
- Clients
- libraryProblem
- Pinned
- .table
- HeadingLevel
- .draw

## God Nodes (most connected - your core abstractions)
1. `Batch` - 84 edges
2. `ReadError` - 67 edges
3. `Reader()` - 59 edges
4. `parse_key()` - 54 edges
5. `ExternalAccess` - 50 edges
6. `writer_app()` - 46 edges
7. `Entry` - 45 edges
8. `user()` - 43 edges
9. `AuthorityAccess` - 42 edges
10. `advance()` - 41 edges

## Surprising Connections (you probably didn't know these)
- `Harness` --implements--> `Drop`  [EXTRACTED]
  crates/auth/src/tests.rs → web/src/reader/TabDragSurface.tsx
- `TestDir` --implements--> `Drop`  [EXTRACTED]
  crates/authority/src/mcp/tests.rs → web/src/reader/TabDragSurface.tsx
- `Fixture` --implements--> `Drop`  [EXTRACTED]
  crates/content/src/external/browsing/tests.rs → web/src/reader/TabDragSurface.tsx
- `Fixture` --implements--> `Drop`  [EXTRACTED]
  crates/content/src/external/tests.rs → web/src/reader/TabDragSurface.tsx
- `create()` --calls--> `random_token()`  [INFERRED]
  crates/documents/src/external/browsing.rs → crates/documents/src/external/browsing/storage.rs

## Import Cycles
- 2-file cycle: `crates/search/src/lib.rs -> crates/search/src/profile.rs -> crates/search/src/lib.rs`

## Communities (216 total, 11 thin omitted)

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
Cohesion: 0.20
Nodes (10): Config, Content, execute(), Preview, Error, PathBuf, Result, TempDir (+2 more)

### Community 11 - "bindTooltipEvents"
Cohesion: 0.15
Nodes (28): bindTooltipEvents(), cancelTimers(), close(), dismiss(), focusIn(), focusOut(), inBubble(), keyDown() (+20 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.05
Nodes (57): previousAnchors, reviews, FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries() (+49 more)

### Community 13 - "Account.tsx"
Cohesion: 0.06
Nodes (45): apiMessages, Screen, AuthenticationPurpose, CreationPurpose, KeyChallenge, User, AuthenticateForm(), submit() (+37 more)

### Community 14 - "prosemirror-state"
Cohesion: 0.09
Nodes (30): prosemirror-state, prosemirror-view, AxisClipboardTarget, EditorClipboard, editorClipboardGuard, fallbackHint(), isWrite(), nativeEvent() (+22 more)

### Community 15 - "content/src/external/browsing.rs"
Cohesion: 0.14
Nodes (46): attach(), bodyless_uri(), close(), create(), current(), current_node(), current_operation(), cursor() (+38 more)

### Community 16 - "reorderRows.test.ts"
Cohesion: 0.06
Nodes (56): Navigation(), renderBranch(), toggle(), scopeLabels, dropTreeMove(), hasOrderGroup(), inBranch(), keyboardTreeMove() (+48 more)

### Community 17 - "choose_task"
Cohesion: 0.21
Nodes (16): BufRead, choose_task(), configure(), Dialog, Dialog<R, W>, displays_help_and_can_exit(), end_of_input_during_required_arguments_cancels(), Operation (+8 more)

### Community 18 - "Wizard"
Cohesion: 0.16
Nodes (16): a_failed_save_can_be_retried_without_changing_the_draft(), ConfigForm, DATABASES, Navigation, revisiting_steps_preserves_input_and_saves_only_the_selected_branches(), Event, Input, Into (+8 more)

### Community 19 - "relations"
Cohesion: 0.10
Nodes (38): authorized_row(), Candidates, Description, ensure_index(), Include, INVALID, Item, json_response() (+30 more)

### Community 20 - "documents/src/external/tests.rs"
Cohesion: 0.06
Nodes (68): ACCOUNT_RECORD, assert_unauthorized(), body(), BodyGate, entry(), entry_row(), Fixture, grant_issuance_and_reads_use_current_visibility() (+60 more)

### Community 21 - "Result"
Cohesion: 0.12
Nodes (26): Active, Auth, ensure_flow_live(), issue_session(), IssuedPre, IssuedSession, Limit, new_email_token() (+18 more)

### Community 22 - "button"
Cohesion: 0.11
Nodes (46): account(), button(), chooseAccountAction(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness (+38 more)

### Community 23 - "oauth/tests.rs"
Cohesion: 0.08
Nodes (49): check_migrated_family_revocation(), disconnect(), LIST, manage(), migrated_integration_revocation_wins_over_refresh_and_redeemed_code(), owner_can_reach_every_connection_across_pages(), owner_list_and_disconnect_follow_the_grant_family_through_rotation(), postgres_migrated_oauth_family_revocation() (+41 more)

### Community 24 - "parse_key"
Cohesion: 0.12
Nodes (43): advance(), owner_key(), parse_key(), User, link_postings_share_a_budget_across_frontiers_even_with_a_full_page(), snippets_are_only_loaded_for_the_selected_page(), put(), BodyGate (+35 more)

### Community 25 - "Account"
Cohesion: 0.11
Nodes (35): Account(), addAuthenticator(), captureLink(), enroll(), login(), logout(), navigate(), prepareAuthenticator() (+27 more)

### Community 26 - "searchSettings.ts"
Cohesion: 0.08
Nodes (43): Client, Results, RunSearch, useSearchResults(), load(), VisibleHit, parseSearchExpression(), conjunction() (+35 more)

### Community 27 - "operations.rs"
Cohesion: 0.13
Nodes (30): PendingSessionRead, authenticate_mcp(), document_query(), DocumentRead, focus_section(), handle_id(), invoke_mcp(), McpGrant (+22 more)

### Community 28 - "Reader.tsx"
Cohesion: 0.06
Nodes (85): releaseClosedEditorTabs(), clearReadAddress(), readAddress(), MenuActions, paneFor(), resizeLayout(), Destination, DocumentAction (+77 more)

### Community 29 - "crypto.rs"
Cohesion: 0.27
Nodes (15): AsRef, argon2(), decode(), encode(), hash(), hash_secret(), is_token(), random() (+7 more)

### Community 30 - "SplitLayout"
Cohesion: 0.15
Nodes (17): flexible, ResizeGesture, SplitLayout(), measurePair(), minimum(), moveResize(), paneSize(), resize() (+9 more)

### Community 31 - "ExternalAccess"
Cohesion: 0.09
Nodes (51): check_receipt(), Completed, consume(), create_page(), edit(), EditRequest, fingerprint(), invalid() (+43 more)

### Community 32 - "ssdf/tests/contract.rs"
Cohesion: 0.10
Nodes (44): encode(), Document, Vec, copy_redirects_only_internal_document_keys_and_preserves_anchors(), depth_body(), editor_tags_use_boolean_records_and_optional_named_arrays(), expected_seed_render(), import() (+36 more)

### Community 33 - "content/src/external/tests.rs"
Cohesion: 0.10
Nodes (47): Authority, cache_requires_current_scope_and_version_on_every_read(), CHILD, children_require_one_hop_and_page_results(), concurrent_issuance_sliding_expiry_reclamation_and_restart(), credential(), data(), denied() (+39 more)

### Community 34 - "auth/src/external/tests.rs"
Cohesion: 0.16
Nodes (33): bearer(), BOOK, browser(), browsing_pat_requires_read_and_an_unreserved_name(), create(), external_session_requires_csrf_and_is_revoked_on_logout(), guard_passes(), integration_all_rolls_back_when_one_member_expires_waiting_for_the_writer() (+25 more)

### Community 35 - "router.rs"
Cohesion: 0.06
Nodes (41): AsHeaderName, Auth, build(), cookie_hash(), CredentialsStart, deserialize_present(), EmailConfirmation, Empty (+33 more)

### Community 36 - "msgpack.rs"
Cohesion: 0.29
Nodes (15): array(), ARRAY_FIELDS, check_value(), is_array(), is_map(), marker(), MAX_DEPTH, object() (+7 more)

### Community 37 - "layout.ts"
Cohesion: 0.13
Nodes (29): canDrop(), canSplitPane(), DropTarget, Layout, maxNodeId(), Metrics, minimumSize(), moveLayout() (+21 more)

### Community 38 - "wasm.cjs"
Cohesion: 0.06
Nodes (30): { analyze_overview, decode, encode_write, summary_units, upgrade_table_body }, anchors, assert, bad, badLink, batchMove, clearedBody, { createHash } (+22 more)

### Community 39 - "compilerOptions"
Cohesion: 0.17
Nodes (11): compilerOptions, allowImportingTsExtensions, jsx, lib, module, moduleResolution, noEmit, skipLibCheck (+3 more)

### Community 40 - "editorInput.ts"
Cohesion: 0.12
Nodes (17): prosemirror-schema-list, blankLine(), clearBlankLine(), editorInputPlugin, enter(), EnterEvent, hardBreak(), inlineText() (+9 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.38
Nodes (14): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-lindera, sousarc-mcp, sousarc-model (+6 more)

### Community 42 - "auth-unit.test.ts"
Cohesion: 0.25
Nodes (18): makeCreationProof(), makeProof(), AuthInputError, decodeBase64Url(), encodeBase64Url(), signChallenge(), createPasskey(), creationOptions() (+10 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 44 - "Toolbar"
Cohesion: 0.19
Nodes (27): navigateControls(), revealControl(), Toolbar(), abandon(), activateKeytipCommand(), cancelMergeOnEscape(), changeKeytipMode(), choosePickerOption() (+19 more)

### Community 50 - "Store"
Cohesion: 0.06
Nodes (57): competing_consumers(), Memory, restart(), BTreeMap, Mutex, Option, Record, Result (+49 more)

### Community 51 - "bookSearch.worker.ts"
Cohesion: 0.09
Nodes (33): lindera-wasm, BookSearchClient, BookSearchReply, BookSearchRequest, LinderaAnalyzer, readRevision(), Revision, search() (+25 more)

### Community 52 - "src/overview.rs"
Cohesion: 0.16
Nodes (27): ChildRendering, code_language(), code_requires_html(), analyze_overview(), analyze_overview_with_links(), DisplayText, export_overview(), image_alt() (+19 more)

### Community 53 - "tableCommands.ts"
Cohesion: 0.18
Nodes (31): bandAllowed(), copy(), directions, insertTableBand(), pad(), remove(), resolveTarget(), warn() (+23 more)

### Community 54 - "Result"
Cohesion: 0.10
Nodes (35): AuthenticationResult, Challenge, Auth, CreateProof, creation_purpose(), credential_indexes(), GetProof, mldsa_challenge() (+27 more)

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
Nodes (46): article(), book, confirmPage(), documentTab(), edit(), editorTitle(), editPath(), form() (+38 more)

### Community 59 - "Toolbar.tsx"
Cohesion: 0.06
Nodes (46): headingCommand(), confirmTableMerge, headerPositions, headings, KeytipMode, KeytipOrigin, PickerOption, ToolbarControl (+38 more)

### Community 60 - "authority/src/mcp/tests.rs"
Cohesion: 0.12
Nodes (41): ALICE_HASH, ALICE_TOKEN, BOB_HASH, BOB_TOKEN, body(), BOOK, browser(), COOKIE (+33 more)

### Community 61 - "mutations.rs"
Cohesion: 0.12
Nodes (33): Action, base_revision(), Change, Completed, editable(), EntryRow, msgpack_body(), Operation (+25 more)

### Community 62 - "reader/types.ts"
Cohesion: 0.04
Nodes (102): DocumentEditor(), notify(), save(), DocumentInformation(), EditorProps, histories, EditorTab(), CreateTagCommand (+94 more)

### Community 63 - "wasm.ts"
Cohesion: 0.12
Nodes (31): emptyDescriptions, hasSummaryLineBreak(), meterState(), overviewLimit, overviewProblem(), summaryLimit, summaryLineProblem, summaryProblem() (+23 more)

### Community 64 - "String"
Cohesion: 0.15
Nodes (37): ConflictingPageId, CreatePage, document_links(), DocumentCrumb, DocumentHeader, EditSnapshot, Entry, enum_name() (+29 more)

### Community 65 - "ui.spec.ts"
Cohesion: 0.13
Nodes (19): beginDrag(), book, box(), confirmRegistrationEmail(), culture, documents, drag(), dropOnPane() (+11 more)

### Community 66 - "delegations.rs"
Cohesion: 0.10
Nodes (26): Auth, Binding, DelegationSession, ExpiredKeys, EXPIRY, expiry_key(), IssuedDelegation, Issuer (+18 more)

### Community 67 - "user"
Cohesion: 0.11
Nodes (41): reindex(), User, app(), authentication_is_required_and_private_targets_are_indistinguishable(), BOOK, CommitGate, concurrent_seed_is_idempotent_and_rejects_other_owners_without_partial_writes(), CULTURE (+33 more)

### Community 68 - "Namespace"
Cohesion: 0.05
Nodes (46): Catalog, claim(), decode(), encode(), entry_segment(), EntryRow, Namespace, read_row() (+38 more)

### Community 69 - "adapter.ts"
Cohesion: 0.09
Nodes (30): blockNode(), docToBody(), inlineNodes(), readBlock(), readInline(), readRow(), readSection(), sectionNode() (+22 more)

### Community 70 - "editor/schema.ts"
Cohesion: 0.08
Nodes (36): prosemirror-model, prosemirror-transform, Occurrence, occurrences(), repair(), anchored, cell, domSpans() (+28 more)

### Community 71 - "editor-model.test.ts"
Cohesion: 0.08
Nodes (41): ancestor(), inlineCommand(), InlineMark, insertBlock(), insertCode, insertionPoint(), insertTable, linkCommand() (+33 more)

### Community 72 - "dependencies"
Cohesion: 0.11
Nodes (19): dependencies, @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight (+11 more)

### Community 73 - "PausedWrite"
Cohesion: 0.16
Nodes (21): competing_consumers(), document_batch(), event(), PausedWrite, restart(), Arc, Box, F (+13 more)

### Community 74 - "DocumentState"
Cohesion: 0.13
Nodes (40): DocumentState, NonZeroU32, book_revision(), book_view(), BrowseQuery, BrowseSelection, Capabilities, compat() (+32 more)

### Community 75 - "startHarness"
Cohesion: 0.12
Nodes (26): authorityBin, availablePort(), Backend, contentBin, editorTagBinary(), HarnessOptions, repo, startHarness() (+18 more)

### Community 76 - "tests_move_entries.rs"
Cohesion: 0.15
Nodes (33): assert_empty_conflict(), assert_order(), body_limit_is_configured_independently_of_the_single_move_limit(), cas_retry_rejects_new_branch_conflicts_and_a_competing_source_reorder(), cas_retry_uses_new_ancestor_order_and_preserves_new_child_and_draft(), create_page(), cross_book_branches_persist_with_hidden_descendants_versions_urls_and_tag_assignments(), hidden_and_incoming_branch_id_collisions_are_sorted_and_leave_no_writes() (+25 more)

### Community 77 - "auth/src/tests.rs"
Cohesion: 0.13
Nodes (38): assertion_proof(), Client, code_only_registration_and_recovery_keep_their_policy_across_delivery_changes(), concurrent_registration_reserves_the_key_and_keeps_the_user_id_unique(), config(), csrf_media_limits_and_expiry_are_applied_before_verification(), delivery_defaults_off_and_only_enabled_delivery_requires_smtp(), disabling_delivery_preserves_legacy_email_registration_and_recovery() (+30 more)

### Community 78 - "Mailer"
Cohesion: 0.12
Nodes (18): AsyncSmtpTransport, ApiVerifierConfig, AuthConfigInput, email_hint(), Mailer, normalize_email(), Default, Error (+10 more)

### Community 79 - "AuthorityAccess"
Cohesion: 0.13
Nodes (42): AuthorityAccess, BrowseSessionLimits, close(), ConfiguredLimits, create(), credential(), empty_view(), guarded() (+34 more)

### Community 80 - "web/package.json"
Cohesion: 0.05
Nodes (45): @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight, prosemirror-commands (+37 more)

### Community 81 - "Result"
Cohesion: 0.15
Nodes (18): Body, deserialize_document_links(), deserialize_metadata(), deserialize_object(), deserialize_present(), Document, KeyWalk<'a>, Block (+10 more)

### Community 82 - ".apply"
Cohesion: 0.17
Nodes (22): command(), Completed, CONFLICT, INVALID, Library, NewDocument, request_id(), revision() (+14 more)

### Community 83 - "Group"
Cohesion: 0.08
Nodes (41): Group, OrderRecord, Position, Projection, BTreeMap, Entry, EntryRow, HashMap (+33 more)

### Community 84 - "writer_app"
Cohesion: 0.15
Nodes (30): assert_writer_contract(), CatalogScanGate, change(), header(), legacy_original_and_working_summaries_stay_plain_and_editable(), legacy_overviews_are_indexed_and_only_one_representative_is_returned(), legacy_table_receipt_replays_and_only_a_body_write_stores_v4(), page_create_replay_reloads_catalog_after_concurrent_commit() (+22 more)

### Community 85 - "wasm.rs"
Cohesion: 0.13
Nodes (24): analyze_overview(), BookSearchSnapshot, decode(), decode_value(), encode_request(), encode_write(), JsAnalyzer, parse_object() (+16 more)

### Community 86 - "document/table.rs"
Cohesion: 0.17
Nodes (18): Block, HeaderPosition, MAX_PADDING_CELLS, padding_key(), release(), BTreeMap, D, Deserialize (+10 more)

### Community 87 - "backends.rs"
Cohesion: 0.52
Nodes (6): fjall_consumers(), fjall_process_restart(), fjall_restart(), fjall_stalled_renewal(), postgres(), Result

### Community 88 - "SearchRequest"
Cohesion: 0.09
Nodes (29): Condition, Evidence, Fragment, NodeHit, Proximity, RelationWeights, Box, BTreeMap (+21 more)

### Community 89 - "session.ts"
Cohesion: 0.04
Nodes (69): DescriptionInput, DraftStore, createEditorApi(), request(), Decode, EditorApi, EditorInputError, EditorWrite (+61 more)

### Community 90 - "Transfer"
Cohesion: 0.11
Nodes (25): Ids, Library<'_>, ApiError, BTreeMap, Entry, EntryRow, Fn, HashSet (+17 more)

### Community 91 - "Term"
Cohesion: 0.13
Nodes (21): Scorer, Candidate, distance(), Field, Lexicon, BTreeMap, Field, Item (+13 more)

### Community 92 - "document.rs"
Cohesion: 0.15
Nodes (30): Block, Cell, Heading, Inline, internal_address(), internal_link(), KeyWalk, ListItem (+22 more)

### Community 93 - "verify_transfers"
Cohesion: 0.17
Nodes (33): SharedStore, User, seed_sprites(), seed_sprites_with_fresh_keys(), book_copy_and_cut_on_fjall(), book_copy_and_cut_on_postgres(), COMMAND, confirmed_delete_racing_a_legacy_create_cannot_hide_the_new_subtree() (+25 more)

### Community 94 - "content/src/external/navigation.rs"
Cohesion: 0.06
Nodes (65): csv_include(), DEFAULT_LIMIT, Description, DocumentFields, HandleDetails, HandleSummary, Include, include_query() (+57 more)

### Community 95 - "NotificationWidget.tsx"
Cohesion: 0.17
Nodes (8): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PageHeader(), PopoverMode, useHoverClickPopover()

### Community 96 - "ContextMenu.tsx"
Cohesion: 0.15
Nodes (26): clamp(), ContextMenu(), cancelHover(), dismiss(), hover(), keyDown(), panelView(), position() (+18 more)

### Community 97 - "Batch"
Cohesion: 0.09
Nodes (38): is_token_id(), change_key(), Integration, Kind, detail(), list(), migrate(), Page (+30 more)

### Community 98 - "member"
Cohesion: 0.22
Nodes (19): add_workshop(), concurrent_create_and_other_group_reorder_retry_but_same_group_conflicts(), deeply_nested_pages_project_once_in_preorder(), groups_order_tree_search_and_tag_documents_after_reopen(), ids(), member(), move_entry(), reorder_requires_one_bounded_named_message() (+11 more)

### Community 99 - "external/management.rs"
Cohesion: 0.15
Nodes (25): audit(), CreateToken, issue(), list(), list_revision_key(), ListTokens, not_found(), PAGE_SIZE (+17 more)

### Community 100 - "Menu"
Cohesion: 0.15
Nodes (22): Component, config_first_screen_returns_to_management_and_ctrl_c_exits_everything(), editing_build_target_after_review_omits_irrelevant_options(), install_requires_a_new_destination_and_explicit_confirmation(), Job, Menu, Menu<'a>, navigate() (+14 more)

### Community 101 - "draftStore.ts"
Cohesion: 0.25
Nodes (15): database(), deleteOwner(), DraftCandidate, DraftRecord, expired(), forgetOwnerDrafts(), invalidateLocal(), localGenerations (+7 more)

### Community 102 - "Path"
Cohesion: 0.17
Nodes (31): Path, build(), check_dist(), copy_tree(), deploy(), publication_keeps_existing_release_and_removes_failed_stage(), publish_new(), replace_dist() (+23 more)

### Community 104 - "collect_members"
Cohesion: 0.20
Nodes (16): Budget, ASSIGNMENT_BATCH, collect_members(), BTreeMap, Catalog, Entry, FnMut, HashSet (+8 more)

### Community 105 - "SearchDocument"
Cohesion: 0.10
Nodes (34): Clone, boost(), Corpus, Corpus<'a>, excerpt(), Expr, MAX_DOCUMENTS, MAX_FRAGMENT_BYTES (+26 more)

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
Cohesion: 0.07
Nodes (51): Auth, cookies(), Grant, grant_key(), Lookup, lookup_key(), migrate_owner(), owned_grant() (+43 more)

### Community 111 - "proximity.rs"
Cohesion: 0.14
Nodes (18): Edge, equal_products_choose_fewer_edges_and_propagate_that_distance(), factor(), paths_remain_reachable_when_the_output_strength_underflows(), PRIMES, rank_context(), Fn, HashMap (+10 more)

### Community 112 - "content/src/search_dictionary.rs"
Cohesion: 0.11
Nodes (24): AUTHORITY, COOKIES, dictionary(), DictionaryMirror, get(), LOCAL, mirror_misses_forward_the_original_get(), mirror_requires_authority_head_for_each_hit() (+16 more)

### Community 113 - "loadWorkshop.ts"
Cohesion: 0.45
Nodes (11): fetchJson(), readArray(), readString(), readText(), loadWorkshop(), register(), visitPage(), parseBook() (+3 more)

### Community 114 - "TabDragSurface"
Cohesion: 0.19
Nodes (14): Edge, Drag, Drop, dropAt(), edgeAt(), TabDragSurface(), cancel(), clear() (+6 more)

### Community 117 - "AuthConfig"
Cohesion: 0.12
Nodes (23): AuthConfig, TryFrom, VerifierProtocol, Auth, Inner, lookup_user(), Arc, FnOnce (+15 more)

### Community 118 - "content/src/external/browsing/tests.rs"
Cohesion: 0.12
Nodes (19): aliases_read_the_focused_document_and_reject_malformed_selectors_before_renewing(), Authority, CODE, Fixture, KEY, management_and_cursor_bind_to_the_grant_and_translate_document_handles(), mcp_renews_the_session_after_its_selected_format_fits(), OWNER (+11 more)

### Community 119 - "MemoryStore"
Cohesion: 0.33
Nodes (7): MemoryStore, BTreeMap, Mutex, Option, Record, Result, Vec

### Community 120 - "DictionaryAnalyzer"
Cohesion: 0.15
Nodes (15): asset(), router(), Arc, Method, Option, Response, Result, State (+7 more)

### Community 121 - "plan.rs"
Cohesion: 0.18
Nodes (16): DEFAULT_LIMIT, Expr, FIELDS, MAX_QUERY_BYTES, MAX_TERMS, Method, methods(), Query (+8 more)

### Community 122 - "relevance.rs"
Cohesion: 0.21
Nodes (18): ASSETS, compare_mode(), compare_rank_and_latency(), ITERATIONS, legacy_top5(), LegacyRow, LIMIT, measure() (+10 more)

### Community 123 - "xtask/src/config.rs"
Cohesion: 0.18
Nodes (18): Certificates, Database, DEFAULT_DB_ENV, DEFAULT_DIR, generate(), generates_separate_configs_with_matching_limits(), leaves_existing_config_and_does_not_generate_a_partial_pair(), LOCAL_EXAMPLE (+10 more)

### Community 124 - "Client"
Cohesion: 0.25
Nodes (7): Client, loopback_parts(), present(), D, Error, Option, T

### Community 125 - "search_cache.rs"
Cohesion: 0.11
Nodes (27): Authority, CACHE_BYTES, each_cache_hit_requires_current_authority_version(), generation(), Key, MAX_SNAPSHOT, read(), RETENTION (+19 more)

### Community 126 - "xtask/src/main.rs"
Cohesion: 0.23
Nodes (15): Cli, execute(), lock(), main(), PreviewAction, RollbackFailed, Display, File (+7 more)

### Community 127 - "Handler"
Cohesion: 0.13
Nodes (23): deliver(), drain(), EFFECT_WINDOW, lane(), LEASE_SECONDS, now_ms(), Pending, POLL (+15 more)

### Community 128 - "content/src/main.rs"
Cohesion: 0.09
Nodes (32): Config, api_error(), ApiError, Args, Config, DocumentLimits, FileConfig, is_editor_path() (+24 more)

### Community 129 - "encode"
Cohesion: 0.14
Nodes (22): Call, encode(), Failure, input(), Param<T>, Principal, Bytes, Error (+14 more)

### Community 130 - "WindowFrame"
Cohesion: 0.22
Nodes (12): place(), raise(), removeFloating(), WindowFrame(), activate(), cancel(), dragWindow(), escape() (+4 more)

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
Cohesion: 0.09
Nodes (52): matches_hash(), EXPIRY_INDEX, expiry_key(), Grant, grant_key(), GRANT_PREFIX, GrantInfo, index_grant() (+44 more)

### Community 135 - "documents/src/external.rs"
Cohesion: 0.11
Nodes (45): Address, canonical_key(), encode_snapshot(), external_read_router(), external_read_router_with_hop_limit(), external_read_router_with_limits(), Generations, grant_target_visible() (+37 more)

### Community 136 - "server_tls"
Cohesion: 0.19
Nodes (17): CertificateDer, ClientConfig, certs(), client_tls(), key(), relative(), roots(), Option (+9 more)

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

### Community 141 - "Recorded"
Cohesion: 0.43
Nodes (5): labeled_precision_at_one(), Recorded, BTreeMap, Result, Vec

### Community 142 - "documents/src/external/browsing/tests.rs"
Cohesion: 0.12
Nodes (31): expiry_key(), a_session_survives_restart_and_close_removes_both_rows(), authority(), BOOK, call(), CHILD, expiry_and_concurrency(), fjall() (+23 more)

### Community 143 - "Rejection"
Cohesion: 0.18
Nodes (21): bounded_response(), Envelope, present(), Rejection, rpc_error(), Bytes, D, Error (+13 more)

### Community 145 - "records"
Cohesion: 0.05
Nodes (77): https_read_path(), body_lead(), encoded_head(), ensure_current(), excerpt(), INDEXED_BYTES, IndexRow, append_records() (+69 more)

### Community 148 - "content/src/external.rs"
Cohesion: 0.13
Nodes (44): audit_result(), Param, browser_search(), BrowserQuery, create_handle(), export(), export_mime(), ExportQuery (+36 more)

### Community 149 - "visit"
Cohesion: 0.13
Nodes (19): entry(), Item, Renderer<'a>, FnMut, Option, Value, title(), visit() (+11 more)

### Community 150 - "auth/api.ts"
Cohesion: 0.06
Nodes (57): Actions, ApiToken, ApiTokenInput, apiTokenName, apiTokenNamePattern, ApiTokenPage, ApiTokenTarget, AuthError (+49 more)

### Community 151 - "HandleStore"
Cohesion: 0.18
Nodes (16): Binding, forward(), fresh(), Handle, HandleStore, LIFETIME, now(), reverse() (+8 more)

### Community 152 - "authority/src/main.rs"
Cohesion: 0.13
Nodes (19): Args, Authority, authorize(), Command, Config, database_env(), main(), Auth (+11 more)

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
Nodes (67): Api, bearer(), check_export(), check_inserted_node(), check_status(), CreatedPage, find_node(), HandleResponse (+59 more)

### Community 158 - "external-api.spec.ts"
Cohesion: 0.07
Nodes (35): TableCell, bookTarget, cellSearch, create(), Created, createEmptyBook(), createLibraryEntry(), createPage() (+27 more)

### Community 159 - "cimd.rs"
Cohesion: 0.16
Nodes (15): cache_age(), CALLBACK, DEADLINE, freshness_uses_http_precedence_and_the_greater_of_date_age_and_reported_age(), ID, MAX_AGE, MAX_BYTES, MAX_CACHE (+7 more)

### Community 160 - "oauth.rs"
Cohesion: 0.10
Nodes (28): audit(), Auth, build(), commit(), Error, form_media(), MCP, metadata() (+20 more)

### Community 161 - "externalApi.ts"
Cohesion: 0.05
Nodes (76): asString(), currentSectionFields, Definition, DocumentContext, exportFields, externalApiDefinition(), ExternalApiOperation, externalApiOperations (+68 more)

### Community 162 - "decide"
Cohesion: 0.13
Nodes (23): Authorization, authorize(), CONSENT_TTL, Consents, decide(), Decision, escape(), page() (+15 more)

### Community 163 - "authority/src/external.rs"
Cohesion: 0.22
Nodes (17): access(), authorize(), challenge(), Channel, principal(), router(), Auth, Extension (+9 more)

### Community 164 - "Service"
Cohesion: 0.11
Nodes (17): Result, validate(), MAX_REQUEST_BYTES, MAX_SEARCH_RESPONSE_BYTES, Grant, HeaderMap, Map, Option (+9 more)

### Community 165 - "Upstream"
Cohesion: 0.15
Nodes (11): rpc(), Grant, HeaderMap, Map, Option, Response, Result, State (+3 more)

### Community 166 - "document/external.rs"
Cohesion: 0.17
Nodes (23): heading_page(), HeadingPage, Node<'a>, nodes(), Block, Cell, Document, FnMut (+15 more)

### Community 167 - "document_key"
Cohesion: 0.23
Nodes (14): Authority, CacheKey, Call, document_key(), Entry, Arc, Mutex, Option (+6 more)

### Community 168 - "RpcError"
Cohesion: 0.28
Nodes (11): array(), Listing, render(), Result, Value, Vec, invalid_response(), RpcError (+3 more)

### Community 169 - "dispatch"
Cohesion: 0.54
Nodes (7): dispatch(), get_and_json_query(), json_query(), S, G, H, MethodRouter

### Community 170 - "browsing.spec.ts"
Cohesion: 0.10
Nodes (15): browsingClient(), json(), Reply, test, ToolResult, childcare, culture, Index (+7 more)

### Community 171 - "revoke"
Cohesion: 0.22
Nodes (16): ensure_owner_index(), GrantPage, INDEX_READY, list(), PAGE_SIZE, revoke(), router(), Auth (+8 more)

### Community 172 - "query"
Cohesion: 0.23
Nodes (14): external_search(), handle(), PublicHit, query(), Results, Bytes, Call, HashMap (+6 more)

### Community 173 - "Output"
Cohesion: 0.18
Nodes (14): Budget, domain_error(), Format, Output, oversized(), prose(), Map, Option (+6 more)

### Community 174 - "decode"
Cohesion: 0.30
Nodes (13): decode(), response(), Response, T, create(), edit(), mutate(), reserve() (+5 more)

### Community 175 - "fjall/src/lib.rs"
Cohesion: 0.18
Nodes (20): encode_key(), FjallStore, FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open(), prepare_directory(), RECORD_PREFIX (+12 more)

### Community 176 - "editor-tables.test.ts"
Cohesion: 0.09
Nodes (36): prosemirror-history, bodyToDoc(), identityPlugin, createEditorState(), target(), nextCell(), clearTableFeedback(), Entry (+28 more)

### Community 177 - "browsing/storage.rs"
Cohesion: 0.10
Nodes (37): Context, destination(), last_visible(), move_cursor(), position(), relative(), Catalog, Option (+29 more)

### Community 178 - "account-integrations.spec.ts"
Cohesion: 0.20
Nodes (7): IntegrationPage, IssuedApiToken, VerifierProtocol, bookTarget, configured, issue(), sessionHeaders()

### Community 179 - "Catalog"
Cohesion: 0.15
Nodes (13): Catalog, encoded_tool_response_fits_the_response_budget(), independent_posts_use_the_authenticated_grant_and_preserve_ids(), ORIGIN, request(), rpc(), HeaderMap, Map (+5 more)

### Community 180 - "words"
Cohesion: 0.21
Nodes (12): Mapped, normalize(), Item, Iterator, Option, Range, Result, Self (+4 more)

### Community 181 - "routes_for"
Cohesion: 0.60
Nodes (5): Channel, routes(), routes_for(), Router, Upstream

### Community 182 - "tui.rs"
Cohesion: 0.14
Nodes (21): bracketed_paste(), control(), draw_controls(), draw_input(), draw_page(), edit(), Failure, paste() (+13 more)

### Community 183 - "ReadError"
Cohesion: 0.09
Nodes (27): ApiError, BUSY, EMPTY, INVALID, STALE, Cursor, direct_query_round_trips_a_v1_cursor(), Include (+19 more)

### Community 185 - ".analyze"
Cohesion: 0.50
Nodes (3): BadAnalyzer, Result, Vec

### Community 186 - "session"
Cohesion: 0.67
Nodes (4): fixture(), session(), memory(), handle()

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

### Community 192 - ".validate_edit_child"
Cohesion: 0.33
Nodes (4): Document, Option, Result, Value

### Community 195 - "http_config"
Cohesion: 0.13
Nodes (14): http_config(), Operation, PROTOCOLS, respond(), Cow, Map, Option, Parts (+6 more)

### Community 197 - "schema.rs"
Cohesion: 0.40
Nodes (12): code(), document_tool(), handle(), resolve(), NonZeroU32, Value, search(), session_tools() (+4 more)

### Community 199 - ".project"
Cohesion: 0.17
Nodes (16): Budget, HopItem, Page, Reach, Catalog, Include, Item, Option (+8 more)

### Community 200 - "tableModel.ts"
Cohesion: 0.19
Nodes (14): checked, checkTableStructure(), index, indexTable(), rowLayout(), tableParts(), headerAt(), inBounds() (+6 more)

### Community 202 - ".list_tools"
Cohesion: 0.24
Nodes (9): CallToolRequestParams, CallToolResponse, Result, T, ErrorData, ListToolsResult, PaginatedRequestParams, RequestContext (+1 more)

### Community 203 - "represent"
Cohesion: 0.27
Nodes (9): IndexQuery, levels(), PAGE, represent(), Option, RangeInclusive, Response, Result (+1 more)

### Community 205 - "pack"
Cohesion: 0.47
Nodes (9): from_mock(), pack(), pack_with_limit(), Document, Result, Vec, unpack(), all_seven_documents_match_their_mock_and_keep_every_key() (+1 more)

### Community 206 - "tests/overview.rs"
Cohesion: 0.12
Nodes (14): patch_destinations(), remap_overview_links(), BTreeMap, Option, Uuid, legacy_overview(), copy_edits_only_resolved_link_destinations_and_retains_markup(), href_visitor_includes_rendered_reader_urls_and_autolinks() (+6 more)

### Community 208 - "process.rs"
Cohesion: 0.43
Nodes (6): CRASH_AFTER_EFFECT, delivery_worker(), restart(), Result, run_worker(), WORKER

### Community 209 - "model/src/external.rs"
Cohesion: 0.19
Nodes (11): created_page_receipt_limit(), DocumentLink, DocumentSnapshot, DocumentVersion, mutation_receipt_limit(), Relation, D, DocumentHeader (+3 more)

### Community 212 - "move_page"
Cohesion: 0.16
Nodes (16): conflicting_ids(), move_page(), ApiResult, Catalog, Fn, HashSet, IntoIterator, Item (+8 more)

### Community 213 - "Editor"
Cohesion: 0.25
Nodes (11): create(), Editor, editor_router(), ApiResult, Query, Router, SharedStore, State (+3 more)

### Community 218 - "render_text"
Cohesion: 0.26
Nodes (8): render_text(), row_text(), Option, Result, Row, Value, Text, single_line_text()

### Community 219 - "decode_named"
Cohesion: 0.21
Nodes (11): decode_named(), Result, T, body(), COPY, fresh_and_migrated_documents_accept_explicit_links_without_rekeying(), READER_URL, rejects_invalid_metadata_and_reference_shapes() (+3 more)

### Community 221 - "treeMove.ts"
Cohesion: 0.27
Nodes (9): moveTreeEntry(), PageIdConflict, onReorder(), applyTreeMove(), MoveNotice, notify(), WindowEventMap, MovePageConflict (+1 more)

### Community 222 - "Clients"
Cohesion: 0.15
Nodes (20): absolute_url(), Clients, decode_response(), fetch(), identifier(), metadata_identity_methods_freshness_and_body_limit(), public(), redirect_url() (+12 more)

### Community 223 - "libraryProblem"
Cohesion: 0.13
Nodes (21): creationDescriptions(), EditorTagCreation(), create(), write(), documentUrl(), Address(), DocumentViewHeader(), kindLabel() (+13 more)

### Community 224 - "Pinned"
Cohesion: 0.25
Nodes (7): Pinned, pinned_dns_never_falls_back_to_a_second_lookup(), SocketAddr, Vec, Name, Resolve, Resolving

### Community 225 - ".table"
Cohesion: 0.25
Nodes (7): markdown_code_html(), Renderer<'a>, HeaderPosition, Option, Result, Row, single_line_html()

### Community 230 - "HeadingLevel"
Cohesion: 0.40
Nodes (4): HeadingLevel, From, TryFrom, u8

## Knowledge Gaps
- **713 isolated node(s):** `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS`, `PREFIX`, `EXPIRY` (+708 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1598 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **11 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `add_entry`, `Preview`, `content/src/external/browsing.rs`, `choose_task`, `Wizard`, `relations`, `documents/src/external/tests.rs`, `Result`, `oauth/tests.rs`, `parse_key`, `operations.rs`, `crypto.rs`, `ExternalAccess`, `ssdf/tests/contract.rs`, `content/src/external/tests.rs`, `auth/src/external/tests.rs`, `router.rs`, `Store`, `src/overview.rs`, `Result`, `.new`, `Mcp`, `authority/src/mcp/tests.rs`, `mutations.rs`, `delegations.rs`, `user`, `Namespace`, `DocumentState`, `tests_move_entries.rs`, `auth/src/tests.rs`, `Mailer`, `AuthorityAccess`, `Result`, `.apply`, `Group`, `writer_app`, `wasm.rs`, `SearchRequest`, `Transfer`, `Term`, `document.rs`, `content/src/external/navigation.rs`, `Batch`, `member`, `external/management.rs`, `Menu`, `SearchDocument`, `tests/search.rs`, `records.rs`, `proximity.rs`, `content/src/search_dictionary.rs`, `AuthConfig`, `content/src/external/browsing/tests.rs`, `MemoryStore`, `DictionaryAnalyzer`, `plan.rs`, `relevance.rs`, `xtask/src/config.rs`, `Client`, `search_cache.rs`, `Handler`, `content/src/main.rs`, `encode`, `Owner`, `Node`, `tokens.rs`, `documents/src/external.rs`, `ssdf/src/external.rs`, `projection.rs`, `Recorded`, `documents/src/external/browsing/tests.rs`, `Rejection`, `records`, `content/src/external.rs`, `visit`, `HandleStore`, `authority/src/main.rs`, `.new`, `tests/external.rs`, `tree.rs`, `verify_external_api.rs`, `decide`, `Service`, `Upstream`, `document_key`, `RpcError`, `revoke`, `query`, `Output`, `decode`, `browsing/storage.rs`, `Catalog`, `words`, `tui.rs`, `ReadError`, `.analyze`, `DocumentHooks`, `lindera/src/lib.rs`, `http_config`, `.project`, `represent`, `tests/overview.rs`, `model/src/external.rs`, `move_page`, `Editor`, `render_text`, `Clients`, `.table`, `HeadingLevel`?**
  _High betweenness centrality (0.681) - this node is a cross-community bridge._
- **Why does `Table` connect `editor-model.test.ts` to `editor-tables.test.ts`, `xtask/src/config.rs`?**
  _High betweenness centrality (0.346) - this node is a cross-community bridge._
- **Why does `Drop` connect `TabDragSurface` to `content/src/external/tests.rs`, `auth/src/tests.rs`, `tui.rs`, `content/src/external/browsing/tests.rs`, `authority/src/mcp/tests.rs`?**
  _High betweenness centrality (0.079) - this node is a cross-community bridge._
- **What connects `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS` to the rest of the system?**
  _713 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `doc-nav.test.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.1396011396011396 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._