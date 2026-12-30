# 実装前に照合できる JSONL 例と拒否試験

[共通契約](contract.md)と[JSON Schema](schema.md)に対する合成データ。読みやすさのため ID の桁を繰り返した。本番は乱数を使う。以下のブロックは異なるファイルをまとめた試験入力で、`projection=error` を `error.log` に、それ以外を `<category>.log` に振り分ける。

### A　証明書の名前不一致で 502

Content だけで元2件と要約2件。`http.response` から `caused_by` をたどる。Authority の HTTP ログはこの trace に現れない。

```jsonl
{"schema_version":1,"timestamp":"2026-12-30T10:00:00.007Z","service":"content","level":"ERROR","category":"conn_authority","projection":"full","event":"upstream.request","log_event_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeee01","trace_id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","span_id":"2222222222222222","parent_span_id":"1111111111111111","operation":"auth.options","outcome":"failure","code":"TLS_SERVER_NAME_MISMATCH","stage":"server_certificate","duration_ms":3}
{"schema_version":1,"timestamp":"2026-12-30T10:00:00.007Z","service":"content","level":"ERROR","category":"conn_authority","projection":"error","event":"upstream.request","log_event_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeee01","trace_id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","span_id":"2222222222222222","parent_span_id":"1111111111111111","outcome":"failure","code":"TLS_SERVER_NAME_MISMATCH"}
{"schema_version":1,"timestamp":"2026-12-30T10:00:00.014Z","service":"content","level":"ERROR","category":"application","projection":"full","event":"http.response","log_event_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeee02","trace_id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","span_id":"1111111111111111","method":"GET","route":"auth.options","status":502,"duration_ms":4,"outcome":"failure","code":"HTTP_5XX","refs":[{"relation":"caused_by","log_event_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeee01"}]}
{"schema_version":1,"timestamp":"2026-12-30T10:00:00.014Z","service":"content","level":"ERROR","category":"application","projection":"error","event":"http.response","log_event_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeee02","trace_id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","span_id":"1111111111111111","outcome":"failure","code":"HTTP_5XX"}
```

### B　Authority がログインを確定した後、応答ヘッダーの受信前に通信断

`b…` の trace を両サーバーで共有する。Content 受付・送信・Authority 受付・DB 読込の span は先頭が順に `3 / 4 / 5 / 6`。個別 DB 計測は DEBUG を有効にした例。Authority は本人確認とセッション作成に成功し、Content は中継失敗を記録する。Content の監査行は成否不明で仮名を持たない。両側の監査行を足して2回ログインした扱いにしない。

```jsonl
{"schema_version":1,"timestamp":"2026-12-30T10:00:00.021Z","service":"authority","level":"DEBUG","category":"db","projection":"full","event":"db.operation","log_event_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeee03","trace_id":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","span_id":"6666666666666666","parent_span_id":"5555555555555555","driver":"postgresql","operation":"get","duration_ms":7,"outcome":"success"}
{"schema_version":1,"timestamp":"2026-12-30T10:00:00.028Z","service":"authority","level":"INFO","category":"user_security_ops","projection":"full","event":"security.operation","log_event_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeee04","trace_id":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","span_id":"5555555555555555","parent_span_id":"4444444444444444","operation":"login.finish","outcome":"success","actor_hash":"1d9019a7c46b8b6a9a1692c0fdd96bc61c2c3642a41bcc4336b171d0923acc41","key_id":"aaaaaaaaaaaaaaaa","refs":[{"relation":"related_to","log_event_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeee03"}]}
{"schema_version":1,"timestamp":"2026-12-30T10:00:00.035Z","service":"content","level":"ERROR","category":"conn_authority","projection":"full","event":"upstream.request","log_event_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeee05","trace_id":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","span_id":"4444444444444444","parent_span_id":"3333333333333333","outcome":"failure","stage":"receive","code":"UPSTREAM_TRANSPORT","duration_ms":31}
{"schema_version":1,"timestamp":"2026-12-30T10:00:00.035Z","service":"content","level":"ERROR","category":"conn_authority","projection":"error","event":"upstream.request","log_event_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeee05","trace_id":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","span_id":"4444444444444444","parent_span_id":"3333333333333333","outcome":"failure","code":"UPSTREAM_TRANSPORT"}
{"schema_version":1,"timestamp":"2026-12-30T10:00:00.042Z","service":"content","level":"INFO","category":"user_security_ops","projection":"full","event":"security.operation","log_event_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeee06","trace_id":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","span_id":"3333333333333333","operation":"login.finish","outcome":"unknown","refs":[{"relation":"caused_by","log_event_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeee05"}]}
{"schema_version":1,"timestamp":"2026-12-30T10:00:00.049Z","service":"content","level":"ERROR","category":"application","projection":"full","event":"http.response","log_event_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeee07","trace_id":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","span_id":"3333333333333333","method":"POST","route":"auth.login","outcome":"failure","status":502,"duration_ms":32,"code":"HTTP_5XX","refs":[{"relation":"caused_by","log_event_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeee05"}]}
{"schema_version":1,"timestamp":"2026-12-30T10:00:00.049Z","service":"content","level":"ERROR","category":"application","projection":"error","event":"http.response","log_event_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeee07","trace_id":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","span_id":"3333333333333333","outcome":"failure","code":"HTTP_5XX"}
```

