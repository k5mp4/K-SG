# K-SG 開発ガイド

Windows 11 優先の Rust + GPUI ベクターエディタ。

## 検証

コードを変更したら、完了前に次をすべて成功させ、結果を報告する。

```powershell
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

- `proc-macro-error2` の将来互換性警告は既知で、対応は不要。
- core だけの変更なら、作業中は `cargo test --locked -p k-sg-core` で素早く確認できる。
- ウィンドウを開くテストは `#[ignore]` にしてあり、上のコマンドでは実行されない。ポインター入力を変えたら `cargo test --locked -p k-sg captured_motion_outside_window -- --ignored --nocapture` も実行する。
- 合成イベントのテストは実機確認の代わりにならない。実機で試していない操作は未確認と報告する。

## 操作レビュー

キャンバスの操作や表示を追加・変更したら、完了前に次を行う。書き方は `docs/REVIEW.md` を参照。

1. `reviews/` に場面を追加するか、既存の場面を更新する。
2. `cargo run --locked -p k-sg -- --review-capture <場面>` を成功させ、`target/review/` の画像を実際に見て、見つけた問題を直す。
3. 報告に主要な画像と、ユーザーが同じ場面を操作できる `cargo run --locked -p k-sg -- --review <場面>` を載せる。最後はユーザーが実際に操作してレビューする。

## 設計の制約

- `k-sg` から `k-sg-core` への一方向依存を保つ。ワールド座標の演算、履歴、永続化は core に置き、GPUI に依存させない。
- UI はドキュメントを直接書き換えず、`Editor` に編集コマンドを発行する。
- ドラッグは毎回、開始時の値から計算する。前フレームの結果に差分を足さない。履歴は確定時に1件だけ増やす。
- ドラッグ操作を追加・変更したら、Escape で開始前に戻ることと、1回の Undo で戻ることをテストする。
- `.ksg` に保存する項目を増やすときは `#[serde(default)]` を付け、既存ファイルを読めるようにする。
- 画面の説明文、操作の案内、通知、エラーは日本語で書く。ボタン、項目名、ツール名、キー名は英語で統一し、説明文の中でも英語の表記のまま使う。

## 依存関係

- GPUI は 0.2.2 に固定し、`Cargo.lock` の既存の版を変えない。
- GPUI の API は記憶や Web の情報で判断せず、`~/.cargo/registry/src/*/gpui-0.2.2` のソースで確認する。同じ場所に 0.3.0 もあるので取り違えない。
- クレートを追加する前に、用途と候補を示してユーザーの確認を取る。

## Git

- コミットはユーザーに指示されたときだけ行う。

## ドキュメント

該当する作業の前に読み、変更で内容が変わったら同じ作業の中で更新する。

- `docs/ARCHITECTURE.md`: 責務の境界、データ構造、計算方法。曲線、拘束、描画キャッシュを触る前に読む。
- `docs/DECISIONS.md`: 技術選定とその理由。
- `docs/INTERACTION.md`: 操作方法とショートカット。
- `docs/REVIEW.md`: 操作レビューの実行方法と台本の書き方。
- `docs/ROADMAP.md`: 実装状況、未対応範囲、未検証の項目。
- `docs/PERFORMANCE.md`: 計測値。日付、機種、ビルド種別、計測に含まない処理も書く。
