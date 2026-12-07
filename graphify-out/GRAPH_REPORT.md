# Graph Report - settings-tree-integration  (2026-12-07)

## Corpus Check
- 394 files · ~272,612 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 35 file(s) not represented in the graph (top: .css 27, (none) 4, .toml 3)

## Summary
- 5679 nodes · 15199 edges · 205 communities (187 shown, 10 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 951 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `38dda2ba`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- doc-nav.test.ts
- compilerOptions
- sousarc-v3-mock/package.json
- compilerOptions
- documents/DocumentContent.tsx
- document.ts
- add_entry
- .oxlintrc.json
- app/App.tsx
- sousarc-v3-mock/tsconfig.json
- Preview
- TooltipLayer.tsx
- ReviewPage.tsx
- UserOptions.tsx
- advance
- records
- reorderRows.test.ts
- choose_task
- Wizard
- Item
- documents/src/external/tests.rs
- Result
- button
- oauth/tests.rs
- parse_key
- Account.tsx
- searchSettings.ts
- editor-tables.test.ts
- Reader.tsx
- crypto.rs
- SplitLayout
- ExternalAccess
- ssdf/tests/contract.rs
- content/src/external/tests.rs
- auth/src/external/tests.rs
- router.rs
- msgpack.rs
- loadWorkshop.ts
- wasm.cjs
- compilerOptions
- commands.ts
- sousarc-authority
- auth-unit.test.ts
- test-smtp.py
- private-library.spec.ts
- dev-certs.sh
- sousarc-v3-mock/playwright.config.ts
- wasm.sh script
- Store
- bookSearch.worker.ts
- src/overview.rs
- tableCommands.ts
- Account
- tree
- .new
- Mcp
- editor-library.ts
- Toolbar.tsx
- mcp/tests.rs
- mutations.rs
- Entry
- wasm.ts
- String
- ui.spec.ts
- delegations.rs
- user
- Catalog
- reader/types.ts
- editor/schema.ts
- editor-model.test.ts
- dependencies
- delivery.rs
- src/search.rs
- startHarness
- tests_move_entries.rs
- auth/src/tests.rs
- AuthConfig
- GrantTarget
- codeBlockView
- Result
- helpers.ts
- Group
- writer_app
- wasm.rs
- document/table.rs
- backends.rs
- search/src/lib.rs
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
- move_page
- SearchDocument
- tables.rs
- tests/search.rs
- seed.rs
- auth/src/external.rs
- proximity.rs
- content/src/search_dictionary.rs
- records.rs
- TabDragSurface
- xtask.sh script
- auth/src/lib.rs
- treeMove.ts
- Harness
- asset
- plan.rs
- relevance.rs
- xtask/src/config.rs
- BodyGate
- search_cache.rs
- xtask/src/main.rs
- bindTooltipEvents
- content/src/main.rs
- Call
- WindowFrame
- Owner
- editor-tag-search.spec.ts
- Node
- tokens.rs
- ReadError
- server_tls
- ReadingPane.tsx
- DocumentState
- ApiError
- validate.py
- Recorded
- DictionaryAnalyzer
- tests/overview.rs
- .incoming_sources
- main
- content/src/external.rs
- .search
- auth/api.ts
- HandleStore
- authority/src/main.rs
- .new
- toolbarConfig.ts
- tests/external.rs
- tree.rs
- verify_external_api.rs
- external-api.spec.ts
- cimd.rs
- oauth.rs
- externalApi.ts
- decide
- authority/src/external.rs
- mcp/src/lib.rs
- rpc
- document/external.rs
- document_key
- request_for
- dispatch
- Hops
- revoke
- external_search
- content/src/mcp.rs
- mutate
- fjall/src/lib.rs
- TableRangeSelection
- .deserialize
- account-integrations.spec.ts
- SearchProfile
- words
- routes_for
- export_overview
- .table
- render
- editor-api.test.ts
- .metadata
- account_key
- lindera/src/lib.rs
- reader-actions.spec.ts
- Fixture
- Reservation
- .validate_edit_child
- distances
- ReceiptWriter<W>
- backfill_and_reader_resolution_follow_the_current_catalog
- HeadingLevel
- .new
- collect_members
- external_response
- ReceiptWriter
- model/src/external.rs
- ReaderPaths
- remap_overview_links

## God Nodes (most connected - your core abstractions)
1. `Batch` - 81 edges
2. `Catalog` - 69 edges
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
- `TestDir` --implements--> `Drop`  [EXTRACTED]
  crates/authority/src/mcp/tests.rs → web/src/reader/TabDragSurface.tsx
- `Fixture` --implements--> `Drop`  [EXTRACTED]
  crates/content/src/external/tests.rs → web/src/reader/TabDragSurface.tsx
- `Fixture` --references--> `SearchRequest`  [EXTRACTED]
  web/tests/book-search-native.rs → crates/search/src/lib.rs
- `Fixture` --references--> `SearchDocument`  [EXTRACTED]
  web/tests/book-search-native.rs → crates/search/src/lib.rs

## Import Cycles
- 2-file cycle: `crates/search/src/lib.rs -> crates/search/src/profile.rs -> crates/search/src/lib.rs`

## Communities (205 total, 10 thin omitted)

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

### Community 4 - "documents/DocumentContent.tsx"
Cohesion: 0.15
Nodes (17): DocumentRow, DocumentContent(), renderBlock(), renderInline(), renderRow(), DocumentViewer(), DocumentTarget, useDocumentSource() (+9 more)

### Community 5 - "document.ts"
Cohesion: 0.21
Nodes (22): children(), loadDocument(), NodeParser, parseBlock(), parseCell(), parseDocument(), parseInline(), parseItem() (+14 more)

### Community 6 - "add_entry"
Cohesion: 0.10
Nodes (47): add_entry(), add_workshop(), a_concurrent_reorder_of_either_group_rejects_the_move_atomically(), a_move_rechecks_descendant_ids_added_by_a_concurrent_create(), a_save_started_before_move_retries_with_effective_parent_and_preserves_a_concurrent_child(), Books, deep_cycle_and_simultaneous_opposite_moves_cannot_detach_a_subtree(), empty_conflict() (+39 more)

### Community 7 - ".oxlintrc.json"
Cohesion: 0.33
Nodes (5): plugins, rules, react/only-export-components, react/rules-of-hooks, $schema

### Community 8 - "app/App.tsx"
Cohesion: 0.13
Nodes (12): App(), DocNav(), DocNavProps, workshopAssetUrls, WorkshopDocuments, useWorkshopSource(), PageFooter(), PageFooterProps (+4 more)

### Community 10 - "Preview"
Cohesion: 0.20
Nodes (10): Config, Content, execute(), Preview, Error, PathBuf, Result, TempDir (+2 more)

### Community 11 - "TooltipLayer.tsx"
Cohesion: 0.25
Nodes (14): open(), readTooltipTarget(), TooltipTarget, TooltipLayer(), scheduleUpdate(), update(), clamp(), opposite (+6 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.08
Nodes (44): previousAnchors, reviews, FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries() (+36 more)

### Community 13 - "UserOptions.tsx"
Cohesion: 0.09
Nodes (27): Method, User, Authenticator, AuthenticatorFormProps, Capabilities, idPattern, KeyDownload(), keyVerificationMessages (+19 more)

### Community 14 - "advance"
Cohesion: 0.14
Nodes (32): advance(), owner_key(), User, entry(), entry_row(), get(), hierarchy_and_siblings_follow_tree_order_and_return_lightweight_rows(), hierarchy_pages_both_directions_without_turning_at_ancestors() (+24 more)

### Community 15 - "records"
Cohesion: 0.18
Nodes (28): body_lead(), encoded_head(), ensure_current(), excerpt(), INDEXED_BYTES, IndexRow, prefix(), read_excerpt() (+20 more)

### Community 16 - "reorderRows.test.ts"
Cohesion: 0.06
Nodes (55): Navigation(), renderBranch(), toggle(), scopeLabels, dropTreeMove(), hasOrderGroup(), inBranch(), keyboardTreeMove() (+47 more)

### Community 17 - "choose_task"
Cohesion: 0.20
Nodes (17): BufRead, Config, choose_task(), configure(), Dialog, Dialog<R, W>, displays_help_and_can_exit(), end_of_input_during_required_arguments_cancels() (+9 more)

### Community 18 - "Wizard"
Cohesion: 0.07
Nodes (41): bracketed_paste(), control(), draw_choices(), draw_controls(), draw_input(), draw_page(), edit(), Failure (+33 more)

### Community 19 - "Item"
Cohesion: 0.11
Nodes (36): AuthorityAccess, authorized_row(), Candidates, Description, ensure_index(), Include, Item, json_response() (+28 more)

### Community 20 - "documents/src/external/tests.rs"
Cohesion: 0.17
Nodes (26): ACCOUNT_RECORD, assert_unauthorized(), body(), grant_issuance_and_reads_use_current_visibility(), GRANT_RECORD, id(), MAX_BYTES, ORIGIN (+18 more)

### Community 21 - "Result"
Cohesion: 0.13
Nodes (25): Active, Auth, ensure_flow_live(), IssuedPre, IssuedSession, Limit, new_email_token(), Binding (+17 more)

### Community 22 - "button"
Cohesion: 0.12
Nodes (43): account(), button(), chooseAccountAction(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness (+35 more)

### Community 23 - "oauth/tests.rs"
Cohesion: 0.08
Nodes (50): check_migrated_family_revocation(), disconnect(), existing_unindexed_grants_get_their_effective_expiry_and_are_pruned(), LIST, manage(), migrated_integration_revocation_wins_over_refresh_and_redeemed_code(), owner_can_reach_every_connection_across_pages(), owner_list_and_disconnect_follow_the_grant_family_through_rotation() (+42 more)

### Community 24 - "parse_key"
Cohesion: 0.11
Nodes (43): parse_key(), put(), BodyGate, book_revision(), dictionary_capabilities_and_revisions_use_the_loaded_identity(), external_post_search(), external_search_app(), external_search_intersects_scope_and_requires_read_permission() (+35 more)

### Community 25 - "Account.tsx"
Cohesion: 0.09
Nodes (39): App(), Account(), addAuthenticator(), captureLink(), enroll(), login(), logout(), navigate() (+31 more)

### Community 26 - "searchSettings.ts"
Cohesion: 0.08
Nodes (44): Client, PaneSearch(), Results, RunSearch, useSearchResults(), load(), VisibleHit, parseSearchExpression() (+36 more)

### Community 27 - "editor-tables.test.ts"
Cohesion: 0.08
Nodes (42): @codemirror/commands, @codemirror/lang-markdown, @codemirror/state, @codemirror/view, lindera-wasm, prosemirror-commands, prosemirror-history, prosemirror-keymap (+34 more)

### Community 28 - "Reader.tsx"
Cohesion: 0.06
Nodes (101): clearReadAddress(), readAddress(), canDrop(), canSplitPane(), DropTarget, Layout, maxNodeId(), Metrics (+93 more)

### Community 29 - "crypto.rs"
Cohesion: 0.27
Nodes (15): AsRef, argon2(), decode(), encode(), hash(), hash_secret(), is_token(), random() (+7 more)

### Community 30 - "SplitLayout"
Cohesion: 0.15
Nodes (17): flexible, ResizeGesture, SplitLayout(), measurePair(), minimum(), moveResize(), paneSize(), resize() (+9 more)

### Community 31 - "ExternalAccess"
Cohesion: 0.13
Nodes (41): check_receipt(), Completed, consume(), create_page(), edit(), fingerprint(), json_body(), json_receipt() (+33 more)

### Community 32 - "ssdf/tests/contract.rs"
Cohesion: 0.07
Nodes (56): decode_named(), encode(), Document, Result, T, Vec, all_seven_documents_match_their_mock_and_keep_every_key(), copy_redirects_only_internal_document_keys_and_preserves_anchors() (+48 more)

### Community 33 - "content/src/external/tests.rs"
Cohesion: 0.09
Nodes (47): Authority, cache_requires_current_scope_and_version_on_every_read(), CHILD, concurrent_issuance_sliding_expiry_reclamation_and_restart(), credential(), data(), denied(), doc() (+39 more)

### Community 34 - "auth/src/external/tests.rs"
Cohesion: 0.18
Nodes (27): bearer(), BOOK, browser(), create(), external_session_requires_csrf_and_is_revoked_on_logout(), guard_passes(), integration_all_rolls_back_when_one_member_expires_waiting_for_the_writer(), integration_pat_migration_and_reissue_preserve_live_and_expired_originals() (+19 more)

### Community 35 - "router.rs"
Cohesion: 0.06
Nodes (43): AsHeaderName, Auth, build(), cookie_hash(), CredentialsStart, deserialize_present(), EmailConfirmation, Empty (+35 more)

### Community 36 - "msgpack.rs"
Cohesion: 0.29
Nodes (15): array(), ARRAY_FIELDS, check_value(), is_array(), is_map(), marker(), MAX_DEPTH, object() (+7 more)

### Community 37 - "loadWorkshop.ts"
Cohesion: 0.40
Nodes (12): fetchJson(), readArray(), readString(), readText(), loadWorkshop(), register(), visitPage(), parseBook() (+4 more)

### Community 38 - "wasm.cjs"
Cohesion: 0.06
Nodes (30): { analyze_overview, decode, encode_write, summary_units, upgrade_table_body }, anchors, assert, bad, badLink, batchMove, clearedBody, { createHash } (+22 more)

### Community 39 - "compilerOptions"
Cohesion: 0.17
Nodes (11): compilerOptions, allowImportingTsExtensions, jsx, lib, module, moduleResolution, noEmit, skipLibCheck (+3 more)

### Community 40 - "commands.ts"
Cohesion: 0.16
Nodes (19): ancestor(), headingCommand(), InlineMark, insertBlock(), insertCode, insertionPoint(), insertTable, listCommand() (+11 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.38
Nodes (14): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-lindera, sousarc-mcp, sousarc-model (+6 more)

### Community 42 - "auth-unit.test.ts"
Cohesion: 0.15
Nodes (30): makeCreationProof(), makeProof(), AuthInputError, KeyChallenge, AuthenticateForm(), submit(), CreateAuthenticatorForm(), submit() (+22 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 44 - "private-library.spec.ts"
Cohesion: 0.23
Nodes (12): api(), authenticate(), Challenge, emailToken(), enroll(), Method, proof(), register() (+4 more)

### Community 50 - "Store"
Cohesion: 0.05
Nodes (58): Cow, competing_consumers(), Memory, restart(), BTreeMap, Mutex, Option, Record (+50 more)

### Community 51 - "bookSearch.worker.ts"
Cohesion: 0.10
Nodes (31): BookSearchClient, BookSearchReply, BookSearchRequest, LinderaAnalyzer, readRevision(), Revision, search(), detail() (+23 more)

### Community 52 - "src/overview.rs"
Cohesion: 0.19
Nodes (21): ChildRendering, analyze_overview(), analyze_overview_with_links(), DisplayText, image_alt(), legacy_literal(), literal_overview(), MAX_PARSE_CHECKS (+13 more)

### Community 53 - "tableCommands.ts"
Cohesion: 0.12
Nodes (41): normalizeTable(), normalizeTableSlice(), normalize(), visit(), Axis, blankSlot(), buildRows(), Dispatch (+33 more)

### Community 54 - "Account"
Cohesion: 0.10
Nodes (36): AuthenticationResult, Challenge, Auth, CreateProof, creation_purpose(), credential_indexes(), GetProof, mldsa_challenge() (+28 more)

### Community 55 - "tree"
Cohesion: 0.24
Nodes (13): entry(), tree(), splitLifeAndBook(), branch(), children(), drop(), expectTree(), grip() (+5 more)

### Community 56 - ".new"
Cohesion: 0.23
Nodes (17): a_global_tag_removed_during_save_is_revalidated_before_commit(), changes(), concurrent_tag_and_document_saves_publish_only_the_winning_batch(), edit(), Fixture, key(), Document, EditSnapshot (+9 more)

### Community 57 - "Mcp"
Cohesion: 0.14
Nodes (21): auth_error(), DelegationRequest, issue(), Mcp, no_store(), router(), rpc(), Auth (+13 more)

### Community 58 - "editor-library.ts"
Cohesion: 0.08
Nodes (56): article(), book, confirmPage(), createPath, documentTab(), edit(), editorTitle(), editPath() (+48 more)

### Community 59 - "Toolbar.tsx"
Cohesion: 0.11
Nodes (28): linkCommand(), selectedLink(), clearTableFeedback(), tableFeedback(), navigateControls(), revealControl(), Toolbar(), cancelMergeOnEscape() (+20 more)

### Community 60 - "mcp/tests.rs"
Cohesion: 0.12
Nodes (39): ALICE_HASH, ALICE_TOKEN, BOB_HASH, BOB_TOKEN, body(), BOOK, browser(), COOKIE (+31 more)

### Community 61 - "mutations.rs"
Cohesion: 0.06
Nodes (66): Action, base_revision(), Change, Completed, create(), editable(), Editor, editor_router() (+58 more)

### Community 62 - "Entry"
Cohesion: 0.05
Nodes (85): TokenIssueForm(), issue(), creationDescriptions(), DocumentEditor(), notify(), save(), DocumentInformation(), EditorProps (+77 more)

### Community 63 - "wasm.ts"
Cohesion: 0.10
Nodes (39): emptyDescriptions, hasSummaryLineBreak(), meterState(), overviewLimit, overviewProblem(), summaryLimit, summaryLineProblem, summaryProblem() (+31 more)

### Community 64 - "String"
Cohesion: 0.09
Nodes (39): claim(), Namespace, ConflictingPageId, CreatePage, document_links(), DocumentCrumb, DocumentHeader, EditSnapshot (+31 more)

### Community 65 - "ui.spec.ts"
Cohesion: 0.13
Nodes (19): beginDrag(), book, box(), confirmRegistrationEmail(), culture, documents, drag(), dropOnPane() (+11 more)

### Community 66 - "delegations.rs"
Cohesion: 0.10
Nodes (26): Auth, Binding, DelegationSession, ExpiredKeys, EXPIRY, expiry_key(), IssuedDelegation, Issuer (+18 more)

### Community 67 - "user"
Cohesion: 0.10
Nodes (43): reindex(), User, seed_sprites(), app(), authentication_is_required_and_private_targets_are_indistinguishable(), BOOK, CommitGate, concurrent_seed_is_idempotent_and_rejects_other_owners_without_partial_writes() (+35 more)

### Community 68 - "Catalog"
Cohesion: 0.10
Nodes (27): Catalog, decode(), encode(), entry_segment(), EntryRow, read_row(), read_rows(), BTreeMap (+19 more)

### Community 69 - "reader/types.ts"
Cohesion: 0.07
Nodes (44): blockNode(), bodyToDoc(), inlineNodes(), readBlock(), readInline(), readRow(), readSection(), sectionNode() (+36 more)

### Community 70 - "editor/schema.ts"
Cohesion: 0.12
Nodes (23): prosemirror-model, anchored, cell, domSpans(), heading, key, keyed, linkIssue() (+15 more)

### Community 71 - "editor-model.test.ts"
Cohesion: 0.09
Nodes (31): prosemirror-transform, freshSlice(), copy(), fresh(), identityPlugin, Occurrence, occurrences(), repair() (+23 more)

### Community 72 - "dependencies"
Cohesion: 0.11
Nodes (19): dependencies, @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight (+11 more)

### Community 73 - "delivery.rs"
Cohesion: 0.05
Nodes (60): deliver(), drain(), EFFECT_WINDOW, lane(), LEASE_SECONDS, now_ms(), Pending, POLL (+52 more)

### Community 74 - "src/search.rs"
Cohesion: 0.15
Nodes (31): book_revision(), book_view(), Capabilities, compat(), CompatQuery, dictionary_identity(), DictionaryIdentity, external_search() (+23 more)

### Community 75 - "startHarness"
Cohesion: 0.19
Nodes (18): authorityBin, availablePort(), Backend, contentBin, editorTagBinary(), HarnessOptions, repo, startHarness() (+10 more)

### Community 76 - "tests_move_entries.rs"
Cohesion: 0.16
Nodes (32): assert_empty_conflict(), assert_order(), body_limit_is_configured_independently_of_the_single_move_limit(), cas_retry_rejects_new_branch_conflicts_and_a_competing_source_reorder(), cas_retry_uses_new_ancestor_order_and_preserves_new_child_and_draft(), create_page(), cross_book_branches_persist_with_hidden_descendants_versions_urls_and_tag_assignments(), hidden_and_incoming_branch_id_collisions_are_sorted_and_leave_no_writes() (+24 more)

### Community 77 - "auth/src/tests.rs"
Cohesion: 0.15
Nodes (33): assertion_proof(), Client, code_only_registration_and_recovery_keep_their_policy_across_delivery_changes(), concurrent_registration_reserves_the_key_and_keeps_the_user_id_unique(), config(), csrf_media_limits_and_expiry_are_applied_before_verification(), delivery_defaults_off_and_only_enabled_delivery_requires_smtp(), disabling_delivery_preserves_legacy_email_registration_and_recovery() (+25 more)

### Community 78 - "AuthConfig"
Cohesion: 0.12
Nodes (21): AsyncSmtpTransport, ApiVerifierConfig, AuthConfig, AuthConfigInput, email_hint(), Mailer, normalize_email(), Default (+13 more)

### Community 79 - "GrantTarget"
Cohesion: 0.17
Nodes (16): EXPIRY_INDEX, expiry_key(), Grant, grant_key(), GRANT_PREFIX, GrantInfo, index_grant(), OWNER_PREFIX (+8 more)

### Community 80 - "codeBlockView"
Cohesion: 0.14
Nodes (13): @codemirror/language, @codemirror/language-data, @lezer/highlight, CodeBlock(), codeBlockView, codeChange(), enterCode(), renderCode() (+5 more)

### Community 81 - "Result"
Cohesion: 0.15
Nodes (12): Body, Document, KeyWalk, KeyWalk<'a>, Block, Deserialize, HashSet, Metadata (+4 more)

### Community 82 - "helpers.ts"
Cohesion: 0.15
Nodes (13): assets, book, culture, life, mockJson(), openEditor(), ready(), settings (+5 more)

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

### Community 88 - "search/src/lib.rs"
Cohesion: 0.09
Nodes (28): Results, SearchHit, Vec, Condition, Evidence, Fragment, NodeHit, Proximity (+20 more)

### Community 89 - "session.ts"
Cohesion: 0.04
Nodes (71): DescriptionInput, DraftStore, createEditorApi(), request(), Decode, EditorApi, EditorInputError, EditorWrite (+63 more)

### Community 90 - "Transfer"
Cohesion: 0.11
Nodes (26): WorkingVersion, Ids, Library<'_>, ApiError, BTreeMap, Entry, EntryRow, Fn (+18 more)

### Community 91 - "Field"
Cohesion: 0.15
Nodes (17): Candidate, distance(), Field, Lexicon, BTreeMap, Field, Iterator, Method (+9 more)

### Community 92 - "document.rs"
Cohesion: 0.16
Nodes (29): Block, Cell, Heading, Inline, internal_address(), internal_link(), ListItem, Metadata (+21 more)

### Community 93 - "verify_transfers"
Cohesion: 0.20
Nodes (29): book_copy_and_cut_on_fjall(), book_copy_and_cut_on_postgres(), COMMAND, confirmed_delete_racing_a_legacy_create_cannot_hide_the_new_subtree(), create_book(), create_book_and_local_tags_validate_and_store_descriptions(), create_checks_namespaces_receipts_and_clicked_targets(), create_tag() (+21 more)

### Community 94 - "content/src/external/navigation.rs"
Cohesion: 0.12
Nodes (40): csv_include(), DEFAULT_LIMIT, Description, DocumentFields, HandleDetails, HandleSummary, Include, include_query() (+32 more)

### Community 95 - "NotificationWidget.tsx"
Cohesion: 0.17
Nodes (8): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PageHeader(), PopoverMode, useHoverClickPopover()

### Community 96 - "ContextMenu.tsx"
Cohesion: 0.15
Nodes (26): clamp(), ContextMenu(), cancelHover(), dismiss(), hover(), keyDown(), panelView(), position() (+18 more)

### Community 97 - "Batch"
Cohesion: 0.09
Nodes (37): is_token_id(), change_key(), Integration, Kind, detail(), list(), migrate(), Page (+29 more)

### Community 98 - "devDependencies"
Cohesion: 0.14
Nodes (13): devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom, typescript, vite, scripts (+5 more)

### Community 99 - "external/management.rs"
Cohesion: 0.16
Nodes (24): audit(), CreateToken, issue(), list(), list_revision_key(), ListTokens, not_found(), PAGE_SIZE (+16 more)

### Community 100 - "Menu"
Cohesion: 0.15
Nodes (22): Component, config_first_screen_returns_to_management_and_ctrl_c_exits_everything(), editing_build_target_after_review_omits_irrelevant_options(), install_requires_a_new_destination_and_explicit_confirmation(), Job, Menu, Menu<'a>, navigate() (+14 more)

### Community 101 - "draftStore.ts"
Cohesion: 0.18
Nodes (17): database(), deleteOwner(), DraftCandidate, DraftRecord, expired(), forgetOwnerDrafts(), invalidateLocal(), localGenerations (+9 more)

### Community 102 - "Path"
Cohesion: 0.18
Nodes (29): Path, build(), check_dist(), copy_tree(), deploy(), publication_keeps_existing_release_and_removes_failed_stage(), publish_new(), replace_dist() (+21 more)

### Community 104 - "move_page"
Cohesion: 0.15
Nodes (16): Context, conflicting_ids(), move_page(), ApiResult, Fn, HashSet, IntoIterator, Option (+8 more)

### Community 105 - "SearchDocument"
Cohesion: 0.10
Nodes (36): Clone, boost(), Corpus, Corpus<'a>, excerpt(), Expr, MAX_DOCUMENTS, MAX_FRAGMENT_BYTES (+28 more)

### Community 106 - "tables.rs"
Cohesion: 0.24
Nodes (15): cell(), DOC, import(), legacy_body(), legacy_tables_infer_headers_after_padding_and_keep_empty_tables(), merged_owners_round_trip_and_appear_once_in_section_search(), mock_table(), padding_keys_match_across_storage_and_drafts_and_resolve_existing_key_collisions() (+7 more)

### Community 107 - "tests/search.rs"
Cohesion: 0.18
Nodes (26): Vec, Term, doc(), request(), Option, an_expensive_scan_preserves_only_whole_documents(), anchored_regex_can_match_a_preprocessed_token_and_empty_boundaries(), bm25_keeps_inverse_frequency_across_plain_query_leaves() (+18 more)

### Community 108 - "seed.rs"
Cohesion: 0.20
Nodes (18): StoredDescriptions, asset(), BookFixture, PageFixture, BTreeSet, Entry, Option, Record (+10 more)

### Community 109 - "auth/src/external.rs"
Cohesion: 0.18
Nodes (20): Auth, cookies(), Grant, grant_key(), Lookup, lookup_key(), migrate_owner(), owned_grant() (+12 more)

### Community 111 - "proximity.rs"
Cohesion: 0.14
Nodes (18): Edge, equal_products_choose_fewer_edges_and_propagate_that_distance(), factor(), paths_remain_reachable_when_the_output_strength_underflows(), PRIMES, rank_context(), Fn, HashMap (+10 more)

### Community 112 - "content/src/search_dictionary.rs"
Cohesion: 0.11
Nodes (25): AUTHORITY, COOKIES, dictionary(), DictionaryMirror, get(), LOCAL, mirror_misses_forward_the_original_get(), mirror_requires_authority_head_for_each_hit() (+17 more)

### Community 113 - "records.rs"
Cohesion: 0.09
Nodes (28): Browser, READ, T, Binding, CAS_RETRIES, Challenge, CHALLENGE_TTL, ChallengeState (+20 more)

### Community 114 - "TabDragSurface"
Cohesion: 0.21
Nodes (13): Edge, Drag, dropAt(), edgeAt(), TabDragSurface(), cancel(), clear(), clearMark() (+5 more)

### Community 117 - "auth/src/lib.rs"
Cohesion: 0.13
Nodes (20): Auth, Inner, lookup_user(), Arc, FnOnce, HeaderMap, Mutex, Option (+12 more)

### Community 118 - "treeMove.ts"
Cohesion: 0.27
Nodes (9): moveTreeEntry(), PageIdConflict, onReorder(), applyTreeMove(), MoveNotice, notify(), WindowEventMap, MovePageConflict (+1 more)

### Community 119 - "Harness"
Cohesion: 0.19
Nodes (12): Harness, MemoryStore, Arc, Auth, BTreeMap, JoinHandle, Mutex, Option (+4 more)

### Community 120 - "asset"
Cohesion: 0.27
Nodes (9): asset(), router(), Arc, Method, Option, Response, Result, State (+1 more)

### Community 121 - "plan.rs"
Cohesion: 0.18
Nodes (16): DEFAULT_LIMIT, Expr, FIELDS, MAX_QUERY_BYTES, MAX_TERMS, Method, methods(), Query (+8 more)

### Community 122 - "relevance.rs"
Cohesion: 0.21
Nodes (18): ASSETS, compare_mode(), compare_rank_and_latency(), ITERATIONS, legacy_top5(), LegacyRow, LIMIT, measure() (+10 more)

### Community 123 - "xtask/src/config.rs"
Cohesion: 0.17
Nodes (20): Certificates, check_output_paths(), Database, DEFAULT_DB_ENV, DEFAULT_DIR, generate(), generates_separate_configs_with_matching_limits(), leaves_existing_config_and_does_not_generate_a_partial_pair() (+12 more)

### Community 124 - "BodyGate"
Cohesion: 0.17
Nodes (12): BodyGate, Fixture, AtomicBool, Entry, Notify, Option, Record, Result (+4 more)

### Community 125 - "search_cache.rs"
Cohesion: 0.11
Nodes (27): Authority, CACHE_BYTES, each_cache_hit_requires_current_authority_version(), generation(), Key, MAX_SNAPSHOT, read(), RETENTION (+19 more)

### Community 126 - "xtask/src/main.rs"
Cohesion: 0.21
Nodes (16): Cli, execute(), lock(), main(), PreviewAction, RollbackFailed, Display, File (+8 more)

### Community 127 - "bindTooltipEvents"
Cohesion: 0.33
Nodes (14): bindTooltipEvents(), cancelTimers(), close(), dismiss(), focusIn(), focusOut(), inBubble(), keyDown() (+6 more)

### Community 128 - "content/src/main.rs"
Cohesion: 0.11
Nodes (25): api_error(), ApiError, Args, Config, DocumentLimits, FileConfig, is_editor_path(), proxy() (+17 more)

### Community 129 - "Call"
Cohesion: 0.12
Nodes (25): Call, decode(), encode(), Failure, Param<T>, Principal, response(), Bytes (+17 more)

### Community 130 - "WindowFrame"
Cohesion: 0.22
Nodes (12): place(), raise(), removeFloating(), WindowFrame(), activate(), cancel(), dragWindow(), escape() (+4 more)

### Community 131 - "Owner"
Cohesion: 0.15
Nodes (27): document(), document_header(), HeaderQuery, list_workshops(), msgpack(), msgpack_bytes(), no_store(), Owner (+19 more)

### Community 132 - "editor-tag-search.spec.ts"
Cohesion: 0.17
Nodes (9): book, edited, entries, global, local, otherBook, shared, unassignable (+1 more)

### Community 133 - "Node"
Cohesion: 0.27
Nodes (9): Node, Renderer<'a>, Block, Inline, Into, V, Cell, Inline (+1 more)

### Community 134 - "tokens.rs"
Cohesion: 0.12
Nodes (38): matches_hash(), ACCESS, access_id(), ACCESS_TTL, Auth, Authorization, check_auth_params(), Code (+30 more)

### Community 135 - "ReadError"
Cohesion: 0.08
Nodes (55): Address, ApiError, canonical_key(), encode_snapshot(), Generations, grant_target_visible(), https_read_path(), JsonBuffer (+47 more)

### Community 136 - "server_tls"
Cohesion: 0.17
Nodes (21): CertificateDer, ClientConfig, main(), main(), Result, certs(), client_tls(), document_request_limit() (+13 more)

### Community 137 - "ReadingPane.tsx"
Cohesion: 0.09
Nodes (21): updateReadAddress(), DocumentContent(), DocumentViewHeader(), kindLabel(), tagKinds, menuHandlers(), open(), nativeControl() (+13 more)

### Community 138 - "DocumentState"
Cohesion: 0.11
Nodes (30): AssignedTags, DocumentState, NonZeroU32, routes(), Router, external_routes(), assigned_tags(), collect() (+22 more)

### Community 139 - "ApiError"
Cohesion: 0.18
Nodes (11): ApiError, .NOT_FOUND, Error, From, IntoResponse, Parts, Rejection, Result (+3 more)

### Community 140 - "validate.py"
Cohesion: 0.53
Nodes (5): fragments(), descend(), key(), Validate labels against the checked-in sample and the read-only dictionary ZIPs., visit()

### Community 141 - "Recorded"
Cohesion: 0.43
Nodes (5): labeled_precision_at_one(), Recorded, BTreeMap, Result, Vec

### Community 142 - "DictionaryAnalyzer"
Cohesion: 0.22
Nodes (11): external_read_router(), external_read_router_with_hop_limit(), Arc, NonZeroU32, Router, DictionaryAnalyzer, PathBuf, open_dictionary() (+3 more)

### Community 143 - "tests/overview.rs"
Cohesion: 0.17
Nodes (8): legacy_overview(), href_visitor_includes_rendered_reader_urls_and_autolinks(), legacy_text_is_readable_and_remains_literal(), long_destinations_count_only_the_label_up_to_the_source_byte_limit(), NEW, OLD, only_rendered_internal_links_are_visited(), stored_oversized_legacy_overview_is_readable_and_searchable_in_full()

### Community 145 - ".incoming_sources"
Cohesion: 0.17
Nodes (25): append_records(), Destination, linked_documents(), LinkTraversal, LinkTraversal<'a>, Occurrence, Posting, Postings (+17 more)

### Community 148 - "content/src/external.rs"
Cohesion: 0.16
Nodes (36): audit_result(), Param, browser_search(), BrowserQuery, create_handle(), export(), ExportQuery, handle_ssdf() (+28 more)

### Community 149 - ".search"
Cohesion: 0.21
Nodes (11): Block, inline_text(), Document, FnMut, Inline, Option, Vec, search_fields() (+3 more)

### Community 150 - "auth/api.ts"
Cohesion: 0.07
Nodes (56): Actions, ApiToken, ApiTokenInput, ApiTokenPage, ApiTokenTarget, AuthenticationPurpose, AuthError, authOptions() (+48 more)

### Community 151 - "HandleStore"
Cohesion: 0.18
Nodes (16): Binding, forward(), fresh(), Handle, HandleStore, LIFETIME, now(), reverse() (+8 more)

### Community 152 - "authority/src/main.rs"
Cohesion: 0.12
Nodes (20): Authority, Args, Authority, authorize(), Command, Config, database_env(), Auth (+12 more)

### Community 153 - ".new"
Cohesion: 0.16
Nodes (24): external_write_router(), Router, concurrent_edit_and_reservation_replays_keep_keys_and_one_event(), create_and_patch_honor_parent_tag_and_replay_scope(), Fixture, full_body_and_envelope_accept_one_source_of_links(), invalid_intermediate_subtree_cannot_be_masked_by_a_later_operation(), legacy_title_receipts_are_bounded_before_commit_and_on_replay() (+16 more)

### Community 154 - "toolbarConfig.ts"
Cohesion: 0.28
Nodes (11): isToolbarCommandId(), ToolbarCommandId, basicTab, initialTab, { tabs: toolbarTabs, operations: toolbarOperations }, ToolbarGroup, ToolbarTab, validateCommands() (+3 more)

### Community 155 - "tests/external.rs"
Cohesion: 0.15
Nodes (26): node(), nodes(), render(), Document, NonZeroUsize, Option, Result, Value (+18 more)

### Community 156 - "tree.rs"
Cohesion: 0.23
Nodes (20): invalid(), at(), edit_body(), Identities, identity(), key_field(), locate(), NodeOperation (+12 more)

### Community 157 - "verify_external_api.rs"
Cohesion: 0.05
Nodes (67): Api, bearer(), check_export(), check_inserted_node(), check_status(), CreatedPage, find_node(), HandleResponse (+59 more)

### Community 158 - "external-api.spec.ts"
Cohesion: 0.07
Nodes (34): bookTarget, cellSearch, create(), Created, createEmptyBook(), createLibraryEntry(), createPage(), DisplayFields (+26 more)

### Community 159 - "cimd.rs"
Cohesion: 0.06
Nodes (49): absolute_url(), cache_age(), CALLBACK, Client, Clients, DEADLINE, decode_response(), fetch() (+41 more)

### Community 160 - "oauth.rs"
Cohesion: 0.08
Nodes (30): audit(), Auth, build(), commit(), Error, form_media(), MCP, metadata() (+22 more)

### Community 161 - "externalApi.ts"
Cohesion: 0.07
Nodes (58): asString(), Definition, DocumentContext, externalApiDefinition(), ExternalApiOperation, externalApiOperations, externalApiRelations, externalApiRequest() (+50 more)

### Community 162 - "decide"
Cohesion: 0.13
Nodes (23): Authorization, authorize(), CONSENT_TTL, Consents, decide(), Decision, escape(), page() (+15 more)

### Community 163 - "authority/src/external.rs"
Cohesion: 0.20
Nodes (18): access(), authorize(), challenge(), Channel, principal(), router(), Auth, Extension (+10 more)

### Community 164 - "mcp/src/lib.rs"
Cohesion: 0.10
Nodes (29): initialize(), MAX_REQUEST_BYTES, MAX_SEARCH_RESPONSE_BYTES, present(), respond(), rpc_error(), RpcId, RpcMessage (+21 more)

### Community 165 - "rpc"
Cohesion: 0.22
Nodes (7): rpc(), HeaderMap, Request, Response, State, Upstream, Upstream

### Community 166 - "document/external.rs"
Cohesion: 0.21
Nodes (13): Node<'a>, nodes(), Block, Document, FnMut, Iterator, NonZeroUsize, Option (+5 more)

### Community 167 - "document_key"
Cohesion: 0.25
Nodes (13): CacheKey, Call, document_key(), Entry, Arc, Mutex, Option, Result (+5 more)

### Community 168 - "request_for"
Cohesion: 0.31
Nodes (12): args(), request(), request_for(), Map, Method, Result, T, segment() (+4 more)

### Community 169 - "dispatch"
Cohesion: 0.54
Nodes (7): dispatch(), get_and_json_query(), json_query(), S, G, H, MethodRouter

### Community 170 - "Hops"
Cohesion: 0.20
Nodes (12): default_max_relation_hops(), HopRange, Hops, parse_and_bound_inclusive_ranges(), Default, Display, Formatter, NonZeroU32 (+4 more)

### Community 171 - "revoke"
Cohesion: 0.23
Nodes (15): ensure_owner_index(), GrantPage, INDEX_READY, list(), PAGE_SIZE, revoke(), router(), Auth (+7 more)

### Community 172 - "external_search"
Cohesion: 0.27
Nodes (10): external_search(), handle(), PublicHit, Call, HashMap, Request, Response, Result (+2 more)

### Community 173 - "content/src/mcp.rs"
Cohesion: 0.15
Nodes (18): advertised_node_tools_address_the_same_document_api(), ListRelations, navigation_tools_require_typed_includes_and_bounded_limits(), object_tool(), Principal, ReadDocument, ReadHandle, ReadNode (+10 more)

### Community 174 - "mutate"
Cohesion: 0.35
Nodes (14): input(), Request, create(), edit(), mutate(), reserve(), Call, Method (+6 more)

### Community 175 - "fjall/src/lib.rs"
Cohesion: 0.19
Nodes (19): encode_key(), FjallStore, FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open(), prepare_directory(), RECORD_PREFIX (+11 more)

### Community 177 - ".deserialize"
Cohesion: 0.53
Nodes (7): deserialize_document_links(), deserialize_metadata(), deserialize_object(), deserialize_present(), D, Error, T

### Community 178 - "account-integrations.spec.ts"
Cohesion: 0.25
Nodes (5): VerifierProtocol, bookTarget, configured, issue(), sessionHeaders()

### Community 179 - "SearchProfile"
Cohesion: 0.29
Nodes (5): LITERAL, Result, Self, SearchProfile, .CROSS_WORKSHOP

### Community 180 - "words"
Cohesion: 0.23
Nodes (11): Mapped, normalize(), Iterator, Option, Range, Result, Self, Vec (+3 more)

### Community 181 - "routes_for"
Cohesion: 0.60
Nodes (5): Channel, routes(), routes_for(), Router, Upstream

### Community 182 - "export_overview"
Cohesion: 0.32
Nodes (8): code_language(), code_requires_html(), preserve_markdown_link(), Arena, export_overview(), options(), parse(), Arena

### Community 183 - ".table"
Cohesion: 0.25
Nodes (7): markdown_code_html(), Renderer<'a>, HeaderPosition, Option, Result, Row, single_line_html()

### Community 184 - "render"
Cohesion: 0.33
Nodes (6): render(), Renderer, Arena, Option, Result, Value

### Community 185 - "editor-api.test.ts"
Cohesion: 0.29
Nodes (5): entry, receipt, snapshot, tag, wire

### Community 186 - ".metadata"
Cohesion: 0.46
Nodes (5): entry(), Renderer<'a>, Option, Value, title()

### Community 187 - "account_key"
Cohesion: 0.60
Nodes (5): owner_disconnect_requires_a_live_session_origin_and_csrf(), account_key(), session_key(), profile_rejects_invalid_requests_and_a_concurrent_logout(), search_delegation_revalidates_session_and_account_generation()

### Community 188 - "lindera/src/lib.rs"
Cohesion: 0.16
Nodes (15): detail(), DICTIONARY_FILES, fingerprint(), fingerprints_binary_contents_and_ignores_unrelated_files(), ipadic_fingerprint(), load_error(), metadata(), open_component() (+7 more)

### Community 189 - "reader-actions.spec.ts"
Cohesion: 0.18
Nodes (10): book, child, editorTitle(), entries, foreground(), openTitleField(), readerTabs(), result (+2 more)

### Community 190 - "Fixture"
Cohesion: 0.29
Nodes (6): Fixture, main(), Box, Error, Result, Vec

### Community 191 - "Reservation"
Cohesion: 0.40
Nodes (5): EditRequest, Reservation, ReservedIds, BTreeSet, Vec

### Community 192 - ".validate_edit_child"
Cohesion: 0.33
Nodes (4): Document, Option, Result, Value

### Community 193 - "distances"
Cohesion: 0.67
Nodes (3): distances(), Value, Vec

### Community 195 - "backfill_and_reader_resolution_follow_the_current_catalog"
Cohesion: 0.22
Nodes (14): WorkingEntry, backfill_and_reader_resolution_follow_the_current_catalog(), body_with_links(), put(), replacements_preserve_independent_sources_and_occurrences(), row(), Document, EntryRow (+6 more)

### Community 197 - "HeadingLevel"
Cohesion: 0.40
Nodes (4): HeadingLevel, From, TryFrom, u8

### Community 198 - ".new"
Cohesion: 0.23
Nodes (8): Cursor, direct_query_round_trips_a_v1_cursor(), Include, Option, Relation, Result, Self, Uuid

### Community 199 - "collect_members"
Cohesion: 0.11
Nodes (28): ASSIGNMENT_BATCH, collect_members(), BTreeMap, Entry, FnMut, HashSet, Option, Relation (+20 more)

### Community 204 - "model/src/external.rs"
Cohesion: 0.28
Nodes (8): DocumentLink, DocumentSnapshot, Locator, Relation, D, DocumentHeader, Kind, Option

### Community 209 - "ReaderPaths"
Cohesion: 0.46
Nodes (5): ReaderPaths, HashMap, Option, Uuid, Vec

### Community 210 - "remap_overview_links"
Cohesion: 0.38
Nodes (6): patch_destinations(), remap_overview_links(), BTreeMap, Option, Uuid, copy_edits_only_resolved_link_destinations_and_retains_markup()

## Knowledge Gaps
- **647 isolated node(s):** `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS`, `PREFIX`, `EXPIRY` (+642 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1439 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **10 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `add_entry`, `Preview`, `advance`, `records`, `choose_task`, `Wizard`, `Item`, `Result`, `oauth/tests.rs`, `parse_key`, `crypto.rs`, `ExternalAccess`, `ssdf/tests/contract.rs`, `content/src/external/tests.rs`, `auth/src/external/tests.rs`, `router.rs`, `Store`, `src/overview.rs`, `Account`, `.new`, `Mcp`, `mcp/tests.rs`, `mutations.rs`, `delegations.rs`, `user`, `Catalog`, `delivery.rs`, `src/search.rs`, `tests_move_entries.rs`, `auth/src/tests.rs`, `AuthConfig`, `GrantTarget`, `Result`, `Group`, `writer_app`, `wasm.rs`, `search/src/lib.rs`, `Transfer`, `Field`, `document.rs`, `content/src/external/navigation.rs`, `Batch`, `external/management.rs`, `Menu`, `move_page`, `SearchDocument`, `tests/search.rs`, `seed.rs`, `auth/src/external.rs`, `proximity.rs`, `content/src/search_dictionary.rs`, `records.rs`, `auth/src/lib.rs`, `Harness`, `asset`, `plan.rs`, `relevance.rs`, `xtask/src/config.rs`, `BodyGate`, `search_cache.rs`, `content/src/main.rs`, `Call`, `Owner`, `Node`, `tokens.rs`, `ReadError`, `DocumentState`, `Recorded`, `DictionaryAnalyzer`, `tests/overview.rs`, `.incoming_sources`, `content/src/external.rs`, `.search`, `HandleStore`, `authority/src/main.rs`, `.new`, `tests/external.rs`, `tree.rs`, `verify_external_api.rs`, `cimd.rs`, `decide`, `mcp/src/lib.rs`, `document_key`, `request_for`, `revoke`, `external_search`, `content/src/mcp.rs`, `mutate`, `SearchProfile`, `words`, `.table`, `render`, `account_key`, `lindera/src/lib.rs`, `Reservation`, `HeadingLevel`, `.new`, `collect_members`, `model/src/external.rs`, `ReaderPaths`, `remap_overview_links`?**
  _High betweenness centrality (0.728) - this node is a cross-community bridge._
- **Why does `Table` connect `editor-model.test.ts` to `editor-tables.test.ts`, `xtask/src/config.rs`?**
  _High betweenness centrality (0.314) - this node is a cross-community bridge._
- **Why does `Drop` connect `Wizard` to `content/src/external/tests.rs`, `TabDragSurface`, `mcp/tests.rs`, `Harness`?**
  _High betweenness centrality (0.096) - this node is a cross-community bridge._
- **What connects `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS` to the rest of the system?**
  _647 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `doc-nav.test.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.1396011396011396 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._