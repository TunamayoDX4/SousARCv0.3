# Graph Report - SousARC-v0.3-Implement  (2026-12-01)

## Corpus Check
- 143 files · ~58,078 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 20 file(s) not represented in the graph (top: .css 13, (none) 4, .toml 3)

## Summary
- 1329 nodes · 2900 edges · 55 communities (50 shown, 3 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 168 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `4aa2beab`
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
- csrf_media_limits_and_expiry_are_applied_before_verification
- server_tls
- Batch
- documents/src/tests.rs
- Cookies
- ui.spec.ts
- api.rs
- records.rs
- router.rs
- auth/src/lib.rs
- web/package.json
- flows.rs
- .verify_assertion
- .drop
- challenges.rs
- seed.rs
- .stage_credential
- documents/types.ts
- .from_request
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
- auth/api.ts
- Account
- Account.tsx
- PageMain.tsx
- AuthInputError

## God Nodes (most connected - your core abstractions)
1. `Batch` - 28 edges
2. `Account()` - 26 edges
3. `Cookies` - 21 edges
4. `Namespace` - 19 edges
5. `compilerOptions` - 19 edges
6. `Account` - 17 edges
7. `passkey_registration_login_addition_and_recovery_replacement()` - 17 edges
8. `csrf_media_limits_and_expiry_are_applied_before_verification()` - 17 edges
9. `Document` - 17 edges
10. `Auth` - 16 edges

## Surprising Connections (you probably didn't know these)
- `credential_indexes()` --calls--> `encode()`  [INFERRED]
  crates/auth/src/challenges.rs → crates/auth/src/crypto.rs
- `verify_email_token()` --calls--> `matches_hash()`  [INFERRED]
  crates/auth/src/flows.rs → crates/auth/src/crypto.rs
- `csrf_media_limits_and_expiry_are_applied_before_verification()` --calls--> `hash_secret()`  [INFERRED]
  crates/auth/src/tests.rs → crates/auth/src/crypto.rs
- `lookup_user()` --calls--> `account_key()`  [INFERRED]
  crates/auth/src/lib.rs → crates/auth/src/records.rs
- `csrf_media_limits_and_expiry_are_applied_before_verification()` --calls--> `account_key()`  [INFERRED]
  crates/auth/src/tests.rs → crates/auth/src/records.rs

## Import Cycles
- None detected.

## Communities (55 total, 3 thin omitted)

### Community 0 - "doc-nav.test.ts"
Cohesion: 0.14
Nodes (20): DocTree(), DocTreeProps, createDocumentTree(), appendPage(), createDocumentIndex(), appendPage(), documentKey(), tagKey() (+12 more)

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
Cohesion: 0.18
Nodes (11): workshopAssetUrls, loadDocument(), DocumentContent(), DocumentViewer(), DocumentSource, useDocumentSource(), DocumentEditor(), drop() (+3 more)

### Community 5 - "document.ts"
Cohesion: 0.51
Nodes (12): children(), NodeParser, parseBlock(), parseCell(), parseDocument(), parseInline(), parseItem(), parseRow() (+4 more)

### Community 6 - "SplitLayout"
Cohesion: 0.15
Nodes (17): flexible, ResizeGesture, SplitLayout(), measurePair(), minimum(), moveResize(), paneSize(), resize() (+9 more)

### Community 7 - ".oxlintrc.json"
Cohesion: 0.33
Nodes (5): plugins, rules, react/only-export-components, react/rules-of-hooks, $schema

### Community 8 - "app/App.tsx"
Cohesion: 0.15
Nodes (11): App(), DocNav(), DocNavProps, WorkshopDocuments, useWorkshopSource(), PageFooter(), PageFooterProps, PageHeader() (+3 more)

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
Cohesion: 0.10
Nodes (25): AuthenticationPurpose, CreationPurpose, Method, AuthenticateForm(), submit(), Authenticator, AuthenticatorFormProps, Capabilities (+17 more)

### Community 14 - "document.rs"
Cohesion: 0.06
Nodes (62): Error, From, IntoResponse, Block, Body, Cell, deserialize_caption(), deserialize_object() (+54 more)

### Community 15 - "String"
Cohesion: 0.06
Nodes (52): advance(), Catalog, claim(), decode(), EntryRow, Namespace, owner_key(), read_row() (+44 more)

### Community 16 - "Reader.tsx"
Cohesion: 0.06
Nodes (39): App(), createReaderApi(), Decoder, Kind, ReaderPayload, readerRoutes, DocumentContent(), renderBlock() (+31 more)

### Community 17 - "csrf_media_limits_and_expiry_are_applied_before_verification"
Cohesion: 0.10
Nodes (38): assertion_proof(), Client, concurrent_registration_reserves_the_key_and_keeps_the_user_id_unique(), config(), csrf_media_limits_and_expiry_are_applied_before_verification(), Harness, MemoryStore, MlKey (+30 more)

### Community 18 - "server_tls"
Cohesion: 0.09
Nodes (33): CertificateDer, ClientConfig, Config, main(), api_error(), ApiError, Args, Config (+25 more)

### Community 19 - "Batch"
Cohesion: 0.05
Nodes (47): Cow, insert(), Serialize, T, Stored<T>, encode_key(), FjallStore, FORMAT_KEY (+39 more)

### Community 20 - "documents/src/tests.rs"
Cohesion: 0.11
Nodes (42): encode(), Serialize, Vec, SharedStore, User, seed_sprites(), add_entry(), add_workshop() (+34 more)

### Community 21 - "Cookies"
Cohesion: 0.18
Nodes (11): matches_hash(), Active, ensure_flow_live(), Limit, Flow, Option, verify_email_token(), flow_key() (+3 more)

### Community 22 - "ui.spec.ts"
Cohesion: 0.07
Nodes (44): availablePort(), Backend, repo, startHarness(), close(), ready(), restart(), sql() (+36 more)

### Community 23 - "api.rs"
Cohesion: 0.12
Nodes (33): ApiResult, ApiError, .NOT_FOUND, document(), DocumentState, list_workshops(), msgpack(), msgpack_bytes() (+25 more)

### Community 24 - "records.rs"
Cohesion: 0.10
Nodes (24): Box, credential_indexes(), new_email_token(), Binding, CAS_RETRIES, Challenge, CHALLENGE_TTL, ChallengeState (+16 more)

### Community 25 - "router.rs"
Cohesion: 0.12
Nodes (18): normalize_email(), CredentialsStart, EmailConfirmation, Finish, LoginStart, Post, PRE_COOKIE, ReauthStart (+10 more)

### Community 26 - "auth/src/lib.rs"
Cohesion: 0.05
Nodes (42): Address, AsyncSmtpTransport, AuthConfig, email_hint(), Mailer, Option, Webauthn, Auth (+34 more)

### Community 27 - "web/package.json"
Cohesion: 0.07
Nodes (27): dependencies, react, react-dom, devDependencies, @playwright/test, @types/node, @types/react, @types/react-dom (+19 more)

### Community 28 - "flows.rs"
Cohesion: 0.26
Nodes (7): issue_session(), IssuedPre, IssuedSession, Response, pre_key(), session_key(), set_cookie()

### Community 29 - ".verify_assertion"
Cohesion: 0.19
Nodes (17): AsRef, Challenge, valid_webauthn_id(), argon2(), decode(), encode(), hash(), hash_secret() (+9 more)

### Community 30 - ".drop"
Cohesion: 0.17
Nodes (20): creates_private_directories_and_rejects_broad_permissions(), opens_exclusively(), oversized_key_aborts_batch(), rejects_unknown_or_missing_format(), reopens_committed_records(), satisfies_shared_contract(), tempdir(), writer_wait_checks_expiry() (+12 more)

### Community 31 - "challenges.rs"
Cohesion: 0.12
Nodes (18): AuthenticationResult, CreateProof, GetProof, mldsa_challenge(), mldsa_ids(), passkeys(), Item, Iterator (+10 more)

### Community 32 - "seed.rs"
Cohesion: 0.26
Nodes (13): BTreeSet, asset(), BookFixture, PageFixture, Entry, Option, Record, Self (+5 more)

### Community 33 - ".stage_credential"
Cohesion: 0.32
Nodes (7): Auth, creation_purpose(), Flow, Option, Response, account_key(), challenge_key()

### Community 34 - "documents/types.ts"
Cohesion: 0.23
Nodes (12): renderBlock(), renderInline(), renderRow(), BlockNode, BookTag, DocumentBody, HeadingLevel, InlineNode (+4 more)

### Community 35 - ".from_request"
Cohesion: 0.12
Nodes (18): AsHeaderName, build(), cookie_hash(), Empty, only_header(), Post<T>, Auth, HeaderMap (+10 more)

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
Nodes (19): Account(), enroll(), login(), logout(), navigate(), reauthenticate(), recheck(), restored() (+11 more)

### Community 41 - "sousarc-authority"
Cohesion: 0.33
Nodes (10): sousarc-auth, sousarc-authority, sousarc-content, sousarc-documents, sousarc-fjall, sousarc-model, sousarc-postgres, sousarc-ssdf (+2 more)

### Community 42 - "auth-unit.test.ts"
Cohesion: 0.28
Nodes (15): KeyChallenge, decodeBase64Url(), encodeBase64Url(), createPasskey(), creationOptions(), credentialJSON(), decodeDescriptor(), decodeExtensions() (+7 more)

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
Cohesion: 0.14
Nodes (14): Actions, AuthError, ConnectionError, CreateChallenge, CreateProof, Flow, GetChallenge, GetProof (+6 more)

### Community 51 - "Account"
Cohesion: 0.27
Nodes (8): Auth, Self, Account, load(), Option, SharedStore, Vec, Stored

### Community 52 - "Account.tsx"
Cohesion: 0.20
Nodes (9): captureLink(), Addition, apiMessages, Screen, EmailFlow, EmailLink, readEmailFlow(), storeEmailFlow() (+1 more)

### Community 53 - "PageMain.tsx"
Cohesion: 0.29
Nodes (7): DocumentRow, DocumentTarget, EditorWorkspace(), EditorWorkspaceProps, PageMain(), PageMainProps, tabs

### Community 54 - "AuthInputError"
Cohesion: 0.83
Nodes (4): makeCreationProof(), makeProof(), AuthInputError, signChallenge()

## Knowledge Gaps
- **222 isolated node(s):** `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL`, `EMAIL_TTL`, `RATE_WINDOW` (+217 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 403 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **3 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `String` connect `String` to `seed.rs`, `.stage_credential`, `.from_request`, `document.rs`, `csrf_media_limits_and_expiry_are_applied_before_verification`, `server_tls`, `Account`, `Batch`, `Cookies`, `documents/src/tests.rs`, `api.rs`, `records.rs`, `router.rs`, `auth/src/lib.rs`, `flows.rs`, `.verify_assertion`, `challenges.rs`?**
  _High betweenness centrality (0.197) - this node is a cross-community bridge._
- **Why does `Batch` connect `Batch` to `.stage_credential`, `String`, `csrf_media_limits_and_expiry_are_applied_before_verification`, `documents/src/tests.rs`, `Cookies`, `flows.rs`, `challenges.rs`?**
  _High betweenness centrality (0.039) - this node is a cross-community bridge._
- **Why does `Harness` connect `csrf_media_limits_and_expiry_are_applied_before_verification` to `.drop`, `String`?**
  _High betweenness centrality (0.017) - this node is a cross-community bridge._
- **Are the 5 inferred relationships involving `Account()` (e.g. with `logout()` and `recheck()`) actually correct?**
  _`Account()` has 5 INFERRED edges - model-reasoned connections that need verification._
- **What connects `PRE_TTL`, `SESSION_TTL`, `CHALLENGE_TTL` to the rest of the system?**
  _222 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `doc-nav.test.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.1396011396011396 - nodes in this community are weakly interconnected._
- **Should `compilerOptions` be split into smaller, more focused modules?**
  _Cohesion score 0.09523809523809523 - nodes in this community are weakly interconnected._