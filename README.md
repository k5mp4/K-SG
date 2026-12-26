# K-SG

Windows 11 優先の Rust + GPUI ベクターエディタ。作字やマーク制作のため、複数案をフレーム単位で扱います。

Rust stable MSVC、Visual Studio の C++ ビルドツールと Windows SDK が必要です。

```powershell
cargo run --locked -p k-sg
```

[操作](docs/INTERACTION.md) ・ [設計](docs/ARCHITECTURE.md) ・ [実装状況と残りの作業](docs/ROADMAP.md) ・ [計測](docs/PERFORMANCE.md)

## ペンとベジェ編集

中央下のペン（P）で、クリックして角を、ドラッグして曲線を作ります。Enter で線を確定し、始点を押すと閉じます。直接選択（A）に切り替えると、アンカー・制御点・曲線をドラッグできます。曲線をダブルクリックすると点を追加できます。V で図形全体の選択に戻ります。

左の Layers でフレームを開閉し、右端の目で表示を切り替えます。中央下のツールバーの上段からシェイプを選んでキャンバスをドラッグします。右端の矢印でプリセットを開閉できます。

[曲線と角丸のサンプル](examples/continuity.ksg) を Ctrl+O で開き、A で中央の点を選ぶと、接続の状態を比較できます。赤は接線が不連続、黄は接線のみ連続、緑は曲率まで連続です。L または点の横のボタンで G2 拘束を切り替え、J で診断表示を切り替えます。折れ線の角を選ぶと金色のリングで半径を調整できます。

**Alt ＋ 頂点をドラッグ**すると、頂点を固定したまま両側にハンドルを引き出せます。ハンドルは通常ドラッグで一直線に連動し、Alt ＋ ドラッグで片側だけが動きます。V で図形を1つ選択して Alt を押すと、編集できる点を確認できます。[ハンドルの操作と G2 拘束](docs/INTERACTION.md#ベジェハンドル) も参照してください。

## 整列・結合・パスファインダー

A で直接選択し、Shift＋クリックや範囲選択で複数の点をまとめて動かせます。Shift ドラッグで方向固定、Ctrl で吸着を一時解除します。M でスマートガイド、K で曲率表示を切り替えます。開いたパスを2本選択して Ctrl+J で結合できます。

図形を複数選択すると右の Pathfinder で塗りと線を独立して演算できます。元の図形は左の Layers に残ります。演算を取り外すには Release を押します。再編集には .ksg を保存してください。

## 角ごとの調整

矩形は四隅の丸い点を個別にドラッグできます。Shift を押すと四隅がそろいます。星や花では右の Edit corners を押して、山や谷を左右にドラッグします。ペンで描いた直線同士の角は A で選択して Round corner を調整します。

右の数値はダブルクリックして直接入力できます。例えば Twist に `180` と入力して Enter を押すと180%になります。Round、Tip、Valley にもマイナスや100%を超える値を使えます。

## まず試す

サンプルのオレンジ色の花を選択した状態で起動します。金色の点をドラッグして花弁の深さを変更し、右の Count を左右にドラッグして数を変えます。白い余白をクリックして Ctrl+D でフレームを複製すると、別案を並べて比較できます。

New で空のキャンバスを開きます。F でフレーム、S で放射形状、R で矩形、O で楕円、U で超楕円を選びドラッグします。Ctrl+S は編集用の .ksg、Ctrl+E はフレーム SVG、Ctrl+Shift+E は選択 SVG の保存です。Open は現在のプロジェクトを置き換えます。

## 開発

```powershell
cargo fmt --all --check
cargo check --workspace
cargo clippy --workspace --all-targets
cargo test --workspace
cargo run --release -p k-sg-core --example measure
```

初回は GPUI と Windows 関連の依存関係のビルドに時間がかかります。ビルド済みの開発版は target/debug/k-sg.exe です。描画環境を必要としないテストは cargo test -p k-sg-core で実行できます。

[製品方針](docs/PRODUCT.md) ・ [リファレンス調査](docs/REFERENCE_RESEARCH.md) ・ [設計判断](docs/DECISIONS.md)

## ファイル例

[パスファインダーと曲率の練習用ファイル](examples/pathfinder.ksg) を Ctrl+O で開くと、3つのフレームが並びます。左は塗りの合体と線の XOR、中央は塗りの差し引きと線の交差です。Layers の FX が付いた図形を選び、キャンバス上の輪郭をドラッグすると結果が追従します。右の緑の線2本は結合と曲率表示を試すためのパスです。

[編集できるサンプル](examples/symbol-studies.ksg) と [同じフレームの SVG](examples/symbol-studies.svg) も同梱しています。放射形状のパラメータは .ksg に記録されます。SVG を開いた場合はパスとして編集します。
# K-SG
