# Graph Report - SousARC-v0.3-Implement  (2026-12-01)

## Corpus Check
- 146 files · ~61,679 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 20 file(s) not represented in the graph (top: .css 13, (none) 4, .toml 3)

## Summary
- 1376 nodes · 3109 edges · 53 communities (47 shown, 4 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 170 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `6d7eef5b`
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
- Store
- documents/src/tests.rs
- Auth
- email-delivery.spec.ts
- api.rs
- records.rs
- auth-unit.test.ts
- AuthConfig
- web/package.json
- .recovery_start
- .verify_assertion
- postgres/src/lib.rs
- challenges.rs
- seed.rs
- Cookies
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
- wasm.rs
- dev-certs.sh
- sousarc-v3-mock/playwright.config.ts
- wasm.sh script
- Account.tsx
- Batch
- rename

## God Nodes (most connected - your core abstractions)
1. `Account()` - 30 edges
2. `Batch` - 28 edges
3. `Cookies` - 21 edges
4. `Namespace` - 19 edges
5. `compilerOptions` - 19 edges
6. `Account` - 17 edges
7. `passkey_registration_login_addition_and_recovery_replacement()` - 17 edges
8. `csrf_media_limits_and_expiry_are_applied_before_verification()` - 17 edges
9. `Document` - 17 edges
10. `account()` - 17 edges

## Surprising Connections (you probably didn't know these)
- `verify_email_token()` --calls--> `matches_hash()`  [INFERRED]
  crates/auth/src/flows.rs → crates/auth/src/crypto.rs
- `csrf_media_limits_and_expiry_are_applied_before_verification()` --calls--> `hash_secret()`  [INFERRED]
  crates/auth/src/tests.rs → crates/auth/src/crypto.rs
- `issue_session()` --calls--> `session_key()`  [INFERRED]
  crates/auth/src/flows.rs → crates/auth/src/records.rs
- `lookup_user()` --calls--> `account_key()`  [INFERRED]
  crates/auth/src/lib.rs → crates/auth/src/records.rs
- `code_only_registration_and_recovery_keep_their_policy_across_delivery_changes()` --calls--> `account_key()`  [INFERRED]
  crates/auth/src/tests.rs → crates/auth/src/records.rs

## Import Cycles
- None detected.

## Communities (53 total, 4 thin omitted)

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
Cohesion: 0.11
Nodes (23): CreationPurpose, Method, AuthenticateForm(), submit(), Authenticator, AuthenticatorFormProps, Capabilities, CreateAuthenticatorForm() (+15 more)

### Community 14 - "document.rs"
Cohesion: 0.06
Nodes (62): Error, From, IntoResponse, Block, Body, Cell, deserialize_caption(), deserialize_object() (+54 more)

### Community 15 - "String"
Cohesion: 0.06
Nodes (53): advance(), Catalog, claim(), decode(), EntryRow, Namespace, owner_key(), parse_key() (+45 more)

### Community 16 - "Reader.tsx"
Cohesion: 0.06
Nodes (39): App(), createReaderApi(), Decoder, Kind, ReaderPayload, readerRoutes, DocumentContent(), renderBlock() (+31 more)

### Community 17 - "auth/src/tests.rs"
Cohesion: 0.10
Nodes (44): assertion_proof(), Client, code_only_registration_and_recovery_keep_their_policy_across_delivery_changes(), concurrent_registration_reserves_the_key_and_keeps_the_user_id_unique(), config(), config_without_smtp(), csrf_media_limits_and_expiry_are_applied_before_verification(), delivery_defaults_off_and_only_enabled_delivery_requires_smtp() (+36 more)

### Community 18 - "authority/src/main.rs"
Cohesion: 0.05
Nodes (51): CertificateDer, ClientConfig, Config, Args, Authority, authorize(), Command, Config (+43 more)

### Community 19 - "Store"
Cohesion: 0.07
Nodes (43): encode_key(), FjallStore, FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open(), prepare_directory(), RECORD_PREFIX (+35 more)

### Community 20 - "documents/src/tests.rs"
Cohesion: 0.11
Nodes (42): encode(), Serialize, Vec, SharedStore, User, seed_sprites(), add_entry(), add_workshop() (+34 more)

### Community 21 - "Auth"
Cohesion: 0.21
Nodes (9): matches_hash(), Auth, ensure_flow_live(), Limit, new_email_token(), Flow, Option, verify_email_token() (+1 more)

### Community 22 - "email-delivery.spec.ts"
Cohesion: 0.07
Nodes (62): account(), button(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness, heading() (+54 more)

### Community 23 - "api.rs"
Cohesion: 0.12
Nodes (32): ApiResult, ApiError, .NOT_FOUND, document(), DocumentState, list_workshops(), msgpack(), msgpack_bytes() (+24 more)

### Community 24 - "records.rs"
Cohesion: 0.14
Nodes (21): Active, Account, Binding, CAS_RETRIES, CHALLENGE_TTL, EMAIL_TTL, Flow, FlowState (+13 more)

### Community 25 - "auth-unit.test.ts"
Cohesion: 0.16
Nodes (21): resumeVerification(), AuthError, authOptions(), ConnectionError, KeyChallenge, post(), RecoveryMethod, request() (+13 more)

### Community 26 - "AuthConfig"
Cohesion: 0.08
Nodes (31): Address, AsyncSmtpTransport, AuthConfig, AuthConfigInput, email_hint(), Mailer, normalize_email(), Option (+23 more)

### Community 27 - "web/package.json"
Cohesion: 0.07
Nodes (27): dependencies, react, react-dom, devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom (+19 more)

### Community 28 - ".recovery_start"
Cohesion: 0.21
Nodes (8): IssuedPre, Response, Self, flow_key(), pre_key(), session_key(), set_cookie(), valid_id()

### Community 29 - ".verify_assertion"
Cohesion: 0.13
Nodes (23): AsRef, Box, Challenge, credential_indexes(), valid_webauthn_id(), argon2(), decode(), encode() (+15 more)

### Community 30 - "postgres/src/lib.rs"
Cohesion: 0.15
Nodes (18): Cow, decode_key(), encode_key(), FORMAT_VERSION, GET, initialize(), open(), PgStore (+10 more)

### Community 31 - "challenges.rs"
Cohesion: 0.10
Nodes (23): AuthenticationResult, CreateProof, GetProof, mldsa_challenge(), mldsa_ids(), passkeys(), Item, Iterator (+15 more)

### Community 32 - "seed.rs"
Cohesion: 0.26
Nodes (13): BTreeSet, asset(), BookFixture, PageFixture, Entry, Option, Record, Self (+5 more)

### Community 33 - "Cookies"
Cohesion: 0.30
Nodes (8): Auth, creation_purpose(), Flow, Option, Response, account_key(), challenge_key(), Cookies

### Community 34 - "documents/types.ts"
Cohesion: 0.22
Nodes (13): DocumentContent(), renderBlock(), renderInline(), renderRow(), BlockNode, BookTag, DocumentBody, HeadingLevel (+5 more)

### Community 35 - "router.rs"
Cohesion: 0.07
Nodes (38): AsHeaderName, build(), cookie_hash(), CredentialsStart, deserialize_present(), EmailConfirmation, Empty, Finish (+30 more)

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

### Community 40 - "Account"
Cohesion: 0.20
Nodes (16): Account(), captureLink(), enroll(), login(), logout(), navigate(), recheck(), restored() (+8 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.33
Nodes (10): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-model, sousarc-postgres, sousarc-ssdf (+2 more)

### Community 42 - "passkey.ts"
Cohesion: 0.26
Nodes (17): reauthenticate(), makeCreationProof(), makeProof(), AuthInputError, decodeBase64Url(), encodeBase64Url(), signChallenge(), createPasskey() (+9 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 44 - "wasm.rs"
Cohesion: 0.67
Nodes (5): decode(), decode_value(), Serialize, to_js(), JsValue

### Community 45 - "dev-certs.sh"
Cohesion: 0.83
Nodes (3): make_ca(), make_leaf(), dev-certs.sh script

### Community 50 - "Account.tsx"
Cohesion: 0.12
Nodes (16): Addition, apiMessages, Screen, Actions, AuthenticationPurpose, CreateChallenge, CreateProof, Flow (+8 more)

### Community 51 - "Batch"
Cohesion: 0.23
Nodes (7): issue_session(), IssuedSession, insert(), Serialize, Stored<T>, Batch, Deref

## Knowledge Gaps
- **228 isolated node(s):** `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL`, `EMAIL_TTL`, `RATE_WINDOW` (+223 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 413 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **4 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `seed.rs`, `Cookies`, `router.rs`, `document.rs`, `auth/src/tests.rs`, `authority/src/main.rs`, `Batch`, `documents/src/tests.rs`, `Auth`, `api.rs`, `records.rs`, `AuthConfig`, `.recovery_start`, `.verify_assertion`, `postgres/src/lib.rs`, `challenges.rs`?**
  _High betweenness centrality (0.189) - this node is a cross-community bridge._
- **Why does `Batch` connect `Batch` to `Cookies`, `String`, `auth/src/tests.rs`, `Store`, `documents/src/tests.rs`, `Auth`, `.recovery_start`, `postgres/src/lib.rs`, `challenges.rs`?**
  _High betweenness centrality (0.021) - this node is a cross-community bridge._
- **Why does `Cookies` connect `Cookies` to `router.rs`, `String`, `Auth`, `records.rs`, `.recovery_start`?**
  _High betweenness centrality (0.012) - this node is a cross-community bridge._
- **Are the 5 inferred relationships involving `Account()` (e.g. with `logout()` and `recheck()`) actually correct?**
  _`Account()` has 5 INFERRED edges - model-reasoned connections that need verification._
- **What connects `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL` to the rest of the system?**
  _228 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._