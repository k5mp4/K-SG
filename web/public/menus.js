// 右クリックのメニューと、Tab で開くラジアルメニュー。
// 項目の並び、使える条件、寸法は GPUI 版の crates/k-sg/src/menus.rs に合わせる。
import { t } from "./lang.js";

/** ラジアルメニューの寸法。中心から DEAD までは、どの方向も選ばない。 */
const DEAD = 28,
  IN = 36,
  OUT = 128,
  MID = 84,
  BOX = OUT + 18;
const MARGIN = 10;
/** 開いているサブメニューへ斜めに動かす間に、通り過ぎた行へ切り替えない時間。 */
const LINGER = 110;

// crates/k-sg/src/icons.rs と同じ形。
export const ICONS = {
  tool: "M4 3L20 13L13 14L10 21Z",
  shape: "M12 1L14.4 6.5L20 4L17.5 9.6L23 12L17.5 14.4L20 20L14.4 17.5L12 23L9.6 17.5L4 20L6.5 14.4L1 12L6.5 9.6L4 4L9.6 6.5Z",
  eye: "M2 12Q12 -1 22 12Q12 25 2 12ZM15 12A3 3 0 1 1 9 12A3 3 0 1 1 15 12",
  closed: "M3 8Q12 20 21 8M7 12L4 16M12 14V19M17 12L20 16",
  up: "M5 15L12 8L19 15",
  down: "M5 9L12 16L19 9",
  reset: "M5 4V10H11M5.5 10A8 8 0 1 1 4.5 14",
  effects: "M4 15Q12 4 20 15M4 19Q12 9 20 19M12 3V6",
  "Corner pin": "M6 5L19 3L21 20L3 18ZM4.5 5A1.5 1.5 0 1 0 4.6 5M19.5 3A1.5 1.5 0 1 0 19.6 3",
  Twist: "M12 12C12 8 16 6 19 9C22 12 20 18 15 20C9 22 4 17 4 11C4 6 8 3 13 4",
  Bevel: "M8 3H16L21 8V16L16 21H8L3 16V8Z",
  Bend: "M3 15Q12 5 21 15L19 20Q12 12 5 20Z",
  Wave: "M2 10Q7 4 12 10T22 10M2 16Q7 10 12 16T22 16",
  Bulge: "M5 6Q12 1 19 6Q23 12 19 18Q12 23 5 18Q1 12 5 6Z",
  Offset: "M7 7H17V17H7ZM3 4H21V20H3Z",
  "Pucker / Bloat": "M4 4Q12 11 20 4Q13 12 20 20Q12 13 4 20Q11 12 4 4Z",
  Repeat: "M3 7H9V17H3ZM10 7H15V17H10ZM16 7H21V17H16Z",
  Extrude: "M3 9H15V21H3ZM15 9L21 4V16L15 21M3 9L9 4H21",
  expand: "M4 4H14V14H4ZM10 10H20V20H10ZM14 4L20 10M4 14L10 20",
  mirror: "M12 2V5M12 8V11M12 14V17M12 20V22M9 6L3 12L9 18ZM15 6L21 12L15 18Z",
  point: "M12 12A1.5 1.5 0 1 0 12.1 12M5 9A7 7 0 0 1 17 6M17 3V7H13M19 15A7 7 0 0 1 7 18M7 21V17H11",
  radial: "M12 3V21M4.2 7.5L19.8 16.5M19.8 7.5L4.2 16.5M12 9A3 3 0 1 0 12.1 9",
  release: "M12 3V8M12 16V21M5 7L9 11M9 7L5 11M15 13L19 17M19 13L15 17",
  union: "M3 8H9V3H21V15H15V21H3Z",
  subtract: "M3 9H15V21H3ZM9 9V3H21V15H15",
  intersect: "M9 9H15V15H9ZM3 9H9V3H21V15H15V21H3Z",
  xor: "M3 9H9V15H15V21H3ZM9 3H21V15H15V9H9Z",
  metaball: "M7 4C12 4 11 9 14.5 9C18 9 22 11 22 15.5C22 24 11 23 11 17C11 13 2 15 2 9C2 6 4 4 7 4Z",
  blend: "M5 12A3 3 0 1 0 5.1 12M12 12A3.5 3.5 0 1 0 12.1 12M19 12A3 3 0 1 0 19.1 12",
  mask: "M3 3H16V16H3ZM21 15A6 6 0 1 1 9 15A6 6 0 1 1 21 15",
  remove: "M6 6L18 18M18 6L6 18",
  flipH: "M12 3V21M8 7L3 12L8 17ZM16 7L21 12L16 17Z",
  flipV: "M3 12H21M7 8L12 3L17 8ZM7 16L12 21L17 16Z",
  group: "M3 3H7M17 3H21V7M21 17V21H17M7 21H3V17M3 7V3M7 7H14V14H7ZM11 11H17V17H11Z",
  ungroup: "M4 4H12V12H4ZM12 12H20V20H12ZM16 4L20 8M4 16L8 20",
  raise: "M5 12L12 5L19 12M12 5V21",
  lower: "M5 12L12 19L19 12M12 19V3",
  duplicate: "M8 8H20V20H8ZM4 15H3V3H15V5",
  copy: "M9 9H20V20H9ZM4 15V4H15",
  paste: "M8 4H16V7H8ZM6 6H5V21H19V6H18M9 12H15M9 16H13",
  fit: "M3 8V3H8M16 3H21V8M21 16V21H16M8 21H3V16M9 9H15V15H9Z",
  grid: "M4 4H8V8H4ZM16 4H20V8H16ZM4 16H8V20H4ZM16 16H20V20H16Z",
  snap: "M4 4V13C4 23 20 23 20 13V4H15V13C15 17 9 17 9 13V4ZM4 9H9M15 9H20",
  next: "M9 5L16 12L9 19",
  undo: "M8 5L3 10L8 15M4 10H14C19 10 21 13 21 18",
  redo: "M16 5L21 10L16 15M20 10H10C5 10 3 13 3 18",
  trash: "M4 6H20M9 6V4H15V6M6 6L7 20H17L18 6M10 10V16M14 10V16",
  Corner: "M3 19L12 6L21 19M10 4H14V8H10Z",
  Smooth: "M3 19C3 11 8 8 12 8C16 8 21 11 21 19M5 8H19M10 6H14V10H10Z",
  Symmetric: "M3 19C3 10 8 8 12 8C16 8 21 10 21 19M4 8H20M4 6V10M20 6V10M10 6H14V10H10Z",
  Auto: "M3 18C7 18 8 6 12 6C16 6 17 18 21 18M12 12V16M10 14H14",
  harmonize: "M3 17C5 7 19 7 21 17M6 9H18M6 9A1.5 1.5 0 1 0 6.1 9M18 9A1.5 1.5 0 1 0 18.1 9",
  curve: "M3 18C4 3 20 21 21 6M2 16H5V19H2ZM19 4H22V7H19Z",
  lock: "M7 11V8A5 5 0 0 1 17 8V11M5 11H19V21H5ZM12 15V17",
  mirrorEdits: "M12 3V21M6 12A2.5 2.5 0 1 0 6.1 12M18 12A2.5 2.5 0 1 0 18.1 12",
  join: "M3 17L10 12L3 7M21 17L14 12L21 7M10 10H14V14H10Z",
  open: "M3 12H9M15 12H21M10 7L14 17",
  proportional: "M2 19C7 19 8 6 12 6C16 6 17 19 22 19M12 4A2 2 0 1 0 12.1 4",
  arrange: "M3 4H13V14H3ZM11 10H21V20H11Z",
  combine: "M9 12A5 5 0 1 0 9.1 12M15 12A5 5 0 1 0 15.1 12",
  curvature: "M3 18Q12 8 21 18M7 14L5 9M12 13V4M17 14L19 9M5 9Q12 2 19 9",
  joints: "M3 18L9 10Q15 4 21 14M7 8H11V12H7ZM15 8A2 2 0 1 0 15.1 8",
  inspect: "M10 4A6 6 0 1 0 10.1 4M14.5 14.5L21 21M7 10Q10 6 13 10",
  tips: "M3 17Q12 5 21 17M12 7V13M9 10H15",
  nextMirror: "M12 3V21M7 8L4 12L7 16M16 7A5 5 0 0 1 20 12A5 5 0 0 1 16 17M16 14V17H19",
  relations: "M4 6V18M20 6V18M7 12H17M9 9L6 12L9 15M15 9L18 12L15 15",
  "Equal width": "M3 5H8V19H3ZM16 5H21V19H16ZM10 10H14M10 14H14",
  "Equal spacing": "M4 5V19M12 5V19M20 5V19M6 12H10M14 12H18",
  "Equal length": "M4 17L10 7M14 17L20 7M6 11L9 13M16 11L19 13",
  "Equal radius": "M7 12A4 4 0 1 0 7.1 12M17 12A4 4 0 1 0 17.1 12M7 12H10M17 12H20",
  Horizontal: "M5 12H19M3 10H7V14H3ZM17 10H21V14H17Z",
  Vertical: "M12 5V19M10 3H14V7H10ZM10 17H14V21H10Z",
  Parallel: "M6 19L12 5M12 19L18 5",
  Perpendicular: "M5 19H19M12 19V5M12 14H17V19",
  Tangent: "M3 18H21M12 6A6 6 0 1 0 12.1 6M11 17H13V19H11Z",
  Coincident: "M4 12H9M15 12H20M12 4V9M12 15V20M12 10A2 2 0 1 0 12.1 10",
  Distance: "M4 5V19M20 5V19M6 12H18M9 9L6 12L9 15M15 9L18 12L15 15",
  "Distance ≥": "M4 5V19M20 5V19M8 9L15 12L8 15M8 17H15",
  "Width ≤": "M4 4V20M20 4V20M9 6H15V18H9ZM4 12H8M16 12H20",
  "Width ≥": "M7 6H17V18H7ZM10 12H14M10 9L7 12L10 15M14 9L17 12L14 15",
  Fixed: "M12 3V14M8 7H16M9 14H15L12 21Z",
};
const EFFECTS = {
  "Corner pin": "四隅を動かして遠近・自由変形します (Q)",
  Twist: "中心からねじります",
  Bevel: "角を面取り・丸め・えぐります",
  Bend: "全体を弓なりに曲げます",
  Wave: "波打つように変形します",
  Bulge: "中央を膨らませる、または絞ります",
  Offset: "輪郭を外へ広げる、または縮めます",
  "Pucker / Bloat": "辺を内側へ絞る、または外へ膨らませます",
  Repeat: "円周上や直線状に複製を並べます",
  Extrude: "奥行きのある側面を付けます",
};
/** サブメニューの名前と説明。 */
const TITLES = {
  effects: ["Effects", "非破壊の変形を追加"],
  symmetry: ["Make symmetric", "形を対称にする"],
  relations: ["Relations", "図形や点の関係を保つ"],
  combine: ["Combine", "複数の図形を組み合わせる"],
  arrange: ["Arrange", "反転・グループ・重なり順"],
  anchor: ["Anchor", "点の種類を切り替え"],
  curve: ["Curve", "曲線とパスの調整"],
  direct: ["Direct selection", "表示・連動モード"],
};
const TWO = "2つ以上の図形を選ぶと使えます";
const ANCHORS = "点の種類（Corner / Smooth / Symmetric / Auto）";
const TIES = "図形や点に拘束・関係を付けます";
const COMB = "曲がりの強さを線の長さで示します";
const JOINTS = "接続の滑らかさを色で示します（G0/G1/G2）";
const INSPECT = "交差、急な曲がり、とがりを探します";

