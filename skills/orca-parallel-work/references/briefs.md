# Worker指示書とRun台帳

親は担当ごとに作業範囲と受入条件を書き、Run台帳から各Dispatchの成果と判断の変更をたどれるようにします。計画を一つのMarkdownで渡す場合は、担当ごとに節を設け、起動時にそのWorkerに必要な節と共通の合意だけを `--spec-file` 用の指示書にまとめます。後続Taskの基点がまだ存在しないときは、どの成果の統合を待つかを書き、起動直前に親が確定した完全SHAを記入します。

## Worker指示書の雛形

```markdown
# 〈このTaskで作る、または確かめるもの〉

- **目的と終点** 〈解決する課題と、完了時に渡すもの〉。
- **依存** 〈先行Task、その成果コミット、着手前に満たす条件。なければ「なし」〉。
- **基点** 〈親が確定したコミットの完全なSHA〉。着手時に `git rev-parse HEAD` で照合する。
- **入力** 〈原典の版またはコミット、パス・節・シンボル、今回使う仕様や観測事実〉。
- **編集担当と範囲** 〈担当する処理または調査、変更してよいパス、参照専用の資料〉。
- **受け渡す契約** 〈受け手となるTask、型・キー・単位などの取り決めと渡す成果物〉。
- **受入条件** 〈再現コマンドまたは調査手順、固定した入力、期待する出力や発見の判定基準〉。
- **報告** 〈成果コミットの完全なSHA、成果物のパス、テストまたは照合方法と結果、未確認事項〉をDispatchの完了報告に記載する。
```

## 親のRun台帳の雛形

```markdown
# 〈Runの目的と完了条件〉

Run ID 〈Orcaが返したID〉

| Task ID・指示書 | Dispatch ID | Worktree・必要ならスレッドID | 基点の完全SHA | 指定モデル・effort | 適用モデル・effort | 成果SHA・受入状況 |
| --- | --- | --- | --- | --- | --- | --- |
| 〈ID・パス〉 | 〈ID〉 | 〈名前またはID〉 | 〈SHA〉 | 〈指定値〉 | 〈適用値〉 | 〈SHA・未確認／受入済み／要修正と根拠〉 |

## 決定の変更

- 〈変えた契約と理由〉。〈変更コミットの完全SHAと該当パス〉を〈通知先のTask・Dispatch ID〉へ伝えた。
```

## ローカルでの起動例

同じ目的のRunは台帳にあるIDを再利用します。親に紐づくRunは `orca orchestration run-current --environment local --json` で確認できます。新しい目的でRunが必要なときだけ `orca orchestration run-create --environment local --objective 'ログ仕様と例の照合' --json` を実行し、返されたRun IDを台帳に控えます。

親のWorktreeで、共通の基盤を統合した時点の `git rev-parse HEAD` を控え、`brief_base` に入れます。`brief_run` には選んだRunのID、`brief_spec` にはこのTaskの指示書パス、`brief_name` にはこの子Worktreeの名前を入れます。配置先としてこのマシンを指定した場合、指示書の最終行に `Placement: this machine (local), <reason>.` を記します。以下はVoxTechの方針でSol Mediumを使う例です。別の環境では `orca skills get orchestration` でそのバージョンの案内を確認できます。

```sh
brief_run='〈選んだRunのID〉'
brief_base='〈共通の基点コミットの完全なSHA〉'
brief_spec='〈このTaskの指示書パス〉'
brief_name='〈この子Worktreeの名前〉'
orca orchestration worker-start --environment local --run "$brief_run" \
  --spec-file "$brief_spec" --task-title 'ログ例の照合' \
  --worktree new-child --name "$brief_name" --base-branch "$brief_base" \
  --agent codex --model gpt-6.2-sol --effort medium --full --json
```

`--spec-file` は新規Taskを作って起動します。並行する新規Taskごとに別のMarkdown、タイトル、Worktree名を用意し、同じRun IDと確定した基点SHAを渡します。Taskを作成済みなら `--task <task_id>` で起動します。既定のモデル設定を使う場合は `--model` と `--effort` を省きます。

起動結果のJSONで `result.launch.requested` と `result.launch.effective` を照合し、Task ID、Dispatch ID、Worktree、基点とともに台帳へ記録します。適用値が返らなければ未確認と記します。失敗時は起動結果の復旧指示に従います。同時起動のシェル例は `orca skills get orchestration --reference references/parallel-start.md` で参照できます。[Orcaの起動オプション](https://github.com/stablyai/orca/blob/main/docs/site/content/docs/cli/orchestration.mdx)

起動後はOrcaからの通知を待ちます。通知に `check` コマンドが示されたら、そのコマンドを実行します。契約変更を伝える必要がある場合は、台帳で通知先を確認し、`orca orchestration send --environment local --to 'dispatch:〈対象のDispatch ID〉' --subject '契約の更新' --body '〈変更SHAと該当パス〉'` で連絡します。完了済みのDispatchへの送信は追加Taskを起動することがあります。

## VoxTech-v2の分担例

作業の分担はVoxTech-v2の `AGENTS.md` に基づきます。表のAstraのモデルIDはGPT-6.3のリリースに合わせて更新しています。

| 作業 | モデル | effort |
| --- | --- | --- |
| 設計判断や並行処理の検証 | `gpt-6.3-astra` | `medium` / `high` / `xhigh` / `max` |
| 確定仕様に沿う実装やテスト | `gpt-6.2-sol` | `medium` / `high` / `xhigh` |
| 確定済みの形式例や値の訂正 | `gpt-6.1-terra` | `xhigh` / `max` |

形式の契約を確定してからJSONL例を作り、親が統合時に例と契約を照合しました。World特定前の `config_loaded` 行にWorld IDが入る誤りが見つかりました。別担当がシード42の例を検証し、先頭行の `world_id` は `null`、`world_resolved` 以降はWorld概要と同じIDになることと、先頭行にIDを入れたときに検査が失敗することを確認しました。出典はプロジェクトの `docs/implementation/README.md` です。
