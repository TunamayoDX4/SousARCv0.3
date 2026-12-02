# Graph Report - SousARC-v0.3-Implement  (2026-12-02)

## Corpus Check
- 218 files · ~125,145 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 28 file(s) not represented in the graph (top: .css 21, (none) 4, .toml 3)

## Summary
- 2442 nodes · 6200 edges · 112 communities (102 shown, 5 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 398 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `f95bb6b0`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- doc-nav.test.ts
- compilerOptions
- sousarc-v3-mock/package.json
- compilerOptions
- app/editor/DocumentEditor.tsx
- document.ts
- writer_app
- .oxlintrc.json
- app/App.tsx
- sousarc-v3-mock/tsconfig.json
- user
- bindTooltipEvents
- ReviewPage.tsx
- AuthenticatorForms.tsx
- document.rs
- records
- Entry
- auth/src/tests.rs
- transport/src/lib.rs
- fjall/src/lib.rs
- Store
- Cookies
- email-delivery.spec.ts
- parse_key
- records.rs
- Account.tsx
- AuthConfig
- web/package.json
- Reader
- .verify_assertion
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
- rename
- reader/types.ts
- Projection
- Reader.tsx
- editor-session.test.ts
- editor-model.test.ts
- e2e/editor.spec.ts
- commands.ts
- TabDragSurface
- mutations.rs
- codeBlock.ts
- src/App.tsx
- draftStore.ts
- ui.spec.ts
- Uuid
- documents/src/tests.rs
- Catalog
- adapter.ts
- SplitLayout
- String
- dependencies
- delivery.rs
- Batch
- startHarness
- ApiError
- Memory
- DocumentHooks
- PausedWrite
- src/editor/DocumentEditor.tsx
- hooks/tests/contract.rs
- editor/schema.ts
- private-library.spec.ts
- post
- process.rs
- ReaderMenus.tsx
- content/src/main.rs
- Transfer
- authority/src/main.rs
- DraftStore
- verify_transfers
- .apply
- useResource.ts
- ContextMenu.tsx
- postgres_store_contract
- authorize
- move_page
- main
- seed.rs
- DocumentLimits
- catalog.rs
- menuTabs.test.ts
- Document
- Error
- wasm.rs
- reader/DocumentContent.tsx
- HeadingLevel
- choose

## God Nodes (most connected - your core abstractions)
1. `Reader()` - 52 edges
2. `Batch` - 47 edges
3. `Catalog` - 37 edges
4. `EditorSession` - 37 edges
5. `Account()` - 33 edges
6. `Namespace` - 31 edges
7. `parse_key()` - 30 edges
8. `Entry` - 29 edges
9. `user()` - 28 edges
10. `button()` - 27 edges

## Surprising Connections (you probably didn't know these)
- `Harness` --implements--> `Drop`  [EXTRACTED]
  crates/auth/src/tests.rs → web/src/reader/TabDragSurface.tsx
- `delivery_worker()` --calls--> `wait_empty()`  [INFERRED]
  crates/documents/src/hooks/tests/process.rs → crates/documents/src/hooks/tests/contract.rs
- `credential_indexes()` --calls--> `encode()`  [INFERRED]
  crates/auth/src/challenges.rs → crates/auth/src/crypto.rs
- `verify_email_token()` --calls--> `matches_hash()`  [INFERRED]
  crates/auth/src/flows.rs → crates/auth/src/crypto.rs
- `csrf_media_limits_and_expiry_are_applied_before_verification()` --calls--> `hash_secret()`  [INFERRED]
  crates/auth/src/tests.rs → crates/auth/src/crypto.rs

## Import Cycles
- None detected.

## Communities (112 total, 5 thin omitted)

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

### Community 6 - "writer_app"
Cohesion: 0.16
Nodes (27): writer_app(), a_concurrent_reorder_of_either_group_rejects_the_move_atomically(), a_move_rechecks_descendant_ids_added_by_a_concurrent_create(), a_save_started_before_move_retries_with_effective_parent_and_preserves_a_concurrent_child(), Books, deep_cycle_and_simultaneous_opposite_moves_cannot_detach_a_subtree(), empty_conflict(), key() (+19 more)

### Community 7 - ".oxlintrc.json"
Cohesion: 0.33
Nodes (5): plugins, rules, react/only-export-components, react/rules-of-hooks, $schema

### Community 8 - "app/App.tsx"
Cohesion: 0.13
Nodes (12): App(), DocNav(), DocNavProps, workshopAssetUrls, WorkshopDocuments, DocumentSource, useWorkshopSource(), PageFooter() (+4 more)

### Community 10 - "user"
Cohesion: 0.17
Nodes (31): encode(), Serialize, add_entry(), add_workshop(), entry(), malformed_commands_and_a_failed_subtree_copy_leave_no_partial_records(), namespace(), concurrent_create_and_other_group_reorder_retry_but_same_group_conflicts() (+23 more)

### Community 11 - "bindTooltipEvents"
Cohesion: 0.08
Nodes (36): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PageHeader(), bindTooltipEvents(), cancelTimers() (+28 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.05
Nodes (55): FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries(), formatDate(), kindLabels (+47 more)

### Community 13 - "AuthenticatorForms.tsx"
Cohesion: 0.09
Nodes (26): AuthenticationPurpose, CreationPurpose, KeyChallenge, Method, AuthenticateForm(), submit(), Authenticator, AuthenticatorFormProps (+18 more)

### Community 14 - "document.rs"
Cohesion: 0.16
Nodes (25): Block, Cell, Heading, Inline, inline_text(), KeyWalk, KeyWalk<'a>, LinkTarget (+17 more)

### Community 15 - "records"
Cohesion: 0.22
Nodes (20): encoded_head(), INDEXED_BYTES, IndexRow, normalized(), prefix(), records(), reindex(), replacement() (+12 more)

### Community 16 - "Entry"
Cohesion: 0.15
Nodes (25): hasOrderGroup(), parentPath(), Placement, ReorderRow, reorderRows(), rowPlacement(), Rows, tagBoundaryMove() (+17 more)

### Community 17 - "auth/src/tests.rs"
Cohesion: 0.10
Nodes (43): assertion_proof(), Client, code_only_registration_and_recovery_keep_their_policy_across_delivery_changes(), concurrent_registration_reserves_the_key_and_keeps_the_user_id_unique(), config(), config_without_smtp(), csrf_media_limits_and_expiry_are_applied_before_verification(), delivery_defaults_off_and_only_enabled_delivery_requires_smtp() (+35 more)

### Community 18 - "transport/src/lib.rs"
Cohesion: 0.18
Nodes (17): CertificateDer, ClientConfig, Self, certs(), client_tls(), default_document_limit(), key(), roots() (+9 more)

### Community 19 - "fjall/src/lib.rs"
Cohesion: 0.17
Nodes (16): encode_key(), FjallStore, FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open(), prepare_directory(), RECORD_PREFIX (+8 more)

### Community 20 - "Store"
Cohesion: 0.16
Nodes (12): deadline_expired(), Future, Option, Output, Record, Send, SharedStore, Sync (+4 more)

### Community 21 - "Cookies"
Cohesion: 0.14
Nodes (20): matches_hash(), Active, Auth, ensure_flow_live(), IssuedPre, Flow, Option, Response (+12 more)

### Community 22 - "email-delivery.spec.ts"
Cohesion: 0.16
Nodes (32): account(), button(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness, heading() (+24 more)

### Community 23 - "parse_key"
Cohesion: 0.16
Nodes (30): document(), document_header(), DocumentState, HeaderQuery, list_workshops(), msgpack(), msgpack_bytes(), no_store() (+22 more)

### Community 24 - "records.rs"
Cohesion: 0.09
Nodes (29): credential_indexes(), new_email_token(), Account, CAS_RETRIES, Challenge, CHALLENGE_TTL, ChallengeState, Credential (+21 more)

### Community 25 - "Account.tsx"
Cohesion: 0.09
Nodes (22): captureLink(), Addition, apiMessages, errorMessage(), Screen, Actions, AuthError, CreateChallenge (+14 more)

### Community 26 - "AuthConfig"
Cohesion: 0.08
Nodes (30): Address, AsyncSmtpTransport, AuthConfig, AuthConfigInput, Mailer, normalize_email(), Option, Self (+22 more)

### Community 27 - "web/package.json"
Cohesion: 0.07
Nodes (26): @codemirror/lang-markdown, prosemirror-keymap, devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom, typescript (+18 more)

### Community 28 - "Reader"
Cohesion: 0.11
Nodes (55): paneFor(), replaceNode(), splitPane(), followMovedDocuments(), navigateFromMenu(), Reader(), browse(), canSplit() (+47 more)

### Community 29 - ".verify_assertion"
Cohesion: 0.17
Nodes (19): AsRef, Challenge, valid_webauthn_id(), argon2(), decode(), encode(), hash(), hash_secret() (+11 more)

### Community 30 - "session.ts"
Cohesion: 0.15
Nodes (14): EditorApi, EditorWrite, api, CachedSession, CreatedPage, Dependencies, EditorState, initialState() (+6 more)

### Community 31 - ".stage_credential"
Cohesion: 0.11
Nodes (24): AuthenticationResult, Auth, CreateProof, creation_purpose(), GetProof, mldsa_challenge(), mldsa_ids(), passkeys() (+16 more)

### Community 32 - "ssdf/tests/contract.rs"
Cohesion: 0.10
Nodes (43): encode(), Vec, from_mock(), pack(), pack_with_limit(), Vec, unpack(), all_seven_documents_match_their_mock_and_keep_every_key() (+35 more)

### Community 33 - "layout.ts"
Cohesion: 0.16
Nodes (25): canDrop(), canSplitPane(), DropTarget, Layout, maxNodeId(), Metrics, minimumSize(), moveLayout() (+17 more)

### Community 34 - "documents/types.ts"
Cohesion: 0.22
Nodes (13): DocumentContent(), renderBlock(), renderInline(), renderRow(), BlockNode, BookTag, DocumentBody, HeadingLevel (+5 more)

### Community 35 - "router.rs"
Cohesion: 0.07
Nodes (37): AsHeaderName, Auth, build(), cookie_hash(), CredentialsStart, deserialize_present(), EmailConfirmation, Empty (+29 more)

### Community 36 - "msgpack.rs"
Cohesion: 0.26
Nodes (14): array(), ARRAY_FIELDS, check_value(), is_array(), is_map(), marker(), MAX_DEPTH, object() (+6 more)

### Community 37 - "loadWorkshop.ts"
Cohesion: 0.45
Nodes (11): fetchJson(), readArray(), readString(), readText(), loadWorkshop(), register(), visitPage(), parseBook() (+3 more)

### Community 38 - "wasm.cjs"
Cohesion: 0.11
Nodes (16): anchors, assert, bad, badLink, cycle, { decode, encode_write }, fixtures, incompleteMove (+8 more)

### Community 39 - "compilerOptions"
Cohesion: 0.17
Nodes (11): compilerOptions, allowImportingTsExtensions, jsx, lib, module, moduleResolution, noEmit, skipLibCheck (+3 more)

### Community 40 - "Account"
Cohesion: 0.15
Nodes (28): Account(), enroll(), login(), logout(), navigate(), reauthenticate(), recheck(), restored() (+20 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.33
Nodes (10): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-model, sousarc-postgres, sousarc-ssdf (+2 more)

### Community 42 - "auth-unit.test.ts"
Cohesion: 0.25
Nodes (18): makeCreationProof(), makeProof(), AuthInputError, decodeBase64Url(), encodeBase64Url(), signChallenge(), createPasskey(), creationOptions() (+10 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 44 - "EditorSession"
Cohesion: 0.17
Nodes (8): belongsTo(), changed(), EditorSession, equal(), fromSnapshot(), loadError(), newBody(), targetKey()

### Community 45 - "dev-certs.sh"
Cohesion: 0.83
Nodes (3): make_ca(), make_leaf(), dev-certs.sh script

### Community 50 - "postgres/src/lib.rs"
Cohesion: 0.15
Nodes (18): Cow, decode_key(), encode_key(), FORMAT_VERSION, GET, initialize(), open(), PgStore (+10 more)

### Community 51 - ".drop"
Cohesion: 0.44
Nodes (8): creates_private_directories_and_rejects_broad_permissions(), opens_exclusively(), oversized_key_aborts_batch(), rejects_unknown_or_missing_format(), reopens_committed_records(), satisfies_shared_contract(), tempdir(), writer_wait_checks_expiry()

### Community 53 - "reader/types.ts"
Cohesion: 0.09
Nodes (30): createEditorApi(), request(), Decode, Encode, createReaderApi(), Decoder, Kind, moveTreeEntry() (+22 more)

### Community 54 - "Projection"
Cohesion: 0.17
Nodes (16): Group, OrderRecord, Position, Projection, BTreeMap, Entry, HashSet, Kind (+8 more)

### Community 55 - "Reader.tsx"
Cohesion: 0.08
Nodes (30): clearReadAddress(), readAddress(), updateReadAddress(), Address(), DocumentViewHeader(), kindLabel(), tagKinds, PaneGeometry (+22 more)

### Community 56 - "editor-session.test.ts"
Cohesion: 0.13
Nodes (14): DraftCandidate, EditorInputError, ClosedTabListener, listeners, onEditorTabClosed(), releaseClosedEditorTabs(), create, fixture() (+6 more)

### Community 57 - "editor-model.test.ts"
Cohesion: 0.17
Nodes (20): prosemirror-commands, prosemirror-history, prosemirror-schema-list, prosemirror-state, previousAnchors, reviews, bodyToDoc(), inlineCommand() (+12 more)

### Community 58 - "e2e/editor.spec.ts"
Cohesion: 0.10
Nodes (45): article(), book, createPath, edit(), editPath(), entry(), form(), Harness (+37 more)

### Community 59 - "commands.ts"
Cohesion: 0.19
Nodes (24): tableParts(), ancestor(), blankRow(), headingCommand(), insertBlock(), insertCode, insertionPoint(), insertTable (+16 more)

### Community 60 - "TabDragSurface"
Cohesion: 0.19
Nodes (14): Edge, Drag, Drop, dropAt(), edgeAt(), TabDragSurface(), cancel(), clear() (+6 more)

### Community 61 - "mutations.rs"
Cohesion: 0.14
Nodes (30): Bytes, Action, Change, Completed, create(), editable(), Editor, editor_router() (+22 more)

### Community 62 - "codeBlock.ts"
Cohesion: 0.11
Nodes (19): @codemirror/commands, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight, CodeBlock(), codeBlockArrowKeys (+11 more)

### Community 64 - "draftStore.ts"
Cohesion: 0.28
Nodes (14): database(), deleteOwner(), DraftRecord, expired(), forgetOwnerDrafts(), invalidateLocal(), localGenerations, openDraftStore() (+6 more)

### Community 65 - "ui.spec.ts"
Cohesion: 0.12
Nodes (20): keyMethod, beginDrag(), book, box(), confirmRegistrationEmail(), culture, documents, drag() (+12 more)

### Community 66 - "Uuid"
Cohesion: 0.15
Nodes (3): advance(), Namespace, Uuid

### Community 67 - "documents/src/tests.rs"
Cohesion: 0.10
Nodes (36): AtomicBool, SharedStore, User, seed_sprites(), seed_sprites_with_fresh_keys(), app(), authentication_is_required_and_private_targets_are_indistinguishable(), BOOK (+28 more)

### Community 68 - "Catalog"
Cohesion: 0.21
Nodes (9): Catalog, entry_segment(), EntryRow, Entry, HashSet, Item, Iterator, Option (+1 more)

### Community 69 - "adapter.ts"
Cohesion: 0.12
Nodes (23): prosemirror-view, blockNode(), docToBody(), inlineNodes(), makeTable(), readBlock(), readInline(), readRow() (+15 more)

### Community 70 - "SplitLayout"
Cohesion: 0.15
Nodes (17): flexible, ResizeGesture, SplitLayout(), measurePair(), minimum(), moveResize(), paneSize(), resize() (+9 more)

### Community 71 - "String"
Cohesion: 0.17
Nodes (29): email_hint(), ConflictingPageId, CreatePage, DocumentCrumb, DocumentHeader, EditSnapshot, Entry, enum_name() (+21 more)

### Community 72 - "dependencies"
Cohesion: 0.11
Nodes (18): dependencies, @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight (+10 more)

### Community 73 - "delivery.rs"
Cohesion: 0.19
Nodes (18): deliver(), drain(), EFFECT_WINDOW, lane(), LEASE_SECONDS, now_ms(), Pending, POLL (+10 more)

### Community 74 - "Batch"
Cohesion: 0.17
Nodes (9): issue_session(), IssuedSession, Limit, insert(), Serialize, T, Stored<T>, Batch (+1 more)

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
Cohesion: 0.15
Nodes (13): DocumentEvent, DocumentHooks, EventType, queued_prefix(), BTreeMap, F, Handler, JoinHandle (+5 more)

### Community 79 - "PausedWrite"
Cohesion: 0.20
Nodes (9): PausedWrite, Arc, Box, Notify, Option, Record, Send, Sync (+1 more)

### Community 80 - "src/editor/DocumentEditor.tsx"
Cohesion: 0.24
Nodes (12): DocumentEditor(), notify(), save(), DocumentInformation(), EditorProps, histories, EditorTab(), forgetEditorSession() (+4 more)

### Community 81 - "hooks/tests/contract.rs"
Cohesion: 0.32
Nodes (11): competing_consumers(), document_batch(), event(), restart(), F, Fn, SharedStore, UnboundedSender (+3 more)

### Community 82 - "editor/schema.ts"
Cohesion: 0.10
Nodes (27): prosemirror-model, prosemirror-transform, freshSlice(), copy(), fresh(), identityPlugin, Occurrence, occurrences() (+19 more)

### Community 83 - "private-library.spec.ts"
Cohesion: 0.36
Nodes (8): api(), authenticate(), Challenge, emailToken(), enroll(), Method, proof(), register()

### Community 84 - "post"
Cohesion: 0.25
Nodes (15): assert_writer_contract(), change(), header(), post(), Option, Response, Router, Serialize (+7 more)

### Community 85 - "process.rs"
Cohesion: 0.33
Nodes (6): CRASH_AFTER_EFFECT, delivery_worker(), restart(), Path, run_worker(), WORKER

### Community 86 - "ReaderMenus.tsx"
Cohesion: 0.08
Nodes (38): contextMenuAnchor(), documentUrl(), CreateKind, MenuTarget, libraryCommand, LibraryResult, TransferTarget, Applied (+30 more)

### Community 89 - "content/src/main.rs"
Cohesion: 0.19
Nodes (14): api_error(), ApiError, Args, Config, is_editor_path(), proxy(), proxy_applies_the_larger_limit_only_to_document_writes(), PathBuf (+6 more)

### Community 90 - "Transfer"
Cohesion: 0.10
Nodes (24): WorkingVersion, Ids, Library<'_>, ApiError, BTreeMap, Entry, Fn, HashSet (+16 more)

### Community 91 - "authority/src/main.rs"
Cohesion: 0.26
Nodes (10): Args, Authority, Command, Config, database_env(), Path, PathBuf, SharedStore (+2 more)

### Community 92 - "DraftStore"
Cohesion: 0.25
Nodes (3): DraftStore, module, Window

### Community 93 - "verify_transfers"
Cohesion: 0.22
Nodes (27): book_copy_and_cut_on_fjall(), book_copy_and_cut_on_postgres(), COMMAND, confirmed_delete_racing_a_legacy_create_cannot_hide_the_new_subtree(), create_book(), create_checks_namespaces_receipts_and_clicked_targets(), create_tag(), create_ws() (+19 more)

### Community 94 - ".apply"
Cohesion: 0.18
Nodes (18): command(), Completed, CONFLICT, INVALID, Library, request_id(), revision(), ApiError (+10 more)

### Community 95 - "useResource.ts"
Cohesion: 0.13
Nodes (16): Navigation(), renderBranch(), toggle(), scopeLabels, applySavedEntry(), countEntries(), countBranch(), EntryCount (+8 more)

### Community 96 - "ContextMenu.tsx"
Cohesion: 0.18
Nodes (22): clamp(), ContextMenu(), cancelHover(), dismiss(), hover(), keyDown(), panelView(), position() (+14 more)

### Community 97 - "postgres_store_contract"
Cohesion: 0.54
Nodes (7): postgres_store_contract(), PgPool, SharedStore, verify_concurrent_commits(), verify_format_version(), verify_prefixes(), verify_rollback()

### Community 98 - "authorize"
Cohesion: 0.29
Nodes (7): authorize(), Auth, Request, Response, State, StatusCode, Next

### Community 99 - "move_page"
Cohesion: 0.17
Nodes (14): conflicting_ids(), move_page(), ApiResult, HashSet, Path, Request, SharedStore, State (+6 more)

### Community 100 - "main"
Cohesion: 0.40
Nodes (5): main(), main(), document_request_limit(), relative(), PathBuf

### Community 101 - "seed.rs"
Cohesion: 0.24
Nodes (13): BTreeSet, asset(), BookFixture, PageFixture, Entry, Option, Record, Self (+5 more)

### Community 102 - "DocumentLimits"
Cohesion: 0.50
Nodes (4): Config, DocumentLimits, FileConfig, Default

### Community 103 - "catalog.rs"
Cohesion: 0.17
Nodes (15): claim(), decode(), owner_key(), read_row(), read_rows(), BTreeMap, Fn, FnOnce (+7 more)

### Community 104 - "menuTabs.test.ts"
Cohesion: 0.18
Nodes (15): action(), documentMenu(), destinations(), kinds, MenuActions, owningBook(), submenu(), Destination (+7 more)

### Community 105 - "Document"
Cohesion: 0.24
Nodes (5): Block, Body, Document, Deserialize, Self

### Community 106 - "Error"
Cohesion: 0.25
Nodes (9): Error, From, IntoResponse, deserialize_caption(), deserialize_object(), D, T, D (+1 more)

### Community 107 - "wasm.rs"
Cohesion: 0.31
Nodes (10): decode(), decode_value(), encode_request(), encode_write(), Deserialize, Serialize, Vec, to_js() (+2 more)

### Community 108 - "reader/DocumentContent.tsx"
Cohesion: 0.29
Nodes (10): DocumentContent(), DocumentNavigation, OpenDocument, renderBlock(), renderBlocks(), renderInline(), renderRow(), BlockNode (+2 more)

### Community 109 - "HeadingLevel"
Cohesion: 0.50
Nodes (3): HeadingLevel, From, u8

### Community 111 - "choose"
Cohesion: 0.50
Nodes (4): backgroundMenu(), choose(), create(), menuItem()

## Knowledge Gaps
- **349 isolated node(s):** `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL`, `EMAIL_TTL`, `RATE_WINDOW` (+344 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 673 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **5 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `writer_app`, `user`, `document.rs`, `records`, `auth/src/tests.rs`, `Cookies`, `parse_key`, `records.rs`, `AuthConfig`, `.verify_assertion`, `.stage_credential`, `ssdf/tests/contract.rs`, `router.rs`, `postgres/src/lib.rs`, `Projection`, `mutations.rs`, `Uuid`, `documents/src/tests.rs`, `Catalog`, `delivery.rs`, `Batch`, `Memory`, `DocumentHooks`, `content/src/main.rs`, `Transfer`, `authority/src/main.rs`, `.apply`, `move_page`, `main`, `seed.rs`, `catalog.rs`, `Document`, `HeadingLevel`?**
  _High betweenness centrality (0.523) - this node is a cross-community bridge._
- **Why does `Harness` connect `auth/src/tests.rs` to `.drop`, `TabDragSurface`, `String`?**
  _High betweenness centrality (0.447) - this node is a cross-community bridge._
- **Why does `Drop` connect `TabDragSurface` to `auth/src/tests.rs`?**
  _High betweenness centrality (0.438) - this node is a cross-community bridge._
- **What connects `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL` to the rest of the system?**
  _349 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.11764705882352941 - nodes in this community are weakly interconnected._