/** 1つの項目。run は app.js の action に渡す名前と値、sub はサブメニューの名前。 */
const item = (icon, label, key, hint, run, more) => ({
  icon,
  label,
  key,
  hint,
  run: [].concat(run),
  on: false,
  off: false,
  ...more,
});
const sub = (name, icon, label, hint, more) => item(icon, label, "", hint, [], { sub: name, ...more });
/** ok でなければ、薄く残して理由を出す。 */
const need = (ok, reason) => (ok ? {} : { off: true, hint: reason });

const curvature = (s) => item("curvature", "Curvature", "K", COMB, "comb", { on: s.comb });
const canRelate = (s) =>
  !s.sealed && (s.relations.some((r) => r[2]) || s.selected > 1 || s.anchors > 1);
const canGroup = (s) => s.selected > 1 && !(s.sealed && s.copy);
const canUngroup = (s) => s.group && !s.sealed;
const canCombine = (s) => (!s.sealed && !s.frame && s.selected > 1) || s.metaball || s.blend;

/** 右クリックで開く最初の一覧。null は区切り線。 */
function rootItems(s) {
  if (!s.selected)
    return [
      item("paste", "Paste", "Ctrl+V", "コピーした図形を貼り付けます", "paste"),
      item("fit", "Fit all", "Home", "全体が収まるように表示します", "fit"),
      null,
      item("grid", "Grid", "G", "グリッドの表示を切り替えます", "grid", { on: s.grid }),
      item("snap", "Snap", "X", "グリッドへの吸着を切り替えます", "snap", { on: s.snap }),
      item("next", "Smart guides", "M", "ほかの図形の位置に吸着します", "smart", { on: s.smart }),
      null,
      item("undo", "Undo", "Ctrl+Z", "元に戻します", "undo", need(s.undo, "戻せる操作がありません")),
      item("redo", "Redo", "Ctrl+Y", "やり直します", "redo", need(s.redo, "やり直せる操作がありません")),
    ];
  if (s.tool === "edit")
    return [
      sub("anchor", "Smooth", "Anchor", ANCHORS, need(s.anchors, "アンカーポイントを選択すると使えます")),
      sub("curve", "harmonize", "Curve", "Harmonize / Lock G2 / Inspect / Add tips / Join"),
      sub("direct", "curvature", "Direct selection", "Curvature / Joints / Mirror edits / Proportional"),
      sub(
        "relations",
        "relations",
        "Relations",
        TIES,
        need(canRelate(s), "関係を付けられる図形や点を選ぶと使えます"),
      ),
      null,
      sub(
        "effects",
        "effects",
        "Effects",
        "Bend / Twist / Bevel などの非破壊エフェクト",
        need(!s.sealed && !s.frame, "この選択には Effects をかけられません"),
      ),
      sub(
        "symmetry",
        "mirror",
        "Make symmetric",
        "Mirror / Point / Radial で対称にします",
        need(!s.sealed && s.curve, "単一の図形を選ぶと使えます"),
      ),
      null,
      item(
        "trash",
        "Delete points",
        "Del",
        "選択中の点を削除します",
        "removePoints",
        need(s.anchors, "削除する点を選択してください"),
      ),
    ];
  return [
    sub(
      "effects",
      "effects",
      "Effects",
      "非破壊の変形エフェクトを追加・確定",
      need(!s.sealed && !s.frame, "フレームには Effects をかけられません"),
    ),
    sub(
      "symmetry",
      "mirror",
      "Make symmetric",
      "線対称・点対称・放射対称にする",
      need(!s.sealed && s.curve, "1つの図形を選ぶと使えます"),
    ),
    sub(
      "relations",
      "relations",
      "Relations",
      "幅・間隔・平行・固定などの関係を付けます",
      need(canRelate(s), "関係を付けられる図形を選ぶと使えます"),
    ),
    sub(
      "combine",
      "combine",
      "Combine",
      "Union / Subtract / Metaball / Blend / Mask",
      need(canCombine(s), TWO),
    ),
    sub("arrange", "arrange", "Arrange", "反転・グループ化・重なり順"),
    curvature(s),
    null,
    item("duplicate", "Duplicate", "Ctrl+D", "選択中の図形を複製します", "duplicate"),
    item("copy", "Copy", "Ctrl+C", "選択中の図形をコピーします", "copy"),
    item("trash", "Delete", "Del", "選択中の図形を削除します", "remove"),
  ];
}

