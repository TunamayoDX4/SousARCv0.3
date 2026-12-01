# Graph Report - SousARC-v0.3-Implement  (2026-12-01)

## Corpus Check
- 151 files · ~65,552 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 22 file(s) not represented in the graph (top: .css 15, (none) 4, .toml 3)

## Summary
- 1425 nodes · 3255 edges · 60 communities (54 shown, 4 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 173 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `5974bf1c`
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
- Namespace
- ReadingPane.tsx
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
- tabs.ts
- String
- fjall/src/lib.rs
- challenges.rs
- contract.rs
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
- auth/api.ts
- Batch
- rename
- Reader.tsx
- reader/types.ts
- Navigation.tsx
- Account.tsx
- model/src/lib.rs
- Reader
- AuthInputError

## God Nodes (most connected - your core abstractions)
1. `Account()` - 31 edges
2. `Batch` - 28 edges
3. `Cookies` - 21 edges
4. `Reader()` - 20 edges
5. `Namespace` - 19 edges
6. `compilerOptions` - 19 edges
7. `Account` - 17 edges
8. `passkey_registration_login_addition_and_recovery_replacement()` - 17 edges
9. `csrf_media_limits_and_expiry_are_applied_before_verification()` - 17 edges
10. `Document` - 17 edges

## Surprising Connections (you probably didn't know these)
- `verify_email_token()` --calls--> `matches_hash()`  [INFERRED]
  crates/auth/src/flows.rs → crates/auth/src/crypto.rs
- `csrf_media_limits_and_expiry_are_applied_before_verification()` --calls--> `hash_secret()`  [INFERRED]
  crates/auth/src/tests.rs → crates/auth/src/crypto.rs
- `lookup_user()` --calls--> `account_key()`  [INFERRED]
  crates/auth/src/lib.rs → crates/auth/src/records.rs
- `code_only_registration_and_recovery_keep_their_policy_across_delivery_changes()` --calls--> `account_key()`  [INFERRED]
  crates/auth/src/tests.rs → crates/auth/src/records.rs
- `csrf_media_limits_and_expiry_are_applied_before_verification()` --calls--> `account_key()`  [INFERRED]
  crates/auth/src/tests.rs → crates/auth/src/records.rs

## Import Cycles
- None detected.

## Communities (60 total, 4 thin omitted)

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
Cohesion: 0.12
Nodes (19): Method, AuthenticateForm(), submit(), Authenticator, AuthenticatorFormProps, Capabilities, CreateAuthenticatorForm(), submit() (+11 more)

### Community 14 - "document.rs"
Cohesion: 0.07
Nodes (44): build(), Empty, Error, Post<T>, Auth, From, IntoResponse, Request (+36 more)

### Community 15 - "Namespace"
Cohesion: 0.07
Nodes (43): advance(), Catalog, claim(), decode(), EntryRow, Namespace, owner_key(), parse_key() (+35 more)

### Community 16 - "ReadingPane.tsx"
Cohesion: 0.13
Nodes (18): createReaderApi(), Decoder, Kind, ReaderHttpError, ReaderPayload, readerRoutes, OpenEntry, PaneProps (+10 more)

### Community 17 - "auth/src/tests.rs"
Cohesion: 0.10
Nodes (44): assertion_proof(), Client, code_only_registration_and_recovery_keep_their_policy_across_delivery_changes(), concurrent_registration_reserves_the_key_and_keeps_the_user_id_unique(), config(), config_without_smtp(), csrf_media_limits_and_expiry_are_applied_before_verification(), delivery_defaults_off_and_only_enabled_delivery_requires_smtp() (+36 more)

### Community 18 - "authority/src/main.rs"
Cohesion: 0.05
Nodes (51): CertificateDer, ClientConfig, Config, Args, Authority, authorize(), Command, Config (+43 more)

### Community 19 - "Store"
Cohesion: 0.06
Nodes (45): Cow, creates_private_directories_and_rejects_broad_permissions(), opens_exclusively(), oversized_key_aborts_batch(), rejects_unknown_or_missing_format(), reopens_committed_records(), satisfies_shared_contract(), tempdir() (+37 more)

### Community 20 - "documents/src/tests.rs"
Cohesion: 0.11
Nodes (42): encode(), Serialize, Vec, SharedStore, User, seed_sprites(), add_entry(), add_workshop() (+34 more)

### Community 21 - "Auth"
Cohesion: 0.13
Nodes (17): Auth, ensure_flow_live(), issue_session(), IssuedPre, IssuedSession, Limit, new_email_token(), Flow (+9 more)

### Community 22 - "email-delivery.spec.ts"
Cohesion: 0.07
Nodes (62): account(), button(), downloadKeyFile(), enablePasskey(), enterKeySecrets(), fillSecret(), Harness, heading() (+54 more)

### Community 23 - "api.rs"
Cohesion: 0.12
Nodes (32): ApiResult, ApiError, .NOT_FOUND, document(), DocumentState, list_workshops(), msgpack(), msgpack_bytes() (+24 more)

### Community 24 - "records.rs"
Cohesion: 0.12
Nodes (26): Active, Option, Account, Binding, CAS_RETRIES, Challenge, CHALLENGE_TTL, ChallengeState (+18 more)

### Community 25 - "auth-unit.test.ts"
Cohesion: 0.17
Nodes (20): resumeVerification(), AuthError, authOptions(), ConnectionError, post(), RecoveryMethod, request(), AuthFlow (+12 more)

### Community 26 - "AuthConfig"
Cohesion: 0.08
Nodes (30): Address, AsyncSmtpTransport, AuthConfig, AuthConfigInput, Mailer, normalize_email(), Option, Self (+22 more)

### Community 27 - "web/package.json"
Cohesion: 0.07
Nodes (27): dependencies, react, react-dom, devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom (+19 more)

### Community 28 - "tabs.ts"
Cohesion: 0.24
Nodes (15): addTab(), closeTab(), DocumentRef, identifier(), initialTabs(), newTab(), nullableString(), offset() (+7 more)

### Community 29 - "String"
Cohesion: 0.13
Nodes (27): AsRef, Box, Challenge, credential_indexes(), valid_webauthn_id(), validate_webauthn_json(), email_hint(), argon2() (+19 more)

### Community 30 - "fjall/src/lib.rs"
Cohesion: 0.17
Nodes (16): encode_key(), FjallStore, FORMAT_KEY, FORMAT_VERSION, KEYSPACE, open(), prepare_directory(), RECORD_PREFIX (+8 more)

### Community 31 - "challenges.rs"
Cohesion: 0.13
Nodes (17): AuthenticationResult, CreateProof, GetProof, mldsa_challenge(), mldsa_ids(), passkeys(), Item, Iterator (+9 more)

### Community 32 - "contract.rs"
Cohesion: 0.09
Nodes (41): BTreeSet, asset(), BookFixture, PageFixture, Entry, Option, Record, Self (+33 more)

### Community 33 - "Cookies"
Cohesion: 0.30
Nodes (8): Auth, creation_purpose(), Flow, Option, Response, account_key(), challenge_key(), Cookies

### Community 34 - "documents/types.ts"
Cohesion: 0.22
Nodes (13): DocumentContent(), renderBlock(), renderInline(), renderRow(), BlockNode, BookTag, DocumentBody, HeadingLevel (+5 more)

### Community 35 - "router.rs"
Cohesion: 0.09
Nodes (28): AsHeaderName, cookie_hash(), CredentialsStart, deserialize_present(), EmailConfirmation, Finish, LoginStart, only_header() (+20 more)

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
Cohesion: 0.25
Nodes (14): Account(), enroll(), login(), logout(), navigate(), recheck(), restored(), signedIn() (+6 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.33
Nodes (10): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-model, sousarc-postgres, sousarc-ssdf (+2 more)

### Community 42 - "passkey.ts"
Cohesion: 0.36
Nodes (12): decodeBase64Url(), encodeBase64Url(), createPasskey(), creationOptions(), credentialJSON(), decodeDescriptor(), decodeExtensions(), encodeExtensionResult() (+4 more)

### Community 43 - "test-smtp.py"
Cohesion: 0.39
Nodes (4): main(), Loopback-only SMTP sink for local development; stores messages as .eml files., SMTPHandler, SMTPServer

### Community 44 - "wasm.rs"
Cohesion: 0.67
Nodes (5): decode(), decode_value(), Serialize, to_js(), JsValue

### Community 45 - "dev-certs.sh"
Cohesion: 0.83
Nodes (3): make_ca(), make_leaf(), dev-certs.sh script

### Community 50 - "auth/api.ts"
Cohesion: 0.12
Nodes (18): Actions, AuthenticationPurpose, CreateChallenge, CreateProof, CreationPurpose, Flow, GetChallenge, GetProof (+10 more)

### Community 51 - "Batch"
Cohesion: 0.27
Nodes (6): insert(), Serialize, T, Stored<T>, Batch, Deref

### Community 53 - "Reader.tsx"
Cohesion: 0.12
Nodes (12): App(), SearchForm(), ResourceStatus(), TabBar(), TabItem, ReaderTab, Search, Tabs (+4 more)

### Community 54 - "reader/types.ts"
Cohesion: 0.25
Nodes (12): DocumentContent(), renderBlock(), renderBlocks(), renderInline(), renderRow(), BlockNode, DocumentBody, HeadingLevel (+4 more)

### Community 55 - "Navigation.tsx"
Cohesion: 0.25
Nodes (9): Navigation(), renderBranch(), toggle(), scopeLabels, countEntries(), countBranch(), EntryCount, groupEntries() (+1 more)

### Community 56 - "Account.tsx"
Cohesion: 0.22
Nodes (6): captureLink(), Addition, apiMessages, Screen, EmailLink, takeEmailLink()

### Community 57 - "model/src/lib.rs"
Cohesion: 0.33
Nodes (9): Entry, Hit, Kind, Option, Vec, Scope, Tree, User (+1 more)

### Community 58 - "Reader"
Cohesion: 0.32
Nodes (11): Reader(), metadata(), openEntry(), patchCurrent(), showDocumentArea(), submitSearch(), capturePosition(), reconcileTab() (+3 more)

### Community 59 - "AuthInputError"
Cohesion: 0.60
Nodes (5): reauthenticate(), makeCreationProof(), makeProof(), AuthInputError, signChallenge()

## Knowledge Gaps
- **233 isolated node(s):** `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL`, `EMAIL_TTL`, `RATE_WINDOW` (+228 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 423 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **4 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `contract.rs`, `Cookies`, `router.rs`, `document.rs`, `Namespace`, `auth/src/tests.rs`, `authority/src/main.rs`, `Batch`, `documents/src/tests.rs`, `Auth`, `Store`, `api.rs`, `records.rs`, `model/src/lib.rs`, `AuthConfig`, `challenges.rs`?**
  _High betweenness centrality (0.182) - this node is a cross-community bridge._
- **Why does `Batch` connect `Batch` to `Cookies`, `Namespace`, `auth/src/tests.rs`, `Store`, `documents/src/tests.rs`, `Auth`, `String`, `fjall/src/lib.rs`, `challenges.rs`?**
  _High betweenness centrality (0.020) - this node is a cross-community bridge._
- **Why does `Cookies` connect `Cookies` to `records.rs`, `String`, `router.rs`, `Auth`?**
  _High betweenness centrality (0.012) - this node is a cross-community bridge._
- **Are the 5 inferred relationships involving `Account()` (e.g. with `logout()` and `recheck()`) actually correct?**
  _`Account()` has 5 INFERRED edges - model-reasoned connections that need verification._
- **What connects `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL` to the rest of the system?**
  _233 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._
- **Should `sousarc-v3-mock/package.json` be split into smaller, more focused modules?**
  _Cohesion score 0.05714285714285714 - nodes in this community are weakly interconnected._