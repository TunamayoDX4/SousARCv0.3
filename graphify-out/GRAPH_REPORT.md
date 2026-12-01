# Graph Report - SousARC-v0.3-Implement  (2026-12-01)

## Corpus Check
- 201 files · ~109,929 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 27 file(s) not represented in the graph (top: .css 20, (none) 4, .toml 3)

## Summary
- 2230 nodes · 5489 edges · 104 communities (95 shown, 5 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 329 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `a1cfadcc`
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
- add_entry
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
- Reader.tsx
- .verify_assertion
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
- reader/types.ts
- Projection
- reader.test.ts
- tabs.ts
- editor-model.test.ts
- e2e/editor.spec.ts
- commands.ts
- TabDragSurface
- mutations.rs
- codeBlock.ts
- src/App.tsx
- draftStore.ts
- ui.spec.ts
- String
- documents/src/tests.rs
- Uuid
- adapter.ts
- seed.rs
- model/src/lib.rs
- dependencies
- delivery.rs
- Batch
- startHarness
- ApiError
- Memory
- DocumentHooks
- PausedWrite
- Self
- hooks/tests/contract.rs
- RichTextEditor.tsx
- private-library.spec.ts
- post
- process.rs
- devDependencies
- content/src/main.rs
- Document
- authority/src/main.rs
- Error
- wasm.rs
- .stage_credential
- useResource.ts
- reader/DocumentContent.tsx
- postgres_store_contract
- authorize
- move_page
- main
- CommitGate
- DocumentLimits
- Workspace.tsx

## God Nodes (most connected - your core abstractions)
1. `Reader()` - 41 edges
2. `Batch` - 38 edges
3. `EditorSession` - 37 edges
4. `Account()` - 33 edges
5. `Namespace` - 29 edges
6. `Catalog` - 27 edges
7. `button()` - 27 edges
8. `parse_key()` - 24 edges
9. `verify_persisted_move()` - 24 edges
10. `add_entry()` - 23 edges

## Surprising Connections (you probably didn't know these)
- `Harness` --implements--> `Drop`  [EXTRACTED]
  crates/auth/src/tests.rs → web/src/reader/TabDragSurface.tsx
- `verify_email_token()` --calls--> `matches_hash()`  [INFERRED]
  crates/auth/src/flows.rs → crates/auth/src/crypto.rs
- `delivery_worker()` --calls--> `wait_empty()`  [INFERRED]
  crates/documents/src/hooks/tests/process.rs → crates/documents/src/hooks/tests/contract.rs
- `credential_indexes()` --calls--> `encode()`  [INFERRED]
  crates/auth/src/challenges.rs → crates/auth/src/crypto.rs
- `csrf_media_limits_and_expiry_are_applied_before_verification()` --calls--> `hash_secret()`  [INFERRED]
  crates/auth/src/tests.rs → crates/auth/src/crypto.rs

## Import Cycles
- None detected.

## Communities (104 total, 5 thin omitted)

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
Cohesion: 0.18
Nodes (24): writer_app(), a_concurrent_reorder_of_either_group_rejects_the_move_atomically(), a_move_rechecks_descendant_ids_added_by_a_concurrent_create(), a_save_started_before_move_retries_with_effective_parent_and_preserves_a_concurrent_child(), Books, deep_cycle_and_simultaneous_opposite_moves_cannot_detach_a_subtree(), empty_conflict(), key() (+16 more)

### Community 7 - ".oxlintrc.json"
Cohesion: 0.33
Nodes (5): plugins, rules, react/only-export-components, react/rules-of-hooks, $schema

### Community 8 - "app/App.tsx"
Cohesion: 0.13
Nodes (12): App(), DocNav(), DocNavProps, workshopAssetUrls, WorkshopDocuments, DocumentSource, useWorkshopSource(), PageFooter() (+4 more)

### Community 10 - "add_entry"
Cohesion: 0.17
Nodes (25): encode(), Serialize, add_entry(), add_workshop(), Self, concurrent_create_and_other_group_reorder_retry_but_same_group_conflicts(), deeply_nested_pages_project_once_in_preorder(), groups_order_tree_search_and_tag_documents_after_reopen() (+17 more)

### Community 11 - "bindTooltipEvents"
Cohesion: 0.05
Nodes (53): mockNotifications, NotificationItem, NotificationWidget(), scheduleUpdate(), PopoverLayout, PageHeader(), flexible, ResizeGesture (+45 more)

### Community 12 - "ReviewPage.tsx"
Cohesion: 0.05
Nodes (57): previousAnchors, reviews, FindingDetail(), SourceEvidence(), sourceKindLabels, countKinds(), entriesOf(), filterEntries() (+49 more)

### Community 13 - "AuthenticatorForms.tsx"
Cohesion: 0.09
Nodes (26): AuthenticationPurpose, CreationPurpose, KeyChallenge, Method, AuthenticateForm(), submit(), Authenticator, AuthenticatorFormProps (+18 more)

### Community 14 - "document.rs"
Cohesion: 0.18
Nodes (22): Block, Cell, Heading, Inline, inline_text(), KeyWalk, KeyWalk<'a>, LinkTarget (+14 more)

### Community 15 - "records"
Cohesion: 0.22
Nodes (20): encoded_head(), INDEXED_BYTES, IndexRow, normalized(), prefix(), records(), reindex(), replacement() (+12 more)

### Community 16 - "Entry"
Cohesion: 0.10
Nodes (33): Navigation(), renderBranch(), toggle(), scopeLabels, hasOrderGroup(), parentPath(), Placement, ReorderRow (+25 more)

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
Cohesion: 0.24
Nodes (7): deadline_expired(), Option, Record, Send, Sync, Vec, Store

### Community 21 - "Cookies"
Cohesion: 0.12
Nodes (23): Active, Auth, issue_session(), IssuedPre, IssuedSession, Limit, new_email_token(), Flow (+15 more)

### Community 22 - "email-delivery.spec.ts"
Cohesion: 0.16
Nodes (32): account(), button(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness, heading() (+24 more)

### Community 23 - "parse_key"
Cohesion: 0.16
Nodes (30): document(), document_header(), DocumentState, HeaderQuery, list_workshops(), msgpack(), msgpack_bytes(), no_store() (+22 more)

### Community 24 - "records.rs"
Cohesion: 0.09
Nodes (27): credential_indexes(), Account, CAS_RETRIES, Challenge, CHALLENGE_TTL, ChallengeState, Credential, credential_key() (+19 more)

### Community 25 - "Account.tsx"
Cohesion: 0.09
Nodes (22): captureLink(), Addition, apiMessages, errorMessage(), Screen, Actions, AuthError, CreateChallenge (+14 more)

### Community 26 - "AuthConfig"
Cohesion: 0.08
Nodes (31): Address, AsyncSmtpTransport, AuthConfig, AuthConfigInput, email_hint(), Mailer, normalize_email(), Option (+23 more)

### Community 27 - "web/package.json"
Cohesion: 0.09
Nodes (22): @codemirror/lang-markdown, @codemirror/view, prosemirror-keymap, prosemirror-schema-list, prosemirror-transform, @playwright/test, react, react-dom (+14 more)

### Community 28 - "Reader.tsx"
Cohesion: 0.13
Nodes (40): releaseClosedEditorTabs(), clearReadAddress(), readAddress(), resizeLayout(), Reader(), browse(), metadata(), onSaved() (+32 more)

### Community 29 - ".verify_assertion"
Cohesion: 0.17
Nodes (19): AsRef, Challenge, valid_webauthn_id(), validate_webauthn_json(), argon2(), decode(), encode(), hash() (+11 more)

### Community 30 - "session.ts"
Cohesion: 0.06
Nodes (44): DocumentEditor(), notify(), save(), EditorProps, histories, createEditorApi(), request(), Decode (+36 more)

### Community 31 - "challenges.rs"
Cohesion: 0.15
Nodes (16): AuthenticationResult, CreateProof, GetProof, mldsa_challenge(), mldsa_ids(), passkeys(), Item, Iterator (+8 more)

### Community 32 - "ssdf/tests/contract.rs"
Cohesion: 0.14
Nodes (28): depth_body(), import(), maximum_v1_depth_can_be_wrapped_without_extending_the_document_limit(), MOCK, mock_body(), mock_documents(), MONEY, rejects_bad_ssdf_keys_and_messagepack() (+20 more)

### Community 33 - "layout.ts"
Cohesion: 0.14
Nodes (27): canDrop(), DropTarget, Layout, maxNodeId(), Metrics, minimumSize(), moveLayout(), Pane (+19 more)

### Community 34 - "documents/types.ts"
Cohesion: 0.22
Nodes (13): DocumentContent(), renderBlock(), renderInline(), renderRow(), BlockNode, BookTag, DocumentBody, HeadingLevel (+5 more)

### Community 35 - "router.rs"
Cohesion: 0.06
Nodes (39): AsHeaderName, Auth, build(), cookie_hash(), CredentialsStart, deserialize_present(), EmailConfirmation, Empty (+31 more)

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

### Community 53 - "reader/types.ts"
Cohesion: 0.10
Nodes (26): Decoder, Kind, moveTreeEntry(), PageIdConflict, updateReadAddress(), onReorder(), OpenEntry, PaneProps (+18 more)

### Community 54 - "Projection"
Cohesion: 0.18
Nodes (16): Group, OrderRecord, Position, Projection, BTreeMap, Entry, HashSet, Kind (+8 more)

### Community 55 - "reader.test.ts"
Cohesion: 0.19
Nodes (13): documentUrl(), Address(), DocumentViewHeader(), kindLabel(), tagKinds, Tabs, DocumentHeader, ChangeTabs (+5 more)

### Community 56 - "tabs.ts"
Cohesion: 0.37
Nodes (12): DocumentRef, identifier(), initialTabs(), newTab(), nullableString(), offset(), record(), restoreTabs() (+4 more)

### Community 57 - "editor-model.test.ts"
Cohesion: 0.10
Nodes (32): prosemirror-state, freshSlice(), copy(), fresh(), identityPlugin, Occurrence, occurrences(), repair() (+24 more)

### Community 58 - "e2e/editor.spec.ts"
Cohesion: 0.11
Nodes (41): article(), book, createPath, edit(), editPath(), entry(), form(), Harness (+33 more)

### Community 59 - "commands.ts"
Cohesion: 0.15
Nodes (29): prosemirror-history, prosemirror-view, makeTable(), tableParts(), ancestor(), blankRow(), headingCommand(), inlineCommand() (+21 more)

### Community 60 - "TabDragSurface"
Cohesion: 0.19
Nodes (14): Edge, Drag, Drop, dropAt(), edgeAt(), TabDragSurface(), cancel(), clear() (+6 more)

### Community 61 - "mutations.rs"
Cohesion: 0.15
Nodes (29): ApiError, Bytes, Action, Change, Completed, create(), editable(), Editor (+21 more)

### Community 62 - "codeBlock.ts"
Cohesion: 0.13
Nodes (17): @codemirror/commands, @codemirror/language, @codemirror/language-data, @codemirror/state, @lezer/highlight, prosemirror-commands, CodeBlock(), codeBlockArrowKeys (+9 more)

### Community 64 - "draftStore.ts"
Cohesion: 0.14
Nodes (18): database(), deleteOwner(), DraftCandidate, DraftRecord, DraftStore, expired(), forgetOwnerDrafts(), invalidateLocal() (+10 more)

### Community 65 - "ui.spec.ts"
Cohesion: 0.12
Nodes (20): keyMethod, beginDrag(), book, box(), confirmRegistrationEmail(), culture, documents, drag() (+12 more)

### Community 66 - "String"
Cohesion: 0.23
Nodes (3): advance(), Namespace, String

### Community 67 - "documents/src/tests.rs"
Cohesion: 0.14
Nodes (33): app(), authentication_is_required_and_private_targets_are_indistinguishable(), BOOK, concurrent_seed_is_idempotent_and_rejects_other_owners_without_partial_writes(), CULTURE, entry(), fresh_keys_allow_independent_samples_for_multiple_owners(), get() (+25 more)

### Community 68 - "Uuid"
Cohesion: 0.12
Nodes (23): Catalog, claim(), decode(), entry_segment(), EntryRow, read_row(), read_rows(), BTreeMap (+15 more)

### Community 69 - "adapter.ts"
Cohesion: 0.15
Nodes (18): prosemirror-model, blockNode(), bodyToDoc(), inlineNodes(), readBlock(), readInline(), readRow(), readSection() (+10 more)

### Community 70 - "seed.rs"
Cohesion: 0.26
Nodes (13): BTreeSet, asset(), BookFixture, PageFixture, Entry, Option, Record, Self (+5 more)

### Community 71 - "model/src/lib.rs"
Cohesion: 0.15
Nodes (27): ConflictingPageId, CreatePage, DocumentCrumb, DocumentHeader, EditSnapshot, Entry, GroupVersion, Hit (+19 more)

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
Cohesion: 0.24
Nodes (15): availablePort(), Backend, editorTagBinary(), repo, startHarness(), close(), configureEmail(), ready() (+7 more)

### Community 76 - "ApiError"
Cohesion: 0.17
Nodes (11): ApiError, .NOT_FOUND, From, IntoResponse, Self, StatusCode, owner_key(), User (+3 more)

### Community 77 - "Memory"
Cohesion: 0.19
Nodes (6): Memory, BTreeMap, Mutex, Option, Record, Vec

### Community 78 - "DocumentHooks"
Cohesion: 0.15
Nodes (13): DocumentEvent, DocumentHooks, EventType, queued_prefix(), BTreeMap, F, Handler, JoinHandle (+5 more)

### Community 79 - "PausedWrite"
Cohesion: 0.20
Nodes (9): PausedWrite, Arc, Box, Notify, Option, Record, Send, Sync (+1 more)

### Community 80 - "Self"
Cohesion: 0.18
Nodes (6): Block, Body, HeadingLevel, From, Self, u8

### Community 81 - "hooks/tests/contract.rs"
Cohesion: 0.32
Nodes (11): competing_consumers(), document_batch(), event(), restart(), F, Fn, SharedStore, UnboundedSender (+3 more)

### Community 82 - "RichTextEditor.tsx"
Cohesion: 0.33
Nodes (10): docToBody(), Props, RichTextEditor(), sessions, createEditorState(), EditableBody, check(), assign() (+2 more)

### Community 83 - "private-library.spec.ts"
Cohesion: 0.36
Nodes (8): api(), authenticate(), Challenge, emailToken(), enroll(), Method, proof(), register()

### Community 84 - "post"
Cohesion: 0.19
Nodes (19): SharedStore, User, seed_sprites(), seed_sprites_with_fresh_keys(), assert_writer_contract(), change(), header(), post() (+11 more)

### Community 85 - "process.rs"
Cohesion: 0.33
Nodes (6): CRASH_AFTER_EFFECT, delivery_worker(), restart(), Path, run_worker(), WORKER

### Community 86 - "devDependencies"
Cohesion: 0.29
Nodes (7): devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom, typescript, vite

### Community 89 - "content/src/main.rs"
Cohesion: 0.19
Nodes (14): api_error(), ApiError, Args, Config, is_editor_path(), proxy(), proxy_applies_the_larger_limit_only_to_document_writes(), PathBuf (+6 more)

### Community 90 - "Document"
Cohesion: 0.17
Nodes (18): Document, Deserialize, decode_named(), encode(), T, Vec, from_mock(), pack() (+10 more)

### Community 91 - "authority/src/main.rs"
Cohesion: 0.26
Nodes (10): Args, Authority, Command, Config, database_env(), Path, PathBuf, SharedStore (+2 more)

### Community 92 - "Error"
Cohesion: 0.25
Nodes (9): Error, From, IntoResponse, deserialize_caption(), deserialize_object(), D, T, D (+1 more)

### Community 93 - "wasm.rs"
Cohesion: 0.31
Nodes (10): decode(), decode_value(), encode_request(), encode_write(), Deserialize, Serialize, Vec, to_js() (+2 more)

### Community 94 - ".stage_credential"
Cohesion: 0.29
Nodes (8): Auth, creation_purpose(), Flow, Option, Response, ensure_flow_live(), account_key(), challenge_key()

### Community 95 - "useResource.ts"
Cohesion: 0.18
Nodes (13): DocumentInformation(), api, ReaderPayload, applySavedEntry(), failure(), get, Result, TreeResult (+5 more)

### Community 96 - "reader/DocumentContent.tsx"
Cohesion: 0.23
Nodes (12): DocumentContent(), DocumentNavigation, InlineLink(), OpenDocument, renderBlock(), renderBlocks(), renderInline(), renderRow() (+4 more)

### Community 97 - "postgres_store_contract"
Cohesion: 0.25
Nodes (12): postgres_store_contract(), PgPool, SharedStore, verify_concurrent_commits(), verify_format_version(), verify_prefixes(), verify_rollback(), Future (+4 more)

### Community 98 - "authorize"
Cohesion: 0.29
Nodes (7): authorize(), Auth, Request, Response, State, StatusCode, Next

### Community 99 - "move_page"
Cohesion: 0.23
Nodes (12): conflicting_ids(), move_page(), ApiResult, HashSet, Path, Request, SharedStore, State (+4 more)

### Community 100 - "main"
Cohesion: 0.40
Nodes (5): main(), main(), document_request_limit(), relative(), PathBuf

### Community 101 - "CommitGate"
Cohesion: 0.22
Nodes (9): AtomicBool, CommitGate, Notify, Option, Router, User, Vec, tagged() (+1 more)

### Community 102 - "DocumentLimits"
Cohesion: 0.50
Nodes (4): Config, DocumentLimits, FileConfig, Default

### Community 103 - "Workspace.tsx"
Cohesion: 0.33
Nodes (4): narrowScreen, subscribeToWidth(), useNarrowScreen(), Workspace()

## Knowledge Gaps
- **329 isolated node(s):** `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL`, `EMAIL_TTL`, `RATE_WINDOW` (+324 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 625 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **5 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `verify_persisted_move`, `add_entry`, `document.rs`, `records`, `auth/src/tests.rs`, `Cookies`, `parse_key`, `records.rs`, `AuthConfig`, `.verify_assertion`, `challenges.rs`, `ssdf/tests/contract.rs`, `router.rs`, `postgres/src/lib.rs`, `Projection`, `mutations.rs`, `documents/src/tests.rs`, `Uuid`, `seed.rs`, `model/src/lib.rs`, `delivery.rs`, `Batch`, `Memory`, `DocumentHooks`, `Self`, `content/src/main.rs`, `Document`, `authority/src/main.rs`, `.stage_credential`, `move_page`, `main`, `CommitGate`?**
  _High betweenness centrality (0.519) - this node is a cross-community bridge._
- **Why does `Harness` connect `auth/src/tests.rs` to `String`, `.drop`, `TabDragSurface`?**
  _High betweenness centrality (0.424) - this node is a cross-community bridge._
- **Why does `Drop` connect `TabDragSurface` to `auth/src/tests.rs`?**
  _High betweenness centrality (0.413) - this node is a cross-community bridge._
- **Are the 5 inferred relationships involving `Account()` (e.g. with `logout()` and `recheck()`) actually correct?**
  _`Account()` has 5 INFERRED edges - model-reasoned connections that need verification._
- **What connects `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL` to the rest of the system?**
  _329 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._