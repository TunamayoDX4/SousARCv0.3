# Graph Report - SousARC-v0.3-Implement  (2026-12-03)

## Corpus Check
- 310 files · ~191,049 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 32 file(s) not represented in the graph (top: .css 25, (none) 4, .toml 3)

## Summary
- 3747 nodes · 9683 edges · 158 communities (142 shown, 7 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 612 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `f7ff88bd`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- doc-nav.test.ts
- compilerOptions
- sousarc-v3-mock/package.json
- compilerOptions
- PageMain.tsx
- document.ts
- member
- .oxlintrc.json
- app/App.tsx
- sousarc-v3-mock/tsconfig.json
- Preview
- bindTooltipEvents
- ReviewPage.tsx
- AuthenticatorForms.tsx
- Vec
- index.rs
- reorderRows.test.ts
- choose_task
- Wizard
- fjall/src/lib.rs
- fjall/src/tests.rs
- Auth
- button
- Owner
- put
- auth-unit.test.ts
- String
- web/package.json
- Reader.tsx
- .verify_assertion
- Account.tsx
- records.rs
- ssdf/tests/contract.rs
- documentMenu.ts
- documents/types.ts
- router.rs
- msgpack.rs
- loadWorkshop.ts
- wasm.cjs
- compilerOptions
- Account
- sousarc-authority
- passkey.ts
- test-smtp.py
- EditorSession
- dev-certs.sh
- sousarc-v3-mock/playwright.config.ts
- wasm.sh script
- postgres/src/lib.rs
- Entry
- src/overview.rs
- NotificationWidget.tsx
- Account
- tree-move.spec.ts
- .new
- mcp.rs
- e2e/editor.spec.ts
- commands.ts
- mcp/tests.rs
- mutations.rs
- codeBlockView
- DescriptionFields.tsx
- model/src/lib.rs
- ui.spec.ts
- ReaderHttpError
- user
- Catalog
- adapter.ts
- editor/schema.ts
- editor-model.test.ts
- dependencies
- delivery.rs
- src/search.rs
- startHarness
- tests_move_entries.rs
- auth/src/tests.rs
- DocumentEvent
- hooks/tests/contract.rs
- layout.ts
- Document
- seed.rs
- Projection
- writer_app
- wasm.rs
- ReaderMenus.tsx
- SearchRequest
- session.ts
- Batch
- Term
- document.rs
- verify_transfers
- .apply
- decode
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
- SearchDocument
- ReadingPane.tsx
- LibraryResult
- DictionaryAnalyzer
- plan.rs
- relevance.rs
- xtask/src/config.rs
- UserOptions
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
- Analyzer
- Toolbar.tsx
- validate.py
- NonBlank
- src/App.tsx
- reader/DocumentContent.tsx
- AuthConfig
- parse_key
- auth/api.ts
- Cookies
- authority/src/main.rs
- Stored<T>
- Active
- Fixture
- routes
- build
- options.spec.ts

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
- `Fixture` --references--> `SearchRequest`  [EXTRACTED]
  web/tests/book-search-native.rs → crates/search/src/lib.rs

## Import Cycles
- 2-file cycle: `crates/search/src/lib.rs -> crates/search/src/profile.rs -> crates/search/src/lib.rs`

## Communities (158 total, 7 thin omitted)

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

### Community 6 - "member"
Cohesion: 0.14
Nodes (29): a_concurrent_reorder_of_either_group_rejects_the_move_atomically(), a_move_rechecks_descendant_ids_added_by_a_concurrent_create(), a_save_started_before_move_retries_with_effective_parent_and_preserves_a_concurrent_child(), Books, deep_cycle_and_simultaneous_opposite_moves_cannot_detach_a_subtree(), empty_conflict(), key(), legacy_tree_move_preserves_documents_and_restores_tag_assignments_after_reopen() (+21 more)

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
Cohesion: 0.12
Nodes (19): Method, AuthenticateForm(), submit(), AuthenticatorFormProps, Capabilities, CreateAuthenticatorForm(), submit(), formFields() (+11 more)

### Community 14 - "Vec"
Cohesion: 0.27
Nodes (8): HeadingLevel, push_body(), From, TryFrom, Vec, search_fields(), u8, SearchField

### Community 15 - "index.rs"
Cohesion: 0.17
Nodes (26): owner_key(), User, encoded_head(), ensure_current(), excerpt(), INDEXED_BYTES, IndexRow, prefix() (+18 more)

### Community 16 - "reorderRows.test.ts"
Cohesion: 0.06
Nodes (54): Navigation(), renderBranch(), toggle(), scopeLabels, dropTreeMove(), hasOrderGroup(), inBranch(), keyboardTreeMove() (+46 more)

### Community 17 - "choose_task"
Cohesion: 0.16
Nodes (15): BufRead, valid_env_name(), choose_task(), configure(), Dialog, Dialog<R, W>, Operation, Option (+7 more)

### Community 18 - "Wizard"
Cohesion: 0.07
Nodes (39): bracketed_paste(), control(), draw_choices(), draw_controls(), draw_input(), draw_page(), edit(), Failure (+31 more)

### Community 19 - "fjall/src/lib.rs"
Cohesion: 0.18
Nodes (15): encode_key(), FjallStore, FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open(), prepare_directory(), RECORD_PREFIX (+7 more)

### Community 20 - "fjall/src/tests.rs"
Cohesion: 0.22
Nodes (13): creates_private_directories_and_rejects_broad_permissions(), opens_exclusively(), oversized_key_aborts_batch(), rejects_unknown_or_missing_format(), reopens_committed_records(), satisfies_shared_contract(), tempdir(), writer_wait_checks_expiry() (+5 more)

### Community 21 - "Auth"
Cohesion: 0.13
Nodes (16): Auth, IssuedPre, IssuedSession, Limit, new_email_token(), Json, Response, Self (+8 more)

### Community 22 - "button"
Cohesion: 0.15
Nodes (35): account(), button(), chooseAccountAction(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness (+27 more)

### Community 23 - "Owner"
Cohesion: 0.18
Nodes (24): document(), document_header(), DocumentState, HeaderQuery, list_workshops(), msgpack(), Owner, router() (+16 more)

### Community 24 - "put"
Cohesion: 0.13
Nodes (31): advance(), put(), BodyGate, book_revision(), dictionary_capabilities_and_revisions_use_the_loaded_identity(), json_response(), post_search(), AtomicBool (+23 more)

### Community 25 - "auth-unit.test.ts"
Cohesion: 0.19
Nodes (14): AuthError, authOptions(), ConnectionError, RecoveryMethod, request(), AuthFlow, CredentialStep, readAuthFlow() (+6 more)

### Community 26 - "String"
Cohesion: 0.14
Nodes (6): claim(), Namespace, detail(), Option, Vec, String

### Community 27 - "web/package.json"
Cohesion: 0.09
Nodes (28): @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/state, @codemirror/view, lindera-wasm, prosemirror-commands, prosemirror-history (+20 more)

### Community 28 - "Reader.tsx"
Cohesion: 0.09
Nodes (70): releaseClosedEditorTabs(), clearReadAddress(), readAddress(), paneFor(), replaceNode(), splitPane(), followMovedDocuments(), navigateFromMenu() (+62 more)

### Community 29 - ".verify_assertion"
Cohesion: 0.17
Nodes (18): AsRef, Challenge, valid_webauthn_id(), argon2(), decode(), encode(), hash(), hash_secret() (+10 more)

### Community 30 - "Account.tsx"
Cohesion: 0.13
Nodes (12): apiMessages, errorMessage(), Screen, User, Authenticator, NewAuthenticator, EmailLink, categories (+4 more)

### Community 31 - "records.rs"
Cohesion: 0.11
Nodes (21): credential_indexes(), Binding, CAS_RETRIES, Challenge, CHALLENGE_TTL, credential_key(), EMAIL_TTL, EmailToken (+13 more)

### Community 32 - "ssdf/tests/contract.rs"
Cohesion: 0.09
Nodes (47): encode(), Vec, from_mock(), pack_with_limit(), Vec, unpack(), all_seven_documents_match_their_mock_and_keep_every_key(), copy_redirects_only_internal_document_keys_and_preserves_anchors() (+39 more)

### Community 33 - "documentMenu.ts"
Cohesion: 0.08
Nodes (27): EditorTagField(), editorTagOptions(), action(), CreateKind, documentMenu(), destinations(), kinds, LibraryCreateKind (+19 more)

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
Nodes (24): Account(), addAuthenticator(), captureLink(), enroll(), login(), logout(), navigate(), prepareAuthenticator() (+16 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.31
Nodes (13): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-lindera, sousarc-model, sousarc-postgres (+5 more)

### Community 42 - "passkey.ts"
Cohesion: 0.28
Nodes (16): makeCreationProof(), makeProof(), AuthInputError, decodeBase64Url(), encodeBase64Url(), signChallenge(), createPasskey(), creationOptions() (+8 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 44 - "EditorSession"
Cohesion: 0.08
Nodes (22): changed(), EditorSession, restoreDraft(), equal(), fromSnapshot(), loadError(), mergeTags(), normalizedTags() (+14 more)

### Community 50 - "postgres/src/lib.rs"
Cohesion: 0.15
Nodes (18): Cow, decode_key(), encode_key(), FORMAT_VERSION, GET, initialize(), open(), PgStore (+10 more)

### Community 51 - "Entry"
Cohesion: 0.08
Nodes (46): Client, Results, RunSearch, VisibleHit, parseSearchExpression(), conjunction(), disjunction(), operand() (+38 more)

### Community 52 - "src/overview.rs"
Cohesion: 0.08
Nodes (36): Arena, ChildRendering, analyze_overview(), analyze_overview_with_links(), patch_destinations(), remap_overview_links(), BTreeMap, Node (+28 more)

### Community 53 - "NotificationWidget.tsx"
Cohesion: 0.19
Nodes (7): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PopoverMode, useHoverClickPopover()

### Community 54 - "Account"
Cohesion: 0.10
Nodes (27): AuthenticationResult, CreateProof, GetProof, mldsa_challenge(), mldsa_ids(), passkeys(), Item, Iterator (+19 more)

### Community 55 - "tree-move.spec.ts"
Cohesion: 0.18
Nodes (20): entry(), loadWire(), postDocument(), tree(), wire(), splitLifeAndBook(), branch(), children() (+12 more)

### Community 56 - ".new"
Cohesion: 0.24
Nodes (16): a_global_tag_removed_during_save_is_revalidated_before_commit(), changes(), concurrent_tag_and_document_saves_publish_only_the_winning_batch(), edit(), Fixture, key(), EditSnapshot, Entry (+8 more)

### Community 57 - "mcp.rs"
Cohesion: 0.10
Nodes (38): auth_error(), DelegationRequest, initialize(), issue(), MAX_REQUEST_BYTES, MAX_SEARCH_RESPONSE_BYTES, Mcp, no_store() (+30 more)

### Community 58 - "e2e/editor.spec.ts"
Cohesion: 0.09
Nodes (46): article(), book, confirmPage(), createPath, edit(), editPath(), form(), Harness (+38 more)

### Community 59 - "commands.ts"
Cohesion: 0.15
Nodes (22): ancestor(), blankRow(), inlineCommand(), InlineMark, insertBlock(), insertCode, insertionPoint(), insertTable (+14 more)

### Community 60 - "mcp/tests.rs"
Cohesion: 0.07
Nodes (48): ALICE_HASH, ALICE_TOKEN, BOB_HASH, BOB_TOKEN, body(), BOOK, browser(), COOKIE (+40 more)

### Community 61 - "mutations.rs"
Cohesion: 0.12
Nodes (33): Action, Change, Completed, create(), editable(), Editor, EntryRow, msgpack_body() (+25 more)

### Community 62 - "codeBlockView"
Cohesion: 0.16
Nodes (11): @codemirror/language-data, @lezer/highlight, CodeBlock(), codeBlockView, codeChange(), enterCode(), renderCode(), codeLanguage() (+3 more)

### Community 63 - "DescriptionFields.tsx"
Cohesion: 0.13
Nodes (29): emptyDescriptions, hasSummaryLineBreak(), meterState(), overviewLimit, overviewProblem(), summaryLimit, summaryLineProblem, summaryProblem() (+21 more)

### Community 64 - "model/src/lib.rs"
Cohesion: 0.14
Nodes (32): ConflictingPageId, CreatePage, DocumentCrumb, DocumentHeader, EditSnapshot, Entry, enum_name(), GroupVersion (+24 more)

### Community 65 - "ui.spec.ts"
Cohesion: 0.13
Nodes (18): beginDrag(), book, box(), culture, documents, drag(), dropOnPane(), Harness (+10 more)

### Community 66 - "ReaderHttpError"
Cohesion: 0.12
Nodes (26): ReaderHttpError, BookSearchClient, BookSearchReply, BookSearchRequest, LinderaAnalyzer, readRevision(), Revision, search() (+18 more)

### Community 67 - "user"
Cohesion: 0.10
Nodes (43): SharedStore, User, seed_sprites(), seed_sprites_with_fresh_keys(), app(), authentication_is_required_and_private_targets_are_indistinguishable(), BOOK, CommitGate (+35 more)

### Community 68 - "Catalog"
Cohesion: 0.17
Nodes (12): Catalog, entry_segment(), EntryRow, Entry, From, HashSet, Item, Iterator (+4 more)

### Community 69 - "adapter.ts"
Cohesion: 0.12
Nodes (27): blockNode(), bodyToDoc(), docToBody(), inlineNodes(), makeTable(), readBlock(), readInline(), readRow() (+19 more)

### Community 70 - "editor/schema.ts"
Cohesion: 0.14
Nodes (18): prosemirror-model, anchored, cell, heading, key, keyed, linkIssue(), list (+10 more)

### Community 71 - "editor-model.test.ts"
Cohesion: 0.11
Nodes (26): prosemirror-transform, freshSlice(), copy(), fresh(), identityPlugin, Occurrence, occurrences(), repair() (+18 more)

### Community 72 - "dependencies"
Cohesion: 0.11
Nodes (19): dependencies, @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight (+11 more)

### Community 73 - "delivery.rs"
Cohesion: 0.19
Nodes (18): deliver(), drain(), EFFECT_WINDOW, lane(), LEASE_SECONDS, now_ms(), Pending, POLL (+10 more)

### Community 74 - "src/search.rs"
Cohesion: 0.15
Nodes (31): book_revision(), book_view(), Capabilities, compat(), CompatQuery, dictionary_identity(), DictionaryIdentity, json_error() (+23 more)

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
Nodes (28): canDrop(), canSplitPane(), DropTarget, Layout, maxNodeId(), Metrics, minimumSize(), moveLayout() (+20 more)

### Community 81 - "Document"
Cohesion: 0.15
Nodes (16): Block, Error, From, IntoResponse, Body, deserialize_caption(), deserialize_object(), Document (+8 more)

### Community 82 - "seed.rs"
Cohesion: 0.24
Nodes (14): BTreeSet, StoredDescriptions, asset(), BookFixture, PageFixture, Entry, Option, Record (+6 more)

### Community 83 - "Projection"
Cohesion: 0.17
Nodes (17): Group, OrderRecord, Position, Projection, BTreeMap, Entry, EntryRow, HashMap (+9 more)

### Community 84 - "writer_app"
Cohesion: 0.22
Nodes (22): editor_router(), Router, SharedStore, assert_writer_contract(), change(), header(), legacy_original_and_working_summaries_stay_plain_and_editable(), legacy_overviews_are_indexed_and_only_one_representative_is_returned() (+14 more)

### Community 85 - "wasm.rs"
Cohesion: 0.17
Nodes (15): analyze_overview(), BookSearchSnapshot, decode(), decode_value(), encode_request(), encode_write(), JsAnalyzer, Display (+7 more)

### Community 86 - "ReaderMenus.tsx"
Cohesion: 0.08
Nodes (43): creationDescriptions(), DescriptionInput, CreateTagCommand, EditorTagCreation(), create(), write(), EditorTagFieldProps, scopeLabels (+35 more)

### Community 88 - "SearchRequest"
Cohesion: 0.12
Nodes (21): Condition, Evidence, Fragment, RelationWeights, Box, BTreeMap, Default, Entry (+13 more)

### Community 89 - "session.ts"
Cohesion: 0.05
Nodes (58): DocumentEditor(), notify(), save(), EditorProps, histories, DraftStore, createEditorApi(), request() (+50 more)

### Community 90 - "Batch"
Cohesion: 0.13
Nodes (20): insert(), Serialize, WorkingEntry, WorkingVersion, Ids, Library<'_>, ApiError, BTreeMap (+12 more)

### Community 91 - "Term"
Cohesion: 0.14
Nodes (19): Prepared<'a>, Candidate, distance(), Field, Lexicon, BTreeMap, Item, Iterator (+11 more)

### Community 92 - "document.rs"
Cohesion: 0.15
Nodes (24): Block, Cell, Inline, inline_text(), internal_address(), internal_link(), KeyWalk, KeyWalk<'a> (+16 more)

### Community 93 - "verify_transfers"
Cohesion: 0.21
Nodes (29): book_copy_and_cut_on_fjall(), book_copy_and_cut_on_postgres(), COMMAND, confirmed_delete_racing_a_legacy_create_cannot_hide_the_new_subtree(), create_book(), create_book_and_local_tags_validate_and_store_descriptions(), create_checks_namespaces_receipts_and_clicked_targets(), create_tag() (+21 more)

### Community 94 - ".apply"
Cohesion: 0.17
Nodes (20): command(), Completed, CONFLICT, INVALID, Library, NewDocument, request_id(), revision() (+12 more)

### Community 95 - "decode"
Cohesion: 0.26
Nodes (11): decode(), read_row(), read_rows(), BTreeMap, Fn, FnOnce, Self, SharedStore (+3 more)

### Community 96 - "ContextMenu.tsx"
Cohesion: 0.08
Nodes (42): clamp(), ContextMenu(), cancelHover(), dismiss(), hover(), keyDown(), panelView(), position() (+34 more)

### Community 97 - "Store"
Cohesion: 0.26
Nodes (7): deadline_expired(), Option, Record, Send, Sync, Vec, Store

### Community 98 - "devDependencies"
Cohesion: 0.14
Nodes (13): devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom, typescript, vite, scripts (+5 more)

### Community 99 - "move_page"
Cohesion: 0.13
Nodes (18): Context, conflicting_ids(), move_page(), ApiResult, Fn, HashSet, Item, Option (+10 more)

### Community 100 - "Menu"
Cohesion: 0.15
Nodes (22): Component, config_first_screen_returns_to_management_and_ctrl_c_exits_everything(), editing_build_target_after_review_omits_irrelevant_options(), install_requires_a_new_destination_and_explicit_confirmation(), Job, Menu, Menu<'a>, navigate() (+14 more)

### Community 101 - "draftStore.ts"
Cohesion: 0.18
Nodes (17): database(), deleteOwner(), DraftCandidate, DraftRecord, expired(), forgetOwnerDrafts(), invalidateLocal(), localGenerations (+9 more)

### Community 102 - "Path"
Cohesion: 0.17
Nodes (26): Path, build(), check_dist(), copy_tree(), deploy(), publication_keeps_existing_release_and_removes_failed_stage(), publish_new(), replace_dist() (+18 more)

### Community 104 - "reader/types.ts"
Cohesion: 0.09
Nodes (30): EditorState, Decoder, Kind, moveTreeEntry(), PageIdConflict, Address(), DocumentViewHeader(), kindLabel() (+22 more)

### Community 105 - "engine.rs"
Cohesion: 0.10
Nodes (23): boost(), Corpus, Corpus<'a>, excerpt(), Expr, MAX_DOCUMENTS, MAX_FRAGMENT_BYTES, MAX_FRAGMENTS (+15 more)

### Community 106 - "Memory"
Cohesion: 0.19
Nodes (6): Memory, BTreeMap, Mutex, Option, Record, Vec

### Community 107 - "tests/search.rs"
Cohesion: 0.21
Nodes (22): doc(), request(), Option, an_expensive_scan_preserves_only_whole_documents(), anchored_regex_can_match_a_preprocessed_token_and_empty_boundaries(), bm25_keeps_inverse_frequency_across_plain_query_leaves(), bm25_uses_filtered_corpus_stats_length_and_token_frequency(), check() (+14 more)

### Community 108 - "ApiError"
Cohesion: 0.15
Nodes (13): ApiError, .NOT_FOUND, msgpack_bytes(), no_store(), Entry, From, IntoResponse, Response (+5 more)

### Community 109 - "postgres_store_contract"
Cohesion: 0.54
Nodes (7): postgres_store_contract(), PgPool, SharedStore, verify_concurrent_commits(), verify_format_version(), verify_prefixes(), verify_rollback()

### Community 111 - "proximity.rs"
Cohesion: 0.14
Nodes (18): Proximity, Edge, equal_products_choose_fewer_edges_and_propagate_that_distance(), factor(), paths_remain_reachable_when_the_output_strength_underflows(), PRIMES, rank_context(), Fn (+10 more)

### Community 112 - "content/src/search_dictionary.rs"
Cohesion: 0.16
Nodes (17): AUTHORITY, COOKIES, dictionary(), get(), LOCAL, mirror_misses_forward_the_original_get(), mirror_requires_authority_head_for_each_hit(), ROUTE (+9 more)

### Community 113 - "delegations.rs"
Cohesion: 0.10
Nodes (23): AsHeaderName, Auth, DelegationSession, Grant, Grants, IssuedDelegation, MAX_GRANTS, MAX_SESSION_GRANTS (+15 more)

### Community 114 - "PausedWrite"
Cohesion: 0.20
Nodes (9): PausedWrite, Arc, Box, Notify, Option, Record, Send, Sync (+1 more)

### Community 117 - "SearchDocument"
Cohesion: 0.18
Nodes (19): AssignedTags, assigned_tags(), collect(), json_space_left(), MAX_BODY_BYTES, MAX_BYTES, MAX_DOCUMENTS, MAX_FRAGMENTS (+11 more)

### Community 118 - "ReadingPane.tsx"
Cohesion: 0.08
Nodes (34): DocumentInformation(), ReaderPayload, readerRoutes, updateReadAddress(), DocumentOverview(), emptyOverview, Measured, Measurement (+26 more)

### Community 119 - "LibraryResult"
Cohesion: 0.33
Nodes (9): DeletedItem, LibraryCommand, LibraryResult, Entry, Option, Vec, Workshop, TransferMode (+1 more)

### Community 120 - "DictionaryAnalyzer"
Cohesion: 0.16
Nodes (14): asset(), router(), Arc, Method, Option, Response, State, StatusCode (+6 more)

### Community 121 - "plan.rs"
Cohesion: 0.16
Nodes (15): DEFAULT_LIMIT, Expr, FIELDS, MAX_QUERY_BYTES, MAX_TERMS, Method, methods(), Query (+7 more)

### Community 122 - "relevance.rs"
Cohesion: 0.20
Nodes (18): ASSETS, compare_mode(), compare_rank_and_latency(), ITERATIONS, legacy_top5(), LegacyRow, LIMIT, measure() (+10 more)

### Community 123 - "xtask/src/config.rs"
Cohesion: 0.17
Nodes (19): Certificates, check_output_paths(), Database, DEFAULT_DB_ENV, DEFAULT_DIR, generate(), generates_separate_configs_with_matching_limits(), leaves_existing_config_and_does_not_generate_a_partial_pair() (+11 more)

### Community 124 - "UserOptions"
Cohesion: 0.32
Nodes (4): validateDisplayName(), UserOptions(), run(), saveProfile()

### Community 125 - "search_cache.rs"
Cohesion: 0.20
Nodes (17): AtomicUsize, Authority, CACHE_BYTES, each_cache_hit_requires_current_authority_version(), generation(), MAX_SNAPSHOT, read(), RETENTION (+9 more)

### Community 126 - "xtask/src/main.rs"
Cohesion: 0.20
Nodes (14): Cli, execute(), lock(), main(), PreviewAction, RollbackFailed, Display, File (+6 more)

### Community 127 - "process.rs"
Cohesion: 0.40
Nodes (5): CRASH_AFTER_EFFECT, delivery_worker(), restart(), run_worker(), WORKER

### Community 128 - "content/src/main.rs"
Cohesion: 0.13
Nodes (20): Config, api_error(), ApiError, Args, Config, DocumentLimits, FileConfig, is_editor_path() (+12 more)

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
Cohesion: 0.29
Nodes (7): Client, Upstream, DictionaryMirror, HeaderMap, Option, PathBuf, Uri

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

### Community 138 - "Analyzer"
Cohesion: 0.26
Nodes (8): Analyzer, Token, labeled_precision_at_one(), Recorded, BTreeMap, Vec, BadAnalyzer, Vec

### Community 139 - "Toolbar.tsx"
Cohesion: 0.15
Nodes (20): headingCommand(), linkCommand(), selectedLink(), headings, navigateControls(), revealControl(), Toolbar(), dispatch() (+12 more)

### Community 140 - "validate.py"
Cohesion: 0.53
Nodes (5): fragments(), descend(), key(), Validate labels against the checked-in sample and the read-only dictionary ZIPs., visit()

### Community 141 - "NonBlank"
Cohesion: 0.50
Nodes (3): Heading, NonBlank, HeadingLevel

### Community 143 - "reader/DocumentContent.tsx"
Cohesion: 0.22
Nodes (13): DocumentContent(), DocumentNavigation, InlineLink(), renderBlock(), renderBlocks(), renderInline(), renderRow(), documentLink() (+5 more)

### Community 145 - "AuthConfig"
Cohesion: 0.15
Nodes (15): Address, AsyncSmtpTransport, AuthConfig, AuthConfigInput, email_hint(), Mailer, normalize_email(), Map (+7 more)

### Community 149 - "parse_key"
Cohesion: 0.19
Nodes (23): encode(), parse_key(), Serialize, add_entry(), add_workshop(), update_replays_a_receipt_written_before_descriptions(), library_receipt_inputs_keep_the_pre_description_wire_encoding(), concurrent_create_and_other_group_reorder_retry_but_same_group_conflicts() (+15 more)

### Community 150 - "auth/api.ts"
Cohesion: 0.12
Nodes (17): Actions, AuthenticationPurpose, CreateChallenge, CreateProof, CreationPurpose, Flow, GetChallenge, GetProof (+9 more)

### Community 151 - "Cookies"
Cohesion: 0.35
Nodes (7): Auth, creation_purpose(), Flow, Response, ensure_flow_live(), challenge_key(), Cookies

### Community 152 - "authority/src/main.rs"
Cohesion: 0.12
Nodes (18): Authority, Args, Authority, authorize(), Command, Config, database_env(), Auth (+10 more)

### Community 154 - "Stored<T>"
Cohesion: 0.43
Nodes (3): T, Stored<T>, Deref

### Community 156 - "Active"
Cohesion: 0.32
Nodes (6): Active, Flow, Option, Pre, Session, Stored

### Community 157 - "Fixture"
Cohesion: 0.40
Nodes (4): Fixture, main(), Box, Vec

### Community 161 - "build"
Cohesion: 0.25
Nodes (7): Auth, build(), Empty, Response, Router, Self, StatusCode

### Community 164 - "options.spec.ts"
Cohesion: 0.29
Nodes (6): keyMethod, userOptions(), owner, bounds(), drag(), moveHandle()

## Knowledge Gaps
- **488 isolated node(s):** `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS`, `PREFIX`, `PRE_TTL` (+483 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1000 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **7 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `content/src/main.rs`, `lindera/src/lib.rs`, `Mapped`, `Upstream`, `DocumentHooks`, `move_entries`, `transport/src/lib.rs`, `member`, `Analyzer`, `Preview`, `NonBlank`, `Vec`, `index.rs`, `AuthConfig`, `choose_task`, `Wizard`, `Auth`, `parse_key`, `Cookies`, `authority/src/main.rs`, `Owner`, `put`, `Active`, `.verify_assertion`, `records.rs`, `ssdf/tests/contract.rs`, `router.rs`, `postgres/src/lib.rs`, `src/overview.rs`, `Account`, `.new`, `mcp.rs`, `mcp/tests.rs`, `mutations.rs`, `model/src/lib.rs`, `user`, `Catalog`, `delivery.rs`, `src/search.rs`, `tests_move_entries.rs`, `auth/src/tests.rs`, `DocumentEvent`, `seed.rs`, `Projection`, `wasm.rs`, `SearchRequest`, `Batch`, `Term`, `document.rs`, `.apply`, `move_page`, `Menu`, `engine.rs`, `Memory`, `tests/search.rs`, `proximity.rs`, `content/src/search_dictionary.rs`, `delegations.rs`, `SearchDocument`, `LibraryResult`, `DictionaryAnalyzer`, `plan.rs`, `relevance.rs`, `xtask/src/config.rs`, `search_cache.rs`?**
  _High betweenness centrality (0.638) - this node is a cross-community bridge._
- **Why does `Drop` connect `mcp/tests.rs` to `Wizard`, `auth/src/tests.rs`?**
  _High betweenness centrality (0.451) - this node is a cross-community bridge._
- **Why does `Harness` connect `auth/src/tests.rs` to `String`, `mcp/tests.rs`?**
  _High betweenness centrality (0.427) - this node is a cross-community bridge._
- **What connects `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS` to the rest of the system?**
  _488 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `doc-nav.test.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.1396011396011396 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._