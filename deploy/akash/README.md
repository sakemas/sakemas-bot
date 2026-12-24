# Akash へのデプロイ

bot 本体を Akash に出す手順。`bot.yaml` はテンプレートなので、秘密を埋めたままコミットしない。

## 準備

1. **イメージを GHCR に push する。** main にマージすれば GitHub Actions が `linux/amd64` でビルドする。`ghcr.io/<リポジトリの所有者>/sakemas-bot` に、`latest` とコミットごとのタグができる
2. **パッケージを Public にする。** GHCR の既定は private で、そのままではプロバイダが pull できない。GitHub → Packages → `sakemas-bot` → Package settings → Change visibility
3. **`bot.yaml` を埋める。** `image` と `<...>` の各値。PEM は改行を `\n` に潰す

   ```bash
   awk 'BEGIN{ORS="\\n"} {print}' "$HOME/Library/Application Support/org.dfinity.icp-cli/identity/keys/bot.pem"
   ```

4. **Console でデプロイする。** [console.akash.network](https://console.akash.network) → New Deployment → SDL を貼る → Create Deployment
5. **入札を選ぶ。** 30〜60秒で来る。最も安いものを選んで Accept

## 確認

- Console のログに `データ層に接続しました` と `Discord に接続します` が出る
- Discord で bot がオンラインになる
- **ローカルで動かしていたものは止める。** 二重接続になる

## 運用

- クレジットが切れるとデプロイが閉じる。Console の残高とランタイム上限を定期的に見る
- イメージを更新するときは SDL のタグを変えて再デプロイする
- プロバイダの安定性を切り分けたくなったら、同じ形の最小コンテナを別プロバイダで並べて `uptime` を比べる
