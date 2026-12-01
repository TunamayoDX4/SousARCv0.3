# Graph Report - SousARC-v0.3-Implement  (2026-12-01)

## Corpus Check
- 196 files · ~104,109 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 27 file(s) not represented in the graph (top: .css 20, (none) 4, .toml 3)

## Summary
- 2129 nodes · 5158 edges · 103 communities (92 shown, 7 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 277 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `b6c03db2`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- doc-nav.test.ts
- compilerOptions
- sousarc-v3-mock/package.json
- compilerOptions
- app/editor/DocumentEditor.tsx
- document.ts
- SplitLayout
- .oxlintrc.json
- app/App.tsx
- sousarc-v3-mock/tsconfig.json
- helpers.ts
- bindTooltipEvents
- ReviewPage.tsx
- AuthenticatorForms.tsx
- document.rs
- records
- reader/types.ts
- auth/src/tests.rs
- transport/src/lib.rs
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
- rename
- Reader.tsx
- Projection
- reader.test.ts
- tabs.ts
- editor-model.test.ts
- e2e/editor.spec.ts
- commands.ts
- TabDragSurface
- mutations.rs
- reader/DocumentContent.tsx
- src/App.tsx
- draftStore.ts
- ui.spec.ts
- String
- documents/src/tests.rs
- Catalog
- adapter.ts
- seed.rs
- model/src/lib.rs
- dependencies
- delivery.rs
- Batch
- startHarness
- catalog.rs
- Memory
- DocumentHooks
- PausedWrite
- Self
- hooks/tests/contract.rs
- RichTextEditor.tsx
- private-library.spec.ts
- .register
- process.rs
- devDependencies
- content/src/main.rs
- Document
- authority/src/main.rs
- Error
- wasm.rs
- editor/schema.ts
- useTreeReorder
- codeBlockView
- postgres_store_contract
- authorize
- recovery-resume.spec.ts
- main
- useDocumentSource.ts
- DocumentLimits

## God Nodes (most connected - your core abstractions)
1. `Reader()` - 41 edges
2. `EditorSession` - 37 edges
3. `Batch` - 34 edges
4. `Account()` - 33 edges
5. `Namespace` - 26 edges
6. `button()` - 26 edges
7. `Catalog` - 24 edges
8. `Document` - 23 edges
9. `parse_key()` - 22 edges
10. `Cookies` - 21 edges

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

## Communities (103 total, 7 thin omitted)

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
Cohesion: 0.17
Nodes (13): DocumentRow, DocumentViewer(), DocumentTarget, useDocumentSource(), DocumentEditor(), drop(), paste(), formatGroups (+5 more)

### Community 5 - "document.ts"
Cohesion: 0.46
Nodes (13): children(), loadDocument(), NodeParser, parseBlock(), parseCell(), parseDocument(), parseInline(), parseItem() (+5 more)

### Community 6 - "SplitLayout"
Cohesion: 0.15
Nodes (17): flexible, ResizeGesture, SplitLayout(), measurePair(), minimum(), moveResize(), paneSize(), resize() (+9 more)

### Community 7 - ".oxlintrc.json"
Cohesion: 0.33
Nodes (5): plugins, rules, react/only-export-components, react/rules-of-hooks, $schema

### Community 8 - "app/App.tsx"
Cohesion: 0.13
Nodes (12): App(), DocNav(), DocNavProps, WorkshopDocuments, useWorkshopSource(), PageFooter(), PageFooterProps, PageHeader() (+4 more)

### Community 10 - "helpers.ts"
Cohesion: 0.12
Nodes (16): assets, book, culture, life, mockJson(), openEditor(), ready(), settings (+8 more)

### Community 11 - "bindTooltipEvents"
Cohesion: 0.09
Nodes (35): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, bindTooltipEvents(), cancelTimers(), close() (+27 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.09
Nodes (41): previousAnchors, reviews, FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries() (+33 more)

### Community 13 - "AuthenticatorForms.tsx"
Cohesion: 0.09
Nodes (26): AuthenticationPurpose, CreationPurpose, KeyChallenge, Method, AuthenticateForm(), submit(), Authenticator, AuthenticatorFormProps (+18 more)

### Community 14 - "document.rs"
Cohesion: 0.17
Nodes (23): Block, Cell, Heading, Inline, inline_text(), KeyWalk, KeyWalk<'a>, LinkTarget (+15 more)

### Community 15 - "records"
Cohesion: 0.23
Nodes (18): encoded_head(), INDEXED_BYTES, IndexRow, normalized(), prefix(), records(), replacement(), BTreeMap (+10 more)

### Community 16 - "reader/types.ts"
Cohesion: 0.08
Nodes (39): DocumentInformation(), api, Decoder, Kind, ReaderPayload, Navigation(), renderBranch(), toggle() (+31 more)

### Community 17 - "auth/src/tests.rs"
Cohesion: 0.10
Nodes (44): account_key(), assertion_proof(), Client, code_only_registration_and_recovery_keep_their_policy_across_delivery_changes(), concurrent_registration_reserves_the_key_and_keeps_the_user_id_unique(), config(), config_without_smtp(), csrf_media_limits_and_expiry_are_applied_before_verification() (+36 more)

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
Nodes (18): Active, Auth, ensure_flow_live(), IssuedPre, Limit, Flow, Option, Response (+10 more)

### Community 22 - "email-delivery.spec.ts"
Cohesion: 0.25
Nodes (18): account(), button(), heading(), authUrl(), enrollKeyFile(), enrollPasskey(), expectDelivery(), KeyFile (+10 more)

### Community 23 - "api.rs"
Cohesion: 0.11
Nodes (38): ApiError, .NOT_FOUND, document(), document_header(), DocumentState, HeaderQuery, list_workshops(), msgpack() (+30 more)

### Community 24 - "records.rs"
Cohesion: 0.10
Nodes (29): credential_indexes(), new_email_token(), Account, CAS_RETRIES, Challenge, CHALLENGE_TTL, ChallengeState, Credential (+21 more)

### Community 25 - "Account.tsx"
Cohesion: 0.09
Nodes (22): captureLink(), Addition, apiMessages, errorMessage(), Screen, Actions, AuthError, CreateChallenge (+14 more)

### Community 26 - "AuthConfig"
Cohesion: 0.09
Nodes (29): Address, AsyncSmtpTransport, AuthConfig, AuthConfigInput, email_hint(), Mailer, normalize_email(), Option (+21 more)

### Community 27 - "web/package.json"
Cohesion: 0.09
Nodes (30): @codemirror/commands, @codemirror/lang-markdown, @codemirror/state, @codemirror/view, prosemirror-commands, prosemirror-history, prosemirror-keymap, prosemirror-schema-list (+22 more)

### Community 28 - "Reader"
Cohesion: 0.13
Nodes (33): reorderEntries(), replaceNode(), resizeLayout(), Reader(), browse(), metadata(), move(), onReorder() (+25 more)

### Community 29 - "crypto.rs"
Cohesion: 0.23
Nodes (14): AsRef, argon2(), decode(), encode(), hash(), hash_secret(), is_token(), matches_hash() (+6 more)

### Community 30 - "session.ts"
Cohesion: 0.06
Nodes (44): DocumentEditor(), notify(), save(), EditorProps, histories, createEditorApi(), request(), Decode (+36 more)

### Community 31 - ".stage_credential"
Cohesion: 0.10
Nodes (29): AuthenticationResult, Challenge, Auth, CreateProof, creation_purpose(), GetProof, mldsa_challenge(), mldsa_ids() (+21 more)

### Community 32 - "ssdf/tests/contract.rs"
Cohesion: 0.12
Nodes (33): from_mock(), all_seven_documents_match_their_mock_and_keep_every_key(), currency_heading_and_table_cell_point_to_the_same_section(), depth_body(), import(), maximum_v1_depth_can_be_wrapped_without_extending_the_document_limit(), MOCK, mock_body() (+25 more)

### Community 33 - "layout.ts"
Cohesion: 0.16
Nodes (25): canDrop(), DropTarget, Layout, maxNodeId(), Metrics, minimumSize(), moveLayout(), Pane (+17 more)

### Community 34 - "documents/types.ts"
Cohesion: 0.22
Nodes (13): DocumentContent(), renderBlock(), renderInline(), renderRow(), BlockNode, BookTag, DocumentBody, HeadingLevel (+5 more)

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
Cohesion: 0.12
Nodes (15): anchors, assert, bad, badLink, cycle, { decode, encode_write }, fixtures, { join } (+7 more)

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
Cohesion: 0.13
Nodes (12): belongsTo(), changed(), EditorSession, equal(), fromSnapshot(), loadError(), newBody(), targetKey() (+4 more)

### Community 45 - "dev-certs.sh"
Cohesion: 0.83
Nodes (3): make_ca(), make_leaf(), dev-certs.sh script

### Community 50 - "postgres/src/lib.rs"
Cohesion: 0.15
Nodes (18): Cow, decode_key(), encode_key(), FORMAT_VERSION, GET, initialize(), open(), PgStore (+10 more)

### Community 51 - ".drop"
Cohesion: 0.44
Nodes (8): creates_private_directories_and_rejects_broad_permissions(), opens_exclusively(), oversized_key_aborts_batch(), rejects_unknown_or_missing_format(), reopens_committed_records(), satisfies_shared_contract(), tempdir(), writer_wait_checks_expiry()

### Community 53 - "Reader.tsx"
Cohesion: 0.11
Nodes (15): clearReadAddress(), readAddress(), SearchForm(), OpenEntry, PaneProps, readPositions(), ViewPosition, ResourceStatus() (+7 more)

### Community 54 - "Projection"
Cohesion: 0.20
Nodes (15): Group, OrderRecord, Position, Projection, BTreeMap, Entry, Kind, Option (+7 more)

### Community 55 - "reader.test.ts"
Cohesion: 0.16
Nodes (18): documentUrl(), Address(), DocumentViewHeader(), kindLabel(), tagKinds, addTab(), beginEditing(), editingDocument() (+10 more)

### Community 56 - "tabs.ts"
Cohesion: 0.37
Nodes (12): DocumentRef, identifier(), initialTabs(), newTab(), nullableString(), offset(), record(), restoreTabs() (+4 more)

### Community 57 - "editor-model.test.ts"
Cohesion: 0.21
Nodes (15): freshSlice(), copy(), fresh(), separateInlineCopies(), newKey(), allKeys(), Block, body() (+7 more)

### Community 58 - "e2e/editor.spec.ts"
Cohesion: 0.09
Nodes (35): button(), run(), addTags(), article(), bodyEditor(), book, create(), edit() (+27 more)

### Community 59 - "commands.ts"
Cohesion: 0.19
Nodes (25): makeTable(), tableParts(), ancestor(), blankRow(), headingCommand(), inlineCommand(), insertBlock(), insertCode (+17 more)

### Community 60 - "TabDragSurface"
Cohesion: 0.19
Nodes (14): Edge, Drag, Drop, dropAt(), edgeAt(), TabDragSurface(), cancel(), clear() (+6 more)

### Community 61 - "mutations.rs"
Cohesion: 0.17
Nodes (26): ApiError, Bytes, Action, Change, Completed, create(), editable(), Editor (+18 more)

### Community 62 - "reader/DocumentContent.tsx"
Cohesion: 0.13
Nodes (22): @codemirror/language, @codemirror/language-data, @lezer/highlight, CodeBlock(), codeChange(), renderCode(), codeLanguage(), CodeToken (+14 more)

### Community 64 - "draftStore.ts"
Cohesion: 0.14
Nodes (18): database(), deleteOwner(), DraftCandidate, DraftRecord, DraftStore, expired(), forgetOwnerDrafts(), invalidateLocal() (+10 more)

### Community 65 - "ui.spec.ts"
Cohesion: 0.11
Nodes (26): downloadKeyFile(), enterKeySecrets(), fillSecret(), Harness, keyMethod, saveRecoveryCodes(), beginDrag(), book (+18 more)

### Community 66 - "String"
Cohesion: 0.21
Nodes (5): advance(), Namespace, Uuid, User, String

### Community 67 - "documents/src/tests.rs"
Cohesion: 0.06
Nodes (83): encode(), parse_key(), Serialize, reindex(), User, editor_router(), Router, SharedStore (+75 more)

### Community 68 - "Catalog"
Cohesion: 0.19
Nodes (11): Catalog, entry_segment(), EntryRow, Entry, Item, Iterator, Option, Vec (+3 more)

### Community 69 - "adapter.ts"
Cohesion: 0.14
Nodes (19): prosemirror-model, blockNode(), bodyToDoc(), inlineNodes(), readBlock(), readInline(), readRow(), readSection() (+11 more)

### Community 70 - "seed.rs"
Cohesion: 0.26
Nodes (13): BTreeSet, asset(), BookFixture, PageFixture, Entry, Option, Record, Self (+5 more)

### Community 71 - "model/src/lib.rs"
Cohesion: 0.23
Nodes (19): CreatePage, DocumentCrumb, DocumentHeader, EditSnapshot, Entry, GroupVersion, Hit, Kind (+11 more)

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

### Community 76 - "catalog.rs"
Cohesion: 0.21
Nodes (13): claim(), decode(), owner_key(), read_row(), read_rows(), BTreeMap, Fn, FnOnce (+5 more)

### Community 77 - "Memory"
Cohesion: 0.19
Nodes (6): Memory, BTreeMap, Mutex, Option, Record, Vec

### Community 78 - "DocumentHooks"
Cohesion: 0.21
Nodes (11): DocumentEvent, DocumentHooks, EventType, queued_prefix(), BTreeMap, Handler, JoinHandle, Kind (+3 more)

### Community 79 - "PausedWrite"
Cohesion: 0.20
Nodes (9): PausedWrite, Arc, Box, Option, Record, Send, Sync, Vec (+1 more)

### Community 80 - "Self"
Cohesion: 0.18
Nodes (6): Block, Body, HeadingLevel, From, Self, u8

### Community 81 - "hooks/tests/contract.rs"
Cohesion: 0.35
Nodes (10): competing_consumers(), event(), restart(), F, Fn, SharedStore, UnboundedSender, stalled_renewal() (+2 more)

### Community 82 - "RichTextEditor.tsx"
Cohesion: 0.33
Nodes (10): docToBody(), Props, RichTextEditor(), sessions, createEditorState(), EditableBody, check(), assign() (+2 more)

### Community 83 - "private-library.spec.ts"
Cohesion: 0.36
Nodes (8): api(), authenticate(), Challenge, emailToken(), enroll(), Method, proof(), register()

### Community 84 - ".register"
Cohesion: 0.40
Nodes (3): F, Self, Into

### Community 85 - "process.rs"
Cohesion: 0.33
Nodes (6): CRASH_AFTER_EFFECT, delivery_worker(), restart(), Path, run_worker(), WORKER

### Community 86 - "devDependencies"
Cohesion: 0.15
Nodes (12): devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom, typescript, vite, scripts (+4 more)

### Community 89 - "content/src/main.rs"
Cohesion: 0.19
Nodes (14): api_error(), ApiError, Args, Config, is_editor_path(), proxy(), proxy_applies_the_larger_limit_only_to_document_writes(), PathBuf (+6 more)

### Community 90 - "Document"
Cohesion: 0.23
Nodes (12): Document, Deserialize, decode_named(), encode(), T, Vec, pack(), pack_with_limit() (+4 more)

### Community 91 - "authority/src/main.rs"
Cohesion: 0.26
Nodes (10): Args, Authority, Command, Config, database_env(), Path, PathBuf, SharedStore (+2 more)

### Community 92 - "Error"
Cohesion: 0.25
Nodes (9): Error, From, IntoResponse, deserialize_caption(), deserialize_object(), D, T, D (+1 more)

### Community 93 - "wasm.rs"
Cohesion: 0.31
Nodes (10): decode(), decode_value(), encode_request(), encode_write(), Deserialize, Serialize, Vec, to_js() (+2 more)

### Community 94 - "editor/schema.ts"
Cohesion: 0.20
Nodes (10): anchored, cell, heading, key, keyed, linkIssue(), list, rowGroup (+2 more)

### Community 95 - "useTreeReorder"
Cohesion: 0.38
Nodes (11): useTreeReorder(), cancel(), dropAt(), escape(), handleProps(), interrupted(), move(), preview() (+3 more)

### Community 97 - "postgres_store_contract"
Cohesion: 0.54
Nodes (7): postgres_store_contract(), PgPool, SharedStore, verify_concurrent_commits(), verify_format_version(), verify_prefixes(), verify_rollback()

### Community 98 - "authorize"
Cohesion: 0.29
Nodes (7): authorize(), Auth, Request, Response, State, StatusCode, Next

### Community 99 - "recovery-resume.spec.ts"
Cohesion: 0.48
Nodes (6): enablePasskey(), mailToken(), recoveryCodes(), Harness, register(), startRegistration()

### Community 100 - "main"
Cohesion: 0.40
Nodes (5): main(), main(), document_request_limit(), relative(), PathBuf

### Community 102 - "DocumentLimits"
Cohesion: 0.50
Nodes (4): Config, DocumentLimits, FileConfig, Default

## Knowledge Gaps
- **325 isolated node(s):** `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL`, `EMAIL_TTL`, `RATE_WINDOW` (+320 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 599 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **7 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `document.rs`, `records`, `auth/src/tests.rs`, `Cookies`, `api.rs`, `records.rs`, `AuthConfig`, `crypto.rs`, `.stage_credential`, `ssdf/tests/contract.rs`, `router.rs`, `postgres/src/lib.rs`, `Projection`, `mutations.rs`, `documents/src/tests.rs`, `Catalog`, `seed.rs`, `model/src/lib.rs`, `delivery.rs`, `Batch`, `catalog.rs`, `Memory`, `DocumentHooks`, `Self`, `.register`, `content/src/main.rs`, `authority/src/main.rs`, `main`?**
  _High betweenness centrality (0.518) - this node is a cross-community bridge._
- **Why does `Harness` connect `auth/src/tests.rs` to `String`, `.drop`, `TabDragSurface`?**
  _High betweenness centrality (0.431) - this node is a cross-community bridge._
- **Why does `Drop` connect `TabDragSurface` to `auth/src/tests.rs`?**
  _High betweenness centrality (0.425) - this node is a cross-community bridge._
- **Are the 5 inferred relationships involving `Account()` (e.g. with `logout()` and `recheck()`) actually correct?**
  _`Account()` has 5 INFERRED edges - model-reasoned connections that need verification._
- **What connects `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL` to the rest of the system?**
  _325 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._