const submenus = {
  effects: (s) => [
    ...s.effects.map((name, k) =>
      item(name, name, name === "Corner pin" ? "Q" : "", EFFECTS[name], ["effect", k]),
    ),
    item(
      "expand",
      "Expand",
      "",
      "エフェクトを確定してパスに変換します",
      "expand",
      need(s.expandable, "確定できるエフェクトがありません"),
    ),
  ],
  symmetry: (s) => [
    item("mirror", "Mirror", "", "軸の片側をもう片側へ反転して対称にします", ["symmetry", 0]),
    item("point", "Point", "", "中心に対して180°回転対称にします", ["symmetry", 1]),
    item("radial", "Radial", "", "中心の周りに放射対称で並べます", ["symmetry", 2]),
    item(
      "release",
      "Release",
      "",
      "対称の連動を解除します（形はそのまま）",
      "releaseSymmetry",
      need(s.symmetric, "保存された対称がありません"),
    ),
    ...(s.tool === "edit"
      ? [item("mirrorEdits", "Mirror edits", "B", "対称な点を連動して動かします", "mirror", { on: s.mirror })]
      : []),
  ],
  relations: (s) =>
    s.relations
      // 図形や点が1つだけのときは、付けられるものだけを見せる。
      .filter(([, , fits]) => fits || s.selected > 1 || s.anchors > 1)
      .map(([name, about, fits, on]) =>
        item(name, name, "", about, ["relate", name], { on, ...need(fits, "この選択には付けられません") }),
      ),
  combine(s) {
    const several = need(s.selected > 1 && !s.sealed, TWO);
    const fill = (icon, label, hint, name = label) =>
      item(icon, label, "", hint, ["pathFill", name], { on: s.combined === name, ...several });
    return [
      fill("union", "Union", "重なる図形を合体します"),
      fill("subtract", "Subtract", "手前の図形で奥を切り抜きます"),
      fill("intersect", "Intersect", "重なっている部分だけを残します"),
      fill("xor", "XOR", "重なりを除いた部分を残します", "Exclude"),
      s.metaball
        ? item("metaball", "Release blob", "Ctrl+Shift+B", "メタボールを解除します", "releaseBall", { on: true })
        : item("metaball", "Metaball", "Ctrl+B", "離れた図形を滑らかにつなぎます", "metaball", several),
      s.blend
        ? item("blend", "Release blend", "", "Blend を解除します", "releaseBlend", { on: true })
        : item(
            "blend",
            "Blend",
            "Ctrl+Alt+B",
            "2つの図形の中間の形を作ります",
            "blend",
            need(s.selected === 2 && !s.sealed, "2つの図形を選ぶと使えます"),
          ),
      s.masked
        ? item("mask", "Release mask", "Ctrl+Shift+M", "マスクを解除します", "unmask", { on: true })
        : item("mask", "Mask", "Ctrl+M", "一番手前の図形で切り抜きます", "mask", several),
      ...(s.combined
        ? [item("remove", "Release", "", "Pathfinder の合成を解除します", ["pathFill", "Release"])]
        : []),
    ];
  },
  arrange: (s) => [
    item("flipH", "Flip H", "O", "左右に反転します", "flipH"),
    item("flipV", "Flip V", "Shift+O", "上下に反転します", "flipV"),
    item("group", "Group", "Ctrl+G", "選択中の図形をグループにします", "group", need(canGroup(s), TWO)),
    item(
      "ungroup",
      "Ungroup",
      "Ctrl+Shift+G",
      "グループを解除します",
      "ungroup",
      need(canUngroup(s), "グループを選ぶと使えます"),
    ),
    item("raise", "Raise", "Ctrl+]", "1つ手前へ移動します", "raise"),
    item("lower", "Lower", "Ctrl+[", "1つ奥へ移動します", "lower"),
  ],
  anchor: (s) =>
    [
      ["Corner", "左右のハンドルが別々に動きます"],
      ["Smooth", "左右のハンドルが一直線を保ちます"],
      ["Symmetric", "左右のハンドルが同じ長さで一直線を保ちます"],
      ["Auto", "隣の点に合わせてハンドルを自動で決めます"],
    ].map(([name, hint]) => item(name, name, "", hint, ["anchor", name], { on: s.kind === name })),
  curve: (s) => [
    item("harmonize", "Harmonize", "Y", "接続点を少し動かして G2 にします", "harmonize"),
    item("curve", "Balance", "", "左右のハンドルの張りをそろえます", "balance"),
    item("lock", "Lock G2", "L", "曲率の連続性 (G2) を固定します", "g2", {
      on: s.locked,
      ...need(s.lockable, "滑らかな接続点を選ぶと使えます"),
    }),
    item("tips", "Add tips", "E", "カーブの先端に点を追加します", "tips"),
    item("inspect", "Inspect", "N", INSPECT, "inspect"),
    item("join", "Join", "Ctrl+J", "端をつなぐか、パスを閉じます", "joinPaths"),
    item(
      "open",
      "Open path",
      "C",
      "選択した点でパスを切り開きます",
      "open",
      need(s.anchors, "アンカーポイントを選ぶと使えます"),
    ),
  ],
  direct: (s) => [
    curvature(s),
    item("joints", "Joints", "J", JOINTS, "joints", { on: s.joints }),
    item("mirrorEdits", "Mirror edits", "B", "対称な相手や反対側を連動させます", "mirror", { on: s.mirror }),
    item(
      "nextMirror",
      "Next symmetry",
      "Shift+B",
      "別の対称軸や相手に切り替えます",
      "nextMirror",
      need(s.nextMirror, "切り替えられる対称候補がありません"),
    ),
    item("proportional", "Proportional", "D", "近くの点も一緒に動かします", "proportional", {
      on: s.proportional,
    }),
    item(
      "curve",
      s.connected ? "Connected" : "Distance",
      "Shift+D",
      s.connected ? "輪郭沿いの距離（クリックで直線距離に切替）" : "直線距離（クリックで輪郭沿いに切替）",
      "connected",
      {
        on: s.proportional && s.connected,
        ...need(s.proportional, "Proportional を有効にすると切り替えられます"),
      },
    ),
  ],
};

