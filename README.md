# SAKEM@S bot

Discordサーバー "**SAKEM@S**" 専用bot。

botは状態を持たない常駐プロセスで、データは ICP の canister に置いています。

```
src/             bot本体（Rust, poise/serenity）
canisters/data/  データ層（ICP canister, Rust）
deploy/akash/    Akash のデプロイ定義
```

## デプロイ

- bot本体は Akash で動かします。手順は [`deploy/akash/README.md`](deploy/akash/README.md) にあります。_main_ ブランチへの merge で GitHub Actions がイメージを GHCR に push しますが、Akash への反映は手で行います。
- canister の手順は [`canisters/data/README.md`](canisters/data/README.md) にあります。

## 機能

- [x] 新規メンバー加入時のリアクション
- [x] Twitterとの連携
- [x] Twitterでの画像投稿
- [ ] 毎週金曜日22時のVC呑み告知機能
- [ ] DMによる告知の保存、キューイング

### 要検討

- [ ] VCに入った人に自動的に'ブラジリアン'ロールを付与
- [ ] 寝落ちた人を寝落ちに送る
- [ ] Blueskyとの連携
- [ ] AIによる告知文生成

## 設計

アーキテクチャ決定は `design/adr/` に記録されています。

## 開発

### 環境変数

`.env.example` を `.env` にコピーして、値を埋めます。必要な変数はこのファイルにまとめてあります。

```bash
cp .env.example .env
```

`BOT_IDENTITY_PEM` には、canister の admin に設定した identity の PEM を入れます。controller の鍵は使わないでください。環境変数は Akash のプロバイダから見えるためです（[ADR 0008](design/adr/0008-data-layer-on-icp.md)）。

同じ `DISCORD_TOKEN` のbotを二重に起動すると、同じイベントに二重に反応します。本番が動いている間は、開発用の別のトークンを使ってください。

### 実行とテスト

```bash
make run
make test
```

ビルドには cmake と C++ コンパイラが必要です。

### X の最初のトークン

X に投稿するには、投稿用アカウントで一度だけ認可します。以後の更新はbotが行います。

1. [Developer Console](https://console.x.com) でアプリの OAuth 2.0 を有効にする
   - アプリの種類は、Client Secret が発行される `Web App` か `Automated App / Bot`
   - Callback URL に `http://127.0.0.1:8739/callback` を登録する（完全一致。`localhost` は不可）
2. `make x-auth` を実行し、開いたブラウザで投稿用アカウントを認可する
3. ターミナルに出たアカウント名を確かめて `y` を押す

トークンは `DATA_CANISTER_ID` の canister に直接保存され、画面やファイルには出ません。アプリの Client ID か Secret を変えたときは、`.env` を直してからやり直してください。
