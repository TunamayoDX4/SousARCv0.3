# Graph Report - SousARC-v0.3-Implement  (2026-12-03)

## Corpus Check
- 300 files · ~180,706 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 32 file(s) not represented in the graph (top: .css 25, (none) 4, .toml 3)

## Summary
- 3590 nodes · 9266 edges · 151 communities (134 shown, 8 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 583 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `79a76498`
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
- AuthenticatorForms.tsx
- Block
- index.rs
- useTreeReorder
- choose_task
- Wizard
- fjall/src/lib.rs
- fjall/src/tests.rs
- Cookies
- button
- DocumentState
- put
- Account.tsx
- String
- web/package.json
- Reader.tsx
- .verify_assertion
- keyFile.ts
- records.rs
- ssdf/tests/contract.rs
- reader/DocumentContent.tsx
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
- searchSettings.ts
- src/overview.rs
- WindowFrame
- .stage_credential
- tree-move.spec.ts
- .new
- mcp.rs
- e2e/editor.spec.ts
- commands.ts
- mcp/tests.rs
- parse_key
- codeBlockView
- src/editor/DocumentEditor.tsx
- model/src/lib.rs
- ui.spec.ts
- PaneSearch.tsx
- user
- Catalog
- adapter.ts
- editor/schema.ts
- editor-model.test.ts
- dependencies
- delivery.rs
- src/search.rs
- startHarness
- SplitLayout
- auth/src/tests.rs
- DocumentEvent
- hooks/tests/contract.rs
- rename
- Document
- seed.rs
- Projection
- writer_app
- wasm.rs
- Entry
- SearchRequest
- session.ts
- Batch
- Field
- document.rs
- verify_transfers
- .apply
- catalog.rs
- ContextMenu.tsx
- Store
- devDependencies
- suspended_tags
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
- Error
- DictionaryAnalyzer
- plan.rs
- relevance.rs
- xtask/src/config.rs
- TabDragSurface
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
- contextMenuAnchor
- msgpack_bytes
- Workspace.tsx
- Recorded
- search_fields
- validate.py
- scripts
- restoreTabs
- Fixture
- routes
- Config
- LibraryResult
- Stored<T>

## God Nodes (most connected - your core abstractions)
1. `Reader()` - 59 edges
2. `Batch` - 49 edges
3. `Catalog` - 45 edges
4. `Entry` - 43 edges
5. `parse_key()` - 41 edges
6. `EditorSession` - 41 edges
7. `user()` - 37 edges
8. `writer_app()` - 36 edges
9. `Account()` - 36 edges
10. `Namespace` - 33 edges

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

## Communities (151 total, 8 thin omitted)

### Community 0 - "doc-nav.test.ts"
Cohesion: 0.15
Nodes (18): DocTree(), DocTreeProps, createDocumentTree(), appendPage(), createDocumentIndex(), appendPage(), documentKey(), tagKey() (+10 more)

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
Cohesion: 0.16
Nodes (14): DocumentRow, DocumentViewer(), DocumentTarget, useDocumentSource(), DocumentEditor(), drop(), paste(), formatGroups (+6 more)

### Community 5 - "document.ts"
Cohesion: 0.46
Nodes (13): children(), loadDocument(), NodeParser, parseBlock(), parseCell(), parseDocument(), parseInline(), parseItem() (+5 more)

### Community 6 - "add_entry"
Cohesion: 0.10
Nodes (47): add_entry(), add_workshop(), a_concurrent_reorder_of_either_group_rejects_the_move_atomically(), a_move_rechecks_descendant_ids_added_by_a_concurrent_create(), a_save_started_before_move_retries_with_effective_parent_and_preserves_a_concurrent_child(), Books, deep_cycle_and_simultaneous_opposite_moves_cannot_detach_a_subtree(), empty_conflict() (+39 more)

### Community 7 - ".oxlintrc.json"
Cohesion: 0.33
Nodes (5): plugins, rules, react/only-export-components, react/rules-of-hooks, $schema

### Community 8 - "app/App.tsx"
Cohesion: 0.13
Nodes (12): App(), DocNav(), DocNavProps, workshopAssetUrls, WorkshopDocuments, DocumentSource, useWorkshopSource(), PageFooter() (+4 more)

### Community 10 - "Preview"
Cohesion: 0.18
Nodes (8): Config, Content, execute(), Preview, PathBuf, TempDir, Unit, UNITS

### Community 11 - "bindTooltipEvents"
Cohesion: 0.08
Nodes (36): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PageHeader(), bindTooltipEvents(), cancelTimers() (+28 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.05
Nodes (57): previousAnchors, reviews, FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries() (+49 more)

### Community 13 - "AuthenticatorForms.tsx"
Cohesion: 0.08
Nodes (21): Method, User, Authenticator, AuthenticatorFormProps, Capabilities, idPattern, KeyDownload(), keyVerificationMessages (+13 more)

### Community 14 - "Block"
Cohesion: 0.22
Nodes (15): Block, Cell, Inline, KeyWalk, KeyWalk<'a>, ListItem, NodeKey, Row (+7 more)

### Community 15 - "index.rs"
Cohesion: 0.20
Nodes (22): encoded_head(), ensure_current(), excerpt(), INDEXED_BYTES, IndexRow, prefix(), read_excerpt(), rebuild() (+14 more)

### Community 16 - "useTreeReorder"
Cohesion: 0.11
Nodes (30): Navigation(), renderBranch(), toggle(), scopeLabels, hasOrderGroup(), parentPath(), Placement, ReorderRow (+22 more)

### Community 17 - "choose_task"
Cohesion: 0.16
Nodes (15): BufRead, valid_env_name(), choose_task(), configure(), Dialog, Dialog<R, W>, Operation, Option (+7 more)

### Community 18 - "Wizard"
Cohesion: 0.07
Nodes (40): Command, bracketed_paste(), control(), draw_choices(), draw_controls(), draw_input(), draw_page(), edit() (+32 more)

### Community 19 - "fjall/src/lib.rs"
Cohesion: 0.18
Nodes (15): encode_key(), FjallStore, FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open(), prepare_directory(), RECORD_PREFIX (+7 more)

### Community 20 - "fjall/src/tests.rs"
Cohesion: 0.42
Nodes (8): creates_private_directories_and_rejects_broad_permissions(), opens_exclusively(), oversized_key_aborts_batch(), rejects_unknown_or_missing_format(), reopens_committed_records(), satisfies_shared_contract(), tempdir(), writer_wait_checks_expiry()

### Community 21 - "Cookies"
Cohesion: 0.14
Nodes (19): Auth, ensure_flow_live(), IssuedPre, IssuedSession, Limit, new_email_token(), Flow, Json (+11 more)

### Community 22 - "button"
Cohesion: 0.14
Nodes (37): account(), button(), chooseAccountAction(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness (+29 more)

### Community 23 - "DocumentState"
Cohesion: 0.24
Nodes (21): document(), document_header(), DocumentState, HeaderQuery, list_workshops(), msgpack(), Owner, router() (+13 more)

### Community 24 - "put"
Cohesion: 0.13
Nodes (30): advance(), put(), BodyGate, book_revision(), dictionary_capabilities_and_revisions_use_the_loaded_identity(), json_response(), post_search(), AtomicBool (+22 more)

### Community 25 - "Account.tsx"
Cohesion: 0.10
Nodes (29): captureLink(), apiMessages, Screen, Actions, AuthError, authOptions(), ConnectionError, CreateChallenge (+21 more)

### Community 27 - "web/package.json"
Cohesion: 0.10
Nodes (23): @codemirror/commands, @codemirror/lang-markdown, @codemirror/state, @codemirror/view, lindera-wasm, prosemirror-commands, prosemirror-history, prosemirror-keymap (+15 more)

### Community 28 - "Reader.tsx"
Cohesion: 0.06
Nodes (95): readAddress(), canDrop(), canSplitPane(), DropTarget, Edge, Layout, maxNodeId(), Metrics (+87 more)

### Community 29 - ".verify_assertion"
Cohesion: 0.13
Nodes (24): AsRef, Challenge, credential_indexes(), valid_webauthn_id(), argon2(), decode(), encode(), hash() (+16 more)

### Community 30 - "keyFile.ts"
Cohesion: 0.17
Nodes (19): makeCreationProof(), makeProof(), AuthenticationPurpose, AuthInputError, CreationPurpose, KeyChallenge, AuthenticateForm(), submit() (+11 more)

### Community 31 - "records.rs"
Cohesion: 0.12
Nodes (26): Active, Option, Account, Binding, CAS_RETRIES, Challenge, CHALLENGE_TTL, ChallengeState (+18 more)

### Community 32 - "ssdf/tests/contract.rs"
Cohesion: 0.12
Nodes (37): encode(), Vec, all_seven_documents_match_their_mock_and_keep_every_key(), copy_redirects_only_internal_document_keys_and_preserves_anchors(), depth_body(), editor_tags_use_boolean_records_and_optional_named_arrays(), import(), internal_links_visit_typed_nodes_at_every_depth() (+29 more)

### Community 33 - "reader/DocumentContent.tsx"
Cohesion: 0.22
Nodes (13): DocumentContent(), DocumentNavigation, InlineLink(), renderBlock(), renderBlocks(), renderInline(), renderRow(), documentLink() (+5 more)

### Community 34 - "documents/types.ts"
Cohesion: 0.22
Nodes (13): DocumentContent(), renderBlock(), renderInline(), renderRow(), BlockNode, BookTag, DocumentBody, HeadingLevel (+5 more)

### Community 35 - "router.rs"
Cohesion: 0.07
Nodes (39): AsHeaderName, Auth, build(), cookie_hash(), CredentialsStart, deserialize_present(), EmailConfirmation, Empty (+31 more)

### Community 36 - "msgpack.rs"
Cohesion: 0.26
Nodes (14): array(), ARRAY_FIELDS, check_value(), is_array(), is_map(), marker(), MAX_DEPTH, object() (+6 more)

### Community 37 - "loadWorkshop.ts"
Cohesion: 0.45
Nodes (11): fetchJson(), readArray(), readString(), readText(), loadWorkshop(), register(), visitPage(), parseBook() (+3 more)

### Community 38 - "wasm.cjs"
Cohesion: 0.10
Nodes (18): { analyze_overview, decode, encode_write, summary_units }, anchors, assert, bad, badLink, cycle, fixtures, incompleteMove (+10 more)

### Community 39 - "compilerOptions"
Cohesion: 0.17
Nodes (11): compilerOptions, allowImportingTsExtensions, jsx, lib, module, moduleResolution, noEmit, skipLibCheck (+3 more)

### Community 40 - "Account"
Cohesion: 0.16
Nodes (23): App(), Account(), addAuthenticator(), enroll(), login(), logout(), navigate(), prepareAuthenticator() (+15 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.31
Nodes (13): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-lindera, sousarc-model, sousarc-postgres (+5 more)

### Community 42 - "passkey.ts"
Cohesion: 0.36
Nodes (12): decodeBase64Url(), encodeBase64Url(), createPasskey(), creationOptions(), credentialJSON(), decodeDescriptor(), decodeExtensions(), encodeExtensionResult() (+4 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 44 - "EditorSession"
Cohesion: 0.09
Nodes (24): belongsTo(), changed(), draftCandidates(), EditorSession, restoreDraft(), equal(), fromSnapshot(), loadError() (+16 more)

### Community 50 - "postgres/src/lib.rs"
Cohesion: 0.15
Nodes (18): Cow, decode_key(), encode_key(), FORMAT_VERSION, GET, initialize(), open(), PgStore (+10 more)

### Community 51 - "searchSettings.ts"
Cohesion: 0.10
Nodes (35): VisibleHit, parseSearchExpression(), conjunction(), disjunction(), operand(), scopes, SearchForm(), update() (+27 more)

### Community 52 - "src/overview.rs"
Cohesion: 0.08
Nodes (36): Arena, ChildRendering, analyze_overview(), analyze_overview_with_links(), patch_destinations(), remap_overview_links(), BTreeMap, Node (+28 more)

### Community 53 - "WindowFrame"
Cohesion: 0.22
Nodes (12): place(), raise(), removeFloating(), WindowFrame(), activate(), cancel(), dragWindow(), escape() (+4 more)

### Community 54 - ".stage_credential"
Cohesion: 0.10
Nodes (25): AuthenticationResult, Auth, CreateProof, creation_purpose(), GetProof, mldsa_challenge(), mldsa_ids(), passkeys() (+17 more)

### Community 55 - "tree-move.spec.ts"
Cohesion: 0.21
Nodes (15): createPath, entry(), life, owner, tree(), watchMoveFeedback(), splitLifeAndBook(), branch() (+7 more)

### Community 56 - ".new"
Cohesion: 0.16
Nodes (22): a_global_tag_removed_during_save_is_revalidated_before_commit(), changes(), concurrent_tag_and_document_saves_publish_only_the_winning_batch(), edit(), Fixture, key(), EditSnapshot, Entry (+14 more)

### Community 57 - "mcp.rs"
Cohesion: 0.10
Nodes (38): auth_error(), DelegationRequest, initialize(), issue(), MAX_REQUEST_BYTES, MAX_SEARCH_RESPONSE_BYTES, Mcp, no_store() (+30 more)

### Community 58 - "e2e/editor.spec.ts"
Cohesion: 0.10
Nodes (42): article(), book, confirmPage(), editPath(), form(), Harness, header(), loadWire() (+34 more)

### Community 59 - "commands.ts"
Cohesion: 0.16
Nodes (27): prosemirror-state, prosemirror-view, ancestor(), blankRow(), headingCommand(), insertBlock(), insertCode, insertionPoint() (+19 more)

### Community 60 - "mcp/tests.rs"
Cohesion: 0.11
Nodes (35): ALICE_HASH, ALICE_TOKEN, BOB_HASH, BOB_TOKEN, body(), BOOK, browser(), COOKIE (+27 more)

### Community 61 - "parse_key"
Cohesion: 0.10
Nodes (40): parse_key(), Action, Change, Completed, create(), editable(), Editor, EntryRow (+32 more)

### Community 62 - "codeBlockView"
Cohesion: 0.14
Nodes (13): @codemirror/language, @codemirror/language-data, @lezer/highlight, CodeBlock(), codeBlockView, codeChange(), enterCode(), renderCode() (+5 more)

### Community 63 - "src/editor/DocumentEditor.tsx"
Cohesion: 0.11
Nodes (36): emptyDescriptions, hasSummaryLineBreak(), meterState(), overviewLimit, overviewProblem(), summaryLimit, summaryLineProblem, summaryProblem() (+28 more)

### Community 64 - "model/src/lib.rs"
Cohesion: 0.15
Nodes (28): ConflictingPageId, CreatePage, DocumentCrumb, DocumentHeader, EditSnapshot, Entry, enum_name(), GroupVersion (+20 more)

### Community 65 - "ui.spec.ts"
Cohesion: 0.11
Nodes (22): keyMethod, userOptions(), beginDrag(), book, box(), confirmRegistrationEmail(), culture, documents (+14 more)

### Community 66 - "PaneSearch.tsx"
Cohesion: 0.09
Nodes (37): BookSearchClient, BookSearchReply, BookSearchRequest, LinderaAnalyzer, readRevision(), Revision, search(), detail() (+29 more)

### Community 67 - "user"
Cohesion: 0.10
Nodes (44): reindex(), User, SharedStore, User, seed_sprites(), seed_sprites_with_fresh_keys(), app(), authentication_is_required_and_private_targets_are_indistinguishable() (+36 more)

### Community 68 - "Catalog"
Cohesion: 0.17
Nodes (13): Catalog, entry_segment(), EntryRow, Entry, From, HashSet, Item, Iterator (+5 more)

### Community 69 - "adapter.ts"
Cohesion: 0.15
Nodes (19): blockNode(), bodyToDoc(), inlineNodes(), makeTable(), readBlock(), readInline(), readRow(), readSection() (+11 more)

### Community 70 - "editor/schema.ts"
Cohesion: 0.12
Nodes (19): prosemirror-model, prosemirror-transform, identityPlugin, Occurrence, occurrences(), repair(), separateInlineCopies(), anchored (+11 more)

### Community 71 - "editor-model.test.ts"
Cohesion: 0.17
Nodes (21): docToBody(), freshSlice(), copy(), fresh(), RichTextEditor(), newKey(), createEditorState(), allKeys() (+13 more)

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

### Community 76 - "SplitLayout"
Cohesion: 0.15
Nodes (17): flexible, ResizeGesture, SplitLayout(), measurePair(), minimum(), moveResize(), paneSize(), resize() (+9 more)

### Community 77 - "auth/src/tests.rs"
Cohesion: 0.05
Nodes (79): Address, AsyncSmtpTransport, AuthConfig, AuthConfigInput, email_hint(), Mailer, normalize_email(), Map (+71 more)

### Community 78 - "DocumentEvent"
Cohesion: 0.31
Nodes (7): DocumentEvent, EventType, queued_prefix(), JoinHandle, Kind, Option, SharedStore

### Community 79 - "hooks/tests/contract.rs"
Cohesion: 0.32
Nodes (11): competing_consumers(), document_batch(), event(), restart(), F, Fn, SharedStore, UnboundedSender (+3 more)

### Community 81 - "Document"
Cohesion: 0.29
Nodes (5): Block, Body, Document, Deserialize, Self

### Community 82 - "seed.rs"
Cohesion: 0.24
Nodes (14): BTreeSet, StoredDescriptions, asset(), BookFixture, PageFixture, Entry, Option, Record (+6 more)

### Community 83 - "Projection"
Cohesion: 0.05
Nodes (55): Authority, CertificateDer, ClientConfig, Args, Authority, authorize(), Config, database_env() (+47 more)

### Community 84 - "writer_app"
Cohesion: 0.18
Nodes (26): encode(), Serialize, editor_router(), Router, SharedStore, assert_writer_contract(), change(), header() (+18 more)

### Community 85 - "wasm.rs"
Cohesion: 0.17
Nodes (15): analyze_overview(), BookSearchSnapshot, decode(), decode_value(), encode_request(), encode_write(), JsAnalyzer, Display (+7 more)

### Community 86 - "Entry"
Cohesion: 0.06
Nodes (54): creationDescriptions(), CreateTagCommand, EditorTagCreation(), create(), write(), EditorTagField(), EditorTagFieldProps, editorTagOptions() (+46 more)

### Community 88 - "SearchRequest"
Cohesion: 0.09
Nodes (26): Condition, Evidence, Fragment, RelationWeights, Box, BTreeMap, Default, Entry (+18 more)

### Community 89 - "session.ts"
Cohesion: 0.06
Nodes (54): DescriptionInput, DraftStore, Decode, EditorApi, EditorInputError, EditorWrite, Encode, creationKey() (+46 more)

### Community 90 - "Batch"
Cohesion: 0.13
Nodes (18): insert(), Serialize, Ids, Library<'_>, ApiError, BTreeMap, Entry, EntryRow (+10 more)

### Community 91 - "Field"
Cohesion: 0.14
Nodes (18): Analyzer, Candidate, distance(), Field, Lexicon, BTreeMap, Item, Iterator (+10 more)

### Community 92 - "document.rs"
Cohesion: 0.25
Nodes (13): Heading, internal_address(), internal_link(), LinkTarget, NonBlank, remapped_link(), FnMut, TryFrom (+5 more)

### Community 93 - "verify_transfers"
Cohesion: 0.21
Nodes (29): book_copy_and_cut_on_fjall(), book_copy_and_cut_on_postgres(), COMMAND, confirmed_delete_racing_a_legacy_create_cannot_hide_the_new_subtree(), create_book(), create_book_and_local_tags_validate_and_store_descriptions(), create_checks_namespaces_receipts_and_clicked_targets(), create_tag() (+21 more)

### Community 94 - ".apply"
Cohesion: 0.17
Nodes (20): command(), Completed, CONFLICT, INVALID, Library, NewDocument, request_id(), revision() (+12 more)

### Community 95 - "catalog.rs"
Cohesion: 0.19
Nodes (15): claim(), decode(), owner_key(), read_row(), read_rows(), BTreeMap, Fn, FnOnce (+7 more)

### Community 96 - "ContextMenu.tsx"
Cohesion: 0.21
Nodes (20): clamp(), ContextMenu(), cancelHover(), dismiss(), hover(), keyDown(), panelView(), position() (+12 more)

### Community 97 - "Store"
Cohesion: 0.24
Nodes (7): deadline_expired(), Option, Record, Send, Sync, Vec, Store

### Community 98 - "devDependencies"
Cohesion: 0.29
Nodes (7): devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom, typescript, vite

### Community 99 - "suspended_tags"
Cohesion: 0.33
Nodes (8): Context, conflicting_ids(), HashSet, SharedStore, Uuid, Vec, suspended_tags(), SuspendedTag

### Community 100 - "Menu"
Cohesion: 0.16
Nodes (21): config_first_screen_returns_to_management_and_ctrl_c_exits_everything(), editing_build_target_after_review_omits_irrelevant_options(), install_requires_a_new_destination_and_explicit_confirmation(), Job, Menu, Menu<'a>, navigate(), Page (+13 more)

### Community 101 - "draftStore.ts"
Cohesion: 0.18
Nodes (17): database(), deleteOwner(), DraftCandidate, DraftRecord, expired(), forgetOwnerDrafts(), invalidateLocal(), localGenerations (+9 more)

### Community 102 - "Path"
Cohesion: 0.15
Nodes (28): Path, build(), check_dist(), copy_tree(), deploy(), publication_keeps_existing_release_and_removes_failed_stage(), publish_new(), replace_dist() (+20 more)

### Community 104 - "reader/types.ts"
Cohesion: 0.09
Nodes (26): createEditorApi(), request(), createReaderApi(), Decoder, Kind, moveTreeEntry(), PageIdConflict, ReaderHttpError (+18 more)

### Community 105 - "engine.rs"
Cohesion: 0.11
Nodes (22): boost(), Corpus, Corpus<'a>, excerpt(), Expr, MAX_DOCUMENTS, MAX_FRAGMENT_BYTES, MAX_FRAGMENTS (+14 more)

### Community 106 - "Memory"
Cohesion: 0.19
Nodes (6): Memory, BTreeMap, Mutex, Option, Record, Vec

### Community 107 - "tests/search.rs"
Cohesion: 0.21
Nodes (23): Term, doc(), request(), Option, an_expensive_scan_preserves_only_whole_documents(), anchored_regex_can_match_a_preprocessed_token_and_empty_boundaries(), bm25_keeps_inverse_frequency_across_plain_query_leaves(), bm25_uses_filtered_corpus_stats_length_and_token_frequency() (+15 more)

### Community 108 - "ApiError"
Cohesion: 0.20
Nodes (9): ApiError, .NOT_FOUND, From, IntoResponse, Self, StatusCode, Parts, Rejection (+1 more)

### Community 109 - "postgres_store_contract"
Cohesion: 0.27
Nodes (12): postgres_store_contract(), PgPool, SharedStore, verify_concurrent_commits(), verify_format_version(), verify_prefixes(), verify_rollback(), Future (+4 more)

### Community 111 - "proximity.rs"
Cohesion: 0.14
Nodes (18): Proximity, Edge, equal_products_choose_fewer_edges_and_propagate_that_distance(), factor(), paths_remain_reachable_when_the_output_strength_underflows(), PRIMES, rank_context(), Fn (+10 more)

### Community 112 - "content/src/search_dictionary.rs"
Cohesion: 0.16
Nodes (17): AUTHORITY, COOKIES, dictionary(), get(), LOCAL, mirror_misses_forward_the_original_get(), mirror_requires_authority_head_for_each_hit(), ROUTE (+9 more)

### Community 113 - "delegations.rs"
Cohesion: 0.15
Nodes (15): Auth, DelegationSession, Grant, Grants, IssuedDelegation, MAX_GRANTS, MAX_SESSION_GRANTS, PREFIX (+7 more)

### Community 114 - "PausedWrite"
Cohesion: 0.20
Nodes (9): PausedWrite, Arc, Box, Notify, Option, Record, Send, Sync (+1 more)

### Community 117 - "SearchDocument"
Cohesion: 0.18
Nodes (19): AssignedTags, assigned_tags(), collect(), json_space_left(), MAX_BODY_BYTES, MAX_BYTES, MAX_DOCUMENTS, MAX_FRAGMENTS (+11 more)

### Community 118 - "ReadingPane.tsx"
Cohesion: 0.06
Nodes (49): DocumentInformation(), ReaderPayload, readerRoutes, clearReadAddress(), documentUrl(), updateReadAddress(), action(), documentMenu() (+41 more)

### Community 119 - "Error"
Cohesion: 0.21
Nodes (11): Error, From, IntoResponse, deserialize_caption(), deserialize_object(), D, T, D (+3 more)

### Community 120 - "DictionaryAnalyzer"
Cohesion: 0.13
Nodes (16): asset(), router(), Arc, Method, Option, Response, State, StatusCode (+8 more)

### Community 121 - "plan.rs"
Cohesion: 0.16
Nodes (15): DEFAULT_LIMIT, Expr, FIELDS, MAX_QUERY_BYTES, MAX_TERMS, Method, methods(), Query (+7 more)

### Community 122 - "relevance.rs"
Cohesion: 0.20
Nodes (18): ASSETS, compare_mode(), compare_rank_and_latency(), ITERATIONS, legacy_top5(), LegacyRow, LIMIT, measure() (+10 more)

### Community 123 - "xtask/src/config.rs"
Cohesion: 0.18
Nodes (17): Certificates, Database, DEFAULT_DB_ENV, DEFAULT_DIR, generate(), generates_separate_configs_with_matching_limits(), leaves_existing_config_and_does_not_generate_a_partial_pair(), LOCAL_EXAMPLE (+9 more)

### Community 124 - "TabDragSurface"
Cohesion: 0.26
Nodes (11): dropAt(), edgeAt(), TabDragSurface(), cancel(), clear(), clearMark(), interrupted(), keydown() (+3 more)

### Community 125 - "search_cache.rs"
Cohesion: 0.20
Nodes (17): AtomicUsize, Authority, CACHE_BYTES, each_cache_hit_requires_current_authority_version(), generation(), MAX_SNAPSHOT, read(), RETENTION (+9 more)

### Community 126 - "xtask/src/main.rs"
Cohesion: 0.19
Nodes (15): Cli, execute(), lock(), main(), parent(), PreviewAction, RollbackFailed, Display (+7 more)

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

### Community 135 - "contextMenuAnchor"
Cohesion: 0.27
Nodes (9): contextMenuAnchor(), MenuAnchor, MenuItem, menuHandlers(), open(), nativeControl(), Fixture(), open() (+1 more)

### Community 136 - "msgpack_bytes"
Cohesion: 0.29
Nodes (7): msgpack_bytes(), no_store(), Entry, Response, Vec, Workshop, TreeResponse

### Community 137 - "Workspace.tsx"
Cohesion: 0.33
Nodes (4): narrowScreen, subscribeToWidth(), useNarrowScreen(), Workspace()

### Community 138 - "Recorded"
Cohesion: 0.53
Nodes (4): labeled_precision_at_one(), Recorded, BTreeMap, Vec

### Community 139 - "search_fields"
Cohesion: 0.24
Nodes (8): HeadingLevel, inline_text(), push_body(), From, search_fields(), u8, currency_heading_and_table_cell_point_to_the_same_section(), SearchField

### Community 140 - "validate.py"
Cohesion: 0.53
Nodes (5): fragments(), descend(), key(), Validate labels against the checked-in sample and the read-only dictionary ZIPs., visit()

### Community 141 - "scripts"
Cohesion: 0.33
Nodes (6): scripts, build, build:wasm, test, test:book-search-browser, test:e2e

### Community 142 - "restoreTabs"
Cohesion: 0.44
Nodes (9): identifier(), nullableString(), offset(), record(), restoreTabs(), validEditor(), validLayout(), visit() (+1 more)

### Community 143 - "Fixture"
Cohesion: 0.40
Nodes (4): Fixture, main(), Box, Vec

### Community 148 - "Config"
Cohesion: 0.40
Nodes (5): Args, Config, Option, PathBuf, SocketAddr

### Community 149 - "LibraryResult"
Cohesion: 0.33
Nodes (9): DeletedItem, LibraryCommand, LibraryResult, Entry, Option, Vec, Workshop, TransferMode (+1 more)

### Community 154 - "Stored<T>"
Cohesion: 0.43
Nodes (3): T, Stored<T>, Deref

## Knowledge Gaps
- **463 isolated node(s):** `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS`, `PREFIX`, `PRE_TTL` (+458 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 947 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **8 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `lindera/src/lib.rs`, `Mapped`, `Upstream`, `DocumentHooks`, `add_entry`, `Recorded`, `search_fields`, `Preview`, `Block`, `index.rs`, `choose_task`, `Wizard`, `Config`, `Cookies`, `LibraryResult`, `DocumentState`, `put`, `.verify_assertion`, `records.rs`, `ssdf/tests/contract.rs`, `router.rs`, `postgres/src/lib.rs`, `src/overview.rs`, `.stage_credential`, `.new`, `mcp.rs`, `mcp/tests.rs`, `parse_key`, `model/src/lib.rs`, `user`, `Catalog`, `delivery.rs`, `src/search.rs`, `auth/src/tests.rs`, `DocumentEvent`, `Document`, `seed.rs`, `Projection`, `wasm.rs`, `SearchRequest`, `Batch`, `Field`, `document.rs`, `.apply`, `catalog.rs`, `Menu`, `engine.rs`, `Memory`, `tests/search.rs`, `proximity.rs`, `content/src/search_dictionary.rs`, `delegations.rs`, `SearchDocument`, `DictionaryAnalyzer`, `plan.rs`, `relevance.rs`, `xtask/src/config.rs`, `search_cache.rs`?**
  _High betweenness centrality (0.606) - this node is a cross-community bridge._
- **Why does `Drop` connect `mcp/tests.rs` to `Wizard`, `Reader.tsx`, `auth/src/tests.rs`?**
  _High betweenness centrality (0.434) - this node is a cross-community bridge._
- **Why does `Harness` connect `auth/src/tests.rs` to `String`, `mcp/tests.rs`?**
  _High betweenness centrality (0.409) - this node is a cross-community bridge._
- **What connects `TTL`, `MAX_GRANTS`, `MAX_SESSION_GRANTS` to the rest of the system?**
  _463 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.11764705882352941 - nodes in this community are weakly interconnected._