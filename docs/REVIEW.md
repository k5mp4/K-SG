# 操作レビュー

`reviews/` の台本から、同じ場面を自動再生と手動操作の両方で確認する。リポジトリの直下で実行する。

## 自分で操作する

```powershell
cargo run --locked -p k-sg -- --review 4-pivot
```

図形、選択、ツールが準備された状態で起動する。名前を省くと最初の場面から始まる。右パネルに試す操作が表示される。

- Prev / Next で場面を移動し、Reset で最初の状態に戻す。
- Demo で台本の操作を再生する。再生中は実際のマウスとキーボードの入力を無視する。
- 変更は保存されず、閉じるときも確認しない。

`--review-demo <場面>` は、Demo と同じ再生を1回だけ行って終了する。画面には `say` の説明と押したキーが出るので、動きを録画して見せるときに使う。録画そのものは別のツールで行う。

## 画像で確認する

```powershell
cargo run --locked -p k-sg -- --review-capture
```

全場面を再生し、`target/review/<場面>/` に PNG を保存する。名前を付けるとその場面だけを実行する。前回の画像は `<場面>-before/` に残るので、変更前後を比べられる。`expect` の条件を満たさないときは終了コード1で終わり、理由を `target/review/report.txt` に書く。ウィンドウは開くが、入力中の別のウィンドウからフォーカスを奪わない設定にしている。途中で最小化されたときは、最背面で元の大きさに戻して撮影を続ける。

画像の保存には Windows の PowerShell を使う。キーはウィンドウ経由、マウスはキャンバスの入力処理へ直接渡す。右パネルやツールバーのボタン、OS のマウスキャプチャ、操作感は手動で確認する。

## 場面を追加する

`reviews/<番号>-<名前>.review` と、`reviews/` に置いた .svg または .ksg を用意する。座標はドキュメント座標。`demo` より前は準備で、手動の場合も実行する。画面に出る title と try は日本語で書く。

| 行 | 動作 |
|---|---|
| `title` / `open` / `try` | 題名 / 開くファイル / 試す操作の案内 |
| `key shift-m` | キーを押す |
| `hold alt` / `hold none` | 続くマウス操作で押しておく修飾キー |
| `move X Y` / `click X Y` | ポインターの移動 / クリック |
| `double X Y` | ダブルクリック |
| `say 文` | Demo の再生中に表示する説明。画像には写らない |
| `down X Y` / `drag X Y` / `up` | 押す / 押したまま移動 / 離す |
| `wheel N` | ポインターの位置でホイールを N 目盛り回す。正の値で拡大 |
| `shot 名前` | 画像を保存 |
| `expect shapes N` | フレームを除く図形数 |
| `anchors N` | 選択中のパスの頂点数を変更。右パネルの Count と同じ処理を直接呼ぶ |
| `angle N` / `length N` | 選択中のハンドルの角度 / 長さを設定。右パネルの Angle、Length と同じ処理を直接呼ぶ |
| `width N` / `align inside` | 選択中の線の太さ / 位置（`inside`、`center`、`outside`）を設定。右パネルと同じ処理を直接呼ぶ |
| `reach N` / `soften N` | 選択中のメタボールの Reach / Soften を設定。右パネルと同じ処理を直接呼ぶ |
| `expect selected N` | 選択中の図形数 |
| `expect handles N` | 選択中のハンドル数 |
| `expect angle N` | 基準のハンドルの角度（度） |
| `expect points N` | 選択中のアンカー数 |
| `expect anchors N` | 選択したパス全体の頂点数 |
| `expect unchanged` | 開いた直後と同じドキュメント |