/** 上から時計回りの8方向。使えない項目も場所を変えない。 */
function radialItems(s) {
  if (s.tool === "edit")
    return [
      sub("anchor", "Smooth", "Anchor", ANCHORS, need(s.anchors, "点を選択すると使えます")),
      sub(
        "curve",
        "harmonize",
        "Curve",
        "Harmonize / Lock G2 / Add tips / Join / Open",
        need(s.curve, "パスを選択すると使えます"),
      ),
      curvature(s),
      item("joints", "Joints", "J", JOINTS, "joints", { on: s.joints }),
      item("inspect", "Inspect", "N", INSPECT, "inspect", {
        on: s.inspecting,
        ...need(s.curve, "パスを選択すると使えます"),
      }),
      sub(
        "relations",
        "relations",
        "Relations",
        TIES,
        need(canRelate(s), "関係を付けられる図形や点を選ぶと使えます"),
      ),
      item("mirrorEdits", "Mirror edits", "B", "対称な点を連動して動かします", "mirror", { on: s.mirror }),
      item("proportional", "Proportional", "D", "周囲の点もなだらかに連動させます", "proportional", {
        on: s.proportional,
      }),
    ];
  const some = need(s.selected, "図形を選択すると使えます");
  return [
    sub(
      "effects",
      "effects",
      "Effects",
      "エフェクト一覧をアイコンから選びます",
      need(s.selected && !s.sealed && !s.frame, "図形を選択すると使えます"),
    ),
    sub(
      "symmetry",
      "mirror",
      "Symmetric",
      "対称の種類をアイコンから選びます",
      need(!s.sealed && s.curve, "1つの図形を選ぶと使えます"),
    ),
    item("flipH", "Flip H", "O", "左右に反転します", "flipH", some),
    item("duplicate", "Duplicate", "Ctrl+D", "選択中の図形を複製します", "duplicate", some),
    canUngroup(s) && !canGroup(s)
      ? item("ungroup", "Ungroup", "Ctrl+Shift+G", "グループを解除します", "ungroup")
      : item("group", "Group", "Ctrl+G", "選択中の図形をグループにします", "group", need(canGroup(s), TWO)),
    sub(
      "combine",
      "combine",
      "Combine",
      "合体・くり抜き・Metaball・Blend・Mask",
      need(canCombine(s), TWO),
    ),
    sub(
      "relations",
      "relations",
      "Relations",
      "幅・間隔・平行・固定などの関係を付けます",
      need(canRelate(s), "関係を付けられる図形を選ぶと使えます"),
    ),
    curvature(s),
  ];
}

