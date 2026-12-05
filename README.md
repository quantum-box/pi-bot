# pi-bot

Pi Bot から Tachyon の Linear 監視を登録・停止し、確認結果を受信箱で読むための Rust CLI です。Tachyon が監視を実行するため、CLI を終了したあとも登録済みの監視は動きます。受信箱はコマンドごとに Tachyon から取得します。

## 使い方

Tachyon で Preview が許可されたテナント、公開済み Bot 定義、読み取り権限付きの Linear 接続を使います。接続先は `TACHYON_API_URL` と `TACHYON_TENANT_ID`、登録者のユーザー Bearer トークンは `TACHYON_AUTH_TOKEN` で指定します。

```sh
cargo install --path . --locked

pi-bot monitor options
pi-bot monitor register \
  --bot bot-reviewer --bot-version revision-3 \
  --connection conn-linear --team team-platform \
  --engine pi-rs-preview
pi-bot monitor list
pi-bot monitor stop watch-01

pi-bot inbox list
pi-bot inbox show inbox-17
```

例の ID は `monitor options`、`monitor list`、`inbox list` の出力に置き換えます。一覧に次のカーソルがあるときは、同じ一覧コマンドに `--cursor '<値>'` を渡します。登録時に応答が途切れた場合は、再送の前に `monitor list` で登録結果を確認します。

## Tachyon API の結合

HTTP 形式は Tachyon の `apps/aip-api/src/linear_preview.rs` と同じです。本番の Tachyon API で `monitor options`、`monitor register`、`monitor list`、`inbox list` が動くことを確認しました。 [設計書](https://planetlibrary.txcloud.app/quantumbox/knowledge/data/data_01m8yegv4wtz3pp89rwgnzzfa0) · [PLT-7182](https://linear.app/quantum-box/issue/PLT-7182)

| 目的 | API |
| --- | --- |
| 選択肢 | `GET /v1/agent/linear-monitors/options` が Preview の可否、公開済み Bot の ID と版、接続ごとの選択可能なチームを返す |
| 監視登録 | `POST /v1/agent/linear-monitors` に `bot_id`、`bot_version`、`connection_id`、`team_id`、`engine: "pi_rs_preview"` を渡す |
| 監視一覧と停止 | 同じパスの `GET` で一覧を取得し、`POST /v1/agent/linear-monitors/{id}/stop` で停止する。登録・停止は監視 ID、有効状態、実行方式と停止理由を返す |
| 受信箱 | `GET /v1/agent/inbox` と `GET /v1/agent/inbox/{id}` で一覧と詳細を取得する。停止時は停止理由を表示し、詳細と元課題リンクは閲覧可能な完了項目で表示する |

通信には既存の Tachyon API と同じ `Authorization: Bearer …` と `x-operator-id` を使います。イベント受付、認可、Workflow Run、重複排除、受信箱の保存は Tachyon が担当します。

`cargo test --locked` はローカル HTTP fixture に対してコマンドを実行し、Preview の明示選択、登録・停止、再接続後の取得、権限失効時の表示を確認します。
