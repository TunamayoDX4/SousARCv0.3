# Graph Report - SousARC-v0.3-Implement  (2026-12-02)

## Corpus Check
- 226 files · ~131,740 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 28 file(s) not represented in the graph (top: .css 21, (none) 4, .toml 3)

## Summary
- 2551 nodes · 6540 edges · 112 communities (104 shown, 3 thin omitted)
- Extraction: 93% EXTRACTED · 7% INFERRED · 0% AMBIGUOUS · INFERRED: 434 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `be709879`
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
- add_workshop
- bindTooltipEvents
- ReviewPage.tsx
- AuthenticatorForms.tsx
- document.rs
- index.rs
- useTreeReorder
- auth/src/tests.rs
- content/src/main.rs
- fjall/src/lib.rs
- Store
- Cookies
- email-delivery.spec.ts
- api.rs
- records.rs
- Account.tsx
- AuthConfig
- web/package.json
- Reader
- crypto.rs
- session.ts
- .stage_credential
- ssdf/tests/contract.rs
- layout.ts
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
- .drop
- src/overview.rs
- reader/types.ts
- Projection
- Reader.tsx
- editor-session.test.ts
- editor-model.test.ts
- e2e/editor.spec.ts
- commands.ts
- TabDragSurface
- mutations.rs
- codeBlockView
- DescriptionFields.tsx
- draftStore.ts
- ui.spec.ts
- String
- user
- Catalog
- adapter.ts
- SplitLayout
- model/src/lib.rs
- dependencies
- delivery.rs
- Batch
- startHarness
- ApiError
- Memory
- DocumentHooks
- PausedWrite
- DocumentEditor
- hooks/tests/contract.rs
- editor/schema.ts
- private-library.spec.ts
- parse_key
- process.rs
- ReaderMenus.tsx
- Document
- Transfer
- restoreTabs
- DraftStore
- verify_transfers
- .apply
- editor-api.test.ts
- ContextMenu.tsx
- postgres_store_contract
- devDependencies
- move_page
- .register
- seed.rs
- scripts
- catalog.rs
- menuTabs.test.ts
- .new
- Error
- wasm.rs
- reader/DocumentContent.tsx
- Self
- seed_sprites

## God Nodes (most connected - your core abstractions)
1. `Reader()` - 52 edges
2. `Batch` - 47 edges
3. `EditorSession` - 40 edges
4. `Catalog` - 37 edges
5. `parse_key()` - 33 edges
6. `user()` - 33 edges
7. `Account()` - 33 edges
8. `Namespace` - 31 edges
9. `writer_app()` - 30 edges
10. `Entry` - 30 edges

## Surprising Connections (you probably didn't know these)
- `Harness` --implements--> `Drop`  [EXTRACTED]
  crates/auth/src/tests.rs → web/src/reader/TabDragSurface.tsx
- `verify_email_token()` --calls--> `matches_hash()`  [INFERRED]
  crates/auth/src/flows.rs → crates/auth/src/crypto.rs
- `delivery_worker()` --calls--> `wait_empty()`  [INFERRED]
  crates/documents/src/hooks/tests/process.rs → crates/documents/src/hooks/tests/contract.rs
- `credential_indexes()` --calls--> `encode()`  [INFERRED]
  crates/auth/src/challenges.rs → crates/auth/src/crypto.rs
- `valid_webauthn_id()` --calls--> `encode()`  [INFERRED]
  crates/auth/src/challenges.rs → crates/auth/src/crypto.rs

## Import Cycles
- None detected.

## Communities (112 total, 3 thin omitted)

### Community 0 - "doc-nav.test.ts"
Cohesion: 0.15
Nodes (19): DocTree(), DocTreeProps, createDocumentTree(), appendPage(), createDocumentIndex(), appendPage(), documentKey(), tagKey() (+11 more)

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
Cohesion: 0.13
Nodes (17): DocumentRow, DocumentViewer(), DocumentBody, DocumentTarget, DocumentSource, useDocumentSource(), DocumentEditor(), drop() (+9 more)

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
Cohesion: 0.16
Nodes (10): App(), DocNav(), DocNavProps, workshopAssetUrls, WorkshopDocuments, useWorkshopSource(), PageFooter(), PageFooterProps (+2 more)

