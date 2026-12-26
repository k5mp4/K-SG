# K-SG 開発ガイド

- 変更は K-SG 内に限定し、親リポジトリの別案件のステージを保持する。
- GPUI の固定版と Cargo.lock を維持する。API はその版のソースで確認する。
- UI は編集コマンドを発行する。ワールド演算と永続化は GPUI に依存させない。
- ドラッグは開始値から評価し、確定まで履歴を増やさない。Escape と Undo をテストする。
- cargo fmt --check、cargo check --workspace、cargo clippy --workspace --all-targets、cargo test --workspace を実行する。
- 操作と未対応範囲、設計判断、実測環境は docs に反映する。
