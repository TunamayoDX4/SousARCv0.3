# Graph Report - SousARC-v0.3-Implement  (2026-12-01)

## Corpus Check
- 157 files · ~72,111 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 24 file(s) not represented in the graph (top: .css 17, (none) 4, .toml 3)

## Summary
- 1517 nodes · 3565 edges · 60 communities (52 shown, 6 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 183 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `ca11eceb`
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
- String
- Reader.tsx
- auth/src/tests.rs
- authority/src/main.rs
- fjall/src/lib.rs
- Batch
- Cookies
- ui.spec.ts
- api.rs
- records.rs
- Account.tsx
- AuthConfig
- web/package.json
- Reader
- crypto.rs
- issue_session
- challenges.rs
- contract.rs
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
- wasm.rs
- dev-certs.sh
- sousarc-v3-mock/playwright.config.ts
- wasm.sh script
- postgres/src/lib.rs
- .drop
- rename
- Workspace.tsx
- reader/types.ts
- reader.test.ts
- tabs.ts
- TabBar.tsx
- TabDragSurface
- src/App.tsx

## God Nodes (most connected - your core abstractions)
1. `Account()` - 31 edges
2. `Reader()` - 31 edges
3. `Batch` - 28 edges
4. `Cookies` - 21 edges
5. `Namespace` - 20 edges
6. `compilerOptions` - 19 edges
7. `Catalog` - 18 edges
8. `Account` - 17 edges
9. `passkey_registration_login_addition_and_recovery_replacement()` - 17 edges
10. `csrf_media_limits_and_expiry_are_applied_before_verification()` - 17 edges

## Surprising Connections (you probably didn't know these)
- `Harness` --implements--> `Drop`  [EXTRACTED]
  crates/auth/src/tests.rs → web/src/reader/TabDragSurface.tsx
- `verify_email_token()` --calls--> `matches_hash()`  [INFERRED]
  crates/auth/src/flows.rs → crates/auth/src/crypto.rs
- `credential_indexes()` --calls--> `encode()`  [INFERRED]
  crates/auth/src/challenges.rs → crates/auth/src/crypto.rs
- `valid_webauthn_id()` --calls--> `encode()`  [INFERRED]
  crates/auth/src/challenges.rs → crates/auth/src/crypto.rs
- `csrf_media_limits_and_expiry_are_applied_before_verification()` --calls--> `hash_secret()`  [INFERRED]
  crates/auth/src/tests.rs → crates/auth/src/crypto.rs

## Import Cycles
- None detected.

## Communities (60 total, 6 thin omitted)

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
Cohesion: 0.10
Nodes (34): Error, From, IntoResponse, Block, Body, Cell, deserialize_caption(), deserialize_object() (+26 more)

### Community 15 - "String"
Cohesion: 0.06
Nodes (59): advance(), Catalog, claim(), decode(), encode(), entry_segment(), EntryRow, Namespace (+51 more)

### Community 16 - "Reader.tsx"
Cohesion: 0.10
Nodes (27): createReaderApi(), Decoder, Kind, ReaderHttpError, ReaderPayload, readerRoutes, SearchForm(), OpenEntry (+19 more)

### Community 17 - "auth/src/tests.rs"
Cohesion: 0.10
Nodes (44): account_key(), assertion_proof(), Client, code_only_registration_and_recovery_keep_their_policy_across_delivery_changes(), concurrent_registration_reserves_the_key_and_keeps_the_user_id_unique(), config(), config_without_smtp(), csrf_media_limits_and_expiry_are_applied_before_verification() (+36 more)

### Community 18 - "authority/src/main.rs"
Cohesion: 0.05
Nodes (51): CertificateDer, ClientConfig, Config, Args, Authority, authorize(), Command, Config (+43 more)

### Community 19 - "fjall/src/lib.rs"
Cohesion: 0.17
Nodes (16): encode_key(), FjallStore, FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open(), prepare_directory(), RECORD_PREFIX (+8 more)

### Community 20 - "Batch"
Cohesion: 0.06
Nodes (59): insert(), Serialize, T, Stored<T>, SharedStore, User, seed_sprites(), seed_sprites_with_fresh_keys() (+51 more)

### Community 21 - "Cookies"
Cohesion: 0.13
Nodes (20): Active, Auth, ensure_flow_live(), IssuedPre, Limit, new_email_token(), Flow, Option (+12 more)

### Community 22 - "ui.spec.ts"
Cohesion: 0.06
Nodes (71): account(), button(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness, heading() (+63 more)

### Community 23 - "api.rs"
Cohesion: 0.12
Nodes (34): ApiResult, ApiError, .NOT_FOUND, document(), document_header(), DocumentState, HeaderQuery, list_workshops() (+26 more)

### Community 24 - "records.rs"
Cohesion: 0.09
Nodes (27): Box, credential_indexes(), Account, CAS_RETRIES, Challenge, CHALLENGE_TTL, ChallengeState, Credential (+19 more)

### Community 25 - "Account.tsx"
Cohesion: 0.09
Nodes (22): captureLink(), Addition, apiMessages, errorMessage(), Screen, Actions, AuthError, CreateChallenge (+14 more)

### Community 26 - "AuthConfig"
Cohesion: 0.09
Nodes (29): Address, AsyncSmtpTransport, AuthConfig, AuthConfigInput, email_hint(), Mailer, normalize_email(), Option (+21 more)

### Community 27 - "web/package.json"
Cohesion: 0.07
Nodes (27): dependencies, react, react-dom, devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom (+19 more)

### Community 28 - "Reader"
Cohesion: 0.20
Nodes (23): replaceNode(), Reader(), metadata(), move(), openEntry(), patchTab(), renderPane(), select() (+15 more)

### Community 29 - "crypto.rs"
Cohesion: 0.23
Nodes (14): AsRef, argon2(), decode(), encode(), hash(), hash_secret(), is_token(), matches_hash() (+6 more)

### Community 30 - "issue_session"
Cohesion: 0.25
Nodes (6): issue_session(), IssuedSession, HeaderMap, StatusCode, session_key(), set_cookie()

### Community 31 - "challenges.rs"
Cohesion: 0.10
Nodes (28): AuthenticationResult, Challenge, Auth, CreateProof, creation_purpose(), GetProof, mldsa_challenge(), mldsa_ids() (+20 more)

### Community 32 - "contract.rs"
Cohesion: 0.08
Nodes (41): BTreeSet, asset(), BookFixture, PageFixture, Entry, Option, Record, Self (+33 more)

### Community 33 - "layout.ts"
Cohesion: 0.18
Nodes (24): canDrop(), DropTarget, Layout, maxNodeId(), Metrics, minimumSize(), moveLayout(), Pane (+16 more)

### Community 34 - "documents/types.ts"
Cohesion: 0.22
Nodes (13): DocumentContent(), renderBlock(), renderInline(), renderRow(), BlockNode, BookTag, DocumentBody, HeadingLevel (+5 more)

### Community 35 - "router.rs"
Cohesion: 0.07
Nodes (37): AsHeaderName, build(), cookie_hash(), CredentialsStart, deserialize_present(), EmailConfirmation, Empty, LoginStart (+29 more)

### Community 36 - "msgpack.rs"
Cohesion: 0.25
Nodes (14): array(), ARRAY_FIELDS, check_value(), is_array(), is_map(), marker(), MAX_DEPTH, object() (+6 more)

### Community 37 - "loadWorkshop.ts"
Cohesion: 0.45
Nodes (11): fetchJson(), readArray(), readString(), readText(), loadWorkshop(), register(), visitPage(), parseBook() (+3 more)

### Community 38 - "wasm.cjs"
Cohesion: 0.18
Nodes (9): anchors, assert, { decode }, fixtures, { join }, metadata, money, { readdirSync, readFileSync } (+1 more)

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

### Community 44 - "wasm.rs"
Cohesion: 0.67
Nodes (5): decode(), decode_value(), Serialize, to_js(), JsValue

### Community 45 - "dev-certs.sh"
Cohesion: 0.83
Nodes (3): make_ca(), make_leaf(), dev-certs.sh script

### Community 50 - "postgres/src/lib.rs"
Cohesion: 0.15
Nodes (18): Cow, decode_key(), encode_key(), FORMAT_VERSION, GET, initialize(), open(), PgStore (+10 more)

### Community 51 - ".drop"
Cohesion: 0.24
Nodes (15): creates_private_directories_and_rejects_broad_permissions(), opens_exclusively(), oversized_key_aborts_batch(), rejects_unknown_or_missing_format(), reopens_committed_records(), satisfies_shared_contract(), tempdir(), writer_wait_checks_expiry() (+7 more)

### Community 53 - "Workspace.tsx"
Cohesion: 0.33
Nodes (4): narrowScreen, subscribeToWidth(), useNarrowScreen(), Workspace()

### Community 54 - "reader/types.ts"
Cohesion: 0.25
Nodes (12): DocumentContent(), renderBlock(), renderBlocks(), renderInline(), renderRow(), BlockNode, DocumentBody, HeadingLevel (+4 more)

### Community 55 - "reader.test.ts"
Cohesion: 0.13
Nodes (17): clearReadAddress(), documentUrl(), readAddress(), Address(), DocumentViewHeader(), kindLabel(), tagKinds, Navigation() (+9 more)

### Community 56 - "tabs.ts"
Cohesion: 0.36
Nodes (11): DocumentRef, identifier(), initialTabs(), newTab(), nullableString(), offset(), record(), restoreTabs() (+3 more)

### Community 60 - "TabDragSurface"
Cohesion: 0.19
Nodes (14): Edge, Drag, Drop, dropAt(), edgeAt(), TabDragSurface(), cancel(), clear() (+6 more)

## Knowledge Gaps
- **241 isolated node(s):** `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL`, `EMAIL_TTL`, `RATE_WINDOW` (+236 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 427 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **6 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `contract.rs`, `router.rs`, `document.rs`, `auth/src/tests.rs`, `authority/src/main.rs`, `postgres/src/lib.rs`, `Batch`, `Cookies`, `api.rs`, `records.rs`, `AuthConfig`, `crypto.rs`, `issue_session`, `challenges.rs`?**
  _High betweenness centrality (0.335) - this node is a cross-community bridge._
- **Why does `Harness` connect `auth/src/tests.rs` to `.drop`, `TabDragSurface`, `String`?**
  _High betweenness centrality (0.204) - this node is a cross-community bridge._
- **Why does `Drop` connect `TabDragSurface` to `auth/src/tests.rs`?**
  _High betweenness centrality (0.194) - this node is a cross-community bridge._
- **Are the 5 inferred relationships involving `Account()` (e.g. with `logout()` and `recheck()`) actually correct?**
  _`Account()` has 5 INFERRED edges - model-reasoned connections that need verification._
- **What connects `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL` to the rest of the system?**
  _241 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._