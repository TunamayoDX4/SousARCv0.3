# Graph Report - SousARC-v0.3-Implement  (2026-12-01)

## Corpus Check
- 142 files · ~55,890 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 20 file(s) not represented in the graph (top: .css 13, (none) 4, .toml 3)

## Summary
- 1294 nodes · 2804 edges · 57 communities (51 shown, 4 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 156 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `4468b36e`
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
- Account.tsx
- contract.rs
- Uuid
- Reader.tsx
- csrf_media_limits_and_expiry_are_applied_before_verification
- authority/src/main.rs
- Store
- get
- Cookies
- ui.spec.ts
- api.rs
- records.rs
- String
- auth/src/lib.rs
- web/package.json
- Batch
- .verify_assertion
- postgres/src/lib.rs
- challenges.rs
- seed.rs
- .stage_credential
- documents/types.ts
- Error
- msgpack.rs
- loadWorkshop.ts
- wasm.cjs
- compilerOptions
- model/src/lib.rs
- sousarc-authority
- records
- test-smtp.py
- wasm.rs
- dev-certs.sh
- sousarc-v3-mock/playwright.config.ts
- wasm.sh script
- document.rs
- documents/src/tests.rs
- Namespace
- Document
- KeyWalk
- HeadingLevel
- rename

## God Nodes (most connected - your core abstractions)
1. `Batch` - 27 edges
2. `Cookies` - 21 edges
3. `Namespace` - 19 edges
4. `compilerOptions` - 19 edges
5. `Account()` - 19 edges
6. `Account` - 17 edges
7. `passkey_registration_login_addition_and_recovery_replacement()` - 17 edges
8. `csrf_media_limits_and_expiry_are_applied_before_verification()` - 17 edges
9. `Auth` - 16 edges
10. `Document` - 16 edges

## Surprising Connections (you probably didn't know these)
- `credential_indexes()` --calls--> `encode()`  [INFERRED]
  crates/auth/src/challenges.rs → crates/auth/src/crypto.rs
- `verify_email_token()` --calls--> `matches_hash()`  [INFERRED]
  crates/auth/src/flows.rs → crates/auth/src/crypto.rs
- `csrf_media_limits_and_expiry_are_applied_before_verification()` --calls--> `hash_secret()`  [INFERRED]
  crates/auth/src/tests.rs → crates/auth/src/crypto.rs
- `issue_session()` --calls--> `session_key()`  [INFERRED]
  crates/auth/src/flows.rs → crates/auth/src/records.rs
- `lookup_user()` --calls--> `account_key()`  [INFERRED]
  crates/auth/src/lib.rs → crates/auth/src/records.rs

## Import Cycles
- None detected.

## Communities (57 total, 4 thin omitted)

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

### Community 13 - "Account.tsx"
Cohesion: 0.05
Nodes (77): Account(), captureLink(), enroll(), login(), logout(), navigate(), reauthenticate(), signedIn() (+69 more)

### Community 14 - "contract.rs"
Cohesion: 0.14
Nodes (26): encode(), Vec, from_mock(), pack(), Vec, unpack(), all_seven_documents_match_their_mock_and_keep_every_key(), import() (+18 more)

### Community 15 - "Uuid"
Cohesion: 0.16
Nodes (21): Catalog, claim(), decode(), EntryRow, owner_key(), parse_key(), read_row(), read_rows() (+13 more)

### Community 16 - "Reader.tsx"
Cohesion: 0.06
Nodes (39): App(), createReaderApi(), Decoder, Kind, ReaderPayload, readerRoutes, DocumentContent(), renderBlock() (+31 more)

### Community 17 - "csrf_media_limits_and_expiry_are_applied_before_verification"
Cohesion: 0.10
Nodes (37): assertion_proof(), Client, concurrent_registration_reserves_the_key_and_keeps_the_user_id_unique(), config(), csrf_media_limits_and_expiry_are_applied_before_verification(), Harness, MemoryStore, MlKey (+29 more)

### Community 18 - "authority/src/main.rs"
Cohesion: 0.06
Nodes (48): CertificateDer, ClientConfig, Config, Args, Authority, authorize(), Command, Config (+40 more)

### Community 19 - "Store"
Cohesion: 0.07
Nodes (34): encode_key(), FjallStore, FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open(), RECORD_PREFIX, Option (+26 more)

### Community 20 - "get"
Cohesion: 0.15
Nodes (24): SharedStore, User, seed_sprites(), app(), authentication_is_required_and_private_targets_are_indistinguishable(), concurrent_seed_is_idempotent_and_rejects_other_owners_without_partial_writes(), get(), Memory (+16 more)

### Community 21 - "Cookies"
Cohesion: 0.14
Nodes (19): email_hint(), normalize_email(), Active, Auth, IssuedPre, new_email_token(), Flow, Response (+11 more)

### Community 22 - "ui.spec.ts"
Cohesion: 0.08
Nodes (34): availablePort(), Backend, repo, startHarness(), close(), ready(), restart(), sql() (+26 more)

### Community 23 - "api.rs"
Cohesion: 0.12
Nodes (32): ApiResult, ApiError, .NOT_FOUND, document(), DocumentState, list_workshops(), msgpack(), msgpack_bytes() (+24 more)

### Community 24 - "records.rs"
Cohesion: 0.09
Nodes (27): Box, credential_indexes(), Account, CAS_RETRIES, Challenge, CHALLENGE_TTL, ChallengeState, Credential (+19 more)

### Community 25 - "String"
Cohesion: 0.11
Nodes (26): AsHeaderName, Webauthn, cookie_hash(), CredentialsStart, EmailConfirmation, Finish, LoginStart, only_header() (+18 more)

### Community 26 - "auth/src/lib.rs"
Cohesion: 0.10
Nodes (22): Address, AsyncSmtpTransport, AuthConfig, Mailer, Option, Auth, Inner, lookup_user() (+14 more)

### Community 27 - "web/package.json"
Cohesion: 0.07
Nodes (27): dependencies, react, react-dom, devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom (+19 more)

### Community 28 - "Batch"
Cohesion: 0.12
Nodes (13): matches_hash(), issue_session(), IssuedSession, Limit, Option, verify_email_token(), EmailToken, insert() (+5 more)

### Community 29 - ".verify_assertion"
Cohesion: 0.19
Nodes (17): AsRef, Challenge, valid_webauthn_id(), argon2(), decode(), encode(), hash(), hash_secret() (+9 more)

### Community 30 - "postgres/src/lib.rs"
Cohesion: 0.15
Nodes (18): Cow, decode_key(), encode_key(), FORMAT_VERSION, GET, initialize(), open(), PgStore (+10 more)

### Community 31 - "challenges.rs"
Cohesion: 0.14
Nodes (17): AuthenticationResult, CreateProof, GetProof, mldsa_challenge(), mldsa_ids(), passkeys(), Item, Iterator (+9 more)

### Community 32 - "seed.rs"
Cohesion: 0.26
Nodes (13): BTreeSet, asset(), BookFixture, PageFixture, Entry, Option, Record, Self (+5 more)

### Community 33 - ".stage_credential"
Cohesion: 0.29
Nodes (8): Auth, creation_purpose(), Flow, Option, Response, ensure_flow_live(), account_key(), challenge_key()

### Community 34 - "documents/types.ts"
Cohesion: 0.22
Nodes (13): DocumentContent(), renderBlock(), renderInline(), renderRow(), BlockNode, BookTag, DocumentBody, HeadingLevel (+5 more)

### Community 35 - "Error"
Cohesion: 0.13
Nodes (17): build(), Empty, Error, Post<T>, Auth, From, IntoResponse, Request (+9 more)

### Community 36 - "msgpack.rs"
Cohesion: 0.28
Nodes (12): array(), check_value(), is_array(), is_map(), marker(), MAX_DEPTH, object(), read_named() (+4 more)

### Community 37 - "loadWorkshop.ts"
Cohesion: 0.40
Nodes (11): fetchJson(), readArray(), readString(), readText(), loadWorkshop(), register(), visitPage(), parseBook() (+3 more)

### Community 38 - "wasm.cjs"
Cohesion: 0.18
Nodes (9): anchors, assert, { decode }, fixtures, { join }, metadata, money, { readdirSync, readFileSync } (+1 more)

### Community 39 - "compilerOptions"
Cohesion: 0.17
Nodes (11): compilerOptions, allowImportingTsExtensions, jsx, lib, module, moduleResolution, noEmit, skipLibCheck (+3 more)

### Community 40 - "model/src/lib.rs"
Cohesion: 0.33
Nodes (9): Entry, Hit, Kind, Option, Vec, Scope, Tree, User (+1 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.33
Nodes (10): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-model, sousarc-postgres, sousarc-ssdf (+2 more)

### Community 42 - "records"
Cohesion: 0.21
Nodes (19): encoded_head(), INDEXED_BYTES, IndexRow, normalized(), prefix(), records(), reindex(), BTreeMap (+11 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 44 - "wasm.rs"
Cohesion: 0.67
Nodes (5): decode(), decode_value(), Serialize, to_js(), JsValue

### Community 45 - "dev-certs.sh"
Cohesion: 0.83
Nodes (3): make_ca(), make_leaf(), dev-certs.sh script

### Community 50 - "document.rs"
Cohesion: 0.27
Nodes (19): Block, Cell, Heading, Inline, inline_text(), ListItem, NodeKey, NonBlank (+11 more)

### Community 51 - "documents/src/tests.rs"
Cohesion: 0.21
Nodes (17): encode(), Serialize, Vec, add_entry(), add_workshop(), BOOK, CULTURE, entry() (+9 more)

### Community 52 - "Namespace"
Cohesion: 0.16
Nodes (3): advance(), Namespace, Self

### Community 53 - "Document"
Cohesion: 0.35
Nodes (3): Body, Document, Self

### Community 54 - "KeyWalk"
Cohesion: 0.31
Nodes (3): KeyWalk, KeyWalk<'a>, KeyOperation

### Community 55 - "HeadingLevel"
Cohesion: 0.50
Nodes (3): HeadingLevel, From, u8

## Knowledge Gaps
- **219 isolated node(s):** `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL`, `EMAIL_TTL`, `RATE_WINDOW` (+214 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 402 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **4 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `contract.rs`, `Uuid`, `csrf_media_limits_and_expiry_are_applied_before_verification`, `authority/src/main.rs`, `get`, `Cookies`, `api.rs`, `records.rs`, `auth/src/lib.rs`, `Batch`, `.verify_assertion`, `postgres/src/lib.rs`, `challenges.rs`, `seed.rs`, `.stage_credential`, `model/src/lib.rs`, `records`, `document.rs`, `documents/src/tests.rs`, `Namespace`, `Document`, `HeadingLevel`?**
  _High betweenness centrality (0.210) - this node is a cross-community bridge._
- **Why does `Batch` connect `Batch` to `.stage_credential`, `records`, `csrf_media_limits_and_expiry_are_applied_before_verification`, `documents/src/tests.rs`, `Namespace`, `Cookies`, `get`, `Store`, `String`, `postgres/src/lib.rs`, `challenges.rs`?**
  _High betweenness centrality (0.028) - this node is a cross-community bridge._
- **Why does `Harness` connect `csrf_media_limits_and_expiry_are_applied_before_verification` to `String`, `Store`?**
  _High betweenness centrality (0.026) - this node is a cross-community bridge._
- **What connects `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL` to the rest of the system?**
  _219 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.11764705882352941 - nodes in this community are weakly interconnected._