#!/usr/bin/env python3
"""Validate labels against the checked-in sample and the read-only dictionary ZIPs."""
import base64
import hashlib
import json
from pathlib import Path
import sys
import subprocess
import uuid
import zipfile

def report_failure(_kind, _error, _traceback):
    # A CLI failure and the default assertion renderer can
    # contain the query, tokens, input document and paths.
    print("Search fixture validation failed", file=sys.stderr)


sys.excepthook = report_failure
if not __debug__:
    sys.exit("Enable assertions to validate search fixtures")

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ASSETS = ROOT / 'src/static-doc/mock/sousarc-v3-mock/src/assets/workshops/sousarc'
queries = json.loads((HERE / 'queries.json').read_text())
inventory = json.loads((HERE / 'dictionary-inventory.json').read_text())
book = json.loads((ASSETS / 'books/sprite-ideas.json').read_text())
docs = {}

def visit(node):
    prefix = 'book' if 'book_uuid' in node else 'page'
    docs[node[prefix + '_id']] = node
    for child in node['child_pages']:
        visit(child)

visit(book)

def key(entry, path):
    h = hashlib.sha256(b'sousarc-ssdf-node-key-v1\0' + uuid.UUID(entry).bytes)
    for i in path:
        h.update(i.to_bytes(8, 'big'))
    return base64.urlsafe_b64encode(h.digest()[:8]).decode().rstrip('=')

def fragments(node, entry, path=()):
    anchor = key(entry, path)
    yield ('heading', anchor, node['heading']['title'])
    def descend(block, p):
        typ = block['type']
        if typ == 'section':
            yield from fragments(block, entry, p)
        elif typ == 'table_cell':
            yield ('body', anchor, ''.join(c.get('text', '') for c in block['children']))
        elif typ == 'paragraph':
            yield ('body', anchor, ''.join(c.get('text', '') for c in block['children']))
        else:
            for i, child in enumerate(block.get('children', [])):
                yield from descend(child, p + (i,))
    for i, child in enumerate(node['children']):
        yield from descend(child, path + (i,))

for q in queries:
    assert q['query'] and isinstance(q['expected'], list)
    for expected in q['expected']:
        doc = docs[expected['id']]
        entry = doc.get('page_uuid', doc.get('book_uuid'))
        assert entry == expected['entry_key'], expected
        if expected['anchor'] is not None:
            root = json.loads((ASSETS / doc['body_path']).read_text())['doc-root']
            assert (expected['field'], expected['anchor'], expected['source_text']) in list(fragments(root, entry)), expected
    if q['category'] == 'no_match':
        assert all(q['query'] not in (ASSETS / doc['body_path']).read_text() for doc in docs.values())

archive_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(inventory['source_path'])
for item in inventory['dictionaries']:
    path = archive_dir / item['archive']
    with path.open('rb') as f:
        assert hashlib.file_digest(f, 'sha256').hexdigest() == item['sha256'], path
    assert path.stat().st_size == item['archive_bytes']
    with zipfile.ZipFile(path) as z:
        infos = z.infolist()
        assert sum(i.file_size for i in infos) == item['uncompressed_bytes']
        assert sum(not i.is_dir() for i in infos) == item['files']
        meta = json.loads(z.read(next(i for i in infos if i.filename.endswith('/metadata.json'))))
        assert (meta['name'], meta['lindera_version'], meta['format_version'], meta['encoding']) == (item['name'], item['version'], item['format_version'], item['encoding'])
    for baseline in item['baseline_sample_outputs']:
        data = baseline['input'].encode('utf-8')
        cursor = 0
        for token in baseline['tokens']:
            assert token['start'] == cursor and token['end'] > cursor
            assert data[token['start']:token['end']].decode('utf-8') == token['surface']
            cursor = token['end']
        assert cursor == len(data)
        if len(sys.argv) > 3:
            cli, dictionary_root = sys.argv[2:4]
            dictionary = Path(dictionary_root) / ('lindera-' + item['name'])
            result = subprocess.run([cli, 'tokenize', '--dict', str(dictionary), '--output', 'json'],
                                    input=baseline['input'], text=True, capture_output=True, check=True)
            actual = json.loads(result.stdout)
            measured = [{k: t[v] for k, v in [('surface', 'surface'), ('base_form', 'base_form'),
                         ('reading', 'reading'), ('part_of_speech', 'part_of_speech'),
                         ('start', 'byte_start'), ('end', 'byte_end')]} for t in actual]
            assert measured == baseline['tokens'], (item['name'], baseline['input'])
print(f'Validated {len(queries)} queries, {len(docs)} sample documents, and {len(inventory["dictionaries"])} ZIPs')
