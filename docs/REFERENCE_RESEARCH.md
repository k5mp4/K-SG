# 技術調査

[GPUI](https://www.gpui.rs/) と [固定版 API](https://docs.rs/gpui/0.2.2/gpui/) を参照。Entity と Render で状態を扱い、canvas の paint 段階で描画し、FocusHandle とイベントで操作し、変更時に notify する。
[Zed](https://github.com/zed-industries/zed) 全体と配布 crate のライセンスを区別する。GPUI 0.2.2 は Apache-2.0。

調査日 2026-12-25。公開リポジトリの README、ライセンス表示と下記ソースを参照した。外部エディタのコードは取り込んでいない。

## 実装に反映した点

- [Strek](https://github.com/HelgeSverre/strek)（MIT）。[editor.rs](https://github.com/HelgeSverre/strek/blob/main/crates/editor_core/src/editor.rs) の変形セッションとアンカー編集、[history.rs](https://github.com/HelgeSverre/strek/blob/main/crates/editor_core/src/history.rs) の履歴・保存状態、[snap.rs](https://github.com/HelgeSverre/strek/blob/main/crates/editor_core/src/snap.rs) の候補と閾値を調べた。[GPUI キャンバス](https://github.com/HelgeSverre/strek/blob/main/apps/gpui/src/canvas.rs) と [SVG ライター](https://github.com/HelgeSverre/strek/blob/main/crates/render_svg/src/lib.rs) は異なる出力を担う。K-SG は開始時のソースと現在のプレビューを分け、履歴には選択も含めた。キャッシュはワールド座標の曲線のみで、パンとズームでは再生成しない。SVG 読み込み時は基本形状をローカルパスへ正規化する。スナップは現在グリッドのみ。
- [Runebender GPUI](https://github.com/eliheuer/runebender-gpui)（MIT / Apache-2.0）と [プロジェクト概要](https://runebender.org/)。グリフ単位の編集コマンドとキャンバスの分離を参考に、将来の輪郭編集は元の文字列と別の編集データとして扱う。アンカーの編集状態を描画キャッシュに置かない。
- [tldraw](https://github.com/tldraw/tldraw) は[独自ライセンス](https://github.com/tldraw/tldraw/blob/main/LICENSE.md)。公開仕様の [ShapeUtil](https://tldraw.dev/reference/editor/ShapeUtil)、[Handles](https://tldraw.dev/sdk-features/handles)、[Frame](https://tldraw.dev/sdk-features/frame-shape)、[Performance](https://tldraw.dev/sdk-features/performance) を参照。形状別の操作は列挙型で表し、単一選択時に仮想ハンドルを生成する。親子の束縛は ID で表し、カメラは画面中心を基準とする。R-tree で描画候補を限定する。SDK の導入、ソースの移植は行わない。
- GPUI のローカル配布ソースの examples/hello_world.rs、input.rs、src/elements/canvas.rs、window.rs、path_builder.rs を確認。独自 Element の全ライフサイクルを実装せず、canvas の描画と親要素の入力イベントを組み合わせた。

## 後続フェーズ

[Speed Punk](https://github.com/yanone/speedpunk) と [SuperTool](https://github.com/simoncozens/SuperTool)（ともに Apache-2.0）、[Glyphs](https://glyphsapp.com/learn/harmonization)、[FontLab](https://www.fontlab.com/) を曲率表示と曲線操作の参考とする。曲率コームと Tunni 線は補助表示として扱う。G2 の判定では接線方向と符号付き曲率を比較し、ゼロ接線や意図した角を除外する。[spline](https://github.com/linebender/spline)（MIT / Apache-2.0）の Hyperbézier は実験を分離し、三次曲線への変換誤差を測るまで採用しない。
[SolveSpace](https://solvespace.com/tech.pl)（[GPL-3.0](https://github.com/solvespace/solvespace)）の方程式と数値解法を参照。放射対称は生成規則で保証する。将来は影響範囲を局所化し、自由度と過剰拘束を区別して解けない場合に直前の有効解を保つ。

## 依存関係

cargo info、Cargo.lock、ローカルの crate ソースを照合。採用した下記の補助ライブラリは MIT または Apache-2.0。Windows MSVC / Rust 1.100.1 を基準とした。最新の採用候補を調べ、GPUI は 0.3.0 も配布されていたが、確認した API に合わせ 0.2.2 を明示指定した。

| 用途 | 採用版 | 判断 |
|---|---|---|
| [kurbo](https://docs.rs/kurbo/0.13.2/kurbo/) | 0.13.2 | f64、Affine、曲線、近傍と境界、serde。専用の行列ライブラリは保留 |
| [serde](https://serde.rs/) / [serde_json](https://docs.rs/serde_json/) | 1.0.230 / 1.0.157 | derive、共有参照と浮動小数点の往復を有効化 |
| [rstar](https://docs.rs/rstar/) | 0.14.0 | 一括構築と部分更新。Rust 1.90 以上が必要 |
| [roxmltree](https://docs.rs/roxmltree/) / [svgtypes](https://docs.rs/svgtypes/) | 0.21.3 / 0.16.2 | XML の要素・属性検査と色・変換の解析。GPUI 内部の旧版と並存する |
| [tempfile](https://docs.rs/tempfile/) | 3.27.0 | 同じディレクトリで書き込み後に置換する |

フォント、ブーリアン演算、汎用ソルバー、追加の UI キットは未採用。導入時に改めて API・保守状況・ライセンスを検証する。

## レイヤーとツールの更新

[Figma の重なり順](https://help.figma.com/hc/en-us/articles/360039956914-Adjust-alignment-rotation-position-and-dimensions) と [レイヤーの表示切り替え](https://help.figma.com/hc/en-us/articles/360041112614-Toggle-visibility-to-hide-layers)、[tldraw のツール構成](https://tldraw.dev/docs/tools) を参考にした。左の一覧は親ごとに前面順で、選択と表示を別の操作にする。ツールは中央下の共通領域から切り替える。GPUI 純正の uniform_list を使い、見える行に対してだけ行要素を生成する。

## Effects の種類と並び

調査日 2026-12-27。公開マニュアルだけを参照し、コードは取り込んでいない。

- [Cinema 4D の Deformer](https://help.maxon.net/c4d/en-us/Content/html/5460.html) は、順番で結果が変わることと、1つずつ無効にできることを明記している。K-SG の一覧も上から順にかけ、目のアイコンで外せるようにした。
- [Inkscape の Live Path Effects](https://inkscape-manuals.readthedocs.io/en/1.3/live-path-effects.html) は、元のパスを残して複数の変形を重ねる。Perspective / Envelope は4つの角を動かし、2種類の計算を選べる。Corner pin の Perspective と Stretch の参考にした。Bend、Offset、Roughen、Pattern Along Path もある。
- [Cavalry の Behaviours](https://cavalry.studio/docs/nodes/behaviours/) は、2D のベクター図形に Bend、Bevel、Four Point Warp、Lattice、Pinch、Skew、Wave などをかける。[共通の設定](https://cavalry.studio/docs/nodes/behaviours/common-attributes-behaviours/) として、効き具合の Strength と範囲の Falloff を持つ。
- [Maya の Nonlinear deformers](https://help.autodesk.com/cloudhelp/ENU/MayaCRE-CharacterAnimation/files/GUID-8DF6AA06-2848-4CA8-AB57-313057EA14B1.htm) は Bend、Flare、Sine、Squash、Twist、Wave。
