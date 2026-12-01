# Graph Report - SousARC-v0.3-Implement  (2026-12-01)

## Corpus Check
- 191 files · ~99,477 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 27 file(s) not represented in the graph (top: .css 20, (none) 4, .toml 3)

## Summary
- 2048 nodes · 4921 edges · 89 communities (80 shown, 5 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 232 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `5003cfdd`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- doc-nav.test.ts
- compilerOptions
- sousarc-v3-mock/package.json
- compilerOptions
- DocumentEditor.tsx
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
- content/src/main.rs
- fjall/src/lib.rs
- Batch
- Cookies
- email-delivery.spec.ts
- api.rs
- records.rs
- Account.tsx
- AuthConfig
- web/package.json
- Reader.tsx
- String
- session.ts
- challenges.rs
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
- Workspace.tsx
- reader/DocumentContent.tsx
- reader.test.ts
- tabs.ts
- editor-model.test.ts
- e2e/editor.spec.ts
- commands.ts
- TabDragSurface
- .save
- codeBlock.ts
- src/App.tsx
- draftStore.ts
- ui.spec.ts
- Uuid
- user
- Catalog
- adapter.ts
- documents/src/tests.rs
- model/src/lib.rs
- dependencies
- delivery.rs
- .stage_credential
- startHarness
- catalog.rs
- Memory
- DocumentEvent
- PausedWrite
- Navigation.tsx
- hooks/tests/contract.rs
- RichTextEditor.tsx
- private-library.spec.ts
- DocumentHooks
- process.rs
- devDependencies

## God Nodes (most connected - your core abstractions)
1. `Reader()` - 39 edges
2. `EditorSession` - 37 edges
3. `Batch` - 34 edges
4. `Account()` - 33 edges
5. `button()` - 26 edges
6. `Namespace` - 25 edges
7. `Catalog` - 24 edges
8. `Document` - 23 edges
9. `Cookies` - 21 edges
10. `parse_key()` - 19 edges

## Surprising Connections (you probably didn't know these)
- `Harness` --implements--> `Drop`  [EXTRACTED]
  crates/auth/src/tests.rs → web/src/reader/TabDragSurface.tsx
- `delivery_worker()` --calls--> `wait_empty()`  [INFERRED]
  crates/documents/src/hooks/tests/process.rs → crates/documents/src/hooks/tests/contract.rs
- `verify_email_token()` --calls--> `matches_hash()`  [INFERRED]
  crates/auth/src/flows.rs → crates/auth/src/crypto.rs
- `csrf_media_limits_and_expiry_are_applied_before_verification()` --calls--> `hash_secret()`  [INFERRED]
  crates/auth/src/tests.rs → crates/auth/src/crypto.rs
- `lookup_user()` --calls--> `account_key()`  [INFERRED]
  crates/auth/src/lib.rs → crates/auth/src/records.rs

## Import Cycles
- None detected.

## Communities (89 total, 5 thin omitted)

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

### Community 4 - "DocumentEditor.tsx"
Cohesion: 0.16
Nodes (14): DocumentRow, DocumentViewer(), DocumentTarget, useDocumentSource(), DocumentEditor(), drop(), paste(), formatGroups (+6 more)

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
Nodes (12): App(), DocNav(), DocNavProps, workshopAssetUrls, WorkshopDocuments, DocumentSource, useWorkshopSource(), PageFooter() (+4 more)

### Community 10 - "helpers.ts"
Cohesion: 0.12
Nodes (16): assets, book, culture, life, mockJson(), openEditor(), ready(), settings (+8 more)

### Community 11 - "bindTooltipEvents"
Cohesion: 0.08
Nodes (36): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PageHeader(), bindTooltipEvents(), cancelTimers() (+28 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.09
Nodes (41): previousAnchors, reviews, FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries() (+33 more)

### Community 13 - "AuthenticatorForms.tsx"
Cohesion: 0.09
Nodes (26): AuthenticationPurpose, CreationPurpose, KeyChallenge, Method, AuthenticateForm(), submit(), Authenticator, AuthenticatorFormProps (+18 more)

### Community 14 - "document.rs"
Cohesion: 0.07
Nodes (48): Block, Error, From, IntoResponse, Block, Body, Cell, deserialize_caption() (+40 more)

### Community 15 - "records"
Cohesion: 0.22
Nodes (20): encoded_head(), INDEXED_BYTES, IndexRow, normalized(), prefix(), records(), reindex(), replacement() (+12 more)

### Community 16 - "reader/types.ts"
Cohesion: 0.09
Nodes (24): api, Decoder, Kind, ReaderPayload, OpenEntry, PaneProps, ReadingPane(), ViewPosition (+16 more)

### Community 17 - "auth/src/tests.rs"
Cohesion: 0.10
Nodes (43): assertion_proof(), Client, code_only_registration_and_recovery_keep_their_policy_across_delivery_changes(), concurrent_registration_reserves_the_key_and_keeps_the_user_id_unique(), config(), config_without_smtp(), csrf_media_limits_and_expiry_are_applied_before_verification(), delivery_defaults_off_and_only_enabled_delivery_requires_smtp() (+35 more)

### Community 18 - "content/src/main.rs"
Cohesion: 0.05
Nodes (57): CertificateDer, ClientConfig, Config, Args, Authority, authorize(), Command, Config (+49 more)

### Community 19 - "fjall/src/lib.rs"
Cohesion: 0.17
Nodes (16): encode_key(), FjallStore, FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open(), prepare_directory(), RECORD_PREFIX (+8 more)

### Community 20 - "Batch"
Cohesion: 0.13
Nodes (14): T, Stored<T>, Memory, BTreeMap, Mutex, Batch, deadline_expired(), Option (+6 more)

### Community 21 - "Cookies"
Cohesion: 0.13
Nodes (19): matches_hash(), Auth, ensure_flow_live(), issue_session(), IssuedPre, IssuedSession, Limit, new_email_token() (+11 more)

### Community 22 - "email-delivery.spec.ts"
Cohesion: 0.18
Nodes (30): account(), button(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness, heading() (+22 more)

### Community 23 - "api.rs"
Cohesion: 0.12
Nodes (34): ApiError, .NOT_FOUND, document(), document_header(), DocumentState, HeaderQuery, list_workshops(), msgpack() (+26 more)

### Community 24 - "records.rs"
Cohesion: 0.11
Nodes (28): Active, Option, Account, Binding, CAS_RETRIES, Challenge, CHALLENGE_TTL, ChallengeState (+20 more)

### Community 25 - "Account.tsx"
Cohesion: 0.09
Nodes (22): captureLink(), Addition, apiMessages, errorMessage(), Screen, Actions, AuthError, CreateChallenge (+14 more)

### Community 26 - "AuthConfig"
Cohesion: 0.08
Nodes (30): Address, AsyncSmtpTransport, AuthConfig, AuthConfigInput, Mailer, normalize_email(), Option, Self (+22 more)

### Community 27 - "web/package.json"
Cohesion: 0.09
Nodes (22): @codemirror/lang-markdown, @codemirror/view, prosemirror-keymap, prosemirror-schema-list, prosemirror-transform, @playwright/test, react, react-dom (+14 more)

### Community 28 - "Reader.tsx"
Cohesion: 0.14
Nodes (38): clearReadAddress(), readAddress(), Reader(), browse(), metadata(), onSaved(), openEntry(), patchTab() (+30 more)

### Community 29 - "String"
Cohesion: 0.14
Nodes (25): AsRef, Challenge, credential_indexes(), valid_webauthn_id(), email_hint(), argon2(), decode(), encode() (+17 more)

### Community 30 - "session.ts"
Cohesion: 0.06
Nodes (46): DocumentEditor(), notify(), save(), DocumentInformation(), EditorProps, histories, createEditorApi(), request() (+38 more)

### Community 31 - "challenges.rs"
Cohesion: 0.12
Nodes (18): AuthenticationResult, CreateProof, GetProof, mldsa_challenge(), mldsa_ids(), passkeys(), Item, Iterator (+10 more)

### Community 32 - "ssdf/tests/contract.rs"
Cohesion: 0.05
Nodes (77): BTreeSet, asset(), BookFixture, PageFixture, Entry, Option, Record, Self (+69 more)

### Community 33 - "layout.ts"
Cohesion: 0.14
Nodes (28): canDrop(), DropTarget, Layout, maxNodeId(), Metrics, minimumSize(), moveLayout(), Pane (+20 more)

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
Cohesion: 0.17
Nodes (20): creates_private_directories_and_rejects_broad_permissions(), opens_exclusively(), oversized_key_aborts_batch(), rejects_unknown_or_missing_format(), reopens_committed_records(), satisfies_shared_contract(), tempdir(), writer_wait_checks_expiry() (+12 more)

### Community 53 - "Workspace.tsx"
Cohesion: 0.33
Nodes (4): narrowScreen, subscribeToWidth(), useNarrowScreen(), Workspace()

### Community 54 - "reader/DocumentContent.tsx"
Cohesion: 0.23
Nodes (12): DocumentContent(), DocumentNavigation, InlineLink(), OpenDocument, renderBlock(), renderBlocks(), renderInline(), renderRow() (+4 more)

### Community 55 - "reader.test.ts"
Cohesion: 0.17
Nodes (14): documentUrl(), Address(), DocumentViewHeader(), kindLabel(), tagKinds, ReaderTab, Tabs, DocumentHeader (+6 more)

### Community 56 - "tabs.ts"
Cohesion: 0.37
Nodes (12): DocumentRef, identifier(), initialTabs(), newTab(), nullableString(), offset(), record(), restoreTabs() (+4 more)

### Community 57 - "editor-model.test.ts"
Cohesion: 0.10
Nodes (32): prosemirror-state, freshSlice(), copy(), fresh(), identityPlugin, Occurrence, occurrences(), repair() (+24 more)

### Community 58 - "e2e/editor.spec.ts"
Cohesion: 0.10
Nodes (32): addTags(), article(), bodyEditor(), book, create(), edit(), editPath(), entry() (+24 more)

### Community 59 - "commands.ts"
Cohesion: 0.15
Nodes (29): prosemirror-history, prosemirror-view, makeTable(), tableParts(), ancestor(), blankRow(), headingCommand(), inlineCommand() (+21 more)

### Community 60 - "TabDragSurface"
Cohesion: 0.19
Nodes (14): Edge, Drag, Drop, dropAt(), edgeAt(), TabDragSurface(), cancel(), clear() (+6 more)

### Community 61 - ".save"
Cohesion: 0.14
Nodes (26): ApiError, claim(), Action, Change, Completed, create(), editable(), Editor (+18 more)

### Community 62 - "codeBlock.ts"
Cohesion: 0.13
Nodes (17): @codemirror/commands, @codemirror/language, @codemirror/language-data, @codemirror/state, @lezer/highlight, prosemirror-commands, CodeBlock(), codeBlockArrowKeys (+9 more)

### Community 64 - "draftStore.ts"
Cohesion: 0.14
Nodes (18): database(), deleteOwner(), DraftCandidate, DraftRecord, DraftStore, expired(), forgetOwnerDrafts(), invalidateLocal() (+10 more)

### Community 65 - "ui.spec.ts"
Cohesion: 0.12
Nodes (21): keyMethod, beginDrag(), book, box(), confirmRegistrationEmail(), culture, documents, drag() (+13 more)

### Community 66 - "Uuid"
Cohesion: 0.15
Nodes (4): advance(), Namespace, Self, Uuid

### Community 67 - "user"
Cohesion: 0.21
Nodes (21): seed_sprites(), app(), authentication_is_required_and_private_targets_are_indistinguishable(), concurrent_seed_is_idempotent_and_rejects_other_owners_without_partial_writes(), fresh_keys_allow_independent_samples_for_multiple_owners(), get(), msgpack(), Hit (+13 more)

### Community 68 - "Catalog"
Cohesion: 0.25
Nodes (9): Catalog, entry_segment(), EntryRow, parse_key(), Entry, Item, Iterator, Option (+1 more)

### Community 69 - "adapter.ts"
Cohesion: 0.15
Nodes (18): prosemirror-model, blockNode(), bodyToDoc(), inlineNodes(), readBlock(), readInline(), readRow(), readSection() (+10 more)

### Community 70 - "documents/src/tests.rs"
Cohesion: 0.21
Nodes (16): encode(), Serialize, add_entry(), add_workshop(), BOOK, CULTURE, entry(), MAX_BYTES (+8 more)

### Community 71 - "model/src/lib.rs"
Cohesion: 0.24
Nodes (17): Operation, CreatePage, DocumentCrumb, DocumentHeader, EditSnapshot, Entry, Hit, Kind (+9 more)

### Community 72 - "dependencies"
Cohesion: 0.11
Nodes (18): dependencies, @codemirror/commands, @codemirror/lang-markdown, @codemirror/language, @codemirror/language-data, @codemirror/state, @codemirror/view, @lezer/highlight (+10 more)

### Community 73 - "delivery.rs"
Cohesion: 0.24
Nodes (15): deliver(), drain(), EFFECT_WINDOW, lane(), LEASE_SECONDS, now_ms(), POLL, RENEW (+7 more)

### Community 74 - ".stage_credential"
Cohesion: 0.29
Nodes (7): Auth, creation_purpose(), Flow, Option, Response, account_key(), challenge_key()

### Community 75 - "startHarness"
Cohesion: 0.24
Nodes (15): availablePort(), Backend, editorTagBinary(), repo, startHarness(), close(), configureEmail(), ready() (+7 more)

### Community 76 - "catalog.rs"
Cohesion: 0.22
Nodes (14): decode(), owner_key(), read_row(), read_rows(), BTreeMap, Fn, FnOnce, SharedStore (+6 more)

### Community 77 - "Memory"
Cohesion: 0.19
Nodes (6): Memory, BTreeMap, Mutex, Option, Record, Vec

### Community 78 - "DocumentEvent"
Cohesion: 0.21
Nodes (10): Pending, Option, Self, DocumentEvent, EventType, queued_prefix(), JoinHandle, Kind (+2 more)

### Community 79 - "PausedWrite"
Cohesion: 0.18
Nodes (10): PausedWrite, Arc, Box, Fn, Option, Record, Send, Sync (+2 more)

### Community 80 - "Navigation.tsx"
Cohesion: 0.30
Nodes (9): Navigation(), renderBranch(), toggle(), scopeLabels, countEntries(), countBranch(), EntryCount, groupEntries() (+1 more)

### Community 81 - "hooks/tests/contract.rs"
Cohesion: 0.36
Nodes (10): competing_consumers(), document_batch(), event(), restart(), F, SharedStore, UnboundedSender, stalled_renewal() (+2 more)

### Community 82 - "RichTextEditor.tsx"
Cohesion: 0.33
Nodes (10): docToBody(), Props, RichTextEditor(), sessions, createEditorState(), EditableBody, check(), assign() (+2 more)

### Community 83 - "private-library.spec.ts"
Cohesion: 0.36
Nodes (8): api(), authenticate(), Challenge, emailToken(), enroll(), Method, proof(), register()

### Community 84 - "DocumentHooks"
Cohesion: 0.29
Nodes (6): DocumentHooks, BTreeMap, F, Handler, Self, Into

### Community 85 - "process.rs"
Cohesion: 0.33
Nodes (6): CRASH_AFTER_EFFECT, delivery_worker(), restart(), Path, run_worker(), WORKER

### Community 86 - "devDependencies"
Cohesion: 0.29
Nodes (7): devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom, typescript, vite

## Knowledge Gaps
- **320 isolated node(s):** `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL`, `EMAIL_TTL`, `RATE_WINDOW` (+315 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 576 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **5 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `document.rs`, `records`, `auth/src/tests.rs`, `content/src/main.rs`, `Batch`, `Cookies`, `api.rs`, `records.rs`, `AuthConfig`, `challenges.rs`, `ssdf/tests/contract.rs`, `router.rs`, `postgres/src/lib.rs`, `.save`, `Uuid`, `Catalog`, `documents/src/tests.rs`, `model/src/lib.rs`, `delivery.rs`, `.stage_credential`, `Memory`, `DocumentEvent`, `DocumentHooks`?**
  _High betweenness centrality (0.492) - this node is a cross-community bridge._
- **Why does `Harness` connect `auth/src/tests.rs` to `.drop`, `TabDragSurface`, `String`?**
  _High betweenness centrality (0.415) - this node is a cross-community bridge._
- **Why does `Drop` connect `TabDragSurface` to `auth/src/tests.rs`?**
  _High betweenness centrality (0.409) - this node is a cross-community bridge._
- **Are the 5 inferred relationships involving `Account()` (e.g. with `logout()` and `recheck()`) actually correct?**
  _`Account()` has 5 INFERRED edges - model-reasoned connections that need verification._
- **What connects `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL` to the rest of the system?**
  _320 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._