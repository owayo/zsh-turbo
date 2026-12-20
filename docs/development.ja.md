# 開発

[README](../README.ja.md)

## 準備と検査

<!-- standard:dev:start -->
[mise](https://mise.jdx.dev/) が必要です。ツールの版は `mise.toml` で固定しています。

```bash
make setup   # ツールチェーン (mise) と依存を取得する
make ci      # CI と同じ検査 (書き換えない)
```

| コマンド | 説明 |
|---|---|
| `make setup` | ツールチェーン (mise) と依存を取得する |
| `make build` | デバッグ版をビルドする |
| `make release` | リリース版をビルドする |
| `make run` | デバッグ版を実行する (引数は ARGS="...") |
| `make test` | テストを実行する |
| `make lint` | clippy を警告ゼロで通す |
| `make fmt` | コードを整形する (書き換える) |
| `make fmt-check` | 整形済みかを確かめる (書き換えない) |
| `make check` | 整形と静的検査 (書き換えない) |
| `make ci` | CI と同じ検査 (書き換えない) |
| `make install` | リリース版を INSTALL_PATH (既定 /usr/local/bin) に入れる |
| `make uninstall` | INSTALL_PATH から取り除く |
| `make clean` | ビルド成果物を消す |

`make` でターゲットの一覧を表示します。リリースは GitHub Actions で行います (**Actions → Release → Run workflow**)。
<!-- standard:dev:end -->

## 配布とライセンス

`make dist` は実行環境向けのバイナリと `LICENSE`、`THIRD_PARTY_NOTICES.md`、`licenses/` を `target/dist/` のアーカイブへまとめます。バイナリの配布時はこれらを一緒に配布してください。依存関係の更新後は `make licenses` で文書を再生成して内容を確認し、`make licenses-check` で現在のロックファイルとの一致を検証できます。ライセンス文書の生成・検証には Python 3.7 以上と Cargo が必要で、Cargo のキャッシュへ依存クレートをダウンロードする場合があります。一覧はデフォルト機能の通常／ビルド依存を全ターゲット分含み、開発専用・無効な任意依存は除外します。

## 履歴検索の計測

比較する各版を `make release` でビルドし、バイナリを別々の名前で保存します。Python 3.7 以上で次を実行してください。

```bash
mise exec -- python3 scripts/bench_history.py /tmp/zsh-turbo-before target/release/zsh-turbo > /tmp/history-bench.json
```

スクリプトは一時ディレクトリに合成した zsh 履歴を作り、設定・キャッシュ・状態の保存先を普段のシェルから分離します。CLI の起動、履歴の復元、順位付けを合わせた時間を測ります。ケースごとに各バイナリを3回ウォームアップし、交互に15回ずつ計測します。JSON には全計測値、中央値、標準偏差、入力サイズ、出力のハッシュを保存します。出力が異なれば比較を中止します。

入力は1,000件と10万件で、前方一致・部分一致・曖昧一致、一致なし、日本語を含む履歴を扱います。大きい入力は明示的な `--history-file` の検証用です。ディレクトリ別履歴には1,000件の上限があります。比較時はツールチェーンと依存関係のロックファイルをそろえてください。

`large-prefix` は候補を20件、`large-prefix-all` は同じ10万件の履歴から重複を除いた全1万件を返します。この2ケースを比べると、多くの候補を返すときの処理時間を確認できます。

## 計測記録

- [履歴検索](benchmarks/history-2026-10-28.md)
- [補完元の容量制限と Git プロンプト](benchmarks/maintenance-2026-11-12.md)
- [Terraform マーカーの探索](benchmarks/terraform-markers-2026-12-01.md)