### Community 10 - "add_workshop"
Cohesion: 0.21
Nodes (20): add_workshop(), concurrent_create_and_other_group_reorder_retry_but_same_group_conflicts(), deeply_nested_pages_project_once_in_preorder(), groups_order_tree_search_and_tag_documents_after_reopen(), ids(), member(), move_entry(), reorder_requires_one_bounded_named_message() (+12 more)

### Community 11 - "bindTooltipEvents"
Cohesion: 0.08
Nodes (36): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PageHeader(), bindTooltipEvents(), cancelTimers() (+28 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.05
Nodes (58): previousAnchors, reviews, FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries() (+50 more)

### Community 13 - "AuthenticatorForms.tsx"
Cohesion: 0.09
Nodes (26): AuthenticationPurpose, CreationPurpose, KeyChallenge, Method, AuthenticateForm(), submit(), Authenticator, AuthenticatorFormProps (+18 more)

### Community 14 - "document.rs"
Cohesion: 0.21
Nodes (18): Block, Cell, Inline, internal_address(), KeyWalk, LinkTarget, ListItem, NodeKey (+10 more)

### Community 15 - "index.rs"
Cohesion: 0.20
Nodes (23): encoded_head(), ensure_current(), excerpt(), INDEXED_BYTES, IndexRow, normalized(), prefix(), read_excerpt() (+15 more)

### Community 16 - "useTreeReorder"
Cohesion: 0.15
Nodes (24): hasOrderGroup(), parentPath(), Placement, ReorderRow, reorderRows(), rowPlacement(), Rows, tagBoundaryMove() (+16 more)

### Community 17 - "auth/src/tests.rs"
Cohesion: 0.10
Nodes (44): account_key(), assertion_proof(), Client, code_only_registration_and_recovery_keep_their_policy_across_delivery_changes(), concurrent_registration_reserves_the_key_and_keeps_the_user_id_unique(), config(), config_without_smtp(), csrf_media_limits_and_expiry_are_applied_before_verification() (+36 more)

### Community 18 - "content/src/main.rs"
Cohesion: 0.05
Nodes (57): CertificateDer, ClientConfig, Config, Args, Authority, authorize(), Command, Config (+49 more)

### Community 19 - "fjall/src/lib.rs"
Cohesion: 0.17
Nodes (16): encode_key(), FjallStore, FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open(), prepare_directory(), RECORD_PREFIX (+8 more)

### Community 20 - "Store"
Cohesion: 0.16
Nodes (12): deadline_expired(), Future, Option, Output, Record, Send, SharedStore, Sync (+4 more)

### Community 21 - "Cookies"
Cohesion: 0.14
Nodes (18): Active, Auth, ensure_flow_live(), IssuedPre, Limit, Flow, Option, Response (+10 more)

### Community 22 - "email-delivery.spec.ts"
Cohesion: 0.17
Nodes (32): account(), button(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness, heading() (+24 more)

### Community 23 - "api.rs"
Cohesion: 0.16
Nodes (29): document(), document_header(), DocumentState, HeaderQuery, list_workshops(), msgpack(), msgpack_bytes(), no_store() (+21 more)

### Community 24 - "records.rs"
Cohesion: 0.10
Nodes (29): credential_indexes(), new_email_token(), Account, CAS_RETRIES, Challenge, CHALLENGE_TTL, ChallengeState, Credential (+21 more)

### Community 25 - "Account.tsx"
Cohesion: 0.10
Nodes (32): Addition, apiMessages, Screen, Actions, AuthError, authOptions(), ConnectionError, CreateChallenge (+24 more)

### Community 26 - "AuthConfig"
Cohesion: 0.09
Nodes (29): Address, AsyncSmtpTransport, AuthConfig, AuthConfigInput, email_hint(), Mailer, normalize_email(), Option (+21 more)

### Community 27 - "web/package.json"
Cohesion: 0.10
Nodes (25): @codemirror/commands, @codemirror/lang-markdown, @codemirror/state, @codemirror/view, prosemirror-commands, prosemirror-keymap, prosemirror-model, prosemirror-schema-list (+17 more)

### Community 28 - "Reader"
Cohesion: 0.14
Nodes (45): paneFor(), replaceNode(), splitPane(), followMovedDocuments(), navigateFromMenu(), Reader(), browse(), canSplit() (+37 more)

### Community 29 - "crypto.rs"
Cohesion: 0.23
Nodes (14): AsRef, argon2(), decode(), encode(), hash(), hash_secret(), is_token(), matches_hash() (+6 more)

### Community 30 - "session.ts"
Cohesion: 0.11
Nodes (22): DescriptionInput, createEditorApi(), request(), Decode, EditorApi, EditorWrite, Encode, CachedSession (+14 more)

### Community 31 - ".stage_credential"
Cohesion: 0.10
Nodes (29): AuthenticationResult, Challenge, Auth, CreateProof, creation_purpose(), GetProof, mldsa_challenge(), mldsa_ids() (+21 more)

### Community 32 - "ssdf/tests/contract.rs"
Cohesion: 0.12
Nodes (32): copy_redirects_only_internal_document_keys_and_preserves_anchors(), depth_body(), import(), maximum_v1_depth_can_be_wrapped_without_extending_the_document_limit(), MOCK, mock_body(), mock_documents(), MONEY (+24 more)

### Community 33 - "layout.ts"
Cohesion: 0.13
Nodes (28): canDrop(), canSplitPane(), DropTarget, Layout, maxNodeId(), Metrics, minimumSize(), moveLayout() (+20 more)

### Community 34 - "documents/types.ts"
Cohesion: 0.21
Nodes (13): DocumentContent(), renderBlock(), renderInline(), renderRow(), BlockNode, BookTag, HeadingLevel, InlineNode (+5 more)

### Community 35 - "router.rs"
Cohesion: 0.06
Nodes (38): AsHeaderName, Auth, build(), cookie_hash(), CredentialsStart, deserialize_present(), EmailConfirmation, Empty (+30 more)

### Community 36 - "msgpack.rs"
Cohesion: 0.26
Nodes (14): array(), ARRAY_FIELDS, check_value(), is_array(), is_map(), marker(), MAX_DEPTH, object() (+6 more)

### Community 37 - "loadWorkshop.ts"
Cohesion: 0.45
Nodes (11): fetchJson(), readArray(), readString(), readText(), loadWorkshop(), register(), visitPage(), parseBook() (+3 more)

### Community 38 - "wasm.cjs"
Cohesion: 0.11
Nodes (16): { analyze_overview, decode, encode_write, summary_units }, anchors, assert, bad, badLink, cycle, fixtures, incompleteMove (+8 more)

### Community 39 - "compilerOptions"
Cohesion: 0.17
Nodes (11): compilerOptions, allowImportingTsExtensions, jsx, lib, module, moduleResolution, noEmit, skipLibCheck (+3 more)

### Community 40 - "Account"
Cohesion: 0.14
Nodes (23): App(), Account(), captureLink(), enroll(), login(), logout(), navigate(), reauthenticate() (+15 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.33
Nodes (10): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-model, sousarc-postgres, sousarc-ssdf (+2 more)

### Community 42 - "auth-unit.test.ts"
Cohesion: 0.31
Nodes (14): decodeBase64Url(), encodeBase64Url(), createPasskey(), creationOptions(), credentialJSON(), decodeDescriptor(), decodeExtensions(), encodeExtensionResult() (+6 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 44 - "EditorSession"
Cohesion: 0.14
Nodes (9): belongsTo(), changed(), EditorSession, equal(), fromSnapshot(), loadError(), newBody(), replayCommand() (+1 more)

### Community 45 - "dev-certs.sh"
Cohesion: 0.83
Nodes (3): make_ca(), make_leaf(), dev-certs.sh script

### Community 50 - "postgres/src/lib.rs"
Cohesion: 0.15
Nodes (18): Cow, decode_key(), encode_key(), FORMAT_VERSION, GET, initialize(), open(), PgStore (+10 more)

### Community 51 - ".drop"
Cohesion: 0.44
Nodes (8): creates_private_directories_and_rejects_broad_permissions(), opens_exclusively(), oversized_key_aborts_batch(), rejects_unknown_or_missing_format(), reopens_committed_records(), satisfies_shared_contract(), tempdir(), writer_wait_checks_expiry()

### Community 52 - "src/overview.rs"
Cohesion: 0.08
Nodes (30): Arena, ChildRendering, analyze_overview(), patch_destinations(), remap_overview_links(), BTreeMap, Node, Option (+22 more)

### Community 53 - "reader/types.ts"
Cohesion: 0.06
Nodes (48): createReaderApi(), Decoder, Kind, moveTreeEntry(), PageIdConflict, ReaderPayload, DocumentViewHeader(), kindLabel() (+40 more)

### Community 54 - "Projection"
Cohesion: 0.16
Nodes (17): Group, OrderRecord, Position, Projection, BTreeMap, Entry, EntryRow, HashSet (+9 more)

### Community 55 - "Reader.tsx"
Cohesion: 0.09
Nodes (27): DocumentInformation(), EditorProps, histories, EditorTab(), readerRoutes, clearReadAddress(), readAddress(), updateReadAddress() (+19 more)

### Community 56 - "editor-session.test.ts"
Cohesion: 0.15
Nodes (13): ClosedTabListener, listeners, onEditorTabClosed(), releaseClosedEditorTabs(), ReaderTab, create, fixture(), session() (+5 more)

### Community 57 - "editor-model.test.ts"
Cohesion: 0.18
Nodes (18): freshSlice(), copy(), fresh(), separateInlineCopies(), newKey(), allKeys(), Block, body() (+10 more)

### Community 58 - "e2e/editor.spec.ts"
Cohesion: 0.09
Nodes (50): article(), book, createPath, edit(), editPath(), entry(), form(), Harness (+42 more)

### Community 59 - "commands.ts"
Cohesion: 0.17
Nodes (27): prosemirror-history, ancestor(), blankRow(), headingCommand(), inlineCommand(), insertBlock(), insertCode, insertionPoint() (+19 more)

### Community 60 - "TabDragSurface"
Cohesion: 0.19
Nodes (14): Edge, Drag, Drop, dropAt(), edgeAt(), TabDragSurface(), cancel(), clear() (+6 more)

### Community 61 - "mutations.rs"
Cohesion: 0.15
Nodes (29): Bytes, Action, Change, Completed, create(), editable(), Editor, EntryRow (+21 more)

### Community 62 - "codeBlockView"
Cohesion: 0.14
Nodes (13): @codemirror/language, @codemirror/language-data, @lezer/highlight, CodeBlock(), codeBlockView, codeChange(), enterCode(), renderCode() (+5 more)

### Community 63 - "DescriptionFields.tsx"
Cohesion: 0.13
Nodes (30): creationDescriptions(), emptyDescriptions, hasSummaryLineBreak(), meterState(), overviewLimit, overviewProblem(), summaryLimit, summaryLineProblem (+22 more)

### Community 64 - "draftStore.ts"
Cohesion: 0.25
Nodes (15): database(), deleteOwner(), DraftCandidate, DraftRecord, expired(), forgetOwnerDrafts(), invalidateLocal(), localGenerations (+7 more)

### Community 65 - "ui.spec.ts"
Cohesion: 0.12
Nodes (19): keyMethod, beginDrag(), book, box(), culture, documents, drag(), dropOnPane() (+11 more)

### Community 66 - "String"
Cohesion: 0.19
Nodes (3): advance(), Namespace, String

### Community 67 - "user"
Cohesion: 0.11
Nodes (40): AtomicBool, reindex(), User, app(), authentication_is_required_and_private_targets_are_indistinguishable(), BOOK, CommitGate, concurrent_seed_is_idempotent_and_rejects_other_owners_without_partial_writes() (+32 more)

### Community 68 - "Catalog"
Cohesion: 0.17
Nodes (13): Catalog, entry_segment(), EntryRow, Entry, From, HashSet, Item, Iterator (+5 more)

### Community 69 - "adapter.ts"
Cohesion: 0.14
Nodes (21): blockNode(), bodyToDoc(), docToBody(), inlineNodes(), makeTable(), readBlock(), readInline(), readRow() (+13 more)

### Community 70 - "SplitLayout"
Cohesion: 0.15
Nodes (17): flexible, ResizeGesture, SplitLayout(), measurePair(), minimum(), moveResize(), paneSize(), resize() (+9 more)

### Community 71 - "model/src/lib.rs"
Cohesion: 0.15
Nodes (27): ConflictingPageId, CreatePage, DocumentCrumb, DocumentHeader, EditSnapshot, Entry, enum_name(), GroupVersion (+19 more)

### Community 72 - "dependencies"
Cohesion: 0.11
Nodes (18): dependencies, @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight (+10 more)

### Community 73 - "delivery.rs"
Cohesion: 0.19
Nodes (18): deliver(), drain(), EFFECT_WINDOW, lane(), LEASE_SECONDS, now_ms(), Pending, POLL (+10 more)

### Community 74 - "Batch"
Cohesion: 0.16
Nodes (11): issue_session(), IssuedSession, HeaderMap, StatusCode, insert(), Serialize, T, session_key() (+3 more)

### Community 75 - "startHarness"
Cohesion: 0.24
Nodes (15): availablePort(), Backend, editorTagBinary(), repo, startHarness(), close(), configureEmail(), ready() (+7 more)

### Community 76 - "ApiError"
Cohesion: 0.20
Nodes (9): ApiError, .NOT_FOUND, From, IntoResponse, Self, StatusCode, Parts, Rejection (+1 more)

### Community 77 - "Memory"
Cohesion: 0.19
Nodes (6): Memory, BTreeMap, Mutex, Option, Record, Vec

### Community 78 - "DocumentHooks"
Cohesion: 0.17
Nodes (13): DocumentEvent, DocumentHooks, EventType, queued_prefix(), BTreeMap, Handler, JoinHandle, Kind (+5 more)

### Community 79 - "PausedWrite"
Cohesion: 0.20
Nodes (9): PausedWrite, Arc, Box, Notify, Option, Record, Send, Sync (+1 more)

### Community 80 - "DocumentEditor"
Cohesion: 0.60
Nodes (5): DocumentEditor(), notify(), save(), forgetEditorSession(), getEditorSession()

### Community 81 - "hooks/tests/contract.rs"
Cohesion: 0.32
Nodes (11): competing_consumers(), document_batch(), event(), restart(), F, Fn, SharedStore, UnboundedSender (+3 more)

### Community 82 - "editor/schema.ts"
Cohesion: 0.13
Nodes (17): prosemirror-transform, identityPlugin, Occurrence, occurrences(), repair(), anchored, cell, heading (+9 more)

### Community 83 - "private-library.spec.ts"
Cohesion: 0.36
Nodes (8): api(), authenticate(), Challenge, emailToken(), enroll(), Method, proof(), register()

### Community 84 - "parse_key"
Cohesion: 0.21
Nodes (25): encode(), parse_key(), Serialize, assert_writer_contract(), change(), header(), legacy_original_and_working_summaries_stay_plain_and_editable(), legacy_overviews_are_indexed_and_only_one_representative_is_returned() (+17 more)

### Community 85 - "process.rs"
Cohesion: 0.33
Nodes (6): CRASH_AFTER_EFFECT, delivery_worker(), restart(), Path, run_worker(), WORKER

### Community 86 - "ReaderMenus.tsx"
Cohesion: 0.08
Nodes (33): ReaderHttpError, contextMenuAnchor(), documentUrl(), Address(), libraryCommand, LibraryResult, TransferTarget, Applied (+25 more)

### Community 89 - "Document"
Cohesion: 0.23
Nodes (14): Document, Deserialize, decode_named(), encode(), T, Vec, from_mock(), pack() (+6 more)

### Community 90 - "Transfer"
Cohesion: 0.10
Nodes (26): WorkingEntry, WorkingVersion, Ids, Library<'_>, ApiError, BTreeMap, Entry, EntryRow (+18 more)

### Community 91 - "restoreTabs"
Cohesion: 0.44
Nodes (9): identifier(), nullableString(), offset(), record(), restoreTabs(), validEditor(), validLayout(), visit() (+1 more)

### Community 92 - "DraftStore"
Cohesion: 0.25
Nodes (3): DraftStore, module, Window

### Community 93 - "verify_transfers"
Cohesion: 0.22
Nodes (28): book_copy_and_cut_on_fjall(), book_copy_and_cut_on_postgres(), COMMAND, create_book(), create_book_and_local_tags_validate_and_store_descriptions(), create_checks_namespaces_receipts_and_clicked_targets(), create_tag(), create_ws() (+20 more)

### Community 94 - ".apply"
Cohesion: 0.17
Nodes (20): command(), Completed, CONFLICT, INVALID, Library, NewDocument, request_id(), revision() (+12 more)

### Community 95 - "editor-api.test.ts"
Cohesion: 0.25
Nodes (5): EditorInputError, entry, receipt, snapshot, wire

### Community 96 - "ContextMenu.tsx"
Cohesion: 0.18
Nodes (22): clamp(), ContextMenu(), cancelHover(), dismiss(), hover(), keyDown(), panelView(), position() (+14 more)

### Community 97 - "postgres_store_contract"
Cohesion: 0.54
Nodes (7): postgres_store_contract(), PgPool, SharedStore, verify_concurrent_commits(), verify_format_version(), verify_prefixes(), verify_rollback()

### Community 98 - "devDependencies"
Cohesion: 0.29
Nodes (7): devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom, typescript, vite

### Community 99 - "move_page"
Cohesion: 0.21
Nodes (13): Context, conflicting_ids(), move_page(), ApiResult, HashSet, Path, Request, SharedStore (+5 more)

### Community 100 - ".register"
Cohesion: 0.40
Nodes (3): F, Self, Into

### Community 101 - "seed.rs"
Cohesion: 0.26
Nodes (14): BTreeSet, StoredDescriptions, asset(), BookFixture, PageFixture, Entry, Option, Record (+6 more)

### Community 102 - "scripts"
Cohesion: 0.40
Nodes (5): scripts, build, build:wasm, test, test:e2e

### Community 103 - "catalog.rs"
Cohesion: 0.22
Nodes (13): claim(), decode(), owner_key(), read_row(), read_rows(), BTreeMap, Fn, FnOnce (+5 more)

### Community 104 - "menuTabs.test.ts"
Cohesion: 0.16
Nodes (18): action(), CreateKind, documentMenu(), destinations(), kinds, MenuActions, MenuTarget, owningBook() (+10 more)

### Community 105 - ".new"
Cohesion: 0.20
Nodes (9): Block, Body, inline_text(), KeyWalk<'a>, push_body(), search_fields(), currency_heading_and_table_cell_point_to_the_same_section(), KeyOperation (+1 more)

### Community 106 - "Error"
Cohesion: 0.21
Nodes (11): Error, From, IntoResponse, deserialize_caption(), deserialize_object(), D, T, D (+3 more)

### Community 107 - "wasm.rs"
Cohesion: 0.35
Nodes (9): analyze_overview(), decode(), decode_value(), encode_request(), encode_write(), Serialize, Vec, to_js() (+1 more)

### Community 108 - "reader/DocumentContent.tsx"
Cohesion: 0.36
Nodes (8): DocumentNavigation, renderBlock(), renderBlocks(), renderInline(), renderRow(), BlockNode, InlineNode, TableRow

### Community 109 - "Self"
Cohesion: 0.19
Nodes (8): Heading, HeadingLevel, NonBlank, From, Self, TryFrom, u8, HeadingLevel

### Community 111 - "seed_sprites"
Cohesion: 0.83
Nodes (4): SharedStore, User, seed_sprites(), seed_sprites_with_fresh_keys()

## Knowledge Gaps
- **356 isolated node(s):** `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL`, `EMAIL_TTL`, `RATE_WINDOW` (+351 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 692 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **3 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `add_entry`, `add_workshop`, `document.rs`, `index.rs`, `auth/src/tests.rs`, `content/src/main.rs`, `Cookies`, `api.rs`, `records.rs`, `AuthConfig`, `crypto.rs`, `.stage_credential`, `ssdf/tests/contract.rs`, `router.rs`, `postgres/src/lib.rs`, `src/overview.rs`, `Projection`, `mutations.rs`, `user`, `Catalog`, `model/src/lib.rs`, `delivery.rs`, `Batch`, `Memory`, `DocumentHooks`, `Transfer`, `.apply`, `move_page`, `.register`, `seed.rs`, `catalog.rs`, `.new`, `Self`?**
  _High betweenness centrality (0.547) - this node is a cross-community bridge._
- **Why does `Harness` connect `auth/src/tests.rs` to `String`, `.drop`, `TabDragSurface`?**
  _High betweenness centrality (0.462) - this node is a cross-community bridge._
- **Why does `Drop` connect `TabDragSurface` to `auth/src/tests.rs`?**
  _High betweenness centrality (0.453) - this node is a cross-community bridge._
- **What connects `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL` to the rest of the system?**
  _356 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `doc-nav.test.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.1476923076923077 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._