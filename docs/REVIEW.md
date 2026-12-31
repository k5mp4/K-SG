# 操作レビュー

Shortcuts は両版で共通の参照ページ。独立した Demo は持たない。`reviews/shortcuts.tsv` は見出しを1列、各操作をキー・日本語・英語のタブ区切り3列で書く。操作の変更時は両版を再ビルドする。`56-direct` では同じパスで Vertex、Edge、Face を順に確認する。

`reviews/` の台本から、同じ場面を自動再生と手動操作の両方で確認する。リポジトリの直下で実行する。

## 自分で操作する

```powershell
cargo run --locked -p k-sg -- --review 58-pivot
```

図形を開き、何も選択していない Select の状態で起動する。図形の選択とツールの切り替えも、案内の手順に含まれている。名前を省くと Select から始まる。旧名（例 `4-pivot`）を指定しても対応する統合後のチュートリアル（`58-pivot`）が開く。

- Next で次のチュートリアルに進むと Demo が自動で始まる。最後のチュートリアルで Next を押すと Select に戻って再生する。
- Prev や右パネルのジャンル別の一覧から開くと、再生せずに操作を始められる。Reset で最初の状態に戻す。手順だけをスクロールできる。Close で Symbol studies に戻る。
- Demo で台本の操作を再生し、右パネルの案内のうち今行っている手順を目立たせる。案内欄の外をクリックするか、キャンバスでホイールを回すか、キーを押すと、Demoが止まってその操作が始まる。Escapeは停止だけに使える。マウスの移動、修飾キーだけの入力、Tab、案内欄のスクロールでは止まらない。
- 変更は保存されず、閉じるときも確認しない。

`--review-demo <場面>` は、Demo と同じ再生を1回だけ行って終了する。画面には `say` の説明と押したキーが出るので、動きを録画して見せるときに使う。録画そのものは別のツールで行う。

## 画像で確認する

```powershell
cargo run --locked -p k-sg -- --review-capture
```

Web 版と同じ順番で全18本を再生し、`target/review/<場面>/` に PNG を保存する。名前を付けるとその場面だけを実行する。撮影時に旧名を指定した場合は、回帰確認のため旧台本そのものを実行する。前回の画像は `<場面>-before/` に残るので、変更前後を比べられる。`expect` の条件を満たさないときは終了コード1で終わり、理由を `target/review/report.txt` に書く。ウィンドウは開くが、入力中の別のウィンドウからフォーカスを奪わない設定にしている。途中で最小化されたときは、最背面で元の大きさに戻して撮影を続ける。

画像の保存には Windows の PowerShell を使う。キーはウィンドウ経由、マウスはキャンバスの入力処理へ直接渡す。右パネル、パネル、ツールバーのボタン、OS のマウスキャプチャ、操作感は手動で確認する。

## 場面を追加する

両版の掲載順は `reviews/tutorials.tsv` で決める。1行にジャンル、ツール名、再生する台本名、旧台本名（0個以上）をタブで区切って書く。1本の Demo で図形を開くのは最初の1回だけ。同じツールの操作を追加するときは、既存の編集結果を引き継いで次の手順を書く。`web` で `npm test` を実行すると、掲載漏れや重複を検出できる。`desktop` の行がある台本は対象外で、載せるとテストが失敗する。

`reviews/<番号>-<名前>.review` と、`reviews/` に置いた .svg または .ksg を用意する。座標はドキュメント座標。`demo` より前には `title`、`open`、`desktop`、`try` だけを書く。図形の選択やツールの切り替えを `demo` より前で済ませると、案内だけを読んだ人が同じ状態にできないため、`try` の手順に書き、`demo` の `step` の下で実行する。守っていない台本はテストで失敗する。画面に出る title と try は日本語で書く。title、try、say を足すか変えたら、同じ文の英語を `web/public/en.js` に書く。漏れは `web` フォルダーの `npm test` で見つかる。