/** 中心からのずれを、上から時計回りの方向 0〜7 にする。中心の近くは null。 */
export function sector(dx, dy) {
  if (Math.hypot(dx, dy) < DEAD) return null;
  const turn = Math.atan2(dy, dx) / (Math.PI / 4) + 2.5;
  return Math.floor(turn + 8) % 8;
}

const svg = (name) => `<svg viewBox="0 0 24 24"><path d="${ICONS[name]}"/></svg>`;
const escape = (s) => s.replaceAll("&", "&amp;").replaceAll('"', "&quot;").replaceAll("<", "&lt;");
const state = (m) => `role="menuitem" class="${m.on ? "on" : ""}" aria-disabled="${m.off}"`;
const row = (m, k) =>
  m
    ? `<button ${state(m)} data-k="${k}" title="${escape(t(m.hint))}"${m.sub ? ` data-sub="${m.sub}" aria-haspopup="menu"` : ""}>` +
      `<span class="icon">${svg(m.icon)}</span><span class="name">${m.label}</span><kbd>${m.key}</kbd>${m.sub ? svg("next") : ""}</button>`
    : "<hr>";
const tile = (m, k) =>
  `<button ${state(m)} data-k="${k}" title="${escape(t(m.hint))}">${svg(m.icon)}<span class="name">${escape(m.label)}</span><kbd>${m.key}</kbd></button>`;

