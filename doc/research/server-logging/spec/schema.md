# JSONL v1 の検査用 JSON Schema

[共通契約](contract.md)の発行側の検査に使う。`json` ブロックをそのまま取り出せる。実装時は `sousarc-log-schema` の列挙型とこの一覧を相互に照合する。`additionalProperties: false` と[条件付きの必須項目](https://json-schema.org/understanding-json-schema/reference/conditionals)で、誤った分類、平文の追加、仮名の片方だけの記録、要約への混入を拒否する。

**この検査だけで出力を許可しない。** 値の出所や本人確認、同一 ID の対応、因果、重複キー、LF・バイト数、実在する日時、入力した数値の字句は、専用の生成型と[行・ファイル横断試験](fixtures.md)で検査する。`format` を注釈扱いにする処理系でも日時を検証する。読み手は未知版や未知コードの原文を端末に流さない。 例えば本人確認済みの登録が成功した Authority の正本では仮名が必要だが、[閲覧用の複写](runtime.md)では権限に応じて仮名と世代を両方除く。出所ごとの必須条件は型と結合試験で検査する。

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "SousARC log record v1",
  "type": "object",
  "additionalProperties": false,
  "required": ["schema_version","timestamp","service","level","category","projection","event","log_event_id","trace_id","span_id"],
  "$defs": {
    "id32": {"type":"string","minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$","not":{"const":"00000000000000000000000000000000"}},
    "id16": {"type":"string","minLength":16,"maxLength":16,"pattern":"^[0-9a-f]{16}$","not":{"const":"0000000000000000"}},
    "link": {
      "type": "object",
      "additionalProperties": false,
      "required": ["relation","log_event_id"],
      "properties": {"relation":{"enum":["caused_by","retry_of","recovery_of","related_to"]},"log_event_id":{"$ref":"#/$defs/id32"}}
    },
    "commonOperation": {
      "enum": [
        "startup","config","runtime","web","tls","auth","db","listener","migration","search","dictionary",
        "hook.delivery","images.recover","images.cleanup","handles.reclaim","external.cleanup","oauth.prune",
        "document.read","document.write","document.transfer","document.export","document.import","document.search",
        "mcp.call","external.request","log.rotate","log.cleanup","log.drain","audit.delivery","audit.expiry",
        "audit.rotate","auth.options","auth.me","auth.credentials","document.preview","search.snapshot","search.authorize",
        "image.fetch","external.json","external.image","oauth.request","public.tls","peer.tls","http.response",
        "http.body","api","unmatched","db.open","db.close","library.change","document.move","document.replay",
        "document.create","image.write","image.update","image.delete","image.storage","mail","external.discovery",
        "browse","browse.open","browse.list","browse.move","browse.close","browse.extend","admin.seed","admin.reindex",
        "public.root","public.prefix","handle.issue","handle.update","handle.lookup","oauth.discovery","search.reindex",
        "search.cleanup","mcp.list","mcp.resource","auth.recovery.summary"
      ]
    }
  },
  "properties": {
    "schema_version": {"const":1},
    "timestamp": {"type":"string","format":"date-time","minLength":24,"maxLength":24,"pattern":"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}\\.[0-9]{3}Z$"},
    "service": {"enum":["authority","content"]},
    "level": {"enum":["ERROR","WARN","INFO","DEBUG","TRACE"]},
    "category": {"enum":["application","db","conn_content","conn_authority","user_important_ops","user_security_ops"]},
    "projection": {"enum":["full","error"]},
    "event": {"type":"string"},
    "log_event_id": {"$ref":"#/$defs/id32"},
    "trace_id": {"$ref":"#/$defs/id32"},
    "span_id": {"$ref":"#/$defs/id16"},
    "parent_span_id": {"$ref":"#/$defs/id16"},
    "connection_id": {"$ref":"#/$defs/id32"},
    "refs": {"type":"array","minItems":1,"maxItems":8,"uniqueItems":true,"items":{"$ref":"#/$defs/link"}},
    "outcome": {"enum":["success","denied","failure","unknown"]},
    "operation": {"type":"string"},
    "stage": {
      "enum": [
        "start","ready","stop","config","runtime","listen","open","close","acquire","release","attempt","commit",
        "send","receive","headers","body","dns","tcp","tls","server_certificate","client_certificate","peer",
        "http","prepare","verify","persist","retry","recover","rotate","expired","unknown","matched","created",
        "unchanged","updated","deleted","cancelled","accepted","pending","reused","released","incomplete",
        "confirmed","read","decode","write","lookup","dispatch","sync","drain"
      ]
    },
    "code": {
      "enum": [
        "STARTUP_CONFIG","STARTUP_RUNTIME","STARTUP_TLS","STARTUP_BIND","STARTUP_ADDR_IN_USE","STARTUP_STORAGE","STARTUP_INVALID",
        "STOP_TIMEOUT","INTERNAL_ERROR","PANIC","HTTP_DENIED","HTTP_4XX","HTTP_5XX","BODY_INTERRUPTED","CLIENT_DISCONNECTED",
        "DB_UNAVAILABLE","DB_SLOW","DB_NOT_APPLIED","DB_LIMIT","DNS_FAILURE","CONNECT_REFUSED","CONNECT_TIMEOUT",
        "CONNECT_FAILED","TLS_SERVER_NAME_MISMATCH","TLS_UNKNOWN_ISSUER","TLS_EXPIRED","TLS_CLIENT_CERTIFICATE",
        "TLS_REJECTED","TLS_ERROR","PEER_INVALID","UPSTREAM_STATUS","UPSTREAM_TRANSPORT","UPSTREAM_BODY",
        "UPSTREAM_LIMIT","AUTH_DENIED","AUTH_UNAVAILABLE","REPLAY_DETECTED","RATE_LIMITED","JOB_FAILED","JOB_RETRY",
        "LOG_IO","LOG_QUEUE_FULL","LOG_INVALID","LOG_ROTATION","LOG_CAPACITY","LOG_RECOVERED","AUDIT_UNAVAILABLE",
        "AUDIT_BACKLOG","AUDIT_KEY_FAILED","AUDIT_LOOKUP_DENIED","LOG_DROPPED","RNG_FAILURE","AUDIT_EXPIRED",
        "AUDIT_INTEGRITY","AUTH_REJECTED","CONFIG_INVALID","DB_RESULT_UNKNOWN","TLS_NOT_YET_VALID","TLS_WRONG_USAGE",
        "CLIENT_TIMEOUT","RETRY_EXHAUSTED","UNKNOWN_FAILURE","SMTP_FAILED","STORAGE_FAILED","ASSET_NOT_FOUND",
        "CACHE_INVALID","RESOURCE_CONFLICT","PARTIAL_RESULT","RPC_FAILED","INVALID_RESPONSE","LIMIT_EXCEEDED",
        "DICTIONARY_DISABLED","HOOK_FAILED",
        "CIMD_METHOD_INVALID", "CIMD_METHOD_CONFLICT", "CIMD_METHOD_UNSUPPORTED",
        "CIMD_SECRET", "CIMD_ID_MISMATCH", "OAUTH_REDIRECT_MISMATCH"
      ]
    },
    "method": {"enum":["GET","HEAD","POST","PUT","PATCH","DELETE","QUERY","OPTIONS","OTHER"]},
    "route": {
      "enum": [
        "auth.options","auth.register","auth.login","auth.me","auth.profile","auth.logout","auth.reauth",
        "auth.recovery.verify","auth.credentials","auth.integrations","auth.pat","auth.oauth","oauth","documents",
        "images","external.rest","external.mcp","external.session","mcp","search","dictionary","static","api",
        "unmatched","redirect","oauth.discovery","public.root","public.prefix"
      ]
    },
    "status": {"type":"integer","minimum":100,"maximum":599},
    "driver": {"enum":["fjall","postgresql"]},
    "duration_ms": {"type":"integer","minimum":0,"maximum":9007199254740991},
    "count": {"type":"integer","minimum":0,"maximum":4294967295},
    "attempt": {"type":"integer","minimum":1,"maximum":65535},
    "actor_hash": {"type":"string","minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"},
    "key_id": {"$ref":"#/$defs/id16"},
    "previous_key_id": {"$ref":"#/$defs/id16"},
    "next_key_id": {"$ref":"#/$defs/id16"},
    "reason": {"enum":["initial","scheduled","manual","emergency"]}
  },
  "dependentRequired": {"actor_hash":["key_id"],"key_id":["actor_hash"]},
  "oneOf": [
    {
      "properties": {
        "category": {"const":"application"},
        "event": {"enum":["service.start","service.stop","component.ready","job.run","log.health","http.response","http.body","client.tls","resource.operation"]},
        "operation": {"$ref":"#/$defs/commonOperation"}
      }
    },
    {
      "properties": {
        "category": {"const":"db"},
        "event": {"enum":["db.open","db.pool","db.operation","db.close"]},
        "operation": {"enum":["open","pool","acquire","release","close","get","scan","scan_limited","scan_before","commit_before","create","update","delete"]}
      }
    },
    {"properties":{"category":{"const":"conn_content"},"service":{"const":"authority"},"event":{"enum":["connection.tls","connection.close"]},"operation":{"$ref":"#/$defs/commonOperation"}}},
    {
      "properties": {
        "category": {"const":"conn_authority"},
        "service": {"const":"content"},
        "event": {"enum":["connection.tls","connection.close","upstream.request","upstream.body"]},
        "operation": {"$ref":"#/$defs/commonOperation"}
      }
    },
    {"properties":{"category":{"const":"user_important_ops"},"event":{"const":"account.operation"},"operation":{"enum":["account.create","account.profile","account.id_change","account.delete"]}}},
    {
      "properties": {
        "category": {"const":"user_security_ops"},
        "event": {"const":"security.operation"},
        "operation": {
          "enum": [
            "register.start","register.email","login.start","login.finish","logout","reauth.start","reauth.finish",
            "recovery.start","recovery.email","recovery.verify","credential.start","credential.add","credential.replace",
            "credential.remove","credential.finish","pat.issue","pat.reissue","pat.update","pat.revoke","oauth.authorize",
            "oauth.consent","oauth.exchange","oauth.refresh","oauth.revoke","oauth.reuse","oauth.deny","integration.revoke",
            "delegation.issue","delegation.revoke","external.authorize","pat.list","oauth.list","integration.list",
            "integration.detail","access.check"
          ]
        }
      }
    },
    {"properties":{"category":{"const":"user_security_ops"},"event":{"enum":["key.rotation","audit.lookup"]},"service":{"const":"authority"}}}
  ],
  "allOf": [
    {"if":{"properties":{"level":{"enum":["WARN","ERROR"]}},"required":["level"]},"then":{"required":["code"]}},
    {"if":{"properties":{"outcome":{"const":"failure"}},"required":["outcome"]},"then":{"required":["code"]}},
    {
      "if": {"properties":{"projection":{"const":"error"}},"required":["projection"]},
      "then": {
        "propertyNames": {"enum":[
          "schema_version","timestamp","service","level","category","projection","event","log_event_id","trace_id",
          "span_id","parent_span_id","outcome","code"
        ]},
        "properties": {"level":{"const":"ERROR"}},
        "not": {"properties":{"service":{"const":"content"},"category":{"enum":["user_security_ops","user_important_ops"]}}}
      }
    },
    {
      "if": {"properties":{"service":{"const":"authority"},"event":{"enum":["security.operation","account.operation"]}},"required":["service","event"]},
      "then": {},
      "else": {"properties":{"actor_hash":false,"key_id":false}}
    },
    {"if":{"properties":{"event":{"const":"key.rotation"}},"required":["event"]},"then":{},"else":{"properties":{"previous_key_id":false,"next_key_id":false,"reason":false}}},
    {"if":{"properties":{"event":{"const":"client.tls"}},"required":["event"]},"then":{"properties":{"service":{"const":"content"}}}},
    {"if":{"properties":{"category":{"const":"db"}},"required":["category"]},"then":{},"else":{"properties":{"driver":false}}},
    {"if":{"properties":{"projection":{"const":"full"},"category":{"const":"db"}},"required":["projection","category"]},"then":{"required":["driver"]}},
    {"if":{"properties":{"projection":{"const":"full"},"event":{"const":"db.operation"}},"required":["projection","event"]},"then":{"required":["operation","duration_ms"]}},
    {"if":{"properties":{"projection":{"const":"full"},"event":{"const":"http.response"}},"required":["projection","event"]},"then":{"required":["method","route","status","duration_ms"]}},
    {"if":{"properties":{"projection":{"const":"full"},"event":{"enum":["account.operation","security.operation"]}},"required":["projection","event"]},"then":{"required":["operation","outcome"]}},
    {"if":{"properties":{"projection":{"const":"full"},"event":{"const":"audit.lookup"}},"required":["projection","event"]},"then":{"required":["outcome"]}},
    {
      "if": {"properties":{"projection":{"const":"full"},"event":{"const":"key.rotation"}},"required":["projection","event"]},
      "then": {
        "required": ["reason","outcome"],
        "properties": {"outcome":{"enum":["success","failure"]}},
        "allOf": [
          {"if":{"properties":{"reason":{"const":"initial"}},"required":["reason"]},"then":{"properties":{"previous_key_id":false}},"else":{"required":["previous_key_id"]}},
          {"if":{"properties":{"outcome":{"const":"success"}},"required":["outcome"]},"then":{"required":["next_key_id"]},"else":{"properties":{"next_key_id":false}}}
        ]
      }
    },
    {
      "if": {"properties":{"category":{"enum":["user_important_ops","user_security_ops"]}},"required":["category"]},
      "then": {"properties":{"method":false,"route":false,"status":false,"connection_id":false}}
    },
    {"if":{"properties":{"event":{"enum":["key.rotation","audit.lookup"]}},"required":["event"]},"then":{"properties":{"operation":false}}},
    {"if":{"properties":{"service":{"const":"content"}}},"then":{"properties":{"driver":{"const":"fjall"}}}},
    {"if":{"properties":{"event":{"const":"db.pool"}}},"then":{"properties":{"driver":{"const":"postgresql"},"service":{"const":"authority"}}}},
    {"if":{"required":["actor_hash"]},"then":{"properties":{"outcome":{"enum":["success","failure"]}}}},
    {"if":{"properties":{"event":{"enum":["account.operation","security.operation","audit.lookup"]}}},"then":{"required":["outcome"]}},
    {
      "if": {"properties":{"projection":{"const":"full"},"event":{"enum":["resource.operation"]}}},
      "then": {
        "required": ["operation","outcome"],
        "properties": {
          "operation": {
            "enum": [
              "auth.options","auth.me","oauth.discovery",
              "external.cleanup","document.read","document.write","document.transfer","document.export","document.import",
              "document.search","mcp.call","external.request","document.preview","search.snapshot","search.authorize",
              "image.fetch","external.json","external.image","library.change","document.move","document.replay",
              "document.create","image.write","image.update","image.delete","image.storage","external.discovery",
              "browse","browse.open","browse.list","browse.move","browse.close","browse.extend","handle.issue",
              "handle.update","handle.lookup","search.reindex","search.cleanup","mcp.list","mcp.resource"
            ]
          }
        }
      }
    },
    {
      "if": {"properties":{"projection":{"const":"full"},"event":{"enum":["audit.lookup"]}}},
      "then": {
        "required": ["stage"],
        "properties": {"stage":{"enum":["start","stop"]}},
        "allOf": [{"if":{"properties":{"stage":{"const":"start"}}},"then":{"properties":{"outcome":{"const":"unknown"}}}},{"if":{"properties":{"outcome":{"const":"success"}}},"then":{"required":["count"]}}]
      }
    },
    {"if":{"required":["method"]},"then":{"properties":{"event":{"enum":["http.response","http.body","upstream.request","upstream.body"]}}}},
    {"if":{"required":["route"]},"then":{"properties":{"event":{"enum":["http.response","http.body","upstream.request","upstream.body"]}}}},
    {"if":{"required":["status"]},"then":{"properties":{"event":{"enum":["http.response","http.body","upstream.request","upstream.body"]}}}},
    {"if":{"required":["connection_id"]},"then":{"properties":{"event":{"enum":[
      "http.response","http.body","client.tls","connection.tls","connection.close","upstream.request","upstream.body"
    ]}}}},
    {
      "if": {"required":["actor_hash"]},
      "then": {
        "required": ["operation"],
        "properties": {
          "operation": {
            "enum": [
              "account.create","account.profile","account.id_change","account.delete","login.finish","logout","reauth.finish",
              "recovery.verify","credential.add","credential.replace","credential.remove","pat.issue","pat.reissue",
              "pat.update","pat.revoke","oauth.consent","oauth.revoke","integration.revoke","delegation.issue",
              "delegation.revoke"
            ]
          }
        }
      }
    },
    {
      "if": {"required":["operation"],"properties":{"operation":{"enum":["recovery.start","recovery.email"]}}},
      "then": {
        "required": ["stage","outcome"],
        "properties": {"level":{"const":"INFO"},"stage":{"const":"start"},"outcome":{"const":"unknown"},"projection":{"const":"full"}},
        "propertyNames": {"enum":[
          "schema_version","timestamp","service","level","category","projection","event","log_event_id","trace_id",
          "span_id","operation","outcome","stage"
        ]}
      }
    },
    {
      "if": {"required":["operation"],"properties":{"operation":{"const":"auth.recovery.summary"}}},
      "then": {
        "properties": {"event":{"const":"job.run"}},
        "propertyNames": {"enum":["schema_version","timestamp","service","level","category","projection","event","log_event_id","trace_id","span_id","operation","outcome","code"]}
      }
    }
  ]
}
```