| 行 | 動作 |
|---|---|
| `title` / `open` / `try` | 題名 / 開くファイル / 試す操作の案内。キーは `` `Shift+M` `` のようにバッククォートで囲むと、画面で強調して表示する |
| `desktop` | デスクトップ版だけの場面。`tutorials.tsv` に載せず、英語も要らない。`--review <場面>` で名前を指定して開く |
| `key shift-m` | キーを押す |
| `hold alt` / `hold none` | 続くマウス操作で押しておく修飾キー |
| `move X Y` / `click X Y` | ポインターの移動 / クリック |
| `double X Y` | ダブルクリック |
| `say 文` | Demo の再生中に表示する説明。画像には写らない |
| `step N` | Demo の再生中に、N 番目（1から）の `try` を目立たせる。次の `step` まで続く。案内にない操作の前では `step 0` で消す。各場面の demo に1つ以上必要 |
| `down X Y` / `drag X Y` / `up` | 押す / 押したまま移動 / 離す |
| `wheel N` | ポインターの位置でホイールを N 目盛り回す。正の値で拡大 |
| `shot 名前` | 画像を保存 |
| `expect shapes N` | フレームを除く図形数 |
| `type 文` / `compose 文` | 日本語入力の代わりに文字を渡す。`compose` は変換中のままにし、次の `type` か `compose` で置き換わる |
| `font gothic` / `font mincho Bold` | 書体を変える。GPUI 版は游ゴシックと游明朝（なければ BIZ UD など）、ブラウザ版は Noto Sans JP と Noto Serif JP |
| `size N` / `tracking N` / `leading N` | 文字の Size、Tracking、Leading を設定。右パネルと同じ処理を直接呼ぶ |
| `letters 操作` | 右パネルの Text のボタン。`fonts`（一覧の開閉）、`left`、`center`、`right`、`tight`、`loose`、`path`、`split`、`skeleton`、`separate`。`separate` はパスを選んでいても使える |
| `expect text 文` | 入力中か選択中の文字。改行は `\n` と書く |
| `anchors N` | 選択中のパスの頂点数を変更。右パネルの Count と同じ処理を直接呼ぶ |
| `angle N` / `length N` | 選択中のハンドルの角度 / 長さを設定。右パネルの Angle、Length と同じ処理を直接呼ぶ |
| `width N` / `align inside` | 選択中の線の太さ / 位置（`inside`、`center`、`outside`）を設定。右パネルと同じ処理を直接呼ぶ |
| `arrange 操作` | 選択中の図形をそろえる。操作は `left`、`center`、`right`、`top`、`middle`、`bottom`、等間隔は `horizontal`、`vertical`。右パネルと同じ処理を直接呼ぶ |
| `reach N` / `soften N` / `smooth N` | 選択中のメタボールの Reach / Soften / Smooth を設定。`smooth` は 0〜1 で、0 が Round。右パネルと同じ処理を直接呼ぶ |
| `blend` / `blend release` / `blend expand` / `blend spread` / `weight N` | Blend の作成・解除・Expand・Spread 5・Weight（0〜1）の設定。右パネルと同じ処理を直接呼ぶ |
| `part unique` / `part detach` / `part reset` | 選択中のコピーに Make unique / Detach / Reset colors を実行。右パネルと同じ処理を直接呼ぶ |
| `part X Y` | 最初の Part のコピーをこの位置でつかむ。続けて `drag` と `up` で置く。Parts の行からキャンバスに入った後と同じ状態になる |
| `fill 7c6cff` | 選択中の図形の塗りを設定。右パネルと同じ処理を直接呼ぶ |
| `kind 種類` / `balance` / `tension a 0.8` | 選択中の点を `corner`、`smooth`、`symmetric`、`auto` に変更 / 左右の張りをそろえる / 張りを数値で設定（1 が 100%）。右パネルと同じ処理を直接呼ぶ |
| `problem show N` / `problem next` / `problem fix N` / `problem keep N` | 検査の一覧の行、Next、Fix、Keep。番号は画面と同じ1から。検査は `key n` で始める |
| `count N` / `inner N` / `radius N` / `edits reset` / `edits discard` / `edits path` | 基本シェイプの数値と、Edits のボタン |
| `relate 種類` | 選択中の図形や点に関係を付ける、または外す。種類は `equal width`、`tangent` など右パネルの名前。大文字と小文字は区別しない |
| `relation N 操作` | 選択に関わる N 番目（1から）の関係を変更。操作は `hard`、`soft`、`guide`、`off`、`remove`、`join`（選択中の図形を加える、または外す）、または数値 |
| `symmetry mirror` / `symmetry release` | Symmetry のボタンを押した状態にする（`mirror`、`point`、`radial`）。続く `click` で残す側が決まる / 対称を外す |
| `axis N` / `petals N` | 保存した対称の Axis angle（度）/ Count を設定 |
| `lift layer N` / `lift relation N` | 左の Layers / Relations の、上から N 番目（1から）に見えている行をつかむ。Relations では関係の名前の行も数えるが、つかめるのは図形の行だけ |
| `carry layer N` / `carry relation N` / `carry canvas` | つかんだ行を、N 番目の行の位置 / キャンバスの中央へ運ぶ。後ろに横のずれ（ピクセル）を書くと、入れ物の深さを変えられる（例: `carry layer 5 -20`） |
| `drop` | 運んだ行を離す。そこに置けないときは失敗にする |
| `expect relations N` | ドキュメント全体の関係の数 |
| `turn 45` / `turn smooth` / `turn corner` | 交点の回転の Angle と、交点のつなぎ方 |
| `expect problems N` / `expect edits N` | Keep を除いた問題の数 / 保持している点の編集の数 |
| `expect parts N` | Part の数 |
| `effect 操作` | Effects を変更。`pin` か、種類の名前の最初の単語（`bend`、`pucker` など）で追加。`toggle N`、`earlier N`、`later N`、`remove N` で N 番目（0から）を変更、`first N` と `second N` で2つある方式の左と右を選択、`expand` で確定。右パネルと同じ処理を直接呼ぶ |
| `twist N 値` / `bevel N 値` / `round N 値` | N 番目（0から）の Effects の Angle / Size / Round を設定。`round` は −1〜1 |
| `param 名前 N 値` | N 番目（0から）の Effects の数値を設定。名前は右パネルの項目名。割合は 1 が 100% |
| `minimum N` | 選択中の図形の Min width を設定。右パネルと同じ処理を直接呼ぶ |
| `serif 種類` / `serif flip` | 選択中の辺の Serif を `serif`、`brush`、`tome`、`hane`、`harai`、`curl` に変更 / 両端を入れ替え。右パネルと同じ処理を直接呼ぶ |
| `curl circle` / `curl arch` / `curl log` | 選択した Curl を円弧、アルキメデス螺旋、対数螺旋に切り替える |
| `flare 端 名前 値` | 選択中の Serif の端 `a` か `b` の数値を設定。名前は `length`、`lift`、`reach`、`curve`、`swell`、`radius`、`wrap`、`width`、`arcwidth`、`taper`、`spacing`、`smooth`。1 が 100% |
| `expect serifs N` | ドキュメント全体の Serif の数 |
| `brush 名前` | 組み込みのブラシを付ける。名前は小文字で、`leaf`、`flourish` など |
| `ornament 操作` | `tool` で Ornament ツールに切り替える。ほかは Ornament のパネルのボタン。`width`、`offset`、`spiral`、`branch`、`symmetry` で追加。`choose N`、`toggle N` は N 番目（下から0）を選択、表示の切り替え。`mode N 名前`、`side N 名前`、`mirror N 名前` は空白を除いた名前で指定。`shape N 項目 形` は Curves の形。`edit-brush`、`edit-copy`、`edit-branch` で編集画面を開き、`done` か `cancel` で閉じる。`push`、`relink`、`reset` は1つのコピー、`own N` は My brushes の N 番目（0から）、`swap` は Change、`create` は Create brush。ほかに `expand`、`release`、`guide`、`path` |
| `amount 名前 N 値` | N 番目の装飾の数値。名前は空白を除いた項目名。渦の終点側は末尾に `2` を付ける |
| `import ファイル` | `reviews/` の SVG をブラシとして読み込む。利用者の My brushes には保存しない |
| `reload` | .ksg の内容に変換し、それを開き直す。ファイルには書かない |
| `panel N` | 右パネルと、開いているパネルを N ピクセル分スクロール |
| `dock take パネル` / `dock drop` / `dock escape` | パネルの名前をつかむ / 離して置く / Escape と同じ処理で元の場所に戻す。パネルは `tool`、`shape`、`effects`、`pathfinder`、`relations`、`symmetry` |
| `dock left` / `dock right` / `dock above パネル` / `dock below パネル` / `dock to X Y` | つかんだパネルをキャンバスの左端 / 右端 / 別のパネルの上 / 下 / キャンバスの左上から X Y ピクセルの位置へ運ぶ |
| `dock fold パネル` / `dock toggle パネル` / `dock reset` | たたむか開く / 右パネルの Panels と同じ処理で開閉する / 最初の位置に戻す |
| `expect panels パネル…` | 開いているパネルの名前を空白で区切って並べる。1つもなければ `none` |
| `theme` | 明るいテーマと暗いテーマを切り替える |
| `menu context X Y` / `menu sub 種類` / `menu radial X Y` / `menu flick DX DY` / `menu close` | 右クリックメニュー・サブメニュー・ラジアルメニューの開閉と方向指定。`flick` は方向を選ぶだけで、実行はしない |
| `expect ornaments N` / `expect copies N` / `expect changed N` / `expect brushes N` | 選択したパスの装飾 / 表示中のコピー / 個別に変えたコピー / ドキュメントのブラシの数 |
| `effects` | Effects パネルと、追加する種類の一覧を開閉 |
| `expect selected N` | 選択中の図形数 |
| `expect handles N` | 選択中のハンドル数 |
| `expect angle N` | 基準のハンドルの角度（度） |
| `expect points N` | 選択中のアンカー数 |
| `expect anchors N` | 選択したパス全体の頂点数 |
| `expect unchanged` | 開いた直後と同じドキュメント |