function wedge(k) {
  const at = (r, a) => `${(r * Math.cos(a)).toFixed(2)} ${(r * Math.sin(a)).toFixed(2)}`;
  const mid = (k * Math.PI) / 4 - Math.PI / 2;
  const [a, b] = [mid - Math.PI / 8 + 0.032, mid + Math.PI / 8 - 0.032];
  return `M${at(OUT, a)}A${OUT} ${OUT} 0 0 1 ${at(OUT, b)}L${at(IN, b)}A${IN} ${IN} 0 0 0 ${at(IN, a)}Z`;
}

/**
 * host.info はメニューを開くときの状態、host.run は選んだ操作の実行、
 * host.closed は閉じた後の処理を受け持つ。座標はすべて画面のピクセル。
 */
export function createMenus(host) {
  const root = document.createElement("div");
  root.id = "menus";
  root.hidden = true;
  document.body.append(root);
  let info, // 開いたときの状態
    radial = null, // { center, from, at, sticky, moved, items }
    list = null, // 右クリックの一覧
    card = null, // サブメニュー { name, items }
    over = null, // 重なっている項目
    timer;

  const isOpen = () => !root.hidden;
  function close() {
    if (!isOpen()) return false;
    clearTimeout(timer);
    root.hidden = true;
    root.replaceChildren();
    radial = list = card = over = null;
    host.closed();
    return true;
  }
  function begin() {
    close();
    info = host.info();
    root.hidden = false;
  }
  function panel(name, html) {
    const el = document.createElement("div");
    el.className = name;
    el.setAttribute("role", "menu");
    el.innerHTML = html;
    root.append(el);
    return el;
  }
  const clamp = (v, size, all) => Math.max(MARGIN, Math.min(v, all - size - MARGIN));
  function put(el, x, y) {
    el.style.left = clamp(x, el.offsetWidth, innerWidth) + "px";
    el.style.top = clamp(y, el.offsetHeight, innerHeight) + "px";
  }
  function openContext(x, y) {
    begin();
    const items = rootItems(info);
    list = { items, el: panel("list", items.map(row).join("")) };
    put(list.el, x, y);
    host.draw();
  }
  /** サブメニューを開く。at があれば、一覧の行ではなくその場所に出す。 */
  function openCard(name, at) {
    clearTimeout(timer);
    if (card?.name === name) return;
    card?.el.remove();
    card = null;
    const [title, about] = TITLES[name] ?? [];
    list?.el.querySelectorAll("[data-sub]").forEach((b) => {
      b.classList.toggle("open", b.dataset.sub === name);
      b.setAttribute("aria-expanded", b.dataset.sub === name);
    });
    if (!name) return;
    const items = submenus[name](info);
    const el = panel("card", `<h4>${title}<small>${t(about)}</small></h4><div>${items.map(tile).join("")}</div>`);
    card = { name, items, el };
    if (at) return put(el, ...at);
    const side = list.el.getBoundingClientRect();
    const line = list.el.querySelector(`[data-sub="${name}"]`)?.getBoundingClientRect() ?? side;
    const right = side.right + 6;
    const fits = right + el.offsetWidth + MARGIN <= innerWidth;
    put(el, fits ? right : side.left - 6 - el.offsetWidth, line.top - 9);
  }
  function openRadial(x, y) {
    begin();
    const view = host.view();
    const margin = OUT + 14;
    const keep = (v, a, b) => (b - a > margin * 2 ? Math.max(a + margin, Math.min(v, b - margin)) : v);
    const center = [keep(x, view.left, view.right), keep(y, view.top, view.bottom)];
    const items = radialItems(info);
    radial = { center, from: [x, y], at: center, sticky: false, moved: false, items };
    const labels = items.map((m, k) => {
      const a = (k * Math.PI) / 4 - Math.PI / 2;
      return (
        `<g ${state(m)} data-k="${k}"><title>${escape(t(m.hint))}</title><path class="wedge" d="${wedge(k)}"/>` +
        `<g transform="translate(${MID * Math.cos(a)} ${MID * Math.sin(a)})">` +
        `<path class="icon" transform="translate(-11.5 -22) scale(.96)" d="${ICONS[m.icon]}"/><text y="14">${m.label}</text></g></g>`
      );
    });
    radial.el = panel(
      "radial",
      `<svg viewBox="${-BOX} ${-BOX} ${2 * BOX} ${2 * BOX}"><circle class="back" r="${OUT + 6}"/>${labels.join("")}` +
        `<circle class="hub" r="${IN - 5}"/><g class="needle"><path d="M${IN - 5} 0H${IN + 10}"/><circle cx="${IN + 10}" r="3.5"/></g>` +
        `<text class="key" y="3.5">Tab</text></svg>`,
    );
    radial.el.style.left = center[0] - BOX + "px";
    radial.el.style.top = center[1] - BOX + "px";
    aim(center);
    host.draw();
  }
  /** ポインターのある方向を目立たせる。 */
  function aim(at) {
    radial.at = at;
    const [dx, dy] = at.map((v, k) => v - radial.center[k]);
    const k = sector(dx, dy);
    over = k === null ? null : radial.items[k];
    radial.el.querySelectorAll("[data-k]").forEach((g, i) => g.classList.toggle("aimed", i === k));
    const needle = radial.el.querySelector(".needle");
    needle.style.display = k === null ? "none" : "";
    needle.style.transform = `rotate(${Math.atan2(dy, dx)}rad)`;
    radial.el.querySelector(".key").textContent = radial.sticky ? "Esc" : "Tab";
  }
  /** 選んだ項目を実行する。使えない項目なら理由を伝える。 */
  function pick(m, at) {
    if (m.off) return false;
    if (m.sub) {
      if (!at) return openCard(m.sub);
      begin();
      openCard(m.sub, at);
      return host.draw();
    }
    close();
    host.run(...m.run);
  }
  /** Tab を離した。動かしていなければ、開いたままにしてクリックを待つ。 */
  function release() {
    if (!radial || radial.sticky) return;
    if (over && radial.moved) {
      const m = over;
      if (m.off) {
        close();
        return host.tell(m.hint);
      }
      return pick(m, radial.center);
    }
    radial.sticky = true;
    aim(radial.at);
    host.draw();
  }

  const found = (e) => {
    const b = e.target.closest?.("[data-k]");
    return b && [b, (b.closest(".card") ? card : (list ?? radial))?.items[+b.dataset.k]];
  };
  root.onpointerover = (e) => {
    if (host.blocks(e) || radial) return;
    const [b, m] = found(e) ?? [];
    if (over !== (m ?? null)) {
      over = m ?? null;
      host.draw();
    }
    clearTimeout(timer);
    if (!m || m.off || b.closest(".card")) return;
    // 別のサブメニューが開いているときは、そこへ動かす途中かもしれないので少し待つ。
    if (!card) openCard(m.sub);
    else if (m.sub !== card.name) timer = setTimeout(() => openCard(m.sub), LINGER);
  };
  root.onclick = (e) => {
    e.stopPropagation();
    if (host.blocks(e)) return;
    if (radial) {
      const k = sector(e.clientX - radial.center[0], e.clientY - radial.center[1]);
      return k === null ? close() : pick(radial.items[k], radial.center);
    }
    const [, m] = found(e) ?? [];
    if (m) pick(m);
  };
  root.onpointerdown = (e) => {
    e.preventDefault();
    if (radial && e.button === 2 && !host.blocks(e)) close();
  };
  // 押してもフォーカスを移さない。閉じた後のキーを、そのままキャンバスで受け取る。
  root.onmousedown = (e) => e.preventDefault();
  root.oncontextmenu = (e) => e.preventDefault();
  window.addEventListener(
    "pointermove",
    (e) => {
      if (!radial || host.blocks(e)) return;
      const at = [e.clientX, e.clientY];
      // 端では中心がポインターからずれるので、実際に動かしたかどうかも見る。
      radial.moved ||= Math.hypot(at[0] - radial.from[0], at[1] - radial.from[1]) > 6;
      const before = over;
      aim(at);
      if (over !== before) host.draw();
    },
    true,
  );
  // 外側を押したら閉じる。押した操作はそのまま続く。
  window.addEventListener(
    "pointerdown",
    (e) => {
      if (isOpen() && !host.blocks(e) && !root.contains(e.target)) close();
    },
    true,
  );

  return {
    get open() {
      return isOpen();
    },
    openContext,
    openRadial,
    release,
    close,
    /** 台本から、サブメニューを開く、方向を選ぶ。 */
    sub(name) {
      if (!list || !TITLES[name]) return false;
      openCard(name);
      return true;
    },
    flick(dx, dy) {
      if (!radial) return false;
      aim([radial.center[0] + dx, radial.center[1] + dy]);
      host.draw();
      return true;
    },
    /** 画面下に出す案内。 */
    hint() {
      if (!isOpen()) return "";
      if (over)
        return `${over.label}${over.key && ` (${over.key})`}　·　${t(over.hint)}`;
      if (radial)
        return radial.sticky
          ? "アイコンをクリックして実行　·　Esc または Tab で閉じる"
          : "方向へ動かして Tab を離すと実行　·　動かさず離すとクリック選択";
      return "操作を選んでクリック　·　Esc で閉じる";
    },
  };
}
