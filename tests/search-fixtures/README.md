# Search QA fixtures

`queries.json` is an array of independently judged relevance examples for the seven checked-in sprite sample documents. Each object has `query`, `category`, and `expected`: a list of `{id, entry_key, anchor}` with `field` and `source_text` for section-level examples. The labels identify **known relevant** results, not a complete ground-truth set, and do not impose rank or assert a method must find semantic, inflectional, or width-normalized matches. The negative control has no relevant results. Entry-level `anchor: null` is distinct from any section anchor. Queries are suitable for recall/rank experiments, but precision or nDCG requires exhaustive relevance judgments first. Multi-term query terms use AND per the search contract.

The source is `src/static-doc/mock/sousarc-v3-mock/src/assets/workshops/sousarc/books/sprite-ideas.json` and its `documents/*.json` files. The UUIDs are the sample UUIDs; deployments seeded with fresh keys must remap by document ID and derive the actual anchors from the imported documents. Anchors shown here apply to deterministic imports with the sample UUIDs, using `crates/ssdf/src/document.rs`'s `from_mock_json` and `search_fields` rules; a table cell points to its enclosing section, not the table's own anchor. See also `crates/ssdf/tests/contract.rs`'s currency anchor test. `source_text` is evidence for a judgment, not a required snippet or a tokenization.

`dictionary-inventory.json` records SHA-256 and both archive and total uncompressed byte sizes, based on the two read-only ZIPs at the indicated machine-local source path. Each archive contains Lindera 7.3.0 binary dictionary format 3 metadata. The baseline outputs were measured with the official Linux x86-64 GNU Lindera CLI 7.3.0 with default tokenization and no filters. The inventory records its release URL and SHA-256; every file of each extracted dictionary was compared byte-for-byte by SHA-256 against its source ZIP before measurement. Each token includes its surface, base form, reading, part of speech, and half-open UTF-8 byte offsets (`*` is the dictionary's original value). The first two samples use project vocabulary and an inflected form; 東京スカイツリー is an additional named-entity probe, not a sample document. IPADIC splits that probe into three tokens; IPADIC-NEologd returns one.

Run from the repository root (Python 3.11+):

```sh
python3 -m json.tool tests/search-fixtures/queries.json >/dev/null
python3 -m json.tool tests/search-fixtures/dictionary-inventory.json >/dev/null
python3 tests/search-fixtures/validate.py [optional-directory-containing-the-two-ZIPs]
# Optional: reproduce all measured outputs with the verified CLI and extracted dictionaries
python3 tests/search-fixtures/validate.py "$ZIP_DIR" "$LINDERA_CLI" "$DICTIONARY_DIR"
cargo test -p sousarc-ssdf --test contract currency_heading_and_table_cell_point_to_the_same_section
```

The validator checks JSON, sample UUIDs, labeled source fragments and section anchors, the negative control, ZIP hashes/sizes/metadata and measured UTF-8 byte offsets; with CLI and dictionary directories supplied, it also reruns and compares every stored token. It does not run search or validate ranking. At the base commit, `sousarc-search::run` returns `search engine unavailable`, and the new POST endpoint is not yet integrated. Once public endpoints and an authenticated sample Book are available, compare legacy GET, the integrated default configuration, and Lindera + BM25 using the same visible snapshot and these query labels. Record method parameters, dictionary fingerprint, result limits, `incomplete`, document/section identities and rank; avoid claiming parity where the old endpoint's prefix and section semantics differ. No benchmark results are asserted here.

To reproduce a single sample without adding a newline to the input:

```sh
printf %s 交換札の仕組み | "$LINDERA_CLI" tokenize --dict "$DICTIONARY_DIR/lindera-ipadic" --output json
```

Verify the CLI archive SHA-256 against the value in the inventory before use, and verify the extracted dictionary files against their corresponding ZIPs. The CLI measurement is independent of the eventual application analyzer configuration, which may apply different filters.