Layers の自動スクロールは `66-layers` で確認する。チュートリアルには載せず、Select の旧台本名の欄に登録した回帰確認用の台本なので、`--review-capture 66-layers` と `npm run check -- 66-layers` で再生する。手で操作するときは、アプリの Open で `reviews/layers.svg` を開く。

パネルの表示とドッキングは `69-panels` で確認する。Select の旧台本名の欄に登録した確認用の台本で、両版で再生できる。各場面はパネルを最初の位置に戻してから始まり、保存した配置は読み書きしない。ブラウザ版の本物のマウスとキーでの動作は `web/docking.test.mjs` が確かめる。

カーソルの形とフレームの名前は `70-pointers` で確認する。デスクトップ版だけの場面で、`tutorials.tsv` には載せていない。再生と撮影では、本物のカーソルと同じ形を画面に描く。本物のカーソルは `--review 70-pointers` で自分のマウスを動かして見る。

点を辺に沿って動かす操作は `72-slide` で確認する。Direct selection の旧台本名の欄に登録している。

辺と中心での拡縮は `71-scale` で確認する。Select の旧台本名の欄に登録した確認用の台本で、両版で再生できる。

右クリックメニューとラジアルメニューは `68-menus` で確認する。Select の旧台本名の欄に登録した確認用の台本で、両版で再生できる。ブラウザ版の本物のマウスとキーでの動作は `web/menus.test.mjs` が確かめる。