### C　監査情報の抜粋と鍵交代

本人確認済みの Authority でプロフィール更新が失敗した。要約に仮名と鍵世代は出ない。別の要求である Content の重要操作の ERROR は要約しない。最後は Authority の定期交代。失敗時は新世代を出さず、失敗コードを付ける。

```jsonl
{"schema_version":1,"timestamp":"2026-12-30T10:00:00.056Z","service":"authority","level":"ERROR","category":"user_important_ops","projection":"full","event":"account.operation","log_event_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeee08","trace_id":"cccccccccccccccccccccccccccccccc","span_id":"7777777777777777","operation":"account.profile","outcome":"failure","code":"DB_UNAVAILABLE","actor_hash":"1d9019a7c46b8b6a9a1692c0fdd96bc61c2c3642a41bcc4336b171d0923acc41","key_id":"aaaaaaaaaaaaaaaa"}
{"schema_version":1,"timestamp":"2026-12-30T10:00:00.056Z","service":"authority","level":"ERROR","category":"user_important_ops","projection":"error","event":"account.operation","log_event_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeee08","trace_id":"cccccccccccccccccccccccccccccccc","span_id":"7777777777777777","outcome":"failure","code":"DB_UNAVAILABLE"}
{"schema_version":1,"timestamp":"2026-12-30T10:00:00.063Z","service":"content","level":"ERROR","category":"user_important_ops","projection":"full","event":"account.operation","log_event_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeee09","trace_id":"dddddddddddddddddddddddddddddddd","span_id":"8888888888888888","operation":"account.profile","outcome":"unknown","code":"UPSTREAM_LIMIT"}
{"schema_version":1,"timestamp":"2026-12-30T10:00:00.070Z","service":"authority","level":"INFO","category":"user_security_ops","projection":"full","event":"key.rotation","log_event_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeee0a","trace_id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee","span_id":"9999999999999999","previous_key_id":"aaaaaaaaaaaaaaaa","next_key_id":"bbbbbbbbbbbbbbbb","reason":"scheduled","outcome":"success"}
```

### 機械照合

