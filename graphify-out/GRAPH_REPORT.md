# Graph Report - SousARC-v0.3-Implement  (2026-12-03)

## Corpus Check
- 305 files · ~188,389 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 32 file(s) not represented in the graph (top: .css 25, (none) 4, .toml 3)

## Summary
- 3707 nodes · 9604 edges · 170 communities (153 shown, 8 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 610 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `2df33098`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- doc-nav.test.ts
- compilerOptions
- sousarc-v3-mock/package.json
- compilerOptions
- PageMain.tsx
- document.ts
- add_entry
- .oxlintrc.json
- app/App.tsx
- sousarc-v3-mock/tsconfig.json
- Preview
- bindTooltipEvents
- ReviewPage.tsx
- AuthenticatorForms.tsx
- Block
- index.rs
- reorderRows.test.ts
- choose_task
- Wizard
- FjallStore
- fjall/src/tests.rs
- Auth
- button
- Owner
- parse_key
- Account.tsx
- String
- web/package.json
- Reader.tsx
- .verify_assertion
- keyFile.ts
- records.rs
- ssdf/tests/contract.rs
- Entry
- documents/types.ts
- router.rs
- msgpack.rs
- loadWorkshop.ts
- wasm.cjs
- compilerOptions
- Account
- sousarc-authority
- auth-unit.test.ts
- test-smtp.py
- EditorSession
- dev-certs.sh
- sousarc-v3-mock/playwright.config.ts
- wasm.sh script
- postgres/src/lib.rs
- searchSettings.ts
- src/overview.rs
- WindowFrame
- Account
- tree-move.spec.ts
- Document
- mcp.rs
- e2e/editor.spec.ts
- commands.ts
- mcp/tests.rs
- mutations.rs
- codeBlockView
- DescriptionFields.tsx
- model/src/lib.rs
- ui.spec.ts
- bookSearch.worker.ts
- user
- Catalog
- adapter.ts
- editor/schema.ts
- editor-model.test.ts
- dependencies
- delivery.rs
- DocumentState
- startHarness
- tests_move_entries.rs
- auth/src/tests.rs
- DocumentEvent
- hooks/tests/contract.rs
- layout.ts
- KeyWalk
- seed.rs
- Projection
- writer_app
- wasm.rs
- src/editor/DocumentEditor.tsx
- SearchDocument
- editor-session.test.ts
- Transfer
- Field
- document.rs
- verify_transfers
- .apply
- catalog.rs
- ContextMenu.tsx
- Store
- devDependencies
- move_page
- Menu
- draftStore.ts
- Path
- reader/types.ts
- engine.rs
- Memory
- tests/search.rs
- ApiError
- postgres_store_contract
- proximity.rs
- content/src/search_dictionary.rs
- delegations.rs
- PausedWrite
- xtask.sh script
- projection.rs
- ReadingPane.tsx
- Error
- DictionaryAnalyzer
- plan.rs
- relevance.rs
- xtask/src/config.rs
- session.ts
- search_cache.rs
- xtask/src/main.rs
- process.rs
- content/src/main.rs
- lindera/src/lib.rs
- Mapped
- SnapshotCache
- editor-tag-search.spec.ts
- Upstream
- DocumentHooks
- move_entries
- transport/src/lib.rs
- Workspace.tsx
- Recorded
- HeadingLevel
- validate.py
- scripts
- libraryCommand
- tui.rs
- AuthConfig
- Config
- add_workshop
- auth/api.ts
- Cookies
- authority/src/main.rs
- NotificationWidget.tsx
- Batch
- private-library.spec.ts
- Active
- tests/overview.rs
- state.ts
- run
- .accept
- build
- remap_overview_links
- DraftStore
- options.spec.ts
- fjall/src/lib.rs
- authorize
- verify_queued_expiry
- RelationWeights
- releaseEditorSession

## God Nodes (most connected - your core abstractions)
1. `Reader()` - 59 edges
2. `Batch` - 52 edges
3. `Catalog` - 47 edges
4. `parse_key()` - 44 edges
5. `writer_app()` - 44 edges
6. `Entry` - 44 edges
7. `EditorSession` - 41 edges
8. `user()` - 39 edges
9. `Account()` - 36 edges
10. `Namespace` - 34 edges

## Surprising Connections (you probably didn't know these)
- `verify_email_token()` --calls--> `matches_hash()`  [INFERRED]
  crates/auth/src/flows.rs → crates/auth/src/crypto.rs
- `main()` --references--> `Error`  [EXTRACTED]
  web/tests/book-search-native.rs → crates/auth/src/router.rs
- `Harness` --implements--> `Drop`  [EXTRACTED]
  crates/auth/src/tests.rs → web/src/reader/TabDragSurface.tsx
- `delivery_worker()` --calls--> `wait_empty()`  [INFERRED]
  crates/documents/src/hooks/tests/process.rs → crates/documents/src/hooks/tests/contract.rs
- `long_destinations_count_only_the_label_up_to_the_source_byte_limit()` --calls--> `try_analyze_overview()`  [INFERRED]
  crates/ssdf/tests/overview.rs → crates/ssdf/src/overview.rs

## Import Cycles
- 2-file cycle: `crates/search/src/lib.rs -> crates/search/src/profile.rs -> crates/search/src/lib.rs`

## Communities (170 total, 8 thin omitted)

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

### Community 4 - "PageMain.tsx"
Cohesion: 0.29
Nodes (7): DocumentRow, DocumentTarget, EditorWorkspace(), EditorWorkspaceProps, PageMain(), PageMainProps, tabs

### Community 5 - "document.ts"
Cohesion: 0.46
Nodes (13): children(), loadDocument(), NodeParser, parseBlock(), parseCell(), parseDocument(), parseInline(), parseItem() (+5 more)

### Community 6 - "add_entry"
Cohesion: 0.14
Nodes (31): add_entry(), a_concurrent_reorder_of_either_group_rejects_the_move_atomically(), a_move_rechecks_descendant_ids_added_by_a_concurrent_create(), a_save_started_before_move_retries_with_effective_parent_and_preserves_a_concurrent_child(), Books, deep_cycle_and_simultaneous_opposite_moves_cannot_detach_a_subtree(), empty_conflict(), key() (+23 more)

### Community 7 - ".oxlintrc.json"
Cohesion: 0.33
Nodes (5): plugins, rules, react/only-export-components, react/rules-of-hooks, $schema

### Community 8 - "app/App.tsx"
Cohesion: 0.15
Nodes (11): App(), DocNav(), DocNavProps, WorkshopDocuments, useWorkshopSource(), PageFooter(), PageFooterProps, PageHeader() (+3 more)

### Community 10 - "Preview"
Cohesion: 0.18
Nodes (8): Config, Content, execute(), Preview, PathBuf, TempDir, Unit, UNITS

### Community 11 - "bindTooltipEvents"
Cohesion: 0.07
Nodes (45): flexible, ResizeGesture, SplitLayout(), measurePair(), minimum(), moveResize(), paneSize(), resize() (+37 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.05
Nodes (57): previousAnchors, reviews, FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries() (+49 more)

### Community 13 - "AuthenticatorForms.tsx"
Cohesion: 0.09
Nodes (21): AuthenticateForm(), submit(), Authenticator, AuthenticatorFormProps, Capabilities, CreateAuthenticatorForm(), submit(), formFields() (+13 more)

### Community 14 - "Block"
Cohesion: 0.31
Nodes (8): Block, push_body(), Vec, search_fields(), currency_heading_and_table_cell_point_to_the_same_section(), Inline, Row, SearchField

### Community 15 - "index.rs"
Cohesion: 0.20
Nodes (22): encoded_head(), ensure_current(), excerpt(), INDEXED_BYTES, IndexRow, prefix(), read_excerpt(), rebuild() (+14 more)

### Community 16 - "reorderRows.test.ts"
Cohesion: 0.06
Nodes (54): Navigation(), renderBranch(), toggle(), scopeLabels, dropTreeMove(), hasOrderGroup(), inBranch(), keyboardTreeMove() (+46 more)

### Community 17 - "choose_task"
Cohesion: 0.16
Nodes (15): BufRead, valid_env_name(), choose_task(), configure(), Dialog, Dialog<R, W>, Operation, Option (+7 more)

### Community 18 - "Wizard"
Cohesion: 0.14
Nodes (17): a_failed_save_can_be_retried_without_changing_the_draft(), ConfigForm, DATABASES, Navigation, revisiting_steps_preserves_input_and_saves_only_the_selected_branches(), Event, Frame, Input (+9 more)

### Community 19 - "FjallStore"
Cohesion: 0.35
Nodes (8): encode_key(), FjallStore, Option, Record, Vec, validate_format(), SingleWriterTxDatabase, SingleWriterTxKeyspace

### Community 20 - "fjall/src/tests.rs"
Cohesion: 0.42
Nodes (8): creates_private_directories_and_rejects_broad_permissions(), opens_exclusively(), oversized_key_aborts_batch(), rejects_unknown_or_missing_format(), reopens_committed_records(), satisfies_shared_contract(), tempdir(), writer_wait_checks_expiry()

### Community 21 - "Auth"
Cohesion: 0.13
Nodes (16): Auth, IssuedPre, IssuedSession, Limit, new_email_token(), Json, Response, Self (+8 more)

### Community 22 - "button"
Cohesion: 0.16
Nodes (34): account(), button(), chooseAccountAction(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness (+26 more)

### Community 23 - "Owner"
Cohesion: 0.15
Nodes (27): document(), document_header(), HeaderQuery, list_workshops(), msgpack(), msgpack_bytes(), no_store(), Owner (+19 more)

### Community 24 - "parse_key"
Cohesion: 0.13
Nodes (31): advance(), parse_key(), put(), BodyGate, book_revision(), dictionary_capabilities_and_revisions_use_the_loaded_identity(), json_response(), post_search() (+23 more)

### Community 25 - "Account.tsx"
Cohesion: 0.13
Nodes (20): resumeVerification(), apiMessages, Screen, authOptions(), ConnectionError, RecoveryMethod, UserIdInput(), EmailLink (+12 more)

### Community 26 - "String"
Cohesion: 0.13
Nodes (10): claim(), Namespace, Uuid, detail(), Option, Vec, Token, BadAnalyzer (+2 more)

### Community 27 - "web/package.json"
Cohesion: 0.09
Nodes (29): @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight, lindera-wasm (+21 more)

### Community 28 - "Reader.tsx"
Cohesion: 0.09
Nodes (69): ClosedTabListener, listeners, releaseClosedEditorTabs(), clearReadAddress(), readAddress(), paneFor(), followMovedDocuments(), navigateFromMenu() (+61 more)

### Community 29 - ".verify_assertion"
Cohesion: 0.17
Nodes (18): AsRef, Challenge, valid_webauthn_id(), argon2(), decode(), encode(), hash(), hash_secret() (+10 more)

### Community 30 - "keyFile.ts"
Cohesion: 0.23
Nodes (11): AuthenticationPurpose, CreationPurpose, KeyChallenge, additionalData(), encoder, fileKey(), generateKeyFile(), importKeyFile() (+3 more)

### Community 31 - "records.rs"
Cohesion: 0.11
Nodes (21): credential_indexes(), Binding, CAS_RETRIES, Challenge, CHALLENGE_TTL, credential_key(), EMAIL_TTL, EmailToken (+13 more)

### Community 32 - "ssdf/tests/contract.rs"
Cohesion: 0.11
Nodes (40): encode(), Vec, all_seven_documents_match_their_mock_and_keep_every_key(), copy_redirects_only_internal_document_keys_and_preserves_anchors(), depth_body(), editor_tags_use_boolean_records_and_optional_named_arrays(), import(), internal_links_visit_typed_nodes_at_every_depth() (+32 more)

### Community 33 - "Entry"
Cohesion: 0.08
Nodes (34): action(), CreateKind, documentMenu(), destinations(), kinds, LibraryCreateKind, MenuActions, MenuTarget (+26 more)

### Community 34 - "documents/types.ts"
Cohesion: 0.11
Nodes (22): workshopAssetUrls, DocumentContent(), renderBlock(), renderInline(), renderRow(), DocumentViewer(), BlockNode, BookTag (+14 more)

### Community 35 - "router.rs"
Cohesion: 0.11
Nodes (23): CredentialsStart, deserialize_present(), EmailConfirmation, Finish, LoginStart, Post, PRE_COOKIE, ReauthStart (+15 more)

### Community 36 - "msgpack.rs"
Cohesion: 0.26
Nodes (14): array(), ARRAY_FIELDS, check_value(), is_array(), is_map(), marker(), MAX_DEPTH, object() (+6 more)

### Community 37 - "loadWorkshop.ts"
Cohesion: 0.45
Nodes (11): fetchJson(), readArray(), readString(), readText(), loadWorkshop(), register(), visitPage(), parseBook() (+3 more)

### Community 38 - "wasm.cjs"
Cohesion: 0.10
Nodes (19): { analyze_overview, decode, encode_write, summary_units }, anchors, assert, bad, badLink, batchMove, cycle, fixtures (+11 more)

### Community 39 - "compilerOptions"
Cohesion: 0.17
Nodes (11): compilerOptions, allowImportingTsExtensions, jsx, lib, module, moduleResolution, noEmit, skipLibCheck (+3 more)

### Community 40 - "Account"
Cohesion: 0.17
Nodes (21): App(), Account(), addAuthenticator(), captureLink(), enroll(), login(), logout(), navigate() (+13 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.31
Nodes (13): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-lindera, sousarc-model, sousarc-postgres (+5 more)

### Community 42 - "auth-unit.test.ts"
Cohesion: 0.25
Nodes (18): makeCreationProof(), makeProof(), AuthInputError, decodeBase64Url(), encodeBase64Url(), signChallenge(), createPasskey(), creationOptions() (+10 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 50 - "postgres/src/lib.rs"
Cohesion: 0.15
Nodes (18): Cow, decode_key(), encode_key(), FORMAT_VERSION, GET, initialize(), open(), PgStore (+10 more)

### Community 51 - "searchSettings.ts"
Cohesion: 0.08
Nodes (46): readerRoutes, Client, PaneSearch(), Results, RunSearch, useSearchResults(), load(), VisibleHit (+38 more)

### Community 52 - "src/overview.rs"
Cohesion: 0.19
Nodes (21): Arena, ChildRendering, analyze_overview(), analyze_overview_with_links(), DisplayText, legacy_literal(), literal_overview(), MAX_PARSE_CHECKS (+13 more)

### Community 53 - "WindowFrame"
Cohesion: 0.22
Nodes (12): place(), raise(), removeFloating(), WindowFrame(), activate(), cancel(), dragWindow(), escape() (+4 more)

### Community 54 - "Account"
Cohesion: 0.10
Nodes (27): AuthenticationResult, CreateProof, GetProof, mldsa_challenge(), mldsa_ids(), passkeys(), Item, Iterator (+19 more)

### Community 55 - "tree-move.spec.ts"
Cohesion: 0.19
Nodes (18): entry(), tree(), watchMoveFeedback(), splitLifeAndBook(), branch(), children(), drop(), dropResponse() (+10 more)

### Community 56 - "Document"
Cohesion: 0.16
Nodes (24): a_global_tag_removed_during_save_is_revalidated_before_commit(), changes(), concurrent_tag_and_document_saves_publish_only_the_winning_batch(), edit(), Fixture, key(), EditSnapshot, Entry (+16 more)

### Community 57 - "mcp.rs"
Cohesion: 0.10
Nodes (38): auth_error(), DelegationRequest, initialize(), issue(), MAX_REQUEST_BYTES, MAX_SEARCH_RESPONSE_BYTES, Mcp, no_store() (+30 more)

### Community 58 - "e2e/editor.spec.ts"
Cohesion: 0.10
Nodes (45): article(), book, confirmPage(), createPath, edit(), editPath(), form(), Harness (+37 more)

### Community 59 - "commands.ts"
Cohesion: 0.17
Nodes (26): prosemirror-history, tableParts(), ancestor(), blankRow(), headingCommand(), insertBlock(), insertCode, insertionPoint() (+18 more)

### Community 60 - "mcp/tests.rs"
Cohesion: 0.07
Nodes (48): ALICE_HASH, ALICE_TOKEN, BOB_HASH, BOB_TOKEN, body(), BOOK, browser(), COOKIE (+40 more)

### Community 61 - "mutations.rs"
Cohesion: 0.12
Nodes (33): Action, Change, Completed, create(), editable(), Editor, EntryRow, msgpack_body() (+25 more)

### Community 63 - "DescriptionFields.tsx"
Cohesion: 0.13
Nodes (30): DescriptionInput, emptyDescriptions, hasSummaryLineBreak(), meterState(), overviewLimit, overviewProblem(), summaryLimit, summaryLineProblem (+22 more)

### Community 64 - "model/src/lib.rs"
Cohesion: 0.14
Nodes (32): ConflictingPageId, CreatePage, DocumentCrumb, DocumentHeader, EditSnapshot, Entry, enum_name(), GroupVersion (+24 more)

### Community 65 - "ui.spec.ts"
Cohesion: 0.13
Nodes (18): beginDrag(), book, box(), culture, documents, drag(), dropOnPane(), Harness (+10 more)

### Community 66 - "bookSearch.worker.ts"
Cohesion: 0.10
Nodes (31): BookSearchClient, BookSearchReply, BookSearchRequest, LinderaAnalyzer, readRevision(), Revision, search(), detail() (+23 more)

### Community 67 - "user"
Cohesion: 0.09
Nodes (46): reindex(), User, SharedStore, User, seed_sprites(), seed_sprites_with_fresh_keys(), app(), authentication_is_required_and_private_targets_are_indistinguishable() (+38 more)

### Community 68 - "Catalog"
Cohesion: 0.16
Nodes (11): Catalog, entry_segment(), EntryRow, Entry, From, HashSet, Item, Iterator (+3 more)

### Community 69 - "adapter.ts"
Cohesion: 0.15
Nodes (18): blockNode(), bodyToDoc(), inlineNodes(), makeTable(), readBlock(), readInline(), readRow(), readSection() (+10 more)

### Community 70 - "editor/schema.ts"
Cohesion: 0.15
Nodes (15): prosemirror-model, prosemirror-transform, Occurrence, occurrences(), repair(), anchored, cell, heading (+7 more)

### Community 71 - "editor-model.test.ts"
Cohesion: 0.14
Nodes (25): docToBody(), inlineCommand(), nextCell(), freshSlice(), copy(), fresh(), separateInlineCopies(), RichTextEditor() (+17 more)

### Community 72 - "dependencies"
Cohesion: 0.11
Nodes (19): dependencies, @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight (+11 more)

### Community 73 - "delivery.rs"
Cohesion: 0.19
Nodes (18): deliver(), drain(), EFFECT_WINDOW, lane(), LEASE_SECONDS, now_ms(), Pending, POLL (+10 more)

### Community 74 - "DocumentState"
Cohesion: 0.14
Nodes (34): DocumentState, book_revision(), book_view(), Capabilities, compat(), CompatQuery, dictionary_identity(), DictionaryIdentity (+26 more)

### Community 75 - "startHarness"
Cohesion: 0.20
Nodes (17): authorityBin, availablePort(), Backend, contentBin, editorTagBinary(), repo, startHarness(), close() (+9 more)

### Community 76 - "tests_move_entries.rs"
Cohesion: 0.16
Nodes (32): assert_empty_conflict(), assert_order(), body_limit_is_configured_independently_of_the_single_move_limit(), cas_retry_rejects_new_branch_conflicts_and_a_competing_source_reorder(), cas_retry_uses_new_ancestor_order_and_preserves_new_child_and_draft(), create_page(), cross_book_branches_persist_with_hidden_descendants_versions_urls_and_tag_assignments(), hidden_and_incoming_branch_id_collisions_are_sorted_and_leave_no_writes() (+24 more)

### Community 77 - "auth/src/tests.rs"
Cohesion: 0.07
Nodes (64): Auth, Inner, lookup_user(), Arc, FnOnce, HeaderMap, Option, Router (+56 more)

### Community 78 - "DocumentEvent"
Cohesion: 0.31
Nodes (7): DocumentEvent, EventType, queued_prefix(), JoinHandle, Kind, Option, SharedStore

### Community 79 - "hooks/tests/contract.rs"
Cohesion: 0.32
Nodes (11): competing_consumers(), document_batch(), event(), restart(), F, Fn, SharedStore, UnboundedSender (+3 more)

### Community 80 - "layout.ts"
Cohesion: 0.13
Nodes (30): canDrop(), canSplitPane(), DropTarget, Layout, maxNodeId(), Metrics, minimumSize(), moveLayout() (+22 more)

### Community 81 - "KeyWalk"
Cohesion: 0.17
Nodes (7): Block, Body, KeyWalk, KeyWalk<'a>, BTreeMap, Self, KeyOperation

### Community 82 - "seed.rs"
Cohesion: 0.24
Nodes (14): BTreeSet, StoredDescriptions, asset(), BookFixture, PageFixture, Entry, Option, Record (+6 more)

### Community 83 - "Projection"
Cohesion: 0.17
Nodes (17): Group, OrderRecord, Position, Projection, BTreeMap, Entry, EntryRow, HashMap (+9 more)

### Community 84 - "writer_app"
Cohesion: 0.18
Nodes (26): encode(), Serialize, editor_router(), Router, SharedStore, assert_writer_contract(), change(), header() (+18 more)

### Community 85 - "wasm.rs"
Cohesion: 0.13
Nodes (19): analyze_overview(), BookSearchSnapshot, decode(), decode_value(), encode_request(), encode_write(), JsAnalyzer, D (+11 more)

### Community 86 - "src/editor/DocumentEditor.tsx"
Cohesion: 0.07
Nodes (44): DocumentEditor(), notify(), save(), DocumentInformation(), EditorProps, histories, EditorTab(), CreateTagCommand (+36 more)

### Community 88 - "SearchDocument"
Cohesion: 0.10
Nodes (28): Condition, Evidence, Fragment, Proximity, Box, BTreeMap, Entry, Kind (+20 more)

### Community 89 - "editor-session.test.ts"
Cohesion: 0.14
Nodes (23): creationKey(), forgetPageCreation(), PageCreation, PageCreationStorageError, preparePageCreation(), readPageCreation(), submitPageCreation(), createPageCommand() (+15 more)

### Community 90 - "Transfer"
Cohesion: 0.11
Nodes (24): Ids, Library<'_>, ApiError, BTreeMap, Entry, EntryRow, Fn, HashSet (+16 more)

### Community 91 - "Field"
Cohesion: 0.15
Nodes (18): Analyzer, Candidate, distance(), Field, Lexicon, BTreeMap, Item, Iterator (+10 more)

### Community 92 - "document.rs"
Cohesion: 0.28
Nodes (17): Cell, Inline, inline_text(), internal_address(), internal_link(), LinkTarget, ListItem, NodeKey (+9 more)

### Community 93 - "verify_transfers"
Cohesion: 0.21
Nodes (29): book_copy_and_cut_on_fjall(), book_copy_and_cut_on_postgres(), COMMAND, confirmed_delete_racing_a_legacy_create_cannot_hide_the_new_subtree(), create_book(), create_book_and_local_tags_validate_and_store_descriptions(), create_checks_namespaces_receipts_and_clicked_targets(), create_tag() (+21 more)

### Community 94 - ".apply"
Cohesion: 0.17
Nodes (20): command(), Completed, CONFLICT, INVALID, Library, NewDocument, request_id(), revision() (+12 more)

### Community 95 - "catalog.rs"
Cohesion: 0.19
Nodes (15): decode(), owner_key(), read_row(), read_rows(), BTreeMap, Fn, FnOnce, Self (+7 more)

### Community 96 - "ContextMenu.tsx"
Cohesion: 0.15
Nodes (26): clamp(), ContextMenu(), cancelHover(), dismiss(), hover(), keyDown(), panelView(), position() (+18 more)

### Community 97 - "Store"
Cohesion: 0.29
Nodes (6): Option, Record, Send, Sync, Vec, Store

### Community 98 - "devDependencies"
Cohesion: 0.29
Nodes (7): devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom, typescript, vite

### Community 99 - "move_page"
Cohesion: 0.13
Nodes (18): Context, conflicting_ids(), move_page(), ApiResult, Fn, HashSet, Item, Option (+10 more)

### Community 100 - "Menu"
Cohesion: 0.15
Nodes (21): Component, config_first_screen_returns_to_management_and_ctrl_c_exits_everything(), editing_build_target_after_review_omits_irrelevant_options(), install_requires_a_new_destination_and_explicit_confirmation(), Job, Menu, Menu<'a>, navigate() (+13 more)

### Community 101 - "draftStore.ts"
Cohesion: 0.23
Nodes (16): database(), deleteOwner(), DraftCandidate, DraftRecord, expired(), forgetOwnerDrafts(), invalidateLocal(), localGenerations (+8 more)

### Community 102 - "Path"
Cohesion: 0.17
Nodes (25): Path, build(), check_dist(), copy_tree(), deploy(), publication_keeps_existing_release_and_removes_failed_stage(), publish_new(), replace_dist() (+17 more)

### Community 104 - "reader/types.ts"
Cohesion: 0.10
Nodes (30): createReaderApi(), Decoder, Kind, moveTreeEntry(), PageIdConflict, ReaderHttpError, DocumentContent(), DocumentNavigation (+22 more)

### Community 105 - "engine.rs"
Cohesion: 0.11
Nodes (22): boost(), Corpus, Corpus<'a>, excerpt(), Expr, MAX_DOCUMENTS, MAX_FRAGMENT_BYTES, MAX_FRAGMENTS (+14 more)

### Community 106 - "Memory"
Cohesion: 0.19
Nodes (6): Memory, BTreeMap, Mutex, Option, Record, Vec

### Community 107 - "tests/search.rs"
Cohesion: 0.20
Nodes (23): Term, doc(), request(), Option, an_expensive_scan_preserves_only_whole_documents(), anchored_regex_can_match_a_preprocessed_token_and_empty_boundaries(), bm25_keeps_inverse_frequency_across_plain_query_leaves(), bm25_uses_filtered_corpus_stats_length_and_token_frequency() (+15 more)

### Community 108 - "ApiError"
Cohesion: 0.20
Nodes (9): ApiError, .NOT_FOUND, From, IntoResponse, Self, StatusCode, Parts, Rejection (+1 more)

### Community 109 - "postgres_store_contract"
Cohesion: 0.54
Nodes (7): postgres_store_contract(), PgPool, SharedStore, verify_concurrent_commits(), verify_format_version(), verify_prefixes(), verify_rollback()

### Community 111 - "proximity.rs"
Cohesion: 0.16
Nodes (15): Edge, equal_products_choose_fewer_edges_and_propagate_that_distance(), factor(), paths_remain_reachable_when_the_output_strength_underflows(), PRIMES, HashMap, Option, Self (+7 more)

### Community 112 - "content/src/search_dictionary.rs"
Cohesion: 0.16
Nodes (17): AUTHORITY, COOKIES, dictionary(), get(), LOCAL, mirror_misses_forward_the_original_get(), mirror_requires_authority_head_for_each_hit(), ROUTE (+9 more)

### Community 113 - "delegations.rs"
Cohesion: 0.10
Nodes (23): AsHeaderName, Auth, DelegationSession, Grant, Grants, IssuedDelegation, MAX_GRANTS, MAX_SESSION_GRANTS (+15 more)

### Community 114 - "PausedWrite"
Cohesion: 0.20
Nodes (9): PausedWrite, Arc, Box, Notify, Option, Record, Send, Sync (+1 more)

### Community 117 - "projection.rs"
Cohesion: 0.19
Nodes (18): AssignedTags, assigned_tags(), collect(), json_space_left(), MAX_BODY_BYTES, MAX_BYTES, MAX_DOCUMENTS, MAX_FRAGMENTS (+10 more)

### Community 118 - "ReadingPane.tsx"
Cohesion: 0.12
Nodes (20): updateReadAddress(), InlineLink(), documentLink(), OpenDocumentLink, DocumentOverview(), emptyOverview, Measured, Measurement (+12 more)

### Community 119 - "Error"
Cohesion: 0.21
Nodes (11): Error, From, IntoResponse, deserialize_caption(), deserialize_object(), Heading, NonBlank, D (+3 more)

### Community 120 - "DictionaryAnalyzer"
Cohesion: 0.17
Nodes (13): asset(), router(), Arc, Method, Option, Response, State, StatusCode (+5 more)

### Community 121 - "plan.rs"
Cohesion: 0.16
Nodes (15): DEFAULT_LIMIT, Expr, FIELDS, MAX_QUERY_BYTES, MAX_TERMS, Method, methods(), Query (+7 more)

### Community 122 - "relevance.rs"
Cohesion: 0.20
Nodes (18): ASSETS, compare_mode(), compare_rank_and_latency(), ITERATIONS, legacy_top5(), LegacyRow, LIMIT, measure() (+10 more)

### Community 123 - "xtask/src/config.rs"
Cohesion: 0.17
Nodes (19): Certificates, check_output_paths(), Database, DEFAULT_DB_ENV, DEFAULT_DIR, generate(), generates_separate_configs_with_matching_limits(), leaves_existing_config_and_does_not_generate_a_partial_pair() (+11 more)

### Community 124 - "session.ts"
Cohesion: 0.09
Nodes (28): createEditorApi(), request(), Decode, EditorApi, EditorInputError, EditorWrite, Encode, belongsTo() (+20 more)

### Community 125 - "search_cache.rs"
Cohesion: 0.20
Nodes (17): AtomicUsize, Authority, CACHE_BYTES, each_cache_hit_requires_current_authority_version(), generation(), MAX_SNAPSHOT, read(), RETENTION (+9 more)

### Community 126 - "xtask/src/main.rs"
Cohesion: 0.18
Nodes (16): Cli, execute(), lock(), main(), parent(), PreviewAction, RollbackFailed, Display (+8 more)

### Community 127 - "process.rs"
Cohesion: 0.40
Nodes (5): CRASH_AFTER_EFFECT, delivery_worker(), restart(), run_worker(), WORKER

### Community 128 - "content/src/main.rs"
Cohesion: 0.18
Nodes (15): Config, api_error(), ApiError, DocumentLimits, FileConfig, is_editor_path(), proxy(), proxy_applies_the_larger_limit_only_to_document_writes() (+7 more)

### Community 129 - "lindera/src/lib.rs"
Cohesion: 0.20
Nodes (11): DICTIONARY_FILES, fingerprint(), fingerprints_binary_contents_and_ignores_unrelated_files(), ipadic_fingerprint(), load_error(), metadata(), open_component(), read_metadata() (+3 more)

### Community 130 - "Mapped"
Cohesion: 0.25
Nodes (10): Mapped, Item, Iterator, Option, Range, Self, Vec, Scalar (+2 more)

### Community 131 - "SnapshotCache"
Cohesion: 0.23
Nodes (8): Key, Arc, Mutex, Option, Self, SnapshotCache, Instant, VecDeque

### Community 132 - "editor-tag-search.spec.ts"
Cohesion: 0.17
Nodes (9): book, edited, entries, global, local, otherBook, shared, unassignable (+1 more)

### Community 133 - "Upstream"
Cohesion: 0.25
Nodes (8): Client, Upstream, DictionaryMirror, HeaderMap, Option, PathBuf, is_dictionary_asset(), Uri

### Community 134 - "DocumentHooks"
Cohesion: 0.25
Nodes (6): DocumentHooks, BTreeMap, F, Handler, Into, Self

### Community 135 - "move_entries"
Cohesion: 0.15
Nodes (22): EntryMove, INVALID, move_entries(), MovePlan, parent_of(), Root, ApiError, ApiResult (+14 more)

### Community 136 - "transport/src/lib.rs"
Cohesion: 0.13
Nodes (21): CertificateDer, ClientConfig, main(), main(), Self, certs(), client_tls(), default_document_limit() (+13 more)

### Community 137 - "Workspace.tsx"
Cohesion: 0.33
Nodes (4): narrowScreen, subscribeToWidth(), useNarrowScreen(), Workspace()

### Community 138 - "Recorded"
Cohesion: 0.53
Nodes (4): labeled_precision_at_one(), Recorded, BTreeMap, Vec

### Community 139 - "HeadingLevel"
Cohesion: 0.50
Nodes (3): HeadingLevel, From, u8

### Community 140 - "validate.py"
Cohesion: 0.53
Nodes (5): fragments(), descend(), key(), Validate labels against the checked-in sample and the read-only dictionary ZIPs., visit()

### Community 141 - "scripts"
Cohesion: 0.33
Nodes (6): scripts, build, build:wasm, test, test:book-search-browser, test:e2e

### Community 142 - "libraryCommand"
Cohesion: 0.14
Nodes (21): creationDescriptions(), EditorTagCreation(), create(), write(), documentUrl(), Address(), DocumentViewHeader(), kindLabel() (+13 more)

### Community 143 - "tui.rs"
Cohesion: 0.18
Nodes (15): control(), draw_choices(), draw_controls(), draw_input(), draw_page(), edit(), Failure, paste() (+7 more)

### Community 145 - "AuthConfig"
Cohesion: 0.15
Nodes (15): Address, AsyncSmtpTransport, AuthConfig, AuthConfigInput, email_hint(), Mailer, normalize_email(), Map (+7 more)

### Community 148 - "Config"
Cohesion: 0.40
Nodes (5): Args, Config, Option, PathBuf, SocketAddr

### Community 149 - "add_workshop"
Cohesion: 0.24
Nodes (16): add_workshop(), concurrent_create_and_other_group_reorder_retry_but_same_group_conflicts(), deeply_nested_pages_project_once_in_preorder(), groups_order_tree_search_and_tag_documents_after_reopen(), ids(), move_entry(), reorder_requires_one_bounded_named_message(), revision() (+8 more)

### Community 150 - "auth/api.ts"
Cohesion: 0.13
Nodes (14): Actions, AuthError, CreateChallenge, CreateProof, Flow, GetChallenge, GetProof, Method (+6 more)

### Community 151 - "Cookies"
Cohesion: 0.35
Nodes (7): Auth, creation_purpose(), Flow, Response, ensure_flow_live(), challenge_key(), Cookies

### Community 152 - "authority/src/main.rs"
Cohesion: 0.20
Nodes (11): Authority, Args, Authority, Command, Config, database_env(), Option, PathBuf (+3 more)

### Community 153 - "NotificationWidget.tsx"
Cohesion: 0.19
Nodes (7): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PopoverMode, useHoverClickPopover()

### Community 154 - "Batch"
Cohesion: 0.31
Nodes (6): insert(), Serialize, T, Stored<T>, Batch, Deref

### Community 155 - "private-library.spec.ts"
Cohesion: 0.23
Nodes (12): api(), authenticate(), Challenge, emailToken(), enroll(), Method, proof(), register() (+4 more)

### Community 156 - "Active"
Cohesion: 0.32
Nodes (6): Active, Flow, Option, Pre, Session, Stored

### Community 157 - "tests/overview.rs"
Cohesion: 0.18
Nodes (7): legacy_overview(), legacy_text_is_readable_and_remains_literal(), long_destinations_count_only_the_label_up_to_the_source_byte_limit(), NEW, OLD, only_rendered_internal_links_are_visited(), stored_oversized_legacy_overview_is_readable_and_searchable_in_full()

### Community 158 - "state.ts"
Cohesion: 0.24
Nodes (9): prosemirror-keymap, prosemirror-schema-list, prosemirror-state, prosemirror-view, codeBlockArrowKeys, identityPlugin, Props, sessions (+1 more)

### Community 159 - "run"
Cohesion: 0.31
Nodes (7): bracketed_paste(), RestoreTerminal, FnMut, Output, run(), run_job(), V

### Community 160 - ".accept"
Cohesion: 0.36
Nodes (7): changed(), restoreDraft(), equal(), fromSnapshot(), mergeTags(), normalizedTags(), tagChanges()

### Community 161 - "build"
Cohesion: 0.25
Nodes (7): Auth, build(), Empty, Response, Router, Self, StatusCode

### Community 162 - "remap_overview_links"
Cohesion: 0.28
Nodes (8): patch_destinations(), remap_overview_links(), BTreeMap, Node, Option, Uuid, copy_edits_only_resolved_link_destinations_and_retains_markup(), Options

### Community 163 - "DraftStore"
Cohesion: 0.25
Nodes (3): DraftStore, module, Window

### Community 164 - "options.spec.ts"
Cohesion: 0.25
Nodes (7): keyMethod, userOptions(), life, owner, bounds(), drag(), moveHandle()

### Community 165 - "fjall/src/lib.rs"
Cohesion: 0.29
Nodes (7): FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open(), prepare_directory(), RECORD_PREFIX, SharedStore

### Community 166 - "authorize"
Cohesion: 0.29
Nodes (7): authorize(), Auth, Request, Response, State, StatusCode, Next

### Community 167 - "verify_queued_expiry"
Cohesion: 0.40
Nodes (5): Future, Output, SharedStore, verify_contract(), verify_queued_expiry()

### Community 168 - "RelationWeights"
Cohesion: 0.50
Nodes (3): RelationWeights, Default, Self

## Knowledge Gaps
- **475 isolated node(s):** `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS`, `PREFIX`, `PRE_TTL` (+470 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 984 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **8 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `lindera/src/lib.rs`, `Mapped`, `Upstream`, `DocumentHooks`, `move_entries`, `transport/src/lib.rs`, `add_entry`, `Recorded`, `HeadingLevel`, `Preview`, `Block`, `index.rs`, `tui.rs`, `AuthConfig`, `choose_task`, `Wizard`, `Config`, `Auth`, `add_workshop`, `Cookies`, `authority/src/main.rs`, `Owner`, `Batch`, `parse_key`, `Active`, `.verify_assertion`, `tests/overview.rs`, `records.rs`, `ssdf/tests/contract.rs`, `remap_overview_links`, `router.rs`, `postgres/src/lib.rs`, `src/overview.rs`, `Account`, `Document`, `mcp.rs`, `mcp/tests.rs`, `mutations.rs`, `model/src/lib.rs`, `user`, `Catalog`, `delivery.rs`, `DocumentState`, `tests_move_entries.rs`, `auth/src/tests.rs`, `DocumentEvent`, `KeyWalk`, `seed.rs`, `Projection`, `wasm.rs`, `SearchDocument`, `Transfer`, `Field`, `document.rs`, `.apply`, `move_page`, `Menu`, `engine.rs`, `Memory`, `tests/search.rs`, `proximity.rs`, `content/src/search_dictionary.rs`, `delegations.rs`, `Error`, `DictionaryAnalyzer`, `plan.rs`, `relevance.rs`, `xtask/src/config.rs`, `search_cache.rs`?**
  _High betweenness centrality (0.640) - this node is a cross-community bridge._
- **Why does `Drop` connect `mcp/tests.rs` to `auth/src/tests.rs`, `run`?**
  _High betweenness centrality (0.457) - this node is a cross-community bridge._
- **Why does `Harness` connect `auth/src/tests.rs` to `String`, `mcp/tests.rs`?**
  _High betweenness centrality (0.430) - this node is a cross-community bridge._
- **What connects `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS` to the rest of the system?**
  _475 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `doc-nav.test.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.1396011396011396 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._