線を回したときの Equal spacing の向きは `67-spacing` で確認する。同じくチュートリアルには載せず、Relations の旧台本名の欄に登録している。

## ブラウザ版で確認する

`web/build.ps1` のあと `web` フォルダーで `npm ci` と `npm run dev` を実行し、`http://127.0.0.1:7812/#58-pivot` のように場面の名前を付けて開く。同じ台本の案内と Demo を使える。ブラウザ版では旧 URL でも統合後の Demo が先頭から流れ、操作すると止まる。通常の検証は18本の Demo を再生する。名前を指定した検証は旧台本も含め、その台本だけを実行する。

```powershell
cd web
npm run check               # 全チュートリアル
npm run check -- 4-pivot    # 1場面
npm test                    # 感想、英語訳、文字の入力、メニュー、パネル（要 build.ps1 と通信）
```

check.mjs は画面を出さずに Chrome か Edge を起動し、demo を待ち時間なしで再生して `expect` を確かめる。`shot` の画像は `target/web-review/` に保存する。ほかのブラウザを使うときは環境変数 `BROWSER` に実行ファイルを指定する。合成した入力なので、実機でのマウスやタッチの確認の代わりにはならない。

typing.test.mjs は、キー、クリック、日本語変換のイベントを Chrome に送り、文字の入力を確かめる。台本の `type` はブラウザの入力欄を通らないため、分けている。文字の場面とこのテストは Google Fonts から書体を読むので、通信が必要。

## 52-wave

GPUI の 52-wave とブラウザ版は同じ wave.svg を使う。ブラウザ版は README の手順で起動し、左上で Bézier を選ぶ。左の山のアンカー、右側のハンドル、中央の曲線を順にドラッグする。それぞれ Escape で元に戻り、確定した場合は Undo 1回で戻ることを確認する。review-capture は GPUI 版だけを撮影する。

## 53-pen

ブラウザ版で Bézier を選び P を押し、青い線の下でクリック、右上で右向きにドラッグ、右下でクリックし、Enter で確定する。余白から左端と山頂の2点を囲んで動かす。V に切り替え、2本を囲んで動かす。どちらも Escape で移動が取り消せ、確定後は Undo 1回で戻ることを確認する。GPUI 版では 53-pen で同じ場面を再生する。

## 54-playground

ブラウザの初期画面と GPUI の 54-playground を比較する。上段中央の Bloom の内径を金色の点で変える。右側の Count もドラッグし、それぞれ Escape と確定後の Ctrl+Z で図形と値が戻るか確かめる。R で上下の図形の間に矩形を描く。矩形を取り消し、Bloom を選び直して Shift+G で候補を表示し、1、3、5 を押して Enter。追加した3案が1回の Undo で消えるか確認する。review-capture は GPUI 版のみを撮影する。