リポジトリのルートで下記 Python を通常モードで実行する。標準ライブラリと [jsonschema 4.26.0](https://python-jsonschema.readthedocs.io/en/stable/validate/) を使用した。期待値は `15 10 5 31`（総行数、固有イベント数、要約数、拒否例数）。検査に失敗しても行の原文をエラーに含めない。参照先がすべて揃っていることはこの試験固有の条件であり、実運用時の読み込み条件にはしない。

```python
from collections import Counter
from datetime import datetime
from pathlib import Path
import json, re
from jsonschema import Draft202012Validator

root = Path("doc/research/server-logging/spec")
def blocks(name, tag):
    return re.findall(r"^```" + tag + r"\n(.*?)^```",
                      (root / name).read_text(encoding="utf-8"), re.M | re.S)

def unique(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("duplicate key")
        result[key] = value
    return result

def reject_number(_):
    raise ValueError("non-integer")

schema, = blocks("schema.md", "json")
spec = json.loads(schema, object_pairs_hook=unique)
Draft202012Validator.check_schema(spec)
v = Draft202012Validator(spec)
def check(line):
    if not (1 < len(line) <= 16384 and line.endswith(b"\n") and
            line.count(b"\n") == 1 and b"\r" not in line):
        raise ValueError("framing")
    x = json.loads(line.decode("utf-8"), object_pairs_hook=unique,
                   parse_float=reject_number, parse_constant=reject_number)
    if not v.is_valid(x):
        raise ValueError("schema")
    datetime.strptime(x["timestamp"], "%Y-%m-%dT%H:%M:%S.%fZ")
    if "previous_key_id" in x and x.get("next_key_id") == x["previous_key_id"]:
        raise ValueError("key reuse")
    if x.get("parent_span_id") == x["span_id"]:
        raise ValueError("self parent")
    if any(r["log_event_id"] == x["log_event_id"] for r in x.get("refs", [])):
        raise ValueError("self reference")
    return x

def wire(x):
    return json.dumps(x, separators=(",", ":")).encode() + b"\n"
lines = [s.encode() for block in blocks("fixtures.md", "jsonl")
         for s in block.splitlines(keepends=True)]
rows = [check(line) for line in lines]
full = [x for x in rows if x["projection"] == "full"]
errors = [x for x in rows if x["projection"] == "error"]
assert (len(rows), len(full), len(errors)) == (15, 10, 5)
ids = {x["log_event_id"] for x in full}
assert len(ids) == 10
assert all(r["log_event_id"] in ids for x in full for r in x.get("refs", []))
keys = set(spec["required"]) | {"code", "parent_span_id", "outcome"}
want = [dict({k: v for k, v in x.items() if k in keys}, projection="error")
        for x in full if x["level"] == "ERROR" and
        (x["service"] == "authority" or x["category"] in
         {"application", "db", "conn_authority"})]
canonical = lambda rows: Counter(json.dumps(x, sort_keys=True) for x in rows)
assert canonical(want) == canonical(errors)
assert full[3]["trace_id"] == full[5]["trace_id"]
assert (full[3]["outcome"], full[5]["outcome"]) == ("success", "unknown")
assert len({x["log_event_id"] for x in rows + [full[3]]}) == 10
x, y, signed = full[0], full[1], full[3]
bad = [
    wire(dict(x, message="SYNTHETIC")), wire(dict(x, event="free text")),
    wire(dict(x, trace_id="0"*32)), wire(dict(y, status=700)),
    wire(dict(x, parent_span_id=x["span_id"])),
    wire(dict(signed, service="content")),
    wire({k: v for k, v in signed.items() if k != "key_id"}),
    wire(dict(errors[-1], actor_hash=signed["actor_hash"], key_id=signed["key_id"])),
    wire(dict(errors[-1], service="content")),
    wire(dict(y, refs=[{"relation":"caused_by","log_event_id":f"{i:032x}"}
                       for i in range(1,10)])),
    wire(dict(y, refs=[{"relation":"caused_by","log_event_id":y["log_event_id"]}])),
    wire(dict(full[-1], outcome="failure", code="AUDIT_KEY_FAILED")),
    b'{"schema_version":1,' + lines[0][1:], lines[0][:-1],
    b" " * 16384 + lines[0], b"\xff\n", b"\n",
    wire(dict(x, code="UNREGISTERED")), wire(dict(y, status=200.0)),
    wire(dict(x, timestamp="2026-02-30T00:00:00.000Z")),
    wire(dict(signed, operation="pat.list")), wire(dict(signed, outcome="denied")),
    wire(dict(signed, method="POST")), wire(dict(signed, status=200)),
    wire(dict(full[-1], next_key_id=full[-1]["previous_key_id"])),
    wire(dict(full[2], service="content")),
    wire(dict(y, refs=[y["refs"][0]] * 2)), wire(dict(x, code=None)),
    wire(dict(x, log_event_id="a"*31 + "G")), wire(dict(y, count=-1)),
    b"\xef\xbb\xbf" + lines[0],
]
for i, line in enumerate(bad):
    try:
        check(line)
    except ValueError:
        continue
    raise AssertionError(i)
table = (root / "diagnostics.md").read_text(encoding="utf-8")
codes = re.findall(r"^\| `([A-Z0-9_]+)` \|", table, re.M)
assert len(bad) == 31
assert len(codes) == len(set(codes)) == 72
assert set(codes) == set(spec["properties"]["code"]["enum"])
assert check(b" " * (16384 - len(lines[0])) + lines[0]) == x
print(len(rows), len(ids), len(errors), len(bad))
```

これは仕様例の回帰検査である。[実プロセス試験](acceptance.md)では収集先を列挙して出力を捕捉し、正しい情報源から作られたこと、禁止した値の不在、必要な行が残ることも調べる。
