# Graph Report - SousARC-v0.3-Implement  (2026-12-02)

## Corpus Check
- 251 files · ~152,474 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 31 file(s) not represented in the graph (top: .css 24, (none) 4, .toml 3)

## Summary
- 2944 nodes · 7611 edges · 123 communities (110 shown, 7 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 474 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `245ad79f`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- doc-nav.test.ts
- compilerOptions
- sousarc-v3-mock/package.json
- compilerOptions
- app/editor/DocumentEditor.tsx
- document.ts
- verify_persisted_move
- .oxlintrc.json
- app/App.tsx
- sousarc-v3-mock/tsconfig.json
- Preview
- bindTooltipEvents
- ReviewPage.tsx
- AuthenticatorForms.tsx
- document.rs
- index.rs
- Entry
- xtask/src/config.rs
- Wizard
- fjall/src/lib.rs
- fjall/src/tests.rs
- Cookies
- button
- api.rs
- parse_key
- auth/api.ts
- AuthConfig
- web/package.json
- Reader
- .verify_assertion
- PageCreationDialog.tsx
- records.rs
- ssdf/tests/contract.rs
- layout.ts
- documents/types.ts
- router.rs
- msgpack.rs
- loadWorkshop.ts
- wasm.cjs
- compilerOptions
- Account.tsx
- sousarc-authority
- auth-unit.test.ts
- test-smtp.py
- EditorSession
- dev-certs.sh
- sousarc-v3-mock/playwright.config.ts
- wasm.sh script
- postgres/src/lib.rs
- session.ts
- src/overview.rs
- reader/types.ts
- .stage_credential
- tree
- .new
- editor-session.test.ts
- e2e/editor.spec.ts
- commands.ts
- TabDragSurface
- .save
- codeBlockView
- DescriptionFields.tsx
- String
- ui.spec.ts
- Uuid
- documents/src/tests.rs
- Catalog
- adapter.ts
- editor/schema.ts
- editor-model.test.ts
- dependencies
- delivery.rs
- Batch
- startHarness
- SplitLayout
- auth/src/tests.rs
- DocumentHooks
- hooks/tests/contract.rs
- rename
- Error
- seed.rs
- Projection
- writer_app
- wasm.rs
- src/editor/DocumentEditor.tsx
- options.spec.ts
- Document
- Transfer
- mutations.rs
- content/src/main.rs
- verify_transfers
- .apply
- catalog.rs
- ContextMenu.tsx
- Store
- devDependencies
- move_page
- Menu
- draftStore.ts
- WindowWidget.tsx
- Reader.tsx
- menuTabs.test.ts
- Memory
- editorApi.ts
- ApiError
- postgres_store_contract
- contextMenuAnchor
- private-library.spec.ts
- DraftStore
- PausedWrite
- xtask.sh script
- UserOptions
- .new
- editor-wire.ts
- takeEmailLink
- src/App.tsx
- process.rs

## God Nodes (most connected - your core abstractions)
1. `Reader()` - 58 edges
2. `Batch` - 48 edges
3. `EditorSession` - 41 edges
4. `Catalog` - 38 edges
5. `Account()` - 36 edges
6. `Entry` - 36 edges
7. `parse_key()` - 34 edges
8. `user()` - 34 edges
9. `writer_app()` - 34 edges
10. `Namespace` - 32 edges

## Surprising Connections (you probably didn't know these)
- `verify_email_token()` --calls--> `matches_hash()`  [INFERRED]
  crates/auth/src/flows.rs → crates/auth/src/crypto.rs
- `Harness` --implements--> `Drop`  [EXTRACTED]
  crates/auth/src/tests.rs → web/src/reader/TabDragSurface.tsx
- `library_receipt_inputs_keep_the_pre_description_wire_encoding()` --calls--> `encode()`  [INFERRED]
  crates/documents/src/tests_library.rs → crates/documents/src/catalog.rs
- `delivery_worker()` --calls--> `wait_empty()`  [INFERRED]
  crates/documents/src/hooks/tests/process.rs → crates/documents/src/hooks/tests/contract.rs
- `credential_indexes()` --calls--> `encode()`  [INFERRED]
  crates/auth/src/challenges.rs → crates/auth/src/crypto.rs

## Import Cycles
- None detected.

## Communities (123 total, 7 thin omitted)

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

### Community 6 - "verify_persisted_move"
Cohesion: 0.15
Nodes (26): a_concurrent_reorder_of_either_group_rejects_the_move_atomically(), a_move_rechecks_descendant_ids_added_by_a_concurrent_create(), a_save_started_before_move_retries_with_effective_parent_and_preserves_a_concurrent_child(), Books, deep_cycle_and_simultaneous_opposite_moves_cannot_detach_a_subtree(), empty_conflict(), key(), legacy_tree_move_preserves_documents_and_restores_tag_assignments_after_reopen() (+18 more)

### Community 7 - ".oxlintrc.json"
Cohesion: 0.33
Nodes (5): plugins, rules, react/only-export-components, react/rules-of-hooks, $schema

### Community 8 - "app/App.tsx"
Cohesion: 0.13
Nodes (12): App(), DocNav(), DocNavProps, workshopAssetUrls, WorkshopDocuments, DocumentSource, useWorkshopSource(), PageFooter() (+4 more)

### Community 10 - "Preview"
Cohesion: 0.18
Nodes (9): Config, Content, execute(), Preview, Path, PathBuf, TempDir, Unit (+1 more)

### Community 11 - "bindTooltipEvents"
Cohesion: 0.08
Nodes (36): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PageHeader(), bindTooltipEvents(), cancelTimers() (+28 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.05
Nodes (57): previousAnchors, reviews, FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries() (+49 more)

### Community 13 - "AuthenticatorForms.tsx"
Cohesion: 0.09
Nodes (25): Method, User, AuthenticateForm(), submit(), Authenticator, AuthenticatorFormProps, Capabilities, CreateAuthenticatorForm() (+17 more)

### Community 14 - "document.rs"
Cohesion: 0.18
Nodes (20): Block, Cell, Heading, Inline, internal_address(), KeyWalk, LinkTarget, ListItem (+12 more)

### Community 15 - "index.rs"
Cohesion: 0.20
Nodes (23): encoded_head(), ensure_current(), excerpt(), INDEXED_BYTES, IndexRow, normalized(), prefix(), read_excerpt() (+15 more)

### Community 16 - "Entry"
Cohesion: 0.10
Nodes (36): EditorTagFieldProps, Navigation(), renderBranch(), toggle(), scopeLabels, hasOrderGroup(), parentPath(), Placement (+28 more)

### Community 17 - "xtask/src/config.rs"
Cohesion: 0.08
Nodes (35): BufRead, Certificates, check_output_paths(), Database, DEFAULT_DB_ENV, DEFAULT_DIR, generate(), generates_separate_configs_with_matching_limits() (+27 more)

### Community 18 - "Wizard"
Cohesion: 0.07
Nodes (41): bracketed_paste(), control(), draw_choices(), draw_controls(), draw_input(), draw_page(), edit(), Failure (+33 more)

### Community 19 - "fjall/src/lib.rs"
Cohesion: 0.17
Nodes (16): encode_key(), FjallStore, FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open(), prepare_directory(), RECORD_PREFIX (+8 more)

### Community 20 - "fjall/src/tests.rs"
Cohesion: 0.42
Nodes (8): creates_private_directories_and_rejects_broad_permissions(), opens_exclusively(), oversized_key_aborts_batch(), rejects_unknown_or_missing_format(), reopens_committed_records(), satisfies_shared_contract(), tempdir(), writer_wait_checks_expiry()

### Community 21 - "Cookies"
Cohesion: 0.12
Nodes (23): Active, Auth, ensure_flow_live(), issue_session(), IssuedPre, IssuedSession, Limit, new_email_token() (+15 more)

### Community 22 - "button"
Cohesion: 0.16
Nodes (34): account(), button(), chooseAccountAction(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness (+26 more)

### Community 23 - "api.rs"
Cohesion: 0.16
Nodes (29): document(), document_header(), DocumentState, HeaderQuery, list_workshops(), msgpack(), msgpack_bytes(), no_store() (+21 more)

### Community 24 - "parse_key"
Cohesion: 0.17
Nodes (33): encode(), parse_key(), Serialize, add_entry(), add_workshop(), update_replays_a_receipt_written_before_descriptions(), entry(), malformed_commands_and_a_failed_subtree_copy_leave_no_partial_records() (+25 more)

### Community 25 - "auth/api.ts"
Cohesion: 0.11
Nodes (18): Actions, AuthenticationPurpose, AuthError, CreateChallenge, CreateProof, CreationPurpose, Flow, GetChallenge (+10 more)

### Community 26 - "AuthConfig"
Cohesion: 0.08
Nodes (32): Address, AsyncSmtpTransport, AuthConfig, AuthConfigInput, email_hint(), Mailer, normalize_email(), Option (+24 more)

### Community 27 - "web/package.json"
Cohesion: 0.10
Nodes (27): @codemirror/commands, @codemirror/lang-markdown, @codemirror/state, @codemirror/view, prosemirror-commands, prosemirror-history, prosemirror-keymap, prosemirror-schema-list (+19 more)

### Community 28 - "Reader"
Cohesion: 0.11
Nodes (59): paneFor(), followMovedDocuments(), navigateFromMenu(), Reader(), browse(), cancelPage(), canSplit(), libraryApplied() (+51 more)

### Community 29 - ".verify_assertion"
Cohesion: 0.14
Nodes (20): AsRef, AuthenticationResult, Challenge, valid_webauthn_id(), VerifiedAssertion, argon2(), decode(), encode() (+12 more)

### Community 30 - "PageCreationDialog.tsx"
Cohesion: 0.19
Nodes (19): creationKey(), forgetPageCreation(), PageCreation, PageCreationStorageError, preparePageCreation(), readPageCreation(), submitPageCreation(), createPageCommand() (+11 more)

### Community 31 - "records.rs"
Cohesion: 0.10
Nodes (28): credential_indexes(), Account, Binding, CAS_RETRIES, Challenge, CHALLENGE_TTL, ChallengeState, Credential (+20 more)

### Community 32 - "ssdf/tests/contract.rs"
Cohesion: 0.12
Nodes (33): copy_redirects_only_internal_document_keys_and_preserves_anchors(), depth_body(), editor_tags_use_boolean_records_and_optional_named_arrays(), import(), maximum_v1_depth_can_be_wrapped_without_extending_the_document_limit(), MOCK, mock_body(), mock_documents() (+25 more)

### Community 33 - "layout.ts"
Cohesion: 0.15
Nodes (28): canDrop(), canSplitPane(), DropTarget, Layout, maxNodeId(), Metrics, minimumSize(), moveLayout() (+20 more)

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

### Community 40 - "Account.tsx"
Cohesion: 0.11
Nodes (35): Account(), addAuthenticator(), enroll(), login(), logout(), navigate(), prepareAuthenticator(), reauthenticate() (+27 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.29
Nodes (11): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-model, sousarc-postgres, sousarc-ssdf (+3 more)

### Community 42 - "auth-unit.test.ts"
Cohesion: 0.25
Nodes (18): makeCreationProof(), makeProof(), AuthInputError, decodeBase64Url(), encodeBase64Url(), signChallenge(), createPasskey(), creationOptions() (+10 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 44 - "EditorSession"
Cohesion: 0.14
Nodes (9): changed(), EditorSession, restoreDraft(), equal(), fromSnapshot(), loadError(), mergeTags(), normalizedTags() (+1 more)

### Community 50 - "postgres/src/lib.rs"
Cohesion: 0.15
Nodes (18): Cow, decode_key(), encode_key(), FORMAT_VERSION, GET, initialize(), open(), PgStore (+10 more)

### Community 51 - "session.ts"
Cohesion: 0.11
Nodes (23): DescriptionInput, EditorApi, EditorWrite, belongsTo(), CachedSession, CreatedPage, Dependencies, draftCandidates() (+15 more)

### Community 52 - "src/overview.rs"
Cohesion: 0.08
Nodes (31): Arena, ChildRendering, Context, analyze_overview(), patch_destinations(), remap_overview_links(), BTreeMap, Node (+23 more)

### Community 53 - "reader/types.ts"
Cohesion: 0.07
Nodes (33): Decoder, Kind, moveTreeEntry(), PageIdConflict, ReaderPayload, DocumentContent(), DocumentNavigation, renderBlock() (+25 more)

### Community 54 - ".stage_credential"
Cohesion: 0.11
Nodes (24): Auth, CreateProof, creation_purpose(), GetProof, mldsa_challenge(), mldsa_ids(), passkeys(), Flow (+16 more)

### Community 55 - "tree"
Cohesion: 0.39
Nodes (8): entry(), tree(), splitLifeAndBook(), branch(), children(), drop(), grip(), row()

### Community 56 - ".new"
Cohesion: 0.24
Nodes (16): a_global_tag_removed_during_save_is_revalidated_before_commit(), changes(), concurrent_tag_and_document_saves_publish_only_the_winning_batch(), edit(), Fixture, key(), EditSnapshot, Entry (+8 more)

### Community 57 - "editor-session.test.ts"
Cohesion: 0.14
Nodes (13): DraftCandidate, getEditorSession(), onEditorTabClosed(), allTags, create, fixture(), session(), memory() (+5 more)

### Community 58 - "e2e/editor.spec.ts"
Cohesion: 0.09
Nodes (49): article(), book, confirmPage(), createPath, edit(), editPath(), form(), Harness (+41 more)

### Community 59 - "commands.ts"
Cohesion: 0.17
Nodes (27): makeTable(), tableParts(), ancestor(), blankRow(), headingCommand(), insertBlock(), insertCode, insertionPoint() (+19 more)

### Community 60 - "TabDragSurface"
Cohesion: 0.21
Nodes (13): Edge, Drag, dropAt(), edgeAt(), TabDragSurface(), cancel(), clear(), clearMark() (+5 more)

### Community 61 - ".save"
Cohesion: 0.16
Nodes (16): Action, Change, Completed, editable(), EntryRow, Operation, ApiError, Arc (+8 more)

### Community 62 - "codeBlockView"
Cohesion: 0.14
Nodes (13): @codemirror/language, @codemirror/language-data, @lezer/highlight, CodeBlock(), codeBlockView, codeChange(), enterCode(), renderCode() (+5 more)

### Community 63 - "DescriptionFields.tsx"
Cohesion: 0.09
Nodes (43): emptyDescriptions, hasSummaryLineBreak(), meterState(), overviewLimit, overviewProblem(), summaryLimit, summaryLineProblem, summaryProblem() (+35 more)

### Community 64 - "String"
Cohesion: 0.17
Nodes (29): ConflictingPageId, CreatePage, DocumentCrumb, DocumentHeader, EditSnapshot, Entry, enum_name(), GroupVersion (+21 more)

### Community 65 - "ui.spec.ts"
Cohesion: 0.13
Nodes (18): beginDrag(), book, box(), culture, documents, drag(), dropOnPane(), Harness (+10 more)

### Community 66 - "Uuid"
Cohesion: 0.16
Nodes (3): advance(), Namespace, Uuid

### Community 67 - "documents/src/tests.rs"
Cohesion: 0.11
Nodes (33): AtomicBool, seed_sprites(), app(), authentication_is_required_and_private_targets_are_indistinguishable(), BOOK, CommitGate, concurrent_seed_is_idempotent_and_rejects_other_owners_without_partial_writes(), CULTURE (+25 more)

### Community 68 - "Catalog"
Cohesion: 0.16
Nodes (12): Catalog, entry_segment(), EntryRow, Entry, From, HashSet, Item, Iterator (+4 more)

### Community 69 - "adapter.ts"
Cohesion: 0.24
Nodes (12): blockNode(), inlineNodes(), readBlock(), readInline(), readRow(), readSection(), sectionNode(), Wrapper (+4 more)

### Community 70 - "editor/schema.ts"
Cohesion: 0.10
Nodes (26): prosemirror-model, prosemirror-transform, freshSlice(), copy(), fresh(), Occurrence, occurrences(), repair() (+18 more)

### Community 71 - "editor-model.test.ts"
Cohesion: 0.26
Nodes (14): bodyToDoc(), docToBody(), inlineCommand(), RichTextEditor(), createEditorState(), allKeys(), Block, check() (+6 more)

### Community 72 - "dependencies"
Cohesion: 0.11
Nodes (18): dependencies, @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight (+10 more)

### Community 73 - "delivery.rs"
Cohesion: 0.19
Nodes (18): deliver(), drain(), EFFECT_WINDOW, lane(), LEASE_SECONDS, now_ms(), Pending, POLL (+10 more)

### Community 74 - "Batch"
Cohesion: 0.27
Nodes (6): insert(), Serialize, T, Stored<T>, Batch, Deref

### Community 75 - "startHarness"
Cohesion: 0.20
Nodes (17): authorityBin, availablePort(), Backend, contentBin, editorTagBinary(), repo, startHarness(), close() (+9 more)

### Community 76 - "SplitLayout"
Cohesion: 0.15
Nodes (17): flexible, ResizeGesture, SplitLayout(), measurePair(), minimum(), moveResize(), paneSize(), resize() (+9 more)

### Community 77 - "auth/src/tests.rs"
Cohesion: 0.11
Nodes (45): assertion_proof(), Client, code_only_registration_and_recovery_keep_their_policy_across_delivery_changes(), concurrent_registration_reserves_the_key_and_keeps_the_user_id_unique(), config(), config_without_smtp(), csrf_media_limits_and_expiry_are_applied_before_verification(), delivery_defaults_off_and_only_enabled_delivery_requires_smtp() (+37 more)

### Community 78 - "DocumentHooks"
Cohesion: 0.15
Nodes (13): DocumentEvent, DocumentHooks, EventType, queued_prefix(), BTreeMap, F, Handler, Into (+5 more)

### Community 79 - "hooks/tests/contract.rs"
Cohesion: 0.36
Nodes (10): competing_consumers(), document_batch(), event(), restart(), F, SharedStore, UnboundedSender, stalled_renewal() (+2 more)

### Community 81 - "Error"
Cohesion: 0.15
Nodes (13): Error, From, IntoResponse, deserialize_caption(), deserialize_object(), HeadingLevel, NonBlank, D (+5 more)

### Community 82 - "seed.rs"
Cohesion: 0.19
Nodes (17): BTreeSet, StoredDescriptions, asset(), BookFixture, PageFixture, Entry, Option, Record (+9 more)

### Community 83 - "Projection"
Cohesion: 0.16
Nodes (17): Group, OrderRecord, Position, Projection, BTreeMap, Entry, EntryRow, HashMap (+9 more)

### Community 84 - "writer_app"
Cohesion: 0.23
Nodes (21): reindex(), User, assert_writer_contract(), change(), header(), legacy_original_and_working_summaries_stay_plain_and_editable(), legacy_overviews_are_indexed_and_only_one_representative_is_returned(), page_description_requests_validate_retry_preserve_and_clear() (+13 more)

### Community 85 - "wasm.rs"
Cohesion: 0.20
Nodes (13): analyze_overview(), decode(), decode_value(), encode_request(), encode_write(), D, Deserialize, Self (+5 more)

### Community 86 - "src/editor/DocumentEditor.tsx"
Cohesion: 0.07
Nodes (46): creationDescriptions(), DocumentInformation(), EditorProps, histories, EditorTab(), CreateTagCommand, EditorTagCreation(), create() (+38 more)

### Community 88 - "options.spec.ts"
Cohesion: 0.25
Nodes (7): keyMethod, userOptions(), life, owner, bounds(), drag(), moveHandle()

### Community 89 - "Document"
Cohesion: 0.23
Nodes (14): Document, Deserialize, decode_named(), encode(), T, Vec, from_mock(), pack() (+6 more)

### Community 90 - "Transfer"
Cohesion: 0.10
Nodes (26): WorkingEntry, WorkingVersion, Ids, Library<'_>, ApiError, BTreeMap, Entry, EntryRow (+18 more)

### Community 91 - "mutations.rs"
Cohesion: 0.18
Nodes (21): Bytes, create(), Editor, editor_router(), msgpack_body(), prepare(), reorder(), ApiResult (+13 more)

### Community 92 - "content/src/main.rs"
Cohesion: 0.05
Nodes (57): CertificateDer, ClientConfig, Config, Args, Authority, authorize(), Command, Config (+49 more)

### Community 93 - "verify_transfers"
Cohesion: 0.21
Nodes (29): book_copy_and_cut_on_fjall(), book_copy_and_cut_on_postgres(), COMMAND, confirmed_delete_racing_a_legacy_create_cannot_hide_the_new_subtree(), create_book(), create_book_and_local_tags_validate_and_store_descriptions(), create_checks_namespaces_receipts_and_clicked_targets(), create_tag() (+21 more)

### Community 94 - ".apply"
Cohesion: 0.17
Nodes (20): command(), Completed, CONFLICT, INVALID, Library, NewDocument, request_id(), revision() (+12 more)

### Community 95 - "catalog.rs"
Cohesion: 0.20
Nodes (13): claim(), decode(), owner_key(), read_row(), read_rows(), BTreeMap, Fn, FnOnce (+5 more)

### Community 96 - "ContextMenu.tsx"
Cohesion: 0.21
Nodes (20): clamp(), ContextMenu(), cancelHover(), dismiss(), hover(), keyDown(), panelView(), position() (+12 more)

### Community 97 - "Store"
Cohesion: 0.16
Nodes (12): deadline_expired(), Future, Option, Output, Record, Send, SharedStore, Sync (+4 more)

### Community 98 - "devDependencies"
Cohesion: 0.15
Nodes (12): devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom, typescript, vite, scripts (+4 more)

### Community 99 - "move_page"
Cohesion: 0.23
Nodes (12): conflicting_ids(), move_page(), ApiResult, HashSet, Path, Request, SharedStore, State (+4 more)

### Community 100 - "Menu"
Cohesion: 0.06
Nodes (65): build(), check_dist(), copy_tree(), deploy(), publication_keeps_existing_release_and_removes_failed_stage(), publish_new(), replace_dist(), FnOnce (+57 more)

### Community 101 - "draftStore.ts"
Cohesion: 0.28
Nodes (14): database(), deleteOwner(), DraftRecord, expired(), forgetOwnerDrafts(), invalidateLocal(), localGenerations, openDraftStore() (+6 more)

### Community 102 - "WindowWidget.tsx"
Cohesion: 0.16
Nodes (16): floatingWindows, moves, place(), Point, raise(), removeFloating(), WindowFrame(), activate() (+8 more)

### Community 104 - "Reader.tsx"
Cohesion: 0.07
Nodes (31): ClosedTabListener, listeners, releaseClosedEditorTabs(), clearReadAddress(), readAddress(), updateReadAddress(), Address(), DocumentViewHeader() (+23 more)

### Community 105 - "menuTabs.test.ts"
Cohesion: 0.15
Nodes (19): action(), CreateKind, documentMenu(), destinations(), kinds, LibraryCreateKind, MenuActions, MenuTarget (+11 more)

### Community 106 - "Memory"
Cohesion: 0.19
Nodes (6): Memory, BTreeMap, Mutex, Option, Record, Vec

### Community 107 - "editorApi.ts"
Cohesion: 0.15
Nodes (12): createEditorApi(), request(), Decode, EditorInputError, Encode, createReaderApi(), ReaderHttpError, entry (+4 more)

### Community 108 - "ApiError"
Cohesion: 0.20
Nodes (9): ApiError, .NOT_FOUND, From, IntoResponse, Self, StatusCode, Parts, Rejection (+1 more)

### Community 109 - "postgres_store_contract"
Cohesion: 0.54
Nodes (7): postgres_store_contract(), PgPool, SharedStore, verify_concurrent_commits(), verify_format_version(), verify_prefixes(), verify_rollback()

### Community 111 - "contextMenuAnchor"
Cohesion: 0.27
Nodes (9): contextMenuAnchor(), MenuAnchor, MenuItem, menuHandlers(), open(), nativeControl(), Fixture(), open() (+1 more)

### Community 112 - "private-library.spec.ts"
Cohesion: 0.36
Nodes (8): api(), authenticate(), Challenge, emailToken(), enroll(), Method, proof(), register()

### Community 113 - "DraftStore"
Cohesion: 0.25
Nodes (3): DraftStore, module, Window

### Community 114 - "PausedWrite"
Cohesion: 0.18
Nodes (10): PausedWrite, Arc, Box, Fn, Notify, Option, Record, Send (+2 more)

### Community 117 - "UserOptions"
Cohesion: 0.32
Nodes (4): validateDisplayName(), UserOptions(), run(), saveProfile()

### Community 118 - ".new"
Cohesion: 0.20
Nodes (9): Block, Body, inline_text(), KeyWalk<'a>, push_body(), search_fields(), currency_heading_and_table_cell_point_to_the_same_section(), KeyOperation (+1 more)

### Community 119 - "editor-wire.ts"
Cohesion: 0.29
Nodes (6): { decode, encode_write }, edit, fixtures, messages, { request_id }, scratch

### Community 120 - "takeEmailLink"
Cohesion: 0.50
Nodes (3): captureLink(), EmailLink, takeEmailLink()

### Community 127 - "process.rs"
Cohesion: 0.33
Nodes (6): CRASH_AFTER_EFFECT, delivery_worker(), restart(), Path, run_worker(), WORKER

## Knowledge Gaps
- **388 isolated node(s):** `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL`, `EMAIL_TTL`, `RATE_WINDOW` (+383 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 778 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **7 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `verify_persisted_move`, `Preview`, `document.rs`, `index.rs`, `xtask/src/config.rs`, `Wizard`, `Cookies`, `api.rs`, `parse_key`, `AuthConfig`, `.verify_assertion`, `records.rs`, `ssdf/tests/contract.rs`, `router.rs`, `postgres/src/lib.rs`, `src/overview.rs`, `.stage_credential`, `.new`, `.save`, `Uuid`, `documents/src/tests.rs`, `Catalog`, `delivery.rs`, `Batch`, `auth/src/tests.rs`, `DocumentHooks`, `Error`, `seed.rs`, `Projection`, `Transfer`, `mutations.rs`, `content/src/main.rs`, `.apply`, `catalog.rs`, `move_page`, `Menu`, `Memory`, `.new`?**
  _High betweenness centrality (0.567) - this node is a cross-community bridge._
- **Why does `Drop` connect `Wizard` to `TabDragSurface`, `auth/src/tests.rs`?**
  _High betweenness centrality (0.425) - this node is a cross-community bridge._
- **Why does `Harness` connect `auth/src/tests.rs` to `String`, `Wizard`?**
  _High betweenness centrality (0.413) - this node is a cross-community bridge._
- **What connects `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL` to the rest of the system?**
  _388 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.11764705882352941 - nodes in this community are weakly interconnected._