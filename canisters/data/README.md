# data canister

bot のデータを保持する。設計の理由は [ADR 0008](../../design/adr/0008-data-layer-on-icp.md) を参照。

## メソッド

| メソッド | 種別 | 権限 |
|---|---|---|
| `list_idols` / `get_announcement` / `list_announcements` / `get_admin` | query | 誰でも読める |
| `create_idol` / `create_announcement` | update | admin のみ |
| `next_announcement` / `bump_usage` / `delete_announcement` / `clear_announcements` | update | admin のみ |
| `put_twitter_token` / `get_twitter_token` | update | admin のみ |
| `set_admin` | update | admin のみ |

**告知とアイドルは、canister ID を知っていれば誰でも読める。** 公開したくない内容は入れない。

- 中間テーブル `announcement_idols` は `Announcement.idol_ids: Vec<u64>` に畳んである
- `SERIAL` は stable memory 上の単調増加カウンタ。削除しても ID を再利用しない
- 書き込み時に制約を検査している（content 2000文字、日付の形、アイドルの存在、idol_ids の重複除去）

カレンダー（誕生日、記念日）は未実装。

## ビルドとテスト

ビルドは `icp` に任せる（`@dfinity/rust` レシピが cargo を回す）。手で cargo を叩くと、
ビルドを忘れたまま古い wasm を配る事故が起きる。

`icp`、`ic-wasm`、`candid-extractor`（`cargo install candid-extractor --locked`）が必要。

```bash
# テストだけは cargo で直接
cargo test

# wasm のビルド
icp build
```

wasm は 656KB、コードセクションは上限の 4% 前後。

**`.did` ファイルは置かない。** `icp.yaml` で `candid` を指定していないので、レシピが
candid-extractor で .did を一時生成し、wasm の `candid:service` メタデータに埋め込む
（`recipe.hbs` で確認済み）。`icp canister call` はメタデータから引数を組み立てるため、
ファイルを持つ必要がない。逆に `candid: <path>` を指定すると「そのファイルをそのまま使う」
ので、インターフェースを変えたときに更新を忘れると古い定義が埋め込まれる。

## デプロイ

```bash
icp network start -d
icp deploy
```

引数なしのメソッドを呼ぶときは `'()'` を明示する。省略すると対話プロンプトに入る。

```bash
icp canister call data get_admin '()'
icp canister call data create_idol '("星街すいせい")'
icp canister call data create_announcement '("本文", opt "2026-10-30", vec { 1; 2 })'
```

Candid のベクタは `;` 区切り。`,` だとパースエラーになる。

### 本番

反映できるのは controller だけ。[`canister.yml`](../../.github/workflows/canister.yml) が、PRでの変更時と手動実行時にテストとビルドを行い、wasm と sha256 を残す。

1. Actions の `Canister` を手動実行する
2. artifact `data-wasm` を落とし、summary の sha256 と一致することを確かめる
3. controller の権限で、その wasm を **Upgrade** で投入する。Reinstall はデータを消すので使わない

本番の canister ID は `.icp/data/mappings/ic.ids.json` にある。Upgrade では `init` が走らず、データと admin は変わらない。

## 注意

- **`init` はインストール時しか走らない。** 既存 canister への `icp deploy` はアップグレードになるので admin が設定されない。ローカルで作り直すときは `icp deploy --mode reinstall`（**データは消える**）
- admin はインストールした principal になる。ローカルでは匿名 principal（`2vxsx-fae`）。本番では名前付き identity でデプロイすること
