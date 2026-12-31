// 英語の表示。キーは画面、台本、編集エンジンにある日本語そのもの。{} には同じ順で値が入る。
// 日本語を変えたら、ここも同じ文に直す。漏れと使われていない訳は web/lang.test.mjs で見つかる。
export default {
  "1 で頂点　·　2 で辺　·　3 で面　·　A で自動判別": "1 Vertex · 2 Edge · 3 Face · A Auto",
  "同じ図形で`1`を押して頂点を、`2`を押して辺を、`3`を押して面をクリックします。`Shift`＋クリックで選択を追加・解除できます。`A`で自動判別に戻ります。": "On the same shape, press `1` and click a vertex, `2` and click an edge, then `3` and click the face. `Shift`-click adds or removes from the selection. Press `A` for automatic selection.",
  // ---- 画面 ----
  "サンプルを切り替える": "Switch samples",
  "空のキャンバスで始める": "Start with an empty canvas",
  "選んだサンプルを初期状態に戻す": "Restore the chosen sample",
  "テーマを切り替える": "Switch between light and dark",
  "全体表示 (Home)": "Show everything (Home)",
  "感想を画面の画像と一緒に送る": "Send feedback with a picture of the screen",
  "フレームを SVG で書き出す (Ctrl+E)": "Export the frame as SVG (Ctrl+E)",
  "前面へ": "Bring forward",
  "背面へ": "Send backward",
  "複製 (Ctrl+D)": "Duplicate (Ctrl+D)",
  "図形とベジェ曲線の編集": "Edit shapes and Bézier curves",
  "操作すると止まります": "Click or press a key to take over",
  "開いた線を確定 (Enter)": "Finish the open line (Enter)",
  "始点とつなぐ": "Connect to the first point",
  "下書きを破棄 (Escape)": "Discard the draft (Escape)",
  "図形ツールの表示を切り替える": "Show or hide the shape tools",
  "読み込み中…": "Loading…",
  "変更を破棄しますか？": "Discard your changes?",
  "切り替えると、現在の編集と履歴が消えます。": "Switching clears your current edits and history.",

  // 起動時の案内
  "K-SG へようこそ": "Welcome to K-SG",
  "ブラウザで試せるベクターエディタです。Tutorial を開くと、操作の手本（Demo）が自動で流れます。":
    "K-SG is a vector editor you can try in your browser. Open the Tutorial and a demo plays by itself to show you how each tool works.",
  "クリックやキー操作で Demo が止まり、続きからそのまま自分で試せます。":
    "Click or press a key at any time to stop the demo and carry on yourself.",
  "赤い枠の中で、ポインターが曲線の点を動かす Demo の見本":
    "A sample demo: inside a red frame, a pointer moves a point on a curve",
  "Tutorial のカードから、操作の手本をいつでも見られます。":
    "You can watch the demos at any time from the Tutorial card.",

  // 感想の送信
  "手書きで印を付ける": "Draw freehand",
  "ドラッグした範囲を円で囲む": "Drag to circle an area",
  "ドラッグを終えた位置を指す矢印": "Drag to the spot the arrow should point at",
  "印の変更を1つ戻す (Ctrl+Z)": "Undo the last mark (Ctrl+Z)",
  "印をすべて消す": "Remove every mark",
  "送信する画面の画像。ドラッグで印を付けられます":
    "The picture of the screen that will be sent. Drag to mark it",
  "拡大した画像を動かす (Space＋ドラッグ)": "Move the enlarged picture (Space+drag)",
  "縮小 (-)": "Zoom out (-)",
  "全体を表示 (0)": "Show the whole picture (0)",
  "拡大 (+)": "Zoom in (+)",
  "画像をドラッグすると、気になる場所に印を付けられます。ホイールか2本の指で拡大でき、拡大中は Hand で動かせます。":
    "Drag on the picture to mark the spot you mean. Scroll or pinch to zoom in, then use Hand to move around.",
  "感想": "Your feedback",
  "気づいたことや、迷ったところを書いてください。":
    "Tell us what you noticed, or where you got stuck.",
  "感想と画像のほかに、場面とツールの名前、画面の大きさ、ブラウザの種類を送ります。画像を送りたくないときは Screenshot を外してください。":
    "Along with your feedback and the picture, we send the names of the scene and tool, your screen size, and your browser type. Untick Screenshot to leave out the picture.",
  "K-SG の改善にだけ使い、1年後に自動で削除します。名前や連絡先などの個人情報は書かないでください。":
    "We use it only to improve K-SG and delete it automatically after one year. Please leave out names, contact details, and other personal information.",
  "送信しました。ありがとうございます。": "Sent. Thank you!",
  "受付番号": "Reference number",
  "番号はこの画面にしか出ません。1年を待たずに削除したいときは、この番号を":
    "This number is shown only here. To have your feedback deleted sooner, use",
  "に書いてください。誰でも読める場所なので、感想の内容や個人情報は書かないでください。":
    "to post this number. Anyone can read Issues, so please do not include your feedback or personal information there.",
  "画像にできませんでした": "The picture could not be made.",
  "送信しています…": "Sending…",
  "続けて送れる回数を超えました。1分ほど待ってから Send を押してください。":
    "You have sent several in a row. Wait about a minute, then press Send.",
  "画像が大きすぎます。Screenshot を外して Send を押してください。":
    "The picture is too large. Untick Screenshot, then press Send.",
  "保存できる件数の上限に達したため、今は感想を受け取れません。":
    "Our storage is full, so we cannot accept feedback right now.",
  "送信できませんでした。入力した内容は残っています。もう一度 Send を押してください。":
    "It could not be sent. Your text is still here. Please press Send again.",
  "フィードバックを送信しました。ありがとうございます。": "Feedback sent. Thank you!",

  // 下の案内と通知
  "編集エンジンを読み込めませんでした。ビルドと配信先を確認してください。":
    "The editing engine could not be loaded. Check the build and the server.",
  "チュートリアルを読み込めませんでした。ビルドと配信先を確認してください。":
    "The tutorials could not be loaded. Check the build and the server.",
  "金色の点をドラッグして変形　·　数値はダブルクリックで入力　·　右クリックか Tab でメニュー":
    "Drag a gold point to reshape　·　Double-click a number to type　·　Right-click or Tab for menus",
  "余白からドラッグで点を囲む　·　Shift で追加　·　Alt で片側を編集":
    "Drag from empty space to select points　·　Shift adds　·　Alt edits one side",
  "クリックで角、ドラッグで曲線　·　Enter で確定　·　始点で閉じる":
    "Click for a corner, drag for a curve　·　Enter finishes　·　Click the first point to close",
  "輪の付いた点を中心に、図形をドラッグして回転　·　点をクリックして中心を変更":
    "Drag a shape to turn it around the ringed point　·　Click a point to change the center",
  "領域をドラッグして結合　·　Alt で削除　·　Enter ですべて分割":
    "Drag across areas to join them　·　Alt erases　·　Enter splits everything",
  "閉じた図形を横切るようにドラッグして幅を調整する範囲を選びます。":
    "Drag across a closed shape to choose the part whose width you want to adjust.",
  "辺をクリックして先端を作成　·　ハンドルをドラッグして調整　·　T で辺を傾斜":
    "Click an edge to add an ending　·　Drag the handles to adjust　·　T slants the edge",
  "ドラッグで表示を移動　·　ホイールで拡大縮小": "Drag to move the view　·　Scroll to zoom",
  "残す側をクリックして確定　·　Escape で取り消す": "Click the side to keep　·　Escape cancels",
  "ポインターを動かして調整　·　Enter で確定　·　Escape で取り消す":
    "Move the pointer to adjust　·　Enter confirms　·　Escape cancels",
  "放して確定　·　Escape で取り消す": "Release to confirm　·　Escape cancels",
  "余白からドラッグで範囲選択　·　Shift で追加": "Drag from empty space to select　·　Shift adds",
  "ドラッグで作成　·　Shift で縦横同寸　·　Alt で中心から描画":
    "Drag to draw　·　Shift keeps width and height equal　·　Alt draws from the center",
  "残っている問題はありません。": "There are no problems left.",
  "閉じるには曲線か3点以上が必要です。": "To close it you need a curve or at least three points.",
  "異なる位置に2点以上置いてください。": "Place at least two points in different positions.",
  "SVG をコピーしました。": "SVG copied.",
  "SVG をコピーできませんでした。ブラウザの権限を確認してください。":
    "The SVG could not be copied. Check your browser's permissions.",
  "数値を入力してください。": "Enter a number.",
  "平行": "Parallel",

  // 右パネルの左に出るパネル
  "使用中のツールの設定": "Settings of the current tool",
  "角や頂点の数、文字など、この図形だけの数値": "Numbers only this shape has, such as corners, points or text",
  "エフェクトの追加と調整": "Add and adjust effects",
  "重なった図形の合体や切り抜き": "Combine or cut overlapping shapes",
  "図形どうしでそろえる位置や大きさ": "Positions and sizes that shapes share",
  "図形を対称に保つ軸": "The axis that keeps a shape symmetrical",
  "このツールに設定はありません": "This tool has no settings",
  "Part の中に入ると使えます": "Enter the part to use this",
  "この図形だけの数値はありません": "This shape has no numbers of its own",
  "フレームには使えません": "Not available for frames",
  "図形を2つ以上選択すると使えます": "Select two or more shapes to use this",
  "図形を1つだけ選択すると使えます": "Select a single shape to use this",
  "Select と Direct selection で使えます": "Available with Select and Direct selection",
  "この選択で使える項目はありません。": "Nothing here applies to this selection.",
  "図形ごとに Effects が違うため、一覧は出せません。": "The shapes have different effects, so there is no list.",
  "図形を2つ以上選択すると、そろえた位置や大きさを保てます。": "Select two or more shapes to keep their positions or sizes matched.",
  "重なった図形か、自己交差した図形を選択してください。": "Select overlapping shapes, or one that crosses itself.",
  "ほかのコピー {}個も変わります": "Other copies that change too: {}",
  "開く": "Unfold",
  "たたむ": "Fold",
  "閉じる": "Close",
  "ダブルクリックでたたむ": "Double-click to fold",
  "ドラッグで、左右の列や好きな位置に移動": "Drag to a column on either side, or anywhere",
  "右の Panels で開き直せます": "Open it again under Panels on the right",
  "パネルを最初の位置に戻します": "Put all panels back in their first place",
  "離すと、ここに列を作ってドッキング　·　Esc で取り消し": "Release to dock it in a column here　·　Esc to cancel",
  "離すと、線の位置にドッキング　·　Esc で取り消し": "Release to dock it at the line　·　Esc to cancel",
  "離すと、ここに浮かべます　·　左右の端かパネルの上でドッキング　·　Esc で取り消し":
    "Release to let it float here　·　Dock it at either side or on a panel　·　Esc to cancel",
  "パネルの配置を変えられませんでした": "The layout of the panels could not be changed",
  "パネルの表示とドッキング": "Showing and docking panels",
  "星をクリックで選びます。右パネルは名前、位置、色などの基本項目だけになり、星だけの数値はその左の Shape パネルに出ます。":
    "Click the star to select it. The right panel keeps to the basics, such as name, position and colors. The numbers of the star are in the Shape panel beside it.",
  "右パネルの Panels で Effects を押し、Twist を選びます。かけた効果は Effects パネルに並び、Angle を左右にドラッグして調整できます。":
    "Press Effects under Panels on the right and choose Twist. Applied effects are listed in the Effects panel, where you can drag Angle sideways to adjust them.",
  "Effects パネルの名前の部分を、キャンバスの左端までドラッグして離します。青い帯が、ドッキングする場所です。`Esc`で元の場所に戻ります。":
    "Drag the Effects panel by its name to the left edge of the canvas and release. The blue band shows where it docks. `Esc` puts it back.",
  "今度はキャンバスの中ほどで離して、パネルを浮かせます。Shape パネルの上に重ねると、青い線の位置に積み重なります。":
    "Now release it in the middle of the canvas to let it float. Over the Shape panel, it stacks at the blue line.",
  "パネルの名前をダブルクリックしてたたみます。右端の × で閉じ、右パネルの Panels から開き直します。Panels の右上の矢印で、すべて最初の位置に戻ります。":
    "Double-click the name of a panel to fold it. Close it with ×, and open it again under Panels on the right. The arrow at the top right of Panels puts everything back.",
  "星を選ぶと、星だけの数値が Shape パネルに出ます": "Select the star to see its numbers in the Shape panel",
  "Effects から効果を選びます": "Choose an effect from Effects",
  "パネルの名前をドラッグして、左端へ運びます": "Drag the panel by its name to the left edge",
  "中ほどで離すと、パネルが浮きます": "Release it in the middle and the panel floats",
  "たたむ、閉じる、最初の位置に戻す": "Fold, close, and put everything back",
  // 左右のパネル
  "表示を切り替える": "Show or hide",
  "横ドラッグで調整、ダブルクリックで入力": "Drag sideways to adjust, double-click to type",
  "問題は見つかりませんでした。": "No problems found.",
  "接している図形を2つ選択してください。": "Select two shapes that touch.",
  "クリックで、つながる図形を選択": "Click to select the connected shapes",
  "Shift＋クリックで図形を選び足すと、Add selected で加えられます": "Shift+click more shapes, then Add selected puts them in",
  "選択中の {}つを、この関係に加えます": "Put the selection into this relation ({})",
  "選択中の {}つを、この関係から外します": "Take the selection out of this relation ({})",
  "この選択では、関係の図形を増減できません": "This selection cannot join or leave the relation",
  // 左パネルの行のドラッグ
  "もうこの関係に入っています": "It already belongs to this relation",
  "フレームと Part のコピーは関係に入れられません": "Frames and copies of a part cannot join a relation",
  "この関係でつなげる図形は2つまでです": "This relation connects two shapes at most",
  "1つの関係でつなげる図形は64個までです": "One relation connects 64 shapes at most",
  "この図形には合わない関係です": "This relation does not fit this shape",
  "外すと成り立たなくなります。関係ごとなくすには Remove を押してください": "The relation cannot do without it. Press Remove to end the whole relation",
  "移動先がもうありません": "That place no longer exists",
  "グループを自分の中へは移せません": "A group cannot go into itself",
  "フレームは、ほかのフレームやグループの中へ移せません": "Frames cannot go into other frames or groups",
  "Part のコピーには出し入れできません。先に Detach を押してください": "Shapes cannot enter or leave a copy of a part. Press Detach first",
  "Blend の図形は出し入れできません。先に Release を押してください": "Shapes cannot enter or leave a blend. Press Release first",
  "Pathfinder でまとめた図形は、一緒に選んで移してください": "Select all shapes of the Pathfinder result and move them together",
  "離すとここへ移動　·　左右に動かすとグループの中と外を切り替え　·　Esc で取り消し": "Release to move it here　·　Move sideways to go into or out of a group　·　Esc to cancel",
  "Layers で順序を変更　·　Relations に重ねて関係に加える　·　Esc で取り消し": "Drop in Layers to reorder　·　Drop on Relations to join　·　Esc to cancel",
  "Layers の中で離すと順序を変更　·　Esc で取り消し": "Drop in Layers to reorder　·　Esc to cancel",
  "{} に加えました": "Added to {}",
  "{} を {} から外しました": "Took {} out of {}",
  "離すと {} に加える　·　Esc で取り消し": "Release to add it to {}　·　Esc to cancel",
  "離すと {} から外す　·　Esc で取り消し": "Release to take it out of {}　·　Esc to cancel",
  "Layers の行をここへドラッグすると加わります": "Drag a row of Layers here to add it",
  "線を回しても等間隔の向きを保つ": "Keep a row straight while a line turns",
  "青い四角を下の線の下へ動かします。円、2本の線、青い四角を`Shift`＋クリックで選び、Equal spacingを押します。": "Move the blue square below the lower line. Select the circle, both lines, and the blue square with `Shift` + click, and press Equal spacing.",
  "上の線を選び、`A`を2回押してから`R`で回します。間隔は上下の向きのまま変わりません。": "Select the upper line, press `A` twice, and turn it with `R`. The gaps stay upright and keep their size.",
  "右のEqual spacingのSpacingを変えると、すべての間隔がまとめて変わります。": "Change Spacing of Equal spacing on the right to change all gaps at once.",
  "この関係から外します": "Take it out of this relation",
  "左のLayersで星の行を下へドラッグし、カードの行の下で放します。ほかの行が場所を空け、キャンバスでは星がカードの後ろに回ります。": "In Layers on the left, drag the row of the star down and release it below the card. The other rows make room, and the star goes behind the card on the canvas.",
  "太陽の行をグループの行のすぐ下までドラッグして放すと、グループに入ります。出すときはグループの外へドラッグします。`Ctrl+Z`で戻します。": "Drag the row of the sun to just below the row of the group to put it in. Drag it outside of the group to take it out. Press `Ctrl+Z` to go back.",
  "左のRelationsには、関係ごとにつながる図形が並びます。Layersの紫の四角の行をEqual widthへドラッグすると加わり、Relationsの行をキャンバスへドラッグすると外れます。": "Relations on the left lists the shapes of each relation. Drag the row of the purple square from Layers onto Equal width to add it. Drag a row of Relations onto the canvas to take it out.",
  "点の編集 {}か所": "Edited points: {}",
  "、保留 {}か所。角の数を戻すと復活します。":
    ", waiting: {}. They return when you restore the number of corners.",
  "コピー {}個が連動": "{} linked copies",
  "{} 件を選択中": "{} selected",

  // 文字
  "文字の入力": "Text input",
  "クリックで文字を入力　·　既存の文字はクリックで編集　·　Esc で終了":
    "Click to type　·　Click existing text to edit it　·　Esc finishes",
  "Enter で改行　·　Alt ← → で字間を調整　·　Esc で確定":
    "Enter starts a new line　·　Alt ← → adjusts spacing　·　Esc finishes",
  "書体を読み込んでいます": "Loading the font",
  "書体を読み込んでいます。": "Loading the font.",
  "書体を読み込んでいます。そのまま入力できます　·　Esc で取り消す":
    "Loading the font. You can keep typing　·　Esc cancels",
  "書体を Google Fonts から読み込めませんでした。通信を確認して、もう一度選んでください。":
    "The font could not be loaded from Google Fonts. Check your connection and choose it again.",
  "{} は一覧にないので、文字を変えられません。":
    "{} is not in the list, so the text cannot be changed.",
  "{} {} を読み込めません。形はそのまま使えます。文字を変えるには、別の書体を選んでください。":
    "{} {} cannot be loaded. The shapes still work. To change the text, choose another font.",
  "この書体にない文字: {}": "Not in this font: {}",
  "Google Fonts の書体を選ぶ": "Choose a font from Google Fonts",
  "文字の組み合わせごとに、書体が持つ詰め幅を使います":
    "Use the spacing the font defines for each pair of letters",
  "仮名や約物を、文字の形に合わせて詰めます (palt)":
    "Fit kana and punctuation to the width of their shapes (palt)",
  "fi などをつながった形にします。Tracking が 0 のときだけ働きます":
    "Join letters such as fi. Works only when Tracking is 0",

  // チュートリアルのカード
  "{} ジャンル、{} 本のチュートリアルで操作を試せます。ツールごとに一連の操作を Demo で再生します。操作すると止まります。":
    "Explore {} categories with {} tutorials. Each tool has one continuous demo. Take over at any time to stop it.",
  "感想を送る": "Send feedback",
  "チュートリアルを終える": "Leave the tutorial",
  "基本操作": "Basics",
  "パスと曲線": "Paths and curves",
  "図形の組み合わせ": "Combining shapes",
  "変形と装飾": "Transforms and styling",
  "文字": "Text",
  "連動とバリエーション": "Linked shapes and variations",
  "チュートリアルを選ぶ": "Choose a tutorial",
  "この場面を最初の状態に戻す": "Start this scene over",
  "操作の手本を再生する": "Play the demo",
  "この場面の感想を送る": "Send feedback about this scene",
  "ダブルクリック": "Double-click",
  "ホイール": "Scroll",
  "Demo が終わりました。Reset を押すと、最初の状態から試せます。":
    "The demo has finished. Press Reset to try it from the start.",
  "Demo を止めました。続きから操作できます。Reset を押すと、最初の状態に戻ります。":
    "The demo has stopped, so you can carry on from here. Press Reset to go back to the start.",

  // ---- 台本 ----
  "先端に点を追加": "Add a point at a tip",
  "図形をクリックで選び、`A` で Direct selection に切り替えます。":
    "Click the shape to select it, then press `A` for Direct selection.",
  "丸い端にポインターを重ねて `E` を押します。": "Point at the rounded end and press `E`.",
  "新しい点をドラッグし、`L` で G2 を固定します。": "Drag the new point, then press `L` to lock G2.",
  "`Ctrl+Z` で元に戻します。": "Press `Ctrl+Z` to undo.",

  "交点で分割": "Split at crossings",
  "図形をクリックで選び、`Shift+M` で Shape builder に切り替えます。":
    "Click the shape to select it, then press `Shift+M` for Shape builder.",
  "上側をクリックして切り離します。": "Click the upper part to separate it.",
  "`Alt` を押しながら片側をクリックして消します。": "Hold `Alt` and click one side to erase it.",
  "`Ctrl+Z` で戻し、`Enter` ですべて分割します。": "Undo with `Ctrl+Z`, then press `Enter` to split everything.",

  "領域の合体": "Join areas",
  "図形をクリックし、もう1つを `Shift`＋クリックで加えます。`Shift+M` で Shape builder に切り替えます。":
    "Click a shape, then `Shift`+click the other to add it. Press `Shift+M` for Shape builder.",
  "重なりをクリックして、別の図形にします。": "Click the overlap to make it a separate shape.",
  "領域をドラッグでなぞって合体します。": "Drag across areas to join them.",
  "ドラッグ中に `Esc` を押すと取り消します。": "Press `Esc` while dragging to cancel.",

  "共有する点を中心に回転": "Turn around a shared point",
  "オレンジの四角をクリックし、円を `Shift`＋クリックで加えます。`Shift+R` で Pivot に切り替えます。":
    "Click the orange square, then `Shift`+click the circle to add it. Press `Shift+R` for Pivot.",
  "最後に選んだ図形が回ります。どこからドラッグしても、輪の付いた点が中心になります。":
    "The shape you selected last turns. Wherever you drag from, it turns around the ringed point.",
  "もう一方のピンクの点をクリックして、中心を変えます。": "Click the other pink point to change the center.",
  "オレンジの四角をクリックして、回す図形を替えます。": "Click the orange square to turn that one instead.",
  "`Shift` で15°単位になります。`Esc` か `Ctrl+Z` で元に戻します。":
    "Hold `Shift` for 15° steps. Press `Esc` or `Ctrl+Z` to go back.",

  "離れた部分の分割": "Split into separate parts",
  "`Alt` を押しながら中央をクリックします。Layers に4つの図形が残ります。":
    "Hold `Alt` and click the middle. Four shapes remain in Layers.",
  "`Ctrl+Z` で戻し、`Alt` なしで中央をクリックします。":
    "Undo with `Ctrl+Z`, then click the middle without `Alt`.",
  "`V` で Select に切り替えて、1つを動かします。": "Press `V` for Select and move one of the parts.",

  "頂点の数": "Number of points",
  "右の Points で Simplify を押します。": "In the right panel, press Simplify under Points.",
  "Count を左右にドラッグして見比べます。": "Drag Count left and right and compare.",
  "Count をダブルクリックして数値を入力します。": "Double-click Count and type a number.",

  "自己交差した図形の片側を回転": "Turn one side of a self-crossing shape",
  "図形をクリックで選び、`Shift+R` で Pivot に切り替えます。":
    "Click the shape to select it, then press `Shift+R` for Pivot.",
  "片側をドラッグすると、輪の付いた交点を中心に回ります。": "Drag one side to turn it around the ringed crossing.",
  "`Shift` で15°単位になります。": "Hold `Shift` for 15° steps.",
  "ドラッグ中は `Esc`、確定後は `Ctrl+Z` で元に戻します。":
    "Press `Esc` while dragging, or `Ctrl+Z` afterwards, to go back.",

  "範囲選択": "Select an area",
  "何もない場所から、図形をまたぐようにドラッグします。": "Drag from empty space across the shapes.",
  "`Shift` を押しながらドラッグして、選択に追加します。": "Hold `Shift` and drag to add to the selection.",
  "ドラッグ中に `Esc` を押すと、元の選択に戻ります。":
    "Press `Esc` while dragging to restore the earlier selection.",

  "複製と移動": "Copy and move",
  "図形を `Alt`＋ドラッグして複製します。": "`Alt`+drag a shape to copy it.",
  "フレームの余白をクリックしてから `Alt`＋ドラッグすると、フレームごと複製します。":
    "Click an empty part of the frame, then `Alt`+drag to copy the whole frame.",
  "矢印キーで1ずつ動かします。`Shift` 併用で10ずつ動きます。":
    "Use the arrow keys to move by 1. Hold `Shift` to move by 10.",

  "ハンドルの角度をそろえる": "Match the angles of handles",
  "丸いハンドルをクリックして基準にします。琥珀色に変わります。":
    "Click a round handle to use it as the reference. It turns amber.",
  "別のハンドルにポインターを重ね、`I` で平行、`T` で直角にします。":
    "Point at another handle and press `I` for parallel or `T` for perpendicular.",
  "`Shift`＋クリックでハンドルを加え、右のボタンを使う方法もあります。":
    "You can also `Shift`+click to add a handle and use the buttons on the right.",

  "滑らかなズーム": "Smooth zoom",
  "図形の上でホイールを回します。ポインターの位置を保ったまま、表示が滑らかに変わります。":
    "Scroll over a shape. The view zooms smoothly around the pointer.",
  "`Home`、`F`、`0`、`+`、`-` でも滑らかに変わります。": "`Home`, `F`, `0`, `+`, and `-` zoom smoothly too.",

  "ハンドルの伸縮と移動": "Stretch and move handles",
  "丸いハンドルをクリックし、`S` を押してポインターを動かします。角度は変わりません。":
    "Click a round handle, press `S`, and move the pointer. The angle stays the same.",
  "`Shift`＋クリックか範囲選択でハンドルを増やし、`S` か `G` を押します。":
    "Add more handles by `Shift`+clicking or dragging an area, then press `S` or `G`.",
  "`G` のあとに `X` か `Y` を押すと軸を固定します。同じキーで解除します。":
    "After `G`, press `X` or `Y` to lock an axis. Press the same key to release it.",
  "クリックか `Enter` で確定し、`Esc` か右クリックで取り消します。":
    "Click or press `Enter` to confirm. Press `Esc` or right-click to cancel.",

  "点を辺に沿って動かす": "Slide points along their edges",
  "赤い図形をクリックで選び、`A`で Direct selection に切り替えます。角の点をクリックします。":
    "Click the red shape and press `A` for Direct selection. Click a corner point.",
  "`G`を2回押してポインターを動かします。両隣の辺のうち、近いほうの辺に沿って点が動きます。":
    "Press `G` twice and move the pointer. The point slides along the closer of the two edges beside it.",
  "もう一度`G`を押すと自由な移動に戻ります。クリックか`Enter`で確定し、`Esc`で取り消します。":
    "Press `G` again to move freely. Click or press `Enter` to confirm, or `Esc` to cancel.",
  "足の先の2点を選んで`G`を2回押すと、両側の辺に沿って長さが変わります。":
    "Select both points at the end of a leg and press `G` twice. The leg changes its length along its sides.",
  "黄色い楕円の点でも試します。滑らかな点では、輪郭の形をほぼ保ったまま点だけが動きます。":
    "Try a point of the yellow ellipse. A smooth point moves while the outline nearly keeps its shape.",
  "G をもう一度押すと、近いほうの辺に沿って動きます": "Press G again to slide along the closer edge",
  "隣の点もすべて選択されているため、辺に沿って動かせません":
    "The neighboring points are all selected too, so there is no edge to slide along",
  "辺に沿って動かせるのは、A で選択した点だけです": "Only points selected with A can slide along edges",

  "ハンドルと点の回転": "Turn handles and points",
  "丸いハンドルをクリックし、`R` を押して、点の周りでポインターを回します。":
    "Click a round handle, press `R`, and move the pointer around its point.",
  "`Shift` を押すと15°単位で回ります。": "Hold `Shift` to turn in 15° steps.",
  "別の点のハンドルを `Shift`＋クリックで加え、`R` を押します。それぞれの点を中心に回ります。":
    "`Shift`+click a handle of another point and press `R`. Each handle turns around its own point.",
  "`Ctrl+A` のあとに `R` を押すと、すべての点とハンドルがまとめて回ります。":
    "Press `Ctrl+A` and then `R` to turn every point and handle together.",

  "ハンドルの角度と長さを入力": "Type the angle and length of a handle",
  "図形をクリックで選び、`A` で Direct selection に切り替えて、丸いハンドルをクリックします。":
    "Click the shape to select it, press `A` for Direct selection, and click a round handle.",
  "右の Angle をダブルクリックし、45 と入力して `Enter` を押します。":
    "Double-click Angle on the right, type 45, and press `Enter`.",
  "Angle か Length を左右にドラッグします。`Esc` で取り消し、`Ctrl+Z` で元に戻します。":
    "Drag Angle or Length left and right. `Esc` cancels and `Ctrl+Z` undoes.",
  "`Shift`＋クリックでハンドルを増やします。入力した値は全体に適用されます。":
    "`Shift`+click to add handles. A value you type applies to all of them.",
  "`R` を押して回します。ラベルには実際の角度も出ます。":
    "Press `R` and turn them. The label also shows the actual angle.",

  "回転と中心からの作成": "Turn shapes and draw from the center",
  "図形をクリックし、角のすぐ外側に移動します。曲がった矢印をドラッグして回します。":
    "Click a shape and move just outside a corner. Drag the curved arrow to turn it.",
  "`R` か `E` を押してドラッグします。途中で `Alt` を押すか離すと、中心からの作成が切り替わります。":
    "Press `R` or `E` and drag. Press or release `Alt` as you go to switch drawing from the center.",
  "2つの図形を `Shift`＋クリックで選び、まとめて回します。": "`Shift`+click two shapes and turn them together.",

  "辺と中心での拡縮": "Scale from the sides and the center",
  "図形をクリックし、枠の辺をドラッグします。その方向にだけ大きさが変わります。":
    "Click a shape and drag a side of its box. It only changes in that direction.",
  "角か辺をドラッグしながら`Alt`を押すと、中心を保って両側へ広がります。離すと戻ります。先に`Alt`を押してからつかんでも同じです。":
    "Hold `Alt` while you drag a corner or side to keep the center and grow to both sides. Release it to go back. You can also press `Alt` before you drag.",
  "`Shift`を加えると、縦横の比率を保ちます。`Esc`で元に戻ります。":
    "Add `Shift` to keep the proportions. `Esc` takes it back.",
  "辺をドラッグすると、その方向にだけ変わります": "Drag a side to change only that direction",
  "Alt を押すと、中心を保って両側へ広がります": "Hold Alt to keep the center and grow to both sides",
  "角でも、Alt で中心から変わります": "Corners also scale around the center with Alt",

  "ハンドルを消す": "Remove handles",
  "もう一度 `A` を押すと、すべての点を選択します。": "Press `A` again to select every point.",
  "選択した点を `Alt`＋クリックして、すべてのハンドルを消します。":
    "`Alt`+click a selected point to remove all the handles.",
  "1点だけを `Alt`＋クリックすると、その点のハンドルが消えます。`Alt`＋ドラッグで引き出せます。":
    "`Alt`+click a single point to remove only its handles. `Alt`+drag to pull them out again.",

  "線の位置とシェイプ化": "Place a stroke and turn it into a shape",
  "図形をクリックで選びます。": "Click the shape to select it.",
  "右の Stroke で Align を Inside、Center、Outside に切り替えます。":
    "Under Stroke on the right, switch Align between Inside, Center, and Outside.",
  "Width を変え、`Ctrl+Shift+O` で線をシェイプに変換します。":
    "Change Width, then press `Ctrl+Shift+O` to turn the stroke into a shape.",
  "`V` で Select に切り替え、新しい図形をドラッグして塗りから離します。":
    "Press `V` for Select and drag the new shape away from the fill.",

  "対称な図形の連動": "Edit symmetrical shapes together",
  "左上の葉をクリックで選び、`A` で Direct selection に切り替えます。":
    "Click the upper-left leaf to select it, then press `A` for Direct selection.",
  "点やハンドルをドラッグすると、右の葉も左右対称に変わります。":
    "Drag a point or handle. The right leaf changes as a mirror image.",
  "`V` で左下の葉を選び、`A` で編集します。もう一方が点対称に変わります。":
    "Press `V`, select the lower-left leaf, and edit it with `A`. The other leaf changes with point symmetry.",
  "`V` で右の花瓶を選び、`A` で編集します。同じ図形の反対側が連動します。`Shift+B` で対称の種類を切り替えます。":
    "Press `V`, select the vase on the right, and edit it with `A`. Its opposite side follows. `Shift+B` switches the kind of symmetry.",
  "`B` で連動を切り、片側だけを編集します。もう一度 `B` で戻ります。":
    "Press `B` to unlink the sides and edit only one. Press `B` again to link them.",

  "図形の反転": "Flip shapes",
  "図形の左右にマウスを置いて `O` を押すと左右に、上下に置いて `O` を押すと上下に反転します。":
    "Point to the left or right of the shape and press `O` to flip it sideways. Point above or below and press `O` to flip it vertically.",
  "`Shift+O` はもう一方の向きに反転します。同じ位置で同じキーをもう一度押すと元の形に戻ります。":
    "`Shift+O` flips it the other way. Press the same key again in the same place to restore it.",
  "`Shift`＋クリックで複数選ぶと、全体の中心を軸にまとめて反転します。":
    "`Shift`+click to select several shapes and flip them together around their shared center.",
  "`A` で点を編集しているときも、`O` で図形全体を反転できます。":
    "`O` also flips the whole shape while you edit points with `A`.",
  "マウスが図形の横にあるときは、O で左右に反転します": "With the pointer beside the shape, O flips it sideways",
  "マウスが図形の上か下にあるときは、O で上下に反転します":
    "With the pointer above or below the shape, O flips it vertically",
  "複数選ぶと、全体の中心を軸にまとめて反転します": "Several shapes flip together around their shared center",
  "点の編集中（A）でも、図形全体を反転できます": "You can flip the whole shape while editing points (A) too",
  "楕円ツールは E に変わりました": "The Ellipse tool is now E",

  "隣の点も一緒に動かす": "Move neighboring points along",
  "上の図形をクリックで選び、`A` で Direct selection に切り替えて、`D` で連動をオンにします。":
    "Click the upper shape to select it, press `A` for Direct selection, and turn on linking with `D`.",
  "点をドラッグすると、隣の点も一緒に動きます。青い円が大きい点ほど大きく動きます。":
    "Drag a point and its neighbors move too. The larger the blue circle, the more a point moves.",
  "ドラッグしたままホイールを回すか `[` と `]` を押して、連動する範囲を変えます。":
    "While dragging, scroll or press `[` and `]` to change how far the effect reaches.",
  "下の図形は左右対称なので、反対側にも同じ変形が付きます。`V` で選び、`A` に切り替えて試します。":
    "The lower shape is symmetrical, so its other side changes in the same way. Select it with `V`, then press `A` to try it.",
  "`D` で連動を切ります。もう一度 `D` で戻ります。": "Press `D` to turn linking off. Press `D` again to turn it back on.",
  "D で連動をオンにした状態です。青い円が大きい点ほど大きく動きます":
    "Linking is on (D). The larger the blue circle, the more a point moves",
  "点をドラッグすると、隣の点も一緒に動きます": "Drag a point and its neighbors move too",
  "ドラッグしたままホイールを回すと、連動する範囲が変わります": "Scroll while dragging to change how far the effect reaches",
  "G でつかむ移動でも連動します。Esc で元に戻ります": "Moving with G is linked too. Esc goes back",
  "左右対称の図形では、反対側にも同じ変形が付きます": "In a symmetrical shape, the other side changes in the same way",
  "D で連動を切ると、隣の点は動きません。対称の連動は残ります":
    "With linking off (D), the neighbors stay still. The symmetry still works",

  "グループにまとめる": "Group shapes",
  "花をドラッグで囲んで `Ctrl+G`。どこをドラッグしても全体が動きます。":
    "Drag around the flower and press `Ctrl+G`. Dragging any part now moves the whole flower.",
  "ダブルクリックで中の図形を選びます。`Esc` で外側のグループに戻ります。":
    "Double-click to select a shape inside. Press `Esc` to return to the outer group.",
  "花と葉を `Shift`＋クリックで選んで `Ctrl+G`。グループを入れ子にできます。":
    "`Shift`+click the flower and the leaf, then press `Ctrl+G`. Groups can contain groups.",
  "左の Layers で、グループの開閉、表示、名前の変更を試します。":
    "In Layers on the left, try opening, hiding, and renaming groups.",
  "複数の図形を選び、Ctrl + G でグループにします": "Select several shapes and group them with Ctrl + G",
  "どこをドラッグしても、全体が一緒に動きます": "Drag any part and the whole group moves",
  "ダブルクリックで、中の図形を1つだけ選べます": "Double-click to select just one shape inside",
  "Esc で外側のグループに戻ります": "Esc returns to the outer group",
  "グループ同士もまとめられます": "Groups can be grouped too",
  "まとめたまま反転や回転もできます": "You can flip and turn them as one",
  "Ctrl + Shift + G で、外側から1段ずつ解除します": "Ctrl + Shift + G ungroups one level at a time, from the outside",

  "手前の図形で切り抜く": "Mask with the front shape",
  "全体をドラッグで囲んで `Ctrl+M`。一番手前の円の形で、残りの図形が切り抜かれます。":
    "Drag around everything and press `Ctrl+M`. The other shapes are cut to the circle in front.",
  "山や太陽をダブルクリックして動かします。円の形は変わりません。":
    "Double-click the mountain or the sun and move it. The circle stays the same.",
  "左の Layers で Mask の付いた行を選ぶと、円のほうを動かしたり変形したりできます。":
    "Select the row marked Mask in Layers on the left to move or reshape the circle.",
  "`Ctrl+Shift+M` で元に戻します。円も再び表示されます。":
    "Press `Ctrl+Shift+M` to release the mask. The circle appears again.",
  "一番手前の図形（ピンクの円）が、切り抜く形になります": "The shape in front, the pink circle, becomes the mask",
  "Ctrl + M でマスクします": "Ctrl + M applies the mask",
  "切り抜いた全体を、1つの絵として動かせます": "The masked artwork moves as one picture",
  "ダブルクリックすると、中の図形だけを動かせます": "Double-click to move only a shape inside",
  "Esc で外側に戻り、Ctrl + Shift + M でマスクを外します":
    "Esc returns to the outside, and Ctrl + Shift + M releases the mask",

  "どの図形でも角を丸める": "Round the corners of any shape",
  "図形をクリックすると、すべての角に金色のリングが出ます。`V` の Select のままリングをドラッグします。":
    "Click a shape and a gold ring appears at every corner. Stay in Select (`V`) and drag a ring.",
  "`Shift` を押しながらドラッグすると、その図形のすべての角が丸くなります。":
    "Hold `Shift` while dragging to round every corner of the shape.",
  "緑の葉のように曲線でできた角も丸められます。リングを角へ戻すと元の形に戻ります。":
    "Corners made of curves, like those of the green leaf, can be rounded too. Drag the ring back to the corner to restore it.",
  "囲んで選んだ複数の図形や、グループの中の図形も、同じリングで丸められます。":
    "The same rings work on several selected shapes and on shapes inside a group.",
  "図形を選ぶと、丸められる角すべてにリングが出ます": "Select a shape and a ring appears at every corner you can round",
  "リングをドラッグすると、その角だけが丸くなります": "Drag a ring to round only that corner",
  "Shift を押しながらドラッグすると、すべての角が丸くなります": "Hold Shift while dragging to round every corner",
  "曲線でできた角も、同じように丸められます": "Corners made of curves work the same way",
  "リングを角へ戻すと、元の形に戻ります": "Drag the ring back to the corner to restore the shape",
  "複数を選んでも、グループにしても使えます": "It works on several shapes and on groups",

  "図形どうしを滑らかにつなぐ": "Join shapes smoothly",
  "全体をドラッグで囲んで `Ctrl+B`。離れた図形が、くびれた1つの形になります。":
    "Drag around everything and press `Ctrl+B`. The separate shapes flow into one.",
  "右側のオレンジのハンドルを左右に動かすと、つながり方が変わります。右の Reach でも同じです。":
    "Move the orange handle on the right sideways to change how they join. Reach in the right panel does the same.",
  "ダブルクリックで中の図形を選んで動かすと、つながり方がその場で変わります。":
    "Double-click a shape inside and move it. The join changes as you go.",
  "右の Soften を上げると、四角の角も丸くなります。Expand で1つのパスに、Release か `Ctrl+Shift+B` で元に戻ります。":
    "Raise Soften in the right panel to round the square's corners as well. Expand turns it into one path. Release or `Ctrl+Shift+B` restores the shapes.",
  "離れた5つの図形を選びます": "Select five separate shapes",
  "Ctrl + B でメタボールにします。1回の操作でつながります": "Ctrl + B makes a metaball and joins them in one step",
  "右のハンドルを左右に動かして、つながり方を決めます": "Move the handle on the right sideways to set how they join",
  "元の図形は残っているので、あとから動かせます": "The original shapes are kept, so you can move them later",
  "Soften を上げると、四角の角も丸くなります": "Raise Soften to round the square's corners too",
  "Ctrl + Shift + B で、元の図形に戻ります": "Ctrl + Shift + B restores the original shapes",

  "つなぎ目を Squircle でなじませる": "Blend joins with Squircle",
  "全体をドラッグで囲んで `Ctrl+B`。右の Metaball で Round と Squircle を切り替えて、つなぎ目を見比べます。":
    "Drag around everything and press `Ctrl+B`. Switch between Round and Squircle under Metaball in the right panel and compare the joins.",
  "Squircle のときに出る Smooth を左右にドラッグすると、なじませ方の強さが変わります。":
    "With Squircle on, drag Smooth left and right to change how gently the joins blend.",
  "オレンジのハンドルや、ダブルクリックで選んだ中の図形を動かして、つなぎ目が急に変わらないか確かめます。":
    "Move the orange handle, or double-click a shape inside and move it, and check that the joins change smoothly.",
  "5つの図形を選んで、Ctrl + B でつなぎます": "Select five shapes and join them with Ctrl + B",
  "Squircle にすると、つなぎ目が手前から少しずつ曲がり始めます":
    "With Squircle, each join starts to bend earlier and more gradually",
  "Smooth で強さを調整します": "Smooth sets the strength",
  "中の図形を動かしても、なめらかにつながり続けます": "The joins stay smooth when you move a shape inside",
  "Soften で丸めた角も、同じようになじみます": "Corners rounded with Soften blend in the same way",

  "Corner pin と、重ねて使える Effects": "Corner pin and stackable Effects",
  "青い四角を選んで `Q`。4つの丸い点をドラッグすると、自由な四角形に変形します。":
    "Select the blue square and press `Q`. Drag the four round points to distort it freely.",
  "`Shift` を押しながら点を横に動かすと左右対称の台形、縦に動かすと上下対称の台形になります。`Esc` で終了します。":
    "Hold `Shift` and move a point sideways or up and down to make an even trapezoid in that direction. Press `Esc` to finish.",
  "右の Effects で Twist と Bevel を足し、矢印で順番を入れ替えると結果が変わります。目のアイコンでかけていない状態に戻ります。":
    "Add Twist and Bevel under Effects in the right panel. Changing their order with the arrows changes the result. Hide an effect to see the shape without it.",
  "緑と黄色の図形を `Shift`＋クリックで両方選んでから `Q`。2つをまとめて1つの形として変形します。":
    "`Shift`+click to select both the green and yellow shapes, then press `Q`. They are distorted as one.",
  "`A` で元の点を編集しても、変形はかかったままです。Expand で通常のパスになります。":
    "The distortion stays while you edit the original points with `A`. Expand turns it into an ordinary path.",
  "四角を選び、Q で Corner pin をかけます": "Select the square and press Q for Corner pin",
  "Shift を押しながら点を横に動かすと、左右対称の台形になります": "Hold Shift and move a point sideways for an even trapezoid",
  "Shift なしでは、4つの点を別々に動かせます": "Without Shift, the four points move separately",
  "Twist を重ねます。上にある Effects から順にかかります": "Add Twist on top. Effects apply in order, from the top of the list",
  "順番を入れ替えると、結果が変わります": "Changing the order changes the result",
  "非表示にすると、かけていない状態になります": "Hide an effect to see the shape without it",
  "角には Bevel を使えます。Round で丸みを変えます": "Use Bevel on corners. Round sets how round they are",
  "複数選ぶと、全体を1つの形として変形します": "Several selected shapes are distorted as one",
  "元の図形は残っているので、A で点を編集できます": "The original shape is kept, so you can edit its points with A",
  "Expand で、見た目のまま通常のパスになります": "Expand keeps the look and makes an ordinary path",

  "Bend、Wave、Bulge、Offset、Pucker / Bloat、Extrude、Repeat":
    "Bend, Wave, Bulge, Offset, Pucker / Bloat, Extrude, Repeat",
  "図形を選び、右の Effects の + Add effect から種類を選びます。数値は左右にドラッグするか、ダブルクリックして入力します。":
    "Select a shape and choose a kind from + Add effect in the right panel. Drag a number sideways, or double-click it to type.",
  "青い帯に Bend をかけて Angle を −360〜360 の間で動かします。Vertical にすると縦方向に曲がります。":
    "Apply Bend to the blue bar and move Angle between −360 and 360. Choose Vertical to bend it the other way.",
  "緑の帯の Wave で Phase を動かすと、波が横に流れます。": "Change Phase in the green bar's Wave and the wave flows sideways.",
  "星に Offset をかけ、Miter と Round を切り替えます。マイナスにすると細くなります。":
    "Apply Offset to the star and switch between Miter and Round. Negative values make it thinner.",
  "紫の四角の Pucker / Bloat は、マイナスで星形、プラスで花形になります。":
    "Pucker / Bloat turns the purple square into a star with negative values and a flower with positive ones.",
  "赤い星の Extrude は Angle で向き、Depth で奥行き、Shade で側面の暗さが変わります。塗りの色を変えると側面の色も付いてきます。":
    "In the red star's Extrude, Angle sets the direction, Depth the depth, and Shade how dark the sides are. The sides follow the fill color.",
  "小さい楕円の Repeat で Count と Radius を動かします。`A` で元の楕円を編集すると、すべてのコピーに反映されます。":
    "Change Count and Radius in the small ellipse's Repeat. Edit the original ellipse with `A` and every copy follows.",
  "右の Effects の + Add effect で一覧が開きます": "+ Add effect in the right panel opens the list",
  "Bend は図形を弧に曲げます": "Bend curves a shape into an arc",
  "Bulge は中央を膨らませ、マイナスでつまみます": "Bulge swells the middle, or pinches it with negative values",
  "Wave は波打たせます": "Wave makes it ripple",
  "Offset は輪郭を均等に太らせます。Miter は角を保ちます": "Offset thickens the outline evenly. Miter keeps the corners",
  "Pucker は辺を中心へすぼめ、Bloat は膨らませます": "Pucker pulls the sides inward and Bloat pushes them out",
  "Repeat は中心の周りか等間隔にコピーを並べます": "Repeat places copies around a center or at even steps",
  "Extrude は奥行きの側面を付けます": "Extrude adds sides for depth",
  "重ねると、並びの全体にも奥行きが付きます": "Stack them to give the whole arrangement depth",
  "順番を入れ替えて Repeat を先に戻しても、元の図形は残っています":
    "The original shape is kept even if you move Repeat back to first",
  "Expand で側面は別の図形になります": "Expand makes the sides separate shapes",

  "Serif: 辺に とめ・はね・はらい を付ける": "Serif: add brush-like endings to edges",
  "`Shift+S` で Serif ツールにして、線の端の辺をクリックします。右の Serif で選んだ形がすぐに付きます。":
    "Press `Shift+S` for the Serif tool and click the edge at the end of a stroke. The style chosen in the right panel is added at once.",
  "辺を選んだまま、右の Serif、Brush、Tome、Hane、Harai を押し比べます。":
    "With the edge selected, compare Serif, Brush, Tome (stop), Hane (flick), and Harai (sweep) in the right panel.",
  "丸い点 A と B をドラッグすると先端が自由に動きます。小さい四角は曲線の始まり、小さい丸は曲線のふくらみです。":
    "Drag the round points A and B to move the tips freely. The small squares set where the curve starts, and the small circles how full it is.",
  "`Alt` を押しながらドラッグすると両端が対称に、`Shift` を押すと水平か垂直に動きます。":
    "Hold `Alt` while dragging to move both ends symmetrically, or `Shift` to move straight across or up and down.",
  "`Shift`＋クリックで複数の辺を選び、Length などの数値をまとめて変えます。Flip ends で左右を入れ替えます。":
    "`Shift`+click to select several edges and change Length and other values together. Flip ends swaps the two sides.",
  "`V` か `A` に切り替えて元の図形を動かしたり変形したりしても、端の形は付いてきます。":
    "Switch to `V` or `A` and move or reshape the original. The endings follow.",
  "Expand を押すとふつうのパスになり、`A` で点を1つずつ編集できます。":
    "Press Expand to make an ordinary path whose points you can edit one by one with `A`.",
  "Shift S で Serif ツールにします。辺に重ねると、付けられる辺が光ります":
    "Shift S chooses the Serif tool. Edges you can use light up as you point at them",
  "クリックすると、右の Serif で選んだ形が付きます": "Click to add the style chosen in the right panel",
  "形はあとから何度でも選び直せます": "You can change the style as often as you like",
  "起筆には Brush が合います": "Brush suits the start of a stroke",
  "はねは横線の右端に付けます": "Add the flick (Hane) to the right end of the horizontal stroke",
  "先端の点は、好きな場所までドラッグできます": "Drag the tip anywhere you like",
  "右の数値でも調整できます": "You can also adjust it with the numbers in the right panel",
  "払いの先は1点に集まります": "A sweep (Harai) narrows to a single point",
  "複数の辺をまとめて変えられます": "Change several edges at once",
  "元の図形を編集しても、端の形は残ります": "The endings stay when you edit the original shape",
  "Expand すると、ふつうのパスとして自由に編集できます": "Expand it to edit it freely as an ordinary path",

  "Min width: 細すぎる部分だけを太くする": "Min width: thicken only the parts that are too thin",
  "`Shift+S` で Serif ツールにして、黒い縦線の上端と下端をクリックします。先端が付いたら、`V` で Select に戻ります。":
    "Press `Shift+S` for the Serif tool and click the top and bottom ends of the black vertical stroke. Then press `V` to return to Select.",
  "左の細い横線をクリックで選び、右の Effects にある Min width を右へドラッグします。設定した線幅より細い部分だけが太くなります。":
    "Click the thin horizontal line on the left and drag Min width, under Effects in the right panel, to the right. Only the parts thinner than that width get thicker.",
  "オレンジの星は先端だけ、青い枠は線全体が太くなり、外側の角は四角のままです。":
    "Only the tips of the orange star get thicker. The whole line of the blue frame does, and its outer corners stay square.",
  "緑の波のように太さが変わる線では、細い両端だけが太くなります。":
    "In a line of varying width, like the green wave, only the thin ends get thicker.",
  "黒い縦線を選んで Min width を上げると、Serif の先端も太くなります。":
    "Select the black vertical stroke and raise Min width. The serif tips get thicker too.",
  "Off で元に戻り、Expand でふつうのパスになります。`Esc` はドラッグ中の変更を取り消します。":
    "Off restores the shape and Expand makes an ordinary path. `Esc` cancels a change while you drag.",
  "もとの図形です。線や先端がとても細くなっています": "The original shapes, with very thin lines and tips",
  "細い横線を選んで Min width を上げます": "Select the thin horizontal line and raise Min width",
  "枠は線全体が太くなり、角はそのままです": "The whole frame gets thicker and its corners stay square",
  "星は先端だけが太くなります": "Only the tips of the star get thicker",
  "太さが変わる線は、細い所だけが変わります": "A line of varying width changes only where it is thin",
  "Serif の先端は、辺をまっすぐに保ったまま厚くなります": "Serif tips get thicker while their edges stay straight",
  "上げすぎても、元の図形は残っています": "Even if you raise it too far, the original shape is kept",

  "Serif の傾斜と S・G・R": "Slant serifs, and use S, G, and R",
  "`Shift+S` で Serif ツールにして、青い横線の左端の辺をクリックします。Serif が付きます。":
    "Press `Shift+S` for the Serif tool and click the left end of the blue horizontal stroke to add a serif.",
  "`R` を押してポインターを回します。上下の辺は水平のまま、端だけが傾きます。もう一度 `R` を押すと、辺をそのまま回す動きに切り替わります。":
    "Press `R` and move the pointer around. The top and bottom edges stay level and only the end slants. Press `R` again to turn the edge itself instead.",
  "A か B の丸い点をクリックし、`T` を押します。点を選んだままでも、`R` と違って辺が傾きます。":
    "Click the round point A or B and press `T`. Unlike `R`, it slants the edge even while a point is selected.",
  "A か B の丸い点をクリックし、`S` を押してポインターを離すと、その先端だけが伸びます。":
    "Click the round point A or B, press `S`, and move the pointer away. Only that tip gets longer.",
  "`Shift`＋クリックで点を追加すると、まとめて伸縮、移動、回転できます。点を選ばずに `S` を押すと、両端が伸びます。":
    "`Shift`+click to add points and stretch, move, or turn them together. Press `S` with no point selected to lengthen both ends.",
  "`A` で Direct selection に切り替えて端の2点を選び、`R` を押したときも、端だけが傾きます。":
    "Press `A` for Direct selection, select the two end points, and press `R`. Again, only the end slants.",
  "横線の左端に Serif を付けます": "Add a serif to the left end of the horizontal stroke",
  "R で回すと、上下の辺は水平のまま端だけが傾きます": "R slants only the end. The top and bottom edges stay level",
  "もう一度 R を押すと、辺をそのまま回します": "Press R again to turn the edge itself",
  "点を選んでいるとき、R は点を回します。T なら辺が傾きます": "With a point selected, R turns the point and T slants the edge",
  "先端の点を選んで S を押すと、片方だけ伸びます": "Select a tip and press S to lengthen just that side",
  "点を選ばずに S を押すと、両方が伸びます": "Press S with no point selected to lengthen both",
  "曲線の点も G で動かせます": "G moves the curve points too",
  "曲がった線の端も、線の向きを保って傾きます": "The end of a curved stroke slants too, keeping the stroke's direction",
  "A で端の2点を選んだときも同じです": "It works the same when you select the two end points with A",

  "Serif の範囲選択・反転・平行への吸着": "Select, flip, and align serifs",
  "`Shift+S` で Serif ツールにして、横線の両端をクリックします。両端に Serif が付きます。":
    "Press `Shift+S` for the Serif tool and click both ends of the horizontal stroke to add serifs.",
  "何もない所からドラッグして囲みます。辺ごと囲むと辺が、先端だけを囲むとその点が選ばれます。`Shift` で追加します。":
    "Drag an area from empty space. Enclose a whole edge to select the edge, or just a tip to select that point. Hold `Shift` to add.",
  "辺を選んで `O` を押すと、その端の向きが反転します。`Shift+O` は傾きを残して両端の形だけを入れ替えます。":
    "Select an edge and press `O` to flip that end. `Shift+O` keeps the slant and swaps only the shapes of the two sides.",
  "片方の端を `R` で傾けて確定し、反対側の端も `R` で回します。同じ角度に近づくと、平行に吸着して相手の辺が光ります。":
    "Slant one end with `R` and confirm, then turn the other end with `R`. Near the same angle, it snaps parallel and the first edge lights up.",
  "`Ctrl` を押している間と、Smart guides が off のときは吸着しません。":
    "It does not snap while you hold `Ctrl` or when Smart guides is off.",
  "横線の両端に Serif を付けます": "Add serifs to both ends of the horizontal stroke",
  "何もない所からドラッグすると、囲んだ Serif をまとめて選べます": "Drag from empty space to select the serifs inside the area",
  "先端だけを囲むと、その点だけが選ばれます": "Enclose just a tip to select only that point",
  "端を R で傾けて Brush にします": "Slant the end with R and choose Brush",
  "O で向きを反転します": "O flips its direction",
  "反対側の端は、平行に近づくと吸着します": "The other end snaps when it is nearly parallel",

  "Serif の角度を保つ辺移動と面移動": "Move edges and shapes without changing serif angles",
  "`Shift+S` で Serif ツールにして、青い横線の左端をクリックし、`R` で傾けます。":
    "Press `Shift+S` for the Serif tool, click the left end of the blue horizontal stroke, and slant it with `R`.",
  "上辺を上下にドラッグし、左端の角度が保たれるか確認します。面をつかむと図形全体が動きます。":
    "Drag the top edge up and down and check that the left end keeps its angle. Drag the inside to move the whole shape.",
  "`A` で Direct selection に切り替えても、辺と面を動かせます。`Alt`＋ドラッグで辺を曲げ、`Shift`＋ドラッグで面から範囲選択します。":
    "You can move edges and shapes in Direct selection (`A`) too. `Alt`+drag bends an edge, and `Shift`+drag selects an area starting inside the shape.",
  "上辺を動かしても左端の角度は変わりません": "The left end keeps its angle when you move the top edge",
  "面をつかんで図形全体を移動します": "Drag the inside to move the whole shape",
  "A でも辺を動かせます": "You can move edges with A too",

  "2つの図形を Blend で補間する": "Blend between two shapes",
  "上のアーチを`Shift`＋クリックで2つ選びます。`Ctrl+Alt+B`か右パネルのBlendでつなぎ、Weightを左右にドラッグして形を変えます。": "`Shift`+click the two arches at the top and join them with `Ctrl+Alt+B` or Blend on the right. Drag Weight left and right.",
  "Expandで1つのパスに変換できます。Spread 5では、形が変わる様子を5段階に分けて並べられます。": "Expand makes one path. Spread 5 lays out five steps side by side.",
  "下の曲線を2本選んでBlendを押します。途中で線が折れる箇所にKinkの警告が出ます。": "Select the two curves at the bottom and blend them. A Kink warning marks where the in-between shape breaks.",
  "Blendで2つの図形をつなぎます。向きが逆でも自動でそろいます。": "Blend joins two shapes, matching their direction automatically",
  "Weightを25%と75%に変えて、形を見比べます。": "Set Weight to 25% and 75% to see the shapes in between",
  "Spread 5で0〜100%の形を5段階に分け、横に並べます。": "Spread 5 lays out five steps from 0 to 100%",
  "Ctrl+Zで元のBlendに戻します。": "Ctrl+Z restores the blend",
  "下の2本をBlendでつなぐと、途中で線が折れる箇所にKinkの警告が出ます。": "Blending the two lower curves warns of a kink in between",

  "円弧の巻き具合と先細り": "Curl an arc and taper it",
  "`Shift+S` で Serif ツールにして、青い縦線の上辺をクリックし、右の Curl を選びます。":
    "Press `Shift+S` for the Serif tool, click the top of the blue vertical stroke, and choose Curl on the right.",
  "Wrap で巻き具合を、Radius で円の大きさを変えます。75% で4分の3周です。":
    "Wrap sets how far it curls and Radius the size of the circle. 75% is three quarters of a turn.",
  "Width で太さを調整し、Taper を上げると先端が細くなります。Flip ends で左右を入れ替えます。":
    "Set the thickness with Width and raise Taper to narrow the tip. Flip ends swaps left and right.",
  "Wrap を下げると円弧が短くなります": "Lower Wrap to shorten the arc",
  "Taper を上げて先端を細くします": "Raise Taper to narrow the tip",

  "Curl の半径と渦巻き": "Curl radius and spirals",
  "中心の四角を上下に動かし、円の大きさを変えます。先端の丸を中心の周りに回します。":
    "Move the square at the center up and down to resize the circle. Turn the round tip around the center.",
  "Arch は等間隔、Log は中心に向かって間隔が狭くなります。先端を回して 3 周まで巻けます。":
    "Arch keeps even gaps, and Log narrows them toward the center. Turn the tip to wind up to 3 turns.",
  "中心の四角を動かして半径を変更します": "Move the center square to change the radius",
  "先端の丸を回して 2 周を超えて巻きます": "Turn the round tip to wind it past 2 turns",

  "渦巻きの間隔と円弧の太さ": "Spiral spacing and arc width",
  "`Shift+S` で Serif ツールにして、青い縦線の上辺をクリックし、右の Curl と Arch を選びます。緑の点を中心に近づけると間隔が広がります。":
    "Press `Shift+S` for the Serif tool, click the top of the blue vertical stroke, and choose Curl and Arch on the right. Move the green point toward the center to widen the gaps.",
  "Log に切り替えて、緑の点を動かします。`Esc` で取り消せます。":
    "Switch to Log and move the green point. Press `Esc` to cancel.",
  "Arc width で円弧の太さを、Smooth で巻き始めの滑らかさを調整します。":
    "Arc width sets the thickness of the arc, and Smooth how gently the curl begins.",

  "シェイプの区間ごとの幅調整": "Adjust the width of part of a shape",
  "`W` で Width ツールにし、青いカプセルや緑のカーブをクリックして幅領域を作ります。":
    "Press `W` for the Width tool and click the blue capsule or the green curve to create a width region.",
  "左右の丸ハンドルをドラッグすると両側対称に膨らみ・くびれが作れます。`Alt`＋ドラッグで片側だけ調整できます。":
    "Drag the round handles on either side to swell or narrow both sides equally. `Alt`+drag adjusts only one side.",
  "中心軸の空いた位置をクリックすると新しい幅ポイントが追加され、四角をドラッグすると位置を動かせます。":
    "Click an empty spot on the center line to add a width point. Drag a square to move one along the line.",
  "オレンジの縦棒の上をドラッグすると、ドラッグした区間だけを選択して滑らかに幅を変えられます。":
    "Drag along the orange bar to select just that stretch and change its width smoothly.",
  "青いシェイプをクリックして端から端までの幅領域を作ります": "Click the blue shape to create a width region from end to end",
  "中央の丸ハンドルを上にドラッグして両側対称に膨らませます": "Drag the middle round handle up to swell both sides equally",
  "中心軸の右側をクリックしてポイントを追加し、くびれを作ります":
    "Click the right part of the center line to add a point and make a waist",
  "中心軸の左側にもポイントを追加し、Alt＋ドラッグで片側だけ広げます":
    "Add a point on the left too, and Alt+drag to widen only one side",
  "緑の曲線シェイプをクリックして中心軸を抽出し、中央を膨らませます":
    "Click the green curved shape to find its center line, then swell the middle",
  "オレンジの縦棒の中央区間だけをドラッグして選択し、部分的に膨らませます":
    "Drag along just the middle of the orange bar to select it, then swell that part",
  "緑のシェイプで A＋D（絶対距離プロポーショナル）を使って頂点を動かし、幅軸が追従することを確認します":
    "Move a point of the green shape with A and D (proportional by distance) and see the center line follow",

  "図形を Part にして使い回す": "Reuse shapes as Parts",
  "オレンジの図形と円を囲み、`Ctrl+K`を押します。2つが1つのPartになり、左下のPartsに表示されます。": "Drag around the orange shape and the circle and press `Ctrl+K`. They become a Part and appear under Parts at the lower left.",
  "`Alt`＋ドラッグか、Partsからのドラッグでコピーを作ります。大きさや向き、反転、色の変更はそのコピーだけに残ります。": "`Alt`+drag, or drag from Parts, to add copies. Size, direction, flips, and color stay with each copy.",
  "コピーをダブルクリックして`A`で点を動かします。紫に光ったコピーも同時に変わります。`Esc`で編集を終えます。": "Double-click to go inside and move points with `A`. The copies glowing purple change at the same time. Press `Esc` to leave.",
  "右のMake uniqueで、選んだコピーを別のPartにします。Detachか`Ctrl+Shift+K`で通常の図形に戻せます。": "Make unique on the right splits a copy into its own Part. Detach (`Ctrl+Shift+K`) turns it back into ordinary shapes.",
  "図形を選んでCtrl+Kを押すと、その場でPartになります。": "Select shapes and press Ctrl + K to turn them into a Part",
  "Altを押しながらドラッグすると、元の図形と連動するコピーができます。": "Hold Alt and drag to make a linked copy",
  "反転や色の変更は、選んだコピーだけに残ります。": "Flips and colors stay with that copy",
  "Partsからドラッグしてもコピーを置けます。": "You can also drag one in from Parts",
  "コピーをダブルクリックして点を動かすと、すべてのコピーが変わります。": "Double-click to go inside and move a point. Every copy changes",
  "Ctrl+Zを1回押すと、すべてのコピーが元に戻ります。": "One Ctrl + Z restores every copy",
  "Make uniqueで、選んだコピーだけを別のPartにします。": "Make unique splits just this copy into its own Part",
  "Reset colorsで元のPartと同じ色に戻します。": "Reset colors goes back to the Part's colors",
  "Ctrl+Shift+Kで連動を外し、通常の図形に戻します。": "Ctrl + Shift + K unlinks it and makes ordinary shapes again",

  "アンカーの種類": "Kinds of points",
  "点をクリックして、右の Corner、Smooth、Symmetric、Auto を押します。点の形が変わります。":
    "Click a point and press Corner, Smooth, Symmetric, or Auto on the right. The point's marker changes.",
  "それぞれの点のハンドルをドラッグし、反対側の動き方を見比べます。":
    "Drag a handle of each point and compare how the opposite side moves.",
  "Auto の点の隣の点を動かすと、ハンドルが自動で追従します。":
    "Move a point next to an Auto point and its handles follow automatically.",
  "種類を選んでいない点の `Alt`＋ドラッグは、片側だけを曲げて Corner にします。":
    "`Alt`+drag a point with no kind chosen to bend only one side and make it a Corner.",

  "カーブの張り": "Curve tension",
  "カーブにポインターを重ねます。ハンドルの先を結ぶ緑の線が出ます。":
    "Point at the curve. A green line appears between the ends of the handles.",
  "緑の線をドラッグします。両端の点とハンドルの向きは変わりません。":
    "Drag the green line. The end points and the directions of the handles stay the same.",
  "緑の線をダブルクリックすると、左右の張りが同じになります。":
    "Double-click the green line to make the tension equal on both sides.",
  "曲線の両端を選ぶと、右の Tension A と B を数値で変えられます。":
    "Select both ends of a curve to set Tension A and B as numbers in the right panel.",

  "点を動かして G2 にする": "Move points to reach G2",
  "図形をクリックで選び、`A` で Direct selection に切り替えます。`K` を押すと曲率が見えます。":
    "Click the shape to select it, then press `A` for Direct selection. Press `K` to see the curvature.",
  "`Y` を押します。黄色い輪の点が少し動き、緑の G2 になります。":
    "Press `Y`. The points with yellow rings move slightly and become green, meaning G2.",
  "点を選んで `Y` を押すと、その点だけが動きます。角は動きません。":
    "Select a point and press `Y` to move only that one. Corners do not move.",
  "動かしたあとに固定したいときは、点を選んで `L` を押します。":
    "To lock a point afterwards, select it and press `L`.",

  "パスを開いて、つなぐ": "Open and join paths",
  "点を1つ選んで `C` を押します。同じ場所で2つの端に分かれます。":
    "Select one point and press `C`. It splits into two ends in the same place.",
  "端をドラッグして離します。塗りは残り、閉じていない部分が点線になります。":
    "Drag an end away. The fill remains and the open part is shown as a dotted line.",
  "`Ctrl+J` で両端を直線でつなぎます。": "Press `Ctrl+J` to join the two ends with a straight line.",

  "必要なときだけ調べる": "Check only when you need to",
  "`N` を押します。押すまでは何も調べません。": "Press `N`. Nothing is checked until you do.",
  "右の一覧の行をクリックすると、その場所へ移動します。Next で順に見られます。":
    "Click a row in the list on the right to go to that spot. Next steps through them in order.",
  "Fix はその場所だけを直します。わざと作った形なら Keep を押します。":
    "Fix repairs only that spot. Press Keep if you made it that way on purpose.",
  "点を動かすと印が消えます。`N` でもう一度調べます。`Esc` で閉じます。":
    "The marks disappear when you move a point. Press `N` to check again and `Esc` to close.",

  "点を動かしても残る数値": "Numbers that survive moving points",
  "星をクリックで選び、`A` で Direct selection に切り替えて、先端を1つドラッグします。":
    "Click the star to select it, press `A` for Direct selection, and drag one of its tips.",
  "`V` で Select に戻り、右の Inner や Count を変えます。動かした先端はそのまま残ります。":
    "Press `V` to return to Select and change Inner or Count on the right. The tip you moved stays where it is.",
  "Count を 3 まで減らすと、角がなくなった編集は保留になります。8 に戻すと復活します。":
    "Lower Count to 3 and edits to corners that no longer exist wait. Set it back to 8 and they return.",
  "Reset edits で元の形に、Make path で通常のパスになります。":
    "Reset edits restores the original shape. Make path turns it into an ordinary path.",

  "線を交点まで消す": "Erase lines up to a crossing",
  "すべての線をドラッグで囲んで選び、`Shift+M` で Shape builder に切り替えます。":
    "Drag around all the lines to select them, then press `Shift+M` for Shape builder.",
  "`Alt` を押しながら線に重ねると、消える部分が赤くなります。":
    "Hold `Alt` and point at a line. The part that will be erased turns red.",
  "`Alt`＋クリックで消し、`Alt`＋ドラッグでなぞった部分をまとめて消します。":
    "`Alt`+click erases it. `Alt`+drag erases every part you pass over.",
  "右の輪も同じように、交点までの一部だけを消せます。":
    "You can erase just part of the ring on the right, up to its crossings, in the same way.",

  "回した交点を滑らかにする": "Smooth a crossing after turning it",
  "下の輪をドラッグして回します。": "Drag the lower loop to turn it.",
  "右の Smooth を押すと、交点の折れがなくなります。Corner で戻ります。":
    "Press Smooth on the right to remove the bend at the crossing. Corner brings it back.",
  "Angle をドラッグするか、ダブルクリックで数値を入力します。角度は元の形から数えます。":
    "Drag Angle, or double-click it and type a number. The angle is measured from the original shape.",

  "等幅と等間隔": "Equal widths and spacing",
  "青い3本を `Shift`＋クリックで選び、右の Relations で Equal width と Equal spacing を押します。":
    "`Shift`+click the three blue bars, then press Equal width and Equal spacing under Relations on the right.",
  "1本の幅を変えると、ほかの2本も線の中心を保ったまま同じ太さになります。":
    "Change the width of one bar. The other two match it and keep their centers.",
  "キャンバスの「=」を押すと、その線だけ連動から外れます。": "Press “=” on the canvas to unlink just that bar.",
  "H の形をクリックで選び、`A` を2回押してすべての点を選びます。Equal width を押すと、縦の2本がそろいます。":
    "Click the H to select it and press `A` twice to select every point. Press Equal width to match its two vertical strokes.",

  "図形をつなぐ関係": "Relations between shapes",
  "線と円を `Shift`＋クリックで選び、Relations で Tangent を押します。付けられない関係は薄く表示されます。":
    "`Shift`+click the line and the circle, then press Tangent under Relations. Relations you cannot use are dimmed.",
  "2本の線を `Shift`＋クリックで選び、Parallel と Distance を押します。":
    "`Shift`+click the two lines, then press Parallel and Distance.",
  "上の線を選び、`A` で端を動かすと、円は線に接したまま、下の線は平行のまま付いてきます。":
    "Select the upper line and move an end with `A`. The circle stays touching it and the lower line stays parallel.",
  "一覧の Remove か、キャンバスの記号で外せます。":
    "Remove a relation with Remove in the list or with its symbol on the canvas.",

  "関係の強さと競合": "Strength of relations and conflicts",
  "緑と紫の四角を `Shift`＋クリックで選んで Distance、紫だけを選んで Fixed を付けます。":
    "`Shift`+click the green and purple squares and add Distance. Then select only the purple one and add Fixed.",
  "緑を動かそうとしても動かず、ぶつかった関係が赤くなります。":
    "Try to move the green square. It stays put and the conflicting relations turn red.",
  "赤い関係を Soft にすると、緑を動かせます。Guide は見せるだけ、Off は一時停止です。":
    "Set a red relation to Soft and the green square can move. Guide only shows a relation, and Off pauses it.",

  "対称を作る・軸を動かす": "Create symmetry and move its axis",
  "青い形をクリックで選び、右の Symmetry で Mirror を押します。":
    "Click the blue shape to select it, then press Mirror under Symmetry on the right.",
  "形の左右にポインターを重ねると、残る側と結果が紫で見えます。クリックで決まります。":
    "Point at the left or right side to see in purple which side stays and the result. Click to confirm.",
  "軸の両端のひし形をドラッグすると、残した側は動かず、幅が変わります。":
    "Drag the diamonds at the ends of the axis. The side you kept stays put and the width changes.",
  "上下にポインターを重ねると、上下対称になります。": "Point at the top or bottom to mirror it vertically instead.",

  "放射状の対称": "Radial symmetry",
  "オレンジの形をクリックで選び、Symmetry で Radial を押します。":
    "Click the orange shape to select it, then press Radial under Symmetry.",
  "ポインターの向きにある1枚が全体に広がります。クリックで決まります。":
    "The petal in the pointer's direction repeats all the way around. Click to confirm.",
  "`A` で Direct selection に切り替えて、どの1枚の点を動かしても、全部が同じように変わります。":
    "Press `A` for Direct selection and move a point on any petal. They all change in the same way.",
  "Count を左右にドラッグすると、枚数が変わります。": "Drag Count left and right to change the number of petals.",

  "形のバリエーションを比較": "Compare variations of a shape",
  "`Shift+G`を押すと、元の星が左上に移り、画面の下半分に候補が並びます。": "Press `Shift+G`. The original moves to the upper left and variations appear below.",
  "`X`と`Y`の項目名をクリックして、各軸で変える項目を選びます。−と+で候補の間隔を調整します。": "Click the `X` and `Y` names to change what each axis varies. Use − and + to change the step.",
  "残したい候補をクリックし、`Enter`で追加します。`Esc`で元の画面に戻ります。": "Click the variations to keep and press `Enter` to add them. Press `Esc` to go back.",

  "ベジェ曲線の編集": "Edit a Bézier curve",
  "四角い点や丸いハンドルをドラッグします。": "Drag the square points and round handles.",
  "`Esc` で取り消し、確定後は `Ctrl+Z` で元に戻します。": "`Esc` cancels. Use `Ctrl+Z` to undo afterwards.",

  "ペンで描いて範囲選択": "Draw with the pen and select an area",
  "`P`でPenに切り替えます。クリックやドラッグで点をつなぎ、`Enter`で線を確定します。": "Press `P` for Pen, click and drag several times, and press `Enter` to finish the line.",
  "`A`でDirect selectionに切り替え、点を囲んでドラッグします。": "Press `A` for Direct selection. Marquee the anchors and drag them.",

  "Symbol studies で図形を編集する": "Edit shapes in Symbol studies",
  "Bloom をクリックで選び、金色の点を動かして内径を変えます。外の青い点で回転します。":
    "Click Bloom to select it and move the gold point to change the inner radius. The blue point outside turns it.",
  "`R` で矩形を描き、`Shift` を押しながら選択を追加します。":
    "Press `R` and draw a rectangle, then hold `Shift` to add to the selection.",

  "文字を入力して形にする": "Type text and shape it",
  "`T` を押してキャンバスをクリックし、日本語入力をオンにして文字を入力します。変換中の文字も書体の形で出ます。`Enter` で改行し、日本語入力をオフにすると英字も続けて打てます。":
    "Press `T`, click the canvas, and type. With a Japanese keyboard, text you are still converting also appears in the font. `Enter` starts a new line, and you can mix Japanese and English.",
  "`Esc` で確定します。確定した文字は `Ctrl+Z` 1回で消え、`Ctrl+Shift+Z` で戻ります。":
    "Press `Esc` to finish. A single `Ctrl+Z` removes the finished text, and `Ctrl+Shift+Z` brings it back.",
  "右の書体名のボタンで一覧を開き、ゴシック体や明朝体を選びます。Size や Tracking の数値をドラッグし、Tight kana を切り替えます。":
    "Click the font name in the right panel to open the list, and choose a Gothic (sans serif) or Mincho (serif) font. Drag the Size and Tracking numbers, and switch Tight kana on and off.",
  "文字をダブルクリックして、もう一度編集します。文字の間に文字カーソルを置き、`Alt+←` か `Alt+→` で字間を調整します。":
    "Double-click the text to edit it again. Put the cursor between two letters and adjust the space with `Alt+←` or `Alt+→`.",
  "`Esc` で確定し、Split letters で1文字ずつに分けます。Make path を押すと普通のパスになり、`A` で点を編集できます。":
    "Press `Esc` to finish, then use Split letters to separate every letter. Make path turns the text into an ordinary path whose points you can edit with `A`.",
  "変換中の文字も、選んだ書体の形で表示されます":
    "Text you are still converting also appears in the chosen font",
  "入力した文字は、1回の Undo で戻ります": "One Undo takes back the text you typed",
  "書体、大きさ、字間を変えても、文字のままです":
    "It stays text when you change the font, size, or spacing",
  "ダブルクリックで続きを編集します": "Double-click to continue editing",
  "Effects は文字を変えても残ります": "Effects stay when you change the text",

  "文字の骨格を動かして作字する": "Design letters by moving their skeleton",
  "`T` を押してキャンバスをクリックし、「木の口」と入力して `Esc` で確定します。":
    "Press `T`, click the canvas, type a few letters, and press `Esc` to finish. The demo uses three Japanese characters.",
  "右の Text にある Skeleton を押します。見た目は変わらず、右に Skeleton の数値が出ます。":
    "Click Skeleton under Text in the right panel. The letters look the same, and the Skeleton numbers appear in the panel.",
  "Vertical と Horizontal で縦画と横画の太さを、Harai、Hane、Uroko で端の形を変えます。0% が元の書体の形です。":
    "Change the thickness of vertical and horizontal strokes with Vertical and Horizontal, and the stroke endings with Harai (sweep), Hane (hook), and Uroko (triangular serif). 0% is the original shape.",
  "`A` で骨格の点を出し、余白からドラッグで囲んで選び、`Shift+↓` で動かします。輪郭が骨格に付いてきます。":
    "Press `A` to show the skeleton points, drag from empty space around some of them, and move them with `Shift+↓`. The outline follows the skeleton.",
  "Skeleton を付けても、見た目は元の書体のままです":
    "Adding Skeleton leaves the letters looking exactly like the original font",
  "縦画と横画の太さ、払い、ハネ、ウロコを別々に変えます":
    "Change the vertical strokes, horizontal strokes, sweeps, hooks, and serifs separately",
  "A で骨格の点を囲んで選び、下へ動かします":
    "Press A, drag around skeleton points to select them, and move them down",

  "うろこを画から切り離して使い回す": "Separate serifs from strokes and reuse them",
  "`T` を押してキャンバスをクリックし、右の書体名のボタンで明朝体を選びます。「三十口」と入力して `Esc` で確定します。":
    "Press `T`, click the canvas, and choose a Mincho font with the font name button in the right panel. Type some Japanese characters and press `Esc` to finish. The demo uses three.",
  "右の Text にある Separate uroko を押します。見た目は変わらず、画とうろこが別の図形になります。":
    "Click Separate uroko under Text in the right panel. The letters look the same, but the strokes and their triangular serifs (uroko) are now separate shapes.",
  "画をダブルクリックして画だけを選び、下へドラッグします。飾りのない形として編集できます。":
    "Double-click a stroke to select just the strokes, and drag them down. You can edit them as plain shapes.",
  "`Esc` で外に出ます。うろこを2回ダブルクリックして中に入り、`A` で点を動かします。同じ形のうろこがすべて変わります。":
    "Press `Esc` to go back out. Double-click a serif twice to go inside it, press `A`, and move its points. Every serif of the same shape changes.",
  "`V` を押し、`Esc` を繰り返して外に出ます。`R` で画を描き、左下の Parts からうろこをドラッグして付けます。":
    "Press `V`, then press `Esc` until you are back outside. Press `R` and draw a stroke, then drag a serif onto it from Parts at the bottom left.",
  "Separate uroko を押しても、見た目は変わりません":
    "Separate uroko does not change how the letters look",
  "ダブルクリックで画だけを選び、下へ動かします。うろこのない形が残ります":
    "Double-click to select just the strokes and move them down. They have no serifs",
  "うろこの中に入り、頂点を動かします。同じ形のうろこがすべて変わります":
    "Go inside a serif and move its top point. Every serif of the same shape changes",
  "Parts のうろこを、新しく描いた画に付けます": "Add a serif from Parts to a newly drawn stroke",

  // ---- 編集エンジンの通知 ----
  "Pathfinder には図形が2つ必要です": "Pathfinder needs two shapes",
  "Pathfinder の元の図形がありません": "The original shapes for Pathfinder are missing",
  "Pathfinder の設定が正しくありません": "The Pathfinder settings are not valid",
  "対応していない K-SG のバージョンか、図形が多すぎます": "This K-SG version is not supported, or there are too many shapes",
  "図形 #{} のデータが正しくありません": "The data for shape #{} is not valid",
  "フレームかグループのデータが正しくありません": "The frame or group data is not valid",
  "開いたパスの端の点を2つか、開いたパスを2本選択してください": "Select two end points of open paths, or two open paths",
  "パスを選び、両側に線がある点を選択してください": "Select a path, then a point with a line on both sides",
  "片側以上が曲線の接続点を選択してください": "Select a point with a curve on at least one side",
  "G2 でつなげませんでした": "It could not be joined with G2",
  "先にパスを1つ選択してください": "Select one path first",
  "同じパスのハンドルを2つ選択してください": "Select two handles of the same path",
  "このハンドルは回せません": "This handle cannot be turned",
  "ハンドルの角度はすでにそろっています": "The handles already match",
  "この2つの端はつなげません": "These two ends cannot be joined",
  "このパスは閉じられません": "This path cannot be closed",
  "先に Pathfinder を Release してから結合してください": "Release Pathfinder before joining",
  "先に Effects、Serif、Min width を Expand してから結合してください":
    "Expand Effects, Serif, and Min width before joining",
  "端のある開いたパスを2つ選択してください": "Select two open paths",
  "これらのパスは結合できません": "These paths cannot be joined",
  "同じフレーム内の開いたパスを1本か2本選択してください": "Select one or two open paths in the same frame",
  "先に図形を選択してください": "Select a shape first",
  "先に Release mask でマスクを外してください": "Remove the mask with Release mask first",
  "図形を2つ以上選択してください": "Select at least two shapes",
  "同じフレーム内の図形を選択してください": "Select shapes in the same frame",
  "先に、選択した図形すべてに塗りか線を設定してください": "Give every selected shape a fill or stroke first",
  "先に、既存の演算を Release してください": "Release the existing operation first",
  "先に図形を1つ選択してください": "Select one shape first",
  "この形は対称にできません": "This shape cannot be made symmetrical",
  "形が複雑すぎて、変更できません": "The shape is too complex to change",
  "両側に線がある点を選択してください": "Select a point with a line on both sides",
  "曲線をクリックするか、曲線の両端の点を選択してください": "Click a curve, or select the points at both of its ends",
  "左右の張りはすでにそろっています": "The tension is already equal on both sides",
  "動かせる接続点がありません   ·   角、直線の端、曲がる向きが変わる点は変更しません":
    "There are no points to move   ·   Corners, ends of straight lines, and points where the curve changes direction stay as they are",
  "切り開く点を1つ選択してください": "Select one point to open",
  "先に Serif を Expand してください": "Expand Serif first",
  "このパスはすでに開いています": "This path is already open",
  "図形が変わっています   ·   もう一度 Inspect を押してください": "The shape has changed   ·   Press Inspect again",
  "この場所は自動で直せません   ·   点を動かすか、Keep で一覧から外してください":
    "This spot cannot be fixed automatically   ·   Move the points, or press Keep to take it off the list",
  "点を編集した基本シェイプを選択してください": "Select a basic shape whose points you have edited",
  "先に、フレーム以外の図形を選択してください": "Select a shape other than a frame first",
  "Effects の構成が同じ図形だけを選択してください": "Select only shapes with the same set of Effects",
  "これ以上は動かせません": "It cannot move any further",
  "選択した図形に Effects、Serif、Min width がありません": "The selected shapes have no Effects, Serif, or Min width",
  "Effects は1つの図形に16個までです": "A shape can have up to 16 Effects",
  "この図形には Effects をかけられません": "Effects cannot be applied to this shape",
  "形が複雑すぎて、パスに変換できません": "The shape is too complex to turn into a path",
  "フレームの中に反転する図形がありません": "The frame has no shapes to flip",
  "先に図形を2つ以上選択してください": "Select at least two shapes first",
  "フレームはまとめられません": "Frames cannot be grouped",
  "Blend には図形を2つ選択してください": "Select two shapes for Blend",
  "切り抜く図形と、その手前に置いたマスク用の図形を選択してください":
    "Select the shapes to mask and a mask shape placed in front of them",
  "一番手前にはグループではなく、マスク用の図形を1つ置いてください": "Put a single mask shape in front, not a group",
  "先に、マスク用の図形の Pathfinder を Release してください": "Release Pathfinder on the mask shape first",
  "マスク用の図形は、先に Release mask で外してください": "Take the mask shape out with Release mask first",
  "先にグループを選択してください": "Select a group first",
  "先にマスクした図形を選択してください": "Select masked shapes first",
  "すでに Metaball です。右の Reach で調整できます": "This is already a metaball. Adjust it with Reach on the right",
  "先に、塗りか線のある図形を選択してください": "Select shapes with a fill or stroke first",
  "先に Metaball の図形を選択してください": "Select a metaball first",
  "形がないため、パスにできません": "There is no shape to turn into a path",
  "先にハンドルか点を選択してください": "Select a handle or point first",
  "選択した点にハンドルがありません   ·   点を Alt＋ドラッグすると引き出せます":
    "The selected point has no handles   ·   Alt+drag the point to pull them out",
  "この点にハンドルがありません   ·   回すには点を2つ以上選択してください":
    "This point has no handles   ·   Select at least two points to turn them",
  "すでに Blend です。右の Weight で調整できます": "This is already a blend. Adjust it with Weight on the right",
  "2つの図形の輪郭数か頂点数が一致しません（{na}点 / {nb}点）。Points の Count で頂点数をそろえてから試してください":
    "The two shapes have different numbers of outlines or points ({na} / {nb}). Match them with Count under Points and try again",
  "先に Blend の図形を選択してください": "Select a blend first",
  "元の図形が2つそろっていません": "One of the two original shapes is missing",
  "2つの図形の輪郭数か頂点数が一致しません": "The two shapes have different numbers of outlines or points",
  "形がないため、展開できません": "There is no shape to expand",
  "先に、線のある図形を選択してください": "Select a shape with a stroke first",
  "先に Pathfinder を Release してください": "Release Pathfinder first",
  "線が細すぎて、シェイプに変換できません": "The stroke is too thin to turn into a shape",
  "コピーの形はここでは変えられません   ·   ダブルクリックで中に入ると全部のコピーが変わり、Detach で連動を外せます":
    "A copy cannot be reshaped here   ·   Double-click to go inside and change every copy, or unlink it with Detach",
  "フレームは Part にできません": "A frame cannot become a Part",
  "Part の中に Part は作れません   ·   Detach で連動を外すか、Make unique で別の Part に分けてください":
    "A Part cannot contain another Part   ·   Unlink it with Detach, or split it off with Make unique",
  "この図形は Part にできません": "This shape cannot become a Part",
  "先に Part のコピーを選択してください": "Select a copy of a Part first",
  "ほかに連動しているコピーがありません": "There are no other linked copies",
  "このコピーだけの色や線はありません": "This copy has no colors or strokes of its own",
  "使われている Part は消せません": "A Part that is in use cannot be deleted",
  "先にパスを選択してください": "Select a path first",
  "点が多すぎて、一度に減らせません": "There are too many points to reduce at once",
  "減らせる点がありません   ·   さらに減らすには Count を下げてください":
    "There are no points to remove   ·   Lower Count to reduce them further",
  "幅を調整する領域を選んでください": "Choose a region whose width you want to adjust",
  "幅ポイントはこれ以上追加できません": "No more width points can be added",
  "削除する幅領域を選んでください": "Choose a width region to remove",
  "リセットする幅領域を選んでください": "Choose a width region to reset",
  "この関係はもうありません": "This relation no longer exists",
  "この選択には付けられない関係です": "This relation cannot be used with this selection",
  "この形には関係を付けられません": "Relations cannot be added to this shape",
  "ほかの関係と両立しません。赤い関係を外すか、Soft にしてください":
    "It conflicts with another relation. Remove a red relation or set it to Soft",
  "Serif は1つの図形に256個までです": "A shape can have up to 256 serifs",
  "この辺には Serif を付けられません": "A serif cannot be added to this edge",
  "先に辺をクリックして選択してください": "Click an edge to select it first",
  "先に、Serif の付いた辺をクリックしてください": "Click an edge with a serif first",
  "曲線が始まる位置は回せません   ·   S か G で動かせます":
    "The start of the curve cannot be turned   ·   Move it with S or G",
  "点が角と重なっています   ·   G かドラッグで動かせます": "The point is on a corner   ·   Move it with G or by dragging",
  "この辺は、両隣の辺の向きを保ったまま傾けられません   ·   R ならそのまま回せます":
    "This edge cannot be slanted without changing its neighbors' directions   ·   R turns the edge itself",
  "先端が見つかりません   ·   隣り合う2点を選ぶか、曲線にポインターを重ねてください":
    "No tip was found   ·   Select two neighboring points, or point at a curve",
  "ここには点を追加できません": "A point cannot be added here",
  "点が多すぎて、シェイプ形成を使えません": "There are too many points to use Shape builder",
  "先に Effects、Serif、Min width を Expand してください": "Expand Effects, Serif, and Min width first",
  "分割できる交点がありません": "There are no crossings to split at",
  "図形を1つ選んでください": "Select one shape",
  "グループに入っていない表示中の図形を選んでください": "Select a visible shape that is not in a group",
  "元の図形が変わりました。もう一度開いてください": "The original shape has changed. Open the grid again",
  "残す候補を選んでください": "Choose the variations to keep",
  "候補を追加できませんでした": "The variations could not be added",
  "グループのデータが正しくありません": "The group data is not valid",
  "Part のデータが正しくありません": "The Part data is not valid",
  "図形の関係のデータが正しくありません": "The relation data is not valid",
  "先にフレームを作成してください": "Create a frame first",
  "フレームを選択してください": "Select a frame",
  "図形かフレームを選択してください": "Select a shape or frame",
  "SVG の数値が正しくありません: {s}": "The SVG contains a number that is not valid: {s}",
  "対応していない塗りの指定です: {s}": "This fill is not supported: {s}",
  "対応していない SVG の不透明度です": "This SVG opacity is not supported",
  "SVG の入れ子が深すぎます": "The SVG is nested too deeply",
  "対応していない線端です": "This line cap is not supported",
  "対応していない線の結合です": "This line join is not supported",
  "対応していない SVG の属性です: {other}": "This SVG attribute is not supported: {other}",
  "clip-path の参照先がありません": "The clip-path refers to something that is missing",
  "図形が1つだけの clipPath に対応しています": "Only a clipPath with a single shape is supported",
  "対応していない clipPath です": "This clipPath is not supported",
  "入れ子の svg 要素には対応していません": "Nested svg elements are not supported",
  "パスのデータがありません": "The path has no data",
  "縦横で半径が違う角丸には対応していません":
    "Rounded corners with different horizontal and vertical radii are not supported",
  "SVG の点のデータが正しくありません": "The SVG point data is not valid",
  "対応していない SVG の要素です: {tag}": "This SVG element is not supported: {tag}",
  "対応していない SVG の子要素があります": "The SVG contains a child element that is not supported",
  "SVG のパスが正しくありません": "The SVG path is not valid",
  "パスの大きさが正しくありません": "The size of the path is not valid",
  "svg 要素で始まるファイルではありません": "The file does not start with an svg element",
  "SVG に図形がありません": "The SVG has no shapes",
  "viewBox が正しくありません": "The viewBox is not valid",
  "この向きでは切り口の数が合いません   ·   ポインターを別の向きへ動かしてください":
    "The cuts do not match in this direction   ·   Move the pointer to another direction",
  "この側には線がありません   ·   ポインターを反対側へ動かしてください":
    "There are no lines on this side   ·   Move the pointer to the other side",
  "候補を開き直してください": "Open the variations again",
  "図形を選択してください": "Select a shape",
  "項目を選び直してください": "Choose the item again",
  "種類を選んでください": "Choose a kind",
  "先に、基準にするハンドルをクリックしてください": "Click the handle to use as the reference first",
  "別のハンドルにポインターを重ねるか、Shift＋クリックしてください": "Point at another handle, or Shift+click it",
  "関係を選び直してください": "Choose the relation again",
  "効果を選択してください": "Choose an effect",
  "閉じた図形の上でドラッグしてください": "Drag over a closed shape",
  "選択を確認してください": "Check your selection",
  "この文字の書体が見つかりません。別の書体を選ぶと編集できます。形はそのまま使えます":
    "The font of this text was not found. Choose another font to edit it. The shapes still work",
  "この文字には形がありません": "This text has no shapes",
  "文字が多すぎます。いくつかに分けてください": "There is too much text. Split it into parts",
  "この書体は読み込めません": "This font cannot be loaded",
  "輪郭のない書体は使えません": "Fonts without outlines cannot be used",
  "文字を選択してください": "Select some text",
  "文字を1つ選択してください": "Select one text object",
  "2文字以上の文字を選択してください": "Select text with two or more letters",
  "文字と文字の間に文字カーソルを置いてください": "Put the cursor between two letters",
  "すべての文字を表示できる書体を選択してください": "Choose a font that has every letter in the text",
  "Skeleton は一度に16字形までです": "Skeleton works on up to 16 glyphs at a time",
  "骨格を抽出できませんでした": "The skeleton could not be found",
  "文字か、文字から作ったパスを選択してください": "Select text, or a path made from text",
  "Part の中では分けられません   ·   Detach で連動を外してください":
    "This does not work inside a Part   ·   Use Detach to unlink it",
  "うろこが見つかりません   ·   明朝体の文字を選択してください":
    "No uroko (triangular serifs) were found   ·   Select text in a Mincho font",
  "この図形は分けられません": "This shape cannot be separated",
  // ---- 装飾（デスクトップ版の Ornament） ----
  "編集するブラシがありません": "There is no brush to edit",
  "編集する Branch がありません": "There is no Branch to edit",
  "この図形はブラシの形にできません": "This shape cannot be part of a brush",
  "枝のパスは消せません": "The path of the branch cannot be deleted",
  "この形は Branch にできません": "This shape cannot be a Branch",
  "ブラシには、塗りか線のある図形が1つ以上必要です": "A brush needs at least one shape with a fill or a stroke",
  "このコピーの形はブラシと同じです": "This copy has the same shape as the brush",
  "先に、ブラシのコピーを1つ選択してください": "Select one copy of the brush first",
  "この装飾はもうありません": "This ornament no longer exists",
  "この設定にはできません": "This setting is not possible",
  "装飾は1つのパスに24個までです": "A path can have up to 24 ornaments",
  "先に、装飾するパスを選択してください": "Select the path to decorate first",
  "選択した図形に装飾がありません": "The selected shape has no ornaments",
  "図形が多くなりすぎます。Count か Spacing を変えてください": "This would make too many shapes. Change Count or Spacing",
  "選択した図形に Live symmetry がありません": "The selected shape has no Live symmetry",
  "この図形の対称は解除できません": "The symmetry of this shape cannot be released",
  "先に、ブラシにする図形を選択してください": "Select the shapes to turn into a brush first",
  "この図形はブラシにできません。塗りか線のある図形を選択してください":
    "This shape cannot be a brush. Select a shape with a fill or a stroke",
  "図形が複雑すぎて、ブラシにできません": "The shapes are too complex to be a brush",
  "このブラシは保存できません": "This brush cannot be saved",
  "このブラシはもうありません": "This brush no longer exists",
  "名前を入力してください": "Enter a name",
  "このブラシは使われています。先に装飾を消すか、別のブラシに替えてください":
    "This brush is in use. Remove its ornaments or change them to another brush first",
  "ブラシのデータが正しくありません": "The data of the brush is not valid",
  "装飾に使うブラシがありません": "A brush used by an ornament is missing",
  "K-SG のブラシのファイルではありません": "This is not a K-SG brush file",
  "ブラシのファイルのデータが正しくありません": "The data of the brush file is not valid",
  "パネルの配置のファイルではありません": "This is not a file with the layout of panels",
  "パネルの配置のファイルのデータが正しくありません": "The data of the panel layout file is not valid",
  "ブラシは1000個まで保存できます": "Up to 1000 brushes can be saved",
  // Tool tutorials
  "星を選び、ホイールを回して拡大・縮小します。`F`で星にフォーカスし、`Home`で全体を表示します。`0`、`+`、`-`も試せます。": "Select the star and zoom with the wheel. Press `F` to focus on the star and `Home` to fit everything. Try `0`, `+` and `-` too.",
  "星の内径は金色の点、回転は外側の青い点で調整します。カードを選び、角の外側を`Shift`＋ドラッグすると15°ずつ回ります。`Ctrl+Z`で戻します。": "Use the gold control for the inner radius and the outer blue control to rotate. Drag outside a corner with `Shift` for 15° steps, then undo with `Ctrl+Z`.",
  "余白からドラッグして星とカードを囲みます。`Shift`で選択を追加できます。選んだ図形はまとめて回せます。ドラッグ中は`Esc`で取り消せます。": "Drag over both shapes from empty space. Add to the selection with `Shift` and rotate together. Cancel a drag with `Esc`.",
  "図形の左右か上下にポインターを置き、`O`で反転します。`Shift+O`ならもう一方の軸で反転します。同じキーを再度押すと元に戻ります。`A`で点を編集中も使えます。": "Place the pointer beside or above the selection and press `O` to flip. Use `Shift+O` for the other axis. Repeat to restore. This also works while editing points with `A`.",
  "`Alt`を押しながら星をカードまでドラッグして複製します。フレームも余白を選んで同じように複製できます。": "Hold `Alt` and drag the star onto the card to copy it. Select a frame margin to duplicate a frame the same way.",
  "`R`で矩形、`E`で楕円を描きます。ドラッグ中に`Alt`を押すと、中心から描けます。": "Draw a rectangle with `R` or an ellipse with `E`. Hold `Alt` during the drag to draw from the center.",
  "星とカードを配置する": "Arrange a star and a card",
  "点やハンドルをドラッグします。`D`を押すと隣の点も動きます。動かす範囲はホイールや`[`、`]`で調整します。": "Press `D` and drag a point or handle to move nearby points. Adjust the range with the wheel or `[` and `]`.",
  "青い円が大きいほど、その点は大きく動きます。対称な図形では反対側も動きます。": "Larger blue circles mean more movement. On symmetric shapes the opposite side follows too.",
  "丸いハンドルを1つ選び、別のハンドルにポインターを合わせます。`I`で平行に、`T`で直角にします。`Shift`＋クリックや範囲選択でハンドルを追加できます。": "Select a handle and hover another. Press `I` for parallel or `T` for perpendicular. Add handles with `Shift` or a marquee.",
  "上の点から左に伸びるハンドルを選びます。`S`で長さを変え、`G`で位置を動かします。": "Select the left handle of the top point. Scale with `S` or move with `G`.",
  "`R`を押すと、ハンドルが根元の点を中心に回ります。`Shift`を押しながら回すと15°ずつ動きます。": "Press `R` to rotate handles around their anchors. Hold `Shift` for 15° steps.",
  "点を`Alt`＋クリックするとハンドルが消えます。`Alt`＋ドラッグで片側を引き出せます。`A`で全点を選べば、まとめて操作できます。": "Use `Alt` and click to remove handles or `Alt` and drag to pull one out. Select all points with `A` to apply to all.",
  "上の点でCorner、Smooth、Symmetric、Autoを切り替えます。片方のハンドルや隣の点を動かし、反対側のハンドルの動きを比べます。": "Compare Corner, Smooth, Symmetric and Auto at the top. Watch the opposite handle and move a neighbor to see how Auto responds.",
  "左の曲線にポインターを合わせます。緑の線をドラッグすると、ハンドルの向きを保ったまま曲線の張りを変えられます。": "Hover the left curve and drag the green line to change tension without changing direction. Double-click to balance, then select both ends to adjust Tension A and B.",
  "下の点を選び、`C`でパスを開きます。片端を離すと隙間に点線が出て、塗りは残ります。`Ctrl+J`で両端を直線でつなぎます。": "Select the bottom anchor, split with `C`, pull one end away and join with `Ctrl+J`. A dotted edge preserves the fill while open.",
  "丸い端にポインターを合わせ、`E`で点を追加します。": "Hover a rounded tip and press `E` to add an anchor.",
  "`N`で輪郭を検査します。検査結果の一覧から項目を選ぶか、一覧のNextで問題のある箇所に移動します。": "Inspect the contour with `N`. Select an entry or press Next to locate an issue.",
  "PointsのSimplifyとCountで頂点を減らします。Countをドラッグして形を比べるか、ダブルクリックで数値を入力します。": "Reduce anchors with Simplify and Count under Points. Drag to compare or double-click to enter a value.",
  "輪郭を整えて検査する": "Refine and inspect a contour",
  "青い帯を選び、StrokeのAlignをInside、Center、Outsideの順に切り替えます。": "Select the blue bar and compare Inside, Center and Outside under Stroke Align.",
  "Widthで線の太さを決め、`Ctrl+Shift+O`で線をシェイプに変換します。`V`で塗りから引き離し、`A`で輪郭を確認します。": "Set Width, outline with `Ctrl+Shift+O`, separate it from the fill with `V`, and inspect the contour with `A`.",
  "緑の曲線でも幅を変えます。オレンジの縦棒をなぞると、その区間だけを滑らかに太くできます。": "Adjust the green curve the same way. Trace a section of the orange bar to widen just that span smoothly.",
  "線を輪郭に変えて太さを描き分ける": "Outline a stroke and sculpt its width",
  "交点を中心に下の輪を回します。`Shift`を押すと15°ずつ回ります。途中なら`Esc`、確定後は`Ctrl+Z`で戻します。": "Rotate the lower loop around the crossing. Snap by 15° with `Shift`, cancel with `Esc`, or undo with `Ctrl+Z`.",
  "`V`でSelectに戻り、`R`で上の輪に重なる矩形を描きます。": "Return to Select with `V`. Press `R` and draw a rectangle across the upper loop.",
  "小さな輪が付いた点が回転の中心です。もう一方のピンクの点を押すと中心が変わります。矩形をクリックすると、今度は矩形が回ります。": "The ring marks the pivot. Click the other pink point to switch pivots, then click the rectangle to rotate it instead.",
  "輪の交点を使って回す": "Rotate around intersections of a loop",
  "左の山を選び、`Shift`＋クリックで右の山を追加します。`Ctrl+G`でまとめると、どちらを動かしても両方の山が動きます。": "Select the outer slopes with `Shift`-click and group them with `Ctrl+G`. Move either mountain to move both.",
  "山をダブルクリックしてグループの中に入り、片方だけ動かします。`Esc`でグループに戻ります。": "Double-click to enter the group, move one mountain, then return with `Esc`.",
  "`Shift`＋クリックで草原を加え、`Ctrl+G`でグループを入れ子にします。Layersでグループの開閉や表示の切り替え、名前の変更ができます。": "Add the grass with `Shift`-click and nest with `Ctrl+G`. Expand, hide or rename groups in Layers.",
  "風景をまとめて円形に切り抜く": "Group a landscape and crop it to a circle",
  "図形の重なりや、線が自分自身と交わる部分をクリックして分けられます。`Ctrl+Z`で戻し、`Enter`ですべての交点を分割します。": "Click an overlap or self-intersection to split it. Undo with `Ctrl+Z` and split all crossings with `Enter`.",
  "帯の左端から中央までドラッグして、なぞった部分を合体します。途中で`Esc`を押すと取り消せます。": "Drag from the left of the band through the center to merge regions. Cancel a drag with `Esc`.",
  "`P`で帯を横切る線を2本描き、1本ずつ`Enter`で確定します。`V`で全体を囲み、`Shift+M`でShape builderに戻ります。": "Use `P` to draw two lines across the band. Finish each with `Enter`. Marquee everything with `V` and return with `Shift+M`.",
  "`Alt`を押しながら赤い区間をクリックすると、交点まで消えます。ドラッグで複数の区間をまとめて消せます。閉じた輪でも同じです。": "Hold `Alt` and click a red segment to erase up to the crossing. Drag to erase several segments, including parts of closed loops.",
  "星と帯でマークを作る": "Build a mark from a star and a band",
  "RoundとSquircleを切り替えて、つなぎ目を比べます。Smoothで曲線のなじみ方を調整します。": "Compare Round and Squircle on the same shape. Adjust the transitions with Smooth.",
  "つなぎ目を調整して仕上げる": "Shape and refine a metaball",
  "星を選び、金色のリングを`Shift`＋ドラッグすると、すべての角が丸くなります。リングを角に戻すと丸みが消えます。曲線の角やグループ、複数の図形にも使えます。": "Select the star and drag a gold ring. Use `Shift` to round all corners or drag back to reset. Curved corners, groups and multiple selections work too.",
  "Min widthを上げると、細い部分だけが太くなります。星の先や波の両端、細い枠やSerifにも使えます。Offで解除し、`Esc`で変更を取り消します。": "Use Min width to thicken only narrow areas such as star tips, tapered waves, thin frames and serifs. Use Off to disable or `Esc` to cancel a change.",
  "`Q`でCorner pinを付け、丸い点をドラッグします。`Shift`を押しながら動かすと左右対称か上下対称の台形になります。複数の図形もまとめて変形できます。`Esc`で終了します。": "Press `Q` for Corner pin. Drag freely or hold `Shift` for a symmetric trapezoid on either axis. You can transform multiple shapes together. Exit with `Esc`.",
  "+ Add effectからBendを選びます。Angleは−360°から360°まで調整できます。数値をドラッグするか、ダブルクリックして入力します。Verticalでは縦に曲がります。": "Add Bend from + Add effect. Angle ranges from −360 to 360°. Use Vertical to bend vertically. Drag or double-click values.",
  "Bendを外し、Bulgeに正の値と負の値を入れて膨らみを比べます。": "Remove Bend and compare positive and negative Bulge values.",
  "Pucker / Bloatで星を花の形に変えます。値をマイナスにすると辺がすぼまり、プラスにすると膨らみます。": "Turn the star into a flower with Pucker / Bloat. Negative values pull the sides in and positive values push them out.",
  "Repeatで横一列に並べたあと、放射状に切り替えます。Countで個数を、Radiusで半径を変えます。`A`で元の星を編集すると、すべてのコピーが変わります。": "Compare linear and radial Repeat, then adjust Count and Radius. Edit the original star with `A` to update all copies.",
  "Extrudeで立体感を出します。Angleで向き、Depthで奥行き、Shadeで側面の暗さを変えます。塗りの色を変えると側面の色も変わります。": "Add Extrude. Adjust direction with Angle, depth with Depth and shading with Shade. The sides follow the fill color.",
  "星を丸めて立体的な花を作る": "Round a star into a dimensional flower",
  "`S`で先端を伸ばします。点を選ぶと片側だけ、選ばないと両端が伸びます。": "Use `S` to stretch a selected tip or both tips if none is selected.",
  "右端を`R`で回して左端の傾きに近づけると、両端が平行にそろいます。`Ctrl`を押している間やSmart guidesがOffのときは吸着しません。": "Rotate the right edge with `R` to snap parallel to the left. Hold `Ctrl` or turn Smart guides off to bypass snapping.",
  "縦線の上端にCurlを付けます。Wrapで巻き具合を変えます。75%で4分の3周です。大きさはRadiusか中心の四角で調整します。": "Apply Curl to the top of the stem. Adjust Wrap for the turn and Radius or the center square for size. 75% makes three quarters of a circle.",
  "緑の点を中心に近づけると、渦の間隔が広がります。Logでも試せます。`Esc`で取り消します。": "Move the green point toward the center to widen the spacing. Try Log too. Cancel with `Esc`.",
  "線の両端を整えて渦巻きを添える": "Style the ends and add a spiral",
  "図形の左右にポインターを合わせ、残す側を選びます。上下に合わせると上下対称になります。ここでは左側をクリックして確定します。": "Preview each side, or hover above or below for vertical symmetry. Click on the left to keep that half.",
  "`A`で点やハンドルを動かすと、反対側も動きます。`Shift+B`で左右対称と点対称を切り替えます。別々の図形でも対になっていれば連動します。": "Move anchors or handles with `A` to edit the opposite side too. Cycle mirror and point symmetry with `Shift+B`. Matching separate shapes can follow each other too.",
  "Releaseで対称を解除し、同じ図形にRadialをかけます。花びらにしたい部分をクリックします。": "Release the symmetry on the blue shape and apply Radial to that same outline. Click the direction to use as a petal.",
  "鏡像から放射状の花を作る": "From a mirror image to a radial flower",
  "緑と青の四角を`Shift`＋クリックで選び、Equal widthを押して幅をそろえます。": "`Shift`+click the green and blue squares, then press Equal width.",
  "青と紫の四角を`Shift`＋クリックで選び、Equal widthの下のAdd selectedを押します。紫の四角があとから加わり、同じ幅になります。": "`Shift`+click the blue and purple squares, then press Add selected under Equal width. The purple square joins later and takes the same width.",
  "Layersには、図形の行に関係の記号が付き、下のRelationsと同じ色で対応します。「= W」をクリックすると、つながる3つを選べます。続けてEqual spacingを押し、間隔をそろえます。": "Rows of Layers show signs of their relations, in the same colors as Relations below. Click “= W” to select all three. Then press Equal spacing to even out the gaps.",
  "四角を1つ広げると、ほかの四角も中心を動かさずに同じ幅になります。右のEqual widthのWidthを横にドラッグするか、数値を入れても、3つの幅がまとめて変わります。": "Widen one square, and the others get the same width around their centers. Drag Width of Equal width on the right sideways, or type a number, to change all three at once.",
  "紫の四角だけを選び、Equal widthのTake out selectedを押すと、その四角だけが外れます。Removeでは関係そのものを解除します。": "Select only the purple square and press Take out selected under Equal width to let just that one go. Remove ends the whole relation.",
  "線と図形の関係を組み立てる": "Build relationships between lines and shapes",
  "複製した星を矢印キーで動かします。1回押すと1、`Shift`と一緒に押すと10ずつ動きます。": "Nudge the copy by 1 with an arrow key or by 10 while holding `Shift`.",
  "`V`でSelectに戻ります。複数のパスを囲むと、まとめて動かせます。": "Press `V` for Select. Marquee several paths to move them together.",
  "ドラッグ中は`Esc`で取り消せます。確定後は`Ctrl+Z`で元に戻します。": "Cancel a drag with `Esc` or undo a completed edit with `Ctrl+Z`.",
  "`X`か`Y`で移動方向を固定し、同じキーで解除します。クリックか`Enter`で確定し、右クリックか`Esc`で取り消します。": "Lock movement with `X` or `Y`. Press again to unlock. Click or press `Enter` to apply. Right-click or press `Esc` to cancel.",
  "AngleとLengthをドラッグするか、ダブルクリックで数値を入力します。選んだハンドルすべてに反映されます。": "Drag Angle and Length or double-click to enter values for all selected handles.",
  "`Ctrl+A`で全点を選んでから`R`を押すと、図形全体が回ります。": "Select all anchors with `Ctrl+A` and press `R` to rotate the whole shape.",
  "緑の線をダブルクリックして左右の張りをそろえます。曲線の両端を選ぶと、Tension AとBを個別に調整できます。": "Double-click the green line to balance tension. Select both ends to adjust Tension A and B separately.",
  "`K`で曲率を表示します。`Y`で全体か選択点をG2に整え、`L`で固定します。角の位置は変わりません。": "Show curvature with `K`. Use `Y` to harmonize all or selected points to G2 and `L` to lock them. Corners stay in place.",
  "Fixで修正します。意図した形ならKeepで残します。図形を編集すると印が消えます。`Esc`で検査を終えます。": "Use Fix to repair a problem or Keep to preserve an intentional detail. Editing clears the markers. Press `Esc` to finish.",
  "`V`で矩形を選び、`Shift`＋クリックで輪を追加します。`Shift+R`で最後に選んだ輪を回します。": "Select the rectangle with `V` and `Shift`-click the loop. Press `Shift+R` to rotate the last selection.",
  "`Alt`を押しながら星と帯の重なりをクリックして消します。Layersに4つの図形が残ります。": "Hold `Alt` and drag the star onto the card to copy it. Select a frame margin to duplicate a frame the same way.",
  "右のSoftenを上げると、四角の角も丸くなります。Expandで全体を1つのパスにできます。": "Raise Soften to round the square’s corners. Expand converts the whole shape to one path.",
  "Releaseか`Ctrl+Shift+B`で図形を元のように分けます。": "Use Release or `Ctrl+Shift+B` to separate the shapes again.",
  "Waveに切り替え、Phaseの値を変えて波をずらします。": "Switch to Wave and adjust Phase to shift the wave.",
  "右端にも飾りを付けます。`Shift`＋クリックで点を追加し、`G`で移動、`R`で回転します。`T`で辺を傾けます。": "Add a serif to the right end too. Add points with `Shift`-click. Move with `G`, rotate with `R` or tilt the edge with `T`.",
  "クリックか`Enter`で角度を確定します。右クリックか`Esc`で取り消します。": "Click or press `Enter` to apply the angle. Right-click or press `Esc` to cancel.",
  "星をクリックして選びます。": "Click the star to select it.",
  "星を選び、`A`でDirect selectionに切り替えます。星の先端を1つドラッグします。": "Click the star to select it, press `A` for Direct selection, and drag one of its tips.",
  "`V`でSelectに戻り、右のInnerやCountを変えます。動かした先端の位置は変わりません。": "Press `V` to return to Select and change Inner or Count on the right. The tip you moved stays where it is.",
  "Countを3に減らすと、動かした角が消えても編集内容は残ります。8に戻すと、その角が編集した位置に戻ります。": "Lower Count to 3 and edits to corners that no longer exist wait. Set it back to 8 and they return.",
  "Reset editsで星を元の形に戻します。Make pathで通常のパスに変換します。": "Reset edits restores the original shape. Make path turns it into an ordinary path.",
  "青い図形をクリックし、`A`でDirect selectionに切り替えます。": "Click the shape to select it, then press `A` for Direct selection.",
  "`W`でWidthに切り替えます。青い帯や緑の曲線をクリックして、幅を変える範囲を作ります。": "Press `W` for the Width tool and click the blue capsule or the green curve to create a width region.",
  "丸いハンドルをドラッグすると、両側が対称に膨らんだりくびれたりします。`Alt`を押しながら動かすと片側だけを調整できます。": "Drag the round handles on either side to swell or narrow both sides equally. `Alt`+drag adjusts only one side.",
  "中心線の空いた所をクリックして幅の調整点を追加します。四角い点をドラッグすると位置を変えられます。": "Click an empty spot on the center line to add a width point. Drag a square to move one along the line.",
  "8の字をクリックし、`Shift+R`でPivotに切り替えます。": "Click the shape to select it, then press `Shift+R` for Pivot.",
  "右のSmoothを押すと、交点が滑らかにつながります。Cornerを押すと元の角に戻ります。": "Press Smooth on the right to remove the bend at the crossing. Corner brings it back.",
  "Angleで元の形からの回転角度を決めます。ドラッグで調整するか、ダブルクリックで数値を入力します。": "Drag Angle, or double-click it and type a number. The angle is measured from the original shape.",
  "風景全体をドラッグで囲み、`Ctrl+M`を押します。一番手前の円に沿って風景が切り抜かれます。": "Drag around everything and press `Ctrl+M`. The other shapes are cut to the circle in front.",
  "山や太陽をダブルクリックして動かします。切り抜く円の形は変わりません。": "Double-click the mountain or the sun and move it. The circle stays the same.",
  "円を動かしたり変形したりするときは、左のLayersでMaskの付いた行を選びます。": "Select the row marked Mask in Layers on the left to move or reshape the circle.",
  "`Ctrl+Shift+M`でマスクを外します。手前の円が再び表示されます。": "Press `Ctrl+Shift+M` to release the mask. The circle appears again.",
  "帯を選び、`Shift`＋クリックで星を追加します。`Shift+M`でShape builderに切り替えます。": "Click a shape, then `Shift`+click the other to add it. Press `Shift+M` for Shape builder.",
  "`Ctrl+Z`で元に戻します。今度は`Alt`を押さずに中央をクリックします。": "Undo with `Ctrl+Z`, then click the middle without `Alt`.",
  "`V`でSelectに戻り、星の上の三角形を動かします。": "Press `V` for Select and move one of the parts.",
  "図形をすべて囲んで`Ctrl+B`を押します。離れていた図形がつながり、間にくびれができます。": "Drag around everything and press `Ctrl+B`. The separate shapes flow into one.",
  "右側のオレンジのハンドルを左右に動かし、つながり方を変えます。右のReachでも調整できます。": "Move the orange handle on the right sideways to change how they join. Reach in the right panel does the same.",
  "中の図形をダブルクリックして動かします。動かすたびにつなぎ目の形が変わります。": "Double-click a shape inside and move it. The join changes as you go.",
  "右のEffectsでTwistとBevelを加えます。矢印で順番を入れ替え、仕上がりを比べます。目のアイコンで効果を一時的に隠せます。": "Add Twist and Bevel under Effects in the right panel. Changing their order with the arrows changes the result. Hide an effect to see the shape without it.",
  "星にOffsetをかけ、MiterとRoundで角の形を比べます。値をマイナスにすると星が細くなります。": "Apply Offset to the star and switch between Miter and Round. Negative values make it thinner.",
  "`A`で元の点を動かしても効果は残ります。Expandで見た目を保ったまま通常のパスに変換します。": "The distortion stays while you edit the original points with `A`. Expand turns it into an ordinary path.",
  "`Shift+S`でSerifに切り替えます。青い横線の左端をクリックすると、端に飾りが付きます。": "Press `Shift+S` for the Serif tool and click the left end of the blue horizontal stroke to add a serif.",
  "辺を選んだまま、右のボタンでSerif、Brush、Tome、Hane、Haraiを順に選び、形を比べます。": "With the edge selected, compare Serif, Brush, Tome (stop), Hane (flick), and Harai (sweep) in the right panel.",
  "丸い点AとBをドラッグして先端を動かします。小さな四角で曲線の始まりを、小さな丸で膨らみを調整します。": "Drag the round points A and B to move the tips freely. The small squares set where the curve starts, and the small circles how full it is.",
  "`Alt`を押しながらドラッグすると、両端が対称に動きます。`Shift`を押すと、動く方向を水平か垂直に絞れます。": "Hold `Alt` while dragging to move both ends symmetrically, or `Shift` to move straight across or up and down.",
  "余白からドラッグし、辺ごと囲むと辺全体を、先端だけを囲むとその点を選べます。`Shift`を押しながら囲むと選択に加わります。": "Drag an area from empty space. Enclose a whole edge to select the edge, or just a tip to select that point. Hold `Shift` to add.",
  "`Shift`＋クリックで複数の辺を選び、Lengthなどの値をまとめて変えます。Flip endsで左右を入れ替えます。": "`Shift`+click to select several edges and change Length and other values together. Flip ends swaps the two sides.",
  "左端を選び、`R`を押してポインターを回します。上下の辺は水平のまま、左端だけが傾きます。もう一度`R`を押すと辺全体が回ります。": "Press `R` and move the pointer around. The top and bottom edges stay level and only the end slants. Press `R` again to turn the edge itself instead.",
  "辺を選んで`O`を押すと端の向きが反転します。`Shift+O`なら傾きを保ったまま、両端の形だけが入れ替わります。": "Select an edge and press `O` to flip that end. `Shift+O` keeps the slant and swaps only the shapes of the two sides.",
  "上辺を上下にドラッグしても左端の角度は変わりません。面をドラッグすると図形全体が動きます。": "Drag the top edge up and down and check that the left end keeps its angle. Drag the inside to move the whole shape.",
  "`A`でDirect selectionに切り替えても、辺や面を動かせます。`Alt`＋ドラッグで辺を曲げます。面の上から範囲選択するには`Shift`＋ドラッグを使います。": "You can move edges and shapes in Direct selection (`A`) too. `Alt`+drag bends an edge, and `Shift`+drag selects an area starting inside the shape.",
  "`A`で線の端の2点を選びます。`R`を押して回すと、端だけが傾きます。": "Press `A` for Direct selection, select the two end points, and press `R`. Again, only the end slants.",
  "Archでは等間隔に巻きます。Logでは中心に近づくほど間隔が狭くなります。先端を回すと3周まで巻けます。": "Arch keeps even gaps, and Log narrows them toward the center. Turn the tip to wind up to 3 turns.",
  "Widthで太さを変えます。Taperを上げるほど先端が細くなります。Flip endsで左右を入れ替えます。": "Set the thickness with Width and raise Taper to narrow the tip. Flip ends swaps left and right.",
  "Arc widthで円弧の太さを、Smoothで巻き始めの滑らかさを調整します。": "Arc width sets the thickness of the arc, and Smooth how gently the curl begins.",
  "`V`や`A`で元の図形を動かしたり変形したりしても、端の飾りは付いたままです。": "Switch to `V` or `A` and move or reshape the original. The endings follow.",
  "Expandで通常のパスに変換します。`A`で点を1つずつ編集できます。": "Press Expand to make an ordinary path whose points you can edit one by one with `A`.",
  "青い図形を選び、右のSymmetryでMirrorを押します。": "Click the blue shape to select it, then press Mirror under Symmetry on the right.",
  "軸の端にあるひし形をドラッグします。残した側を動かさずに幅を変えられます。": "Drag the diamonds at the ends of the axis. The side you kept stays put and the width changes.",
  "`B`で連動を切り、片側だけを編集します。もう一度`B`を押すと、両側が再び連動します。": "Press `B` to unlink the sides and edit only one. Press `B` again to link them.",
  "Countを左右にドラッグして、花びらの枚数を変えます。": "Drag Count left and right to change the number of petals.",
  "`A`でDirect selectionに切り替えます。花びらの点を1つ動かすと、すべての花びらが同じように変わります。": "Press `A` for Direct selection and move a point on any petal. They all change in the same way.",
  "上の線と円を`Shift`＋クリックで選び、RelationsでTangentを押します。選べない関係は薄く表示されます。": "`Shift`+click the line and the circle, then press Tangent under Relations. Relations you cannot use are dimmed.",
  "線を2本とも`Shift`＋クリックで選び、ParallelとDistanceを順に押します。": "`Shift`+click the two lines, then press Parallel and Distance.",
  "上の線を選び、`A`で端を動かします。円は上の線に接したまま、下の線は上の線と平行なまま動きます。": "Select the upper line and move an end with `A`. The circle stays touching it and the lower line stays parallel.",
  "緑と紫の四角を`Shift`＋クリックで選び、Distanceを押します。次に紫の四角だけを選び、Fixedで固定します。": "`Shift`+click the green and purple squares and add Distance. Then select only the purple one and add Fixed.",
  "緑の四角をドラッグしても動きません。両立しない関係が赤く表示されます。": "Try to move the green square. It stays put and the conflicting relations turn red.",
  "赤い関係をSoftに切り替えると、緑の四角を動かせます。Guideでは関係を表示するだけです。Offで連動を一時停止します。": "Set a red relation to Soft and the green square can move. Guide only shows a relation, and Off pauses it.",
  "Hを選び、`A`を2回押してすべての点を選びます。Equal widthを押すと、左右の縦線が同じ太さになります。": "Click the H to select it and press `A` twice to select every point. Press Equal width to match its two vertical strokes.",
  "選んだ図形の行まで Layers を動かす": "Bring the selected row into view in Layers",
  "上から2段目の図形をクリックします。左の Layers が、その図形の行まで動きます。": "Click a shape in the second row. Layers on the left scrolls to its row.",
  "一番上の段をダブルクリックします。グループの中の図形の行が見えます。": "Double-click the top row to see the row of a shape inside the group.",
  "Layers をホイールで動かしてから、同じ図形をもう一度クリックします。選択中の行に戻ります。": "Scroll Layers with the wheel, then click the same shape again to return to the selected row.",
  "一番下の段の行は Layers の上のほうにあります": "The bottom row of shapes sits near the top of Layers",
  "円を2つ描き、余白からドラッグして矩形と一緒に囲みます。右パネルのAlignで上下の中央をそろえ、左右の間隔を均等にします。": "Draw two circles, then drag from empty space around them and the rectangle. Under Align on the right, align their middles and make the horizontal gaps equal.",
  "左端をそろえます": "Lines up the left edges",
  "左右の中央をそろえます": "Lines up the centers from left to right",
  "右端をそろえます": "Lines up the right edges",
  "左右の間隔を均等にします": "Makes the horizontal gaps equal",
  "上端をそろえます": "Lines up the top edges",
  "上下の中央をそろえます": "Lines up the middles from top to bottom",
  "下端をそろえます": "Lines up the bottom edges",
  "上下の間隔を均等にします": "Makes the vertical gaps equal",
  "フレームに合わせます": "Aligns to the frame",
  "図形を3つ以上選択すると使えます": "Select three or more shapes to use this",
  "等間隔に並べるには、図形を3つ以上選択してください": "Select three or more shapes to distribute them",
  "図形を2つ以上選択するか、フレームの中の図形を選択してください": "Select two or more shapes, or one shape inside a frame",
  "すでにそろっています": "Already lined up",
  "図形どうしの関係があるため、動かせません": "Relations between the shapes hold them in place",
  // ---- 右クリックメニューとラジアルメニュー ----
  "右クリックメニューとラジアルメニュー": "Context menu and radial menu",
  "図形の上で右クリックすると、アイコン中心の2段階層メニューが開きます。Effects、Make symmetric、Relations などに重ねるとアイコン一覧が出ます。": "Right-click a shape to open a two-level menu of icons. Point at Effects, Make symmetric or Relations to see their icons.",
  "キャンバス上で `Tab` を長押ししながら方向へ動かして離すと、ラジアルメニューから素早く呼び出せます。動かさず離すとクリックで選べます。": "On the canvas, hold `Tab`, move toward a command and let go to run it from the radial menu. Let go without moving to choose with a click.",
  "`A` で Direct selection に切り替えて右クリックや `Tab` を押すと、Curvature、Joints、Inspect、Relations などの点・曲線編集メニューに切り替わります。": "Press `A` for Direct selection, then right-click or press `Tab`. The menus now edit points and curves: Curvature, Joints, Inspect, Relations and more.",
  "図形を選んで右クリックメニューを開きます": "Select a shape and open the context menu",
  "Effects のアイコン一覧を表示します": "Show the icons under Effects",
  "Relations のアイコン一覧を表示します": "Show the icons under Relations",
  "Tab で Select ツール用のラジアルメニューを開きます（Relations・Curvature も含む）": "Press Tab for the Select tool's radial menu, which includes Relations and Curvature",
  "Direct selection (A) で点を選び、右クリックから Direct selection サブメニューを開きます": "In Direct selection (A), select a point, then right-click and open the Direct selection submenu",
  "Direct selection (A) のラジアルメニュー（Curvature・Joints・Inspect・Relations 等）": "The radial menu for Direct selection (A): Curvature, Joints, Inspect, Relations and more",
  "暗いテーマでもアイコンと補助ラベルの視認性を確認します": "Check that icons and labels stay readable in the dark theme",
  "太さをそろえます。線は線幅、図形は短い側の寸法が対象です": "Matches thickness: stroke width for lines, the shorter side for shapes",
  "すき間をそろえます。線は中心から、円や四角は端から測ります": "Matches gaps, measured from the center of lines and the edge of circles and squares",
  "長さをそろえます。図形は長い側の寸法が対象です": "Matches length. Shapes use their longer side",
  "円の半径をそろえます": "Matches the radius of circles",
  "線を水平にします。図形は中心の高さをそろえます": "Makes lines horizontal. Shapes line up their centers at one height",
  "線を垂直にします。図形は中心を縦にそろえます": "Makes lines vertical. Shapes line up their centers in a column",
  "線を平行にします": "Makes lines parallel",
  "線を直角にします": "Sets lines at a right angle",
  "円を、線かほかの図形に接したままにします": "Keeps a circle touching a line or another shape",
  "線の端か図形の中心を、同じ位置に重ねます": "Puts line ends or shape centers at the same place",
  "2つの図形の間隔を保ちます": "Keeps the distance between two shapes",
  "2つの図形を、この間隔より近づけません": "Never lets two shapes come closer than this",
  "太さの上限を決めます": "Sets the greatest thickness",
  "太さの下限を決めます": "Sets the least thickness",
  "位置と大きさを固定します": "Locks position and size",
  "Ctrl J で端点を結合するか、パスを1つだけクリックしてください": "Press Ctrl J to join the end points, or click just one path",
  "開いたパスは2点、閉じたパスは3点が必要です": "An open path needs 2 points and a closed path needs 3",
  "四隅を動かして遠近・自由変形します (Q)": "Moves the four corners for perspective and free distortion (Q)",
  "中心からねじります": "Twists around the center",
  "角を面取り・丸め・えぐります": "Cuts, rounds or scoops the corners",
  "全体を弓なりに曲げます": "Bends the whole shape into an arc",
  "波打つように変形します": "Makes the shape wavy",
  "中央を膨らませる、または絞ります": "Swells or pinches the middle",
  "輪郭を外へ広げる、または縮めます": "Grows or shrinks the outline",
  "辺を内側へ絞る、または外へ膨らませます": "Pulls the edges in or puffs them out",
  "円周上や直線状に複製を並べます": "Places copies around a circle or along a line",
  "奥行きのある側面を付けます": "Adds sides with depth",
  "非破壊の変形を追加": "Add an editable distortion",
  "形を対称にする": "Mirror or turn the shape",
  "図形や点の関係を保つ": "Keep shapes and points in relation",
  "複数の図形を組み合わせる": "Put several shapes together",
  "反転・グループ・重なり順": "Flip, group and stack",
  "点の種類を切り替え": "Change the kind of point",
  "曲線とパスの調整": "Refine curves and paths",
  "表示・連動モード": "Display and linked editing",
  "2つ以上の図形を選ぶと使えます": "Select two or more shapes to use this",
  "点の種類（Corner / Smooth / Symmetric / Auto）": "The kind of point (Corner / Smooth / Symmetric / Auto)",
  "図形や点に拘束・関係を付けます": "Ties shapes and points together",
  "曲がりの強さを線の長さで示します": "Shows how sharply a curve bends by the length of lines",
  "接続の滑らかさを色で示します（G0/G1/G2）": "Colors joints by how smooth they are (G0/G1/G2)",
  "交差、急な曲がり、とがりを探します": "Finds crossings, sharp bends and spikes",
  "コピーした図形を貼り付けます": "Pastes the copied shapes",
  "全体が収まるように表示します": "Zooms to show everything",
  "グリッドの表示を切り替えます": "Shows or hides the grid",
  "グリッドへの吸着を切り替えます": "Turns snapping to the grid on or off",
  "ほかの図形の位置に吸着します": "Snaps to the position of other shapes",
  "元に戻します": "Undoes the last change",
  "戻せる操作がありません": "Nothing to undo",
  "やり直します": "Redoes the change",
  "やり直せる操作がありません": "Nothing to redo",
  "アンカーポイントを選択すると使えます": "Select anchor points to use this",
  "関係を付けられる図形や点を選ぶと使えます": "Select shapes or points that can be related to use this",
  "Bend / Twist / Bevel などの非破壊エフェクト": "Editable effects such as Bend, Twist and Bevel",
  "この選択には Effects をかけられません": "Effects cannot be added to this selection",
  "Mirror / Point / Radial で対称にします": "Makes the shape symmetric with Mirror, Point or Radial",
  "単一の図形を選ぶと使えます": "Select a single shape to use this",
  "選択中の点を削除します": "Deletes the selected points",
  "削除する点を選択してください": "Select the points to delete",
  "非破壊の変形エフェクトを追加・確定": "Add editable effects or make them permanent",
  "フレームには Effects をかけられません": "Effects cannot be added to frames",
  "線対称・点対称・放射対称にする": "Mirror, point or radial symmetry",
  "1つの図形を選ぶと使えます": "Select one shape to use this",
  "幅・間隔・平行・固定などの関係を付けます": "Ties shapes by width, spacing, direction or position",
  "関係を付けられる図形を選ぶと使えます": "Select shapes that can be related to use this",
  "反転・グループ化・重なり順": "Flip, group and stack shapes",
  "選択中の図形を複製します": "Duplicates the selected shapes",
  "選択中の図形をコピーします": "Copies the selected shapes",
  "選択中の図形を削除します": "Deletes the selected shapes",
  "エフェクトを確定してパスに変換します": "Makes the effects permanent as an ordinary path",
  "確定できるエフェクトがありません": "There are no effects to expand",
  "軸の片側をもう片側へ反転して対称にします": "Mirrors one side of an axis onto the other",
  "中心に対して180°回転対称にします": "Repeats the shape turned 180° around its center",
  "中心の周りに放射対称で並べます": "Repeats the shape around its center",
  "対称の連動を解除します（形はそのまま）": "Unlinks the symmetry and keeps the shape",
  "保存された対称がありません": "There is no saved symmetry",
  "対称な点を連動して動かします": "Moves matching points together",
  "この選択には付けられません": "Cannot be added to this selection",
  "重なる図形を合体します": "Merges overlapping shapes",
  "手前の図形で奥を切り抜きます": "Cuts the front shapes out of the back one",
  "重なっている部分だけを残します": "Keeps only the overlap",
  "重なりを除いた部分を残します": "Keeps everything but the overlap",
  "メタボールを解除します": "Separates the blob",
  "離れた図形を滑らかにつなぎます": "Joins separate shapes smoothly",
  "Blend を解除します": "Removes the blend",
  "2つの図形の中間の形を作ります": "Makes the shapes between two shapes",
  "2つの図形を選ぶと使えます": "Select two shapes to use this",
  "マスクを解除します": "Removes the mask",
  "一番手前の図形で切り抜きます": "Clips to the front shape",
  "Pathfinder の合成を解除します": "Takes the combined shapes apart",
  "左右に反転します": "Flips left to right",
  "上下に反転します": "Flips top to bottom",
  "選択中の図形をグループにします": "Groups the selected shapes",
  "グループを解除します": "Ungroups the shapes",
  "グループを選ぶと使えます": "Select a group to use this",
  "1つ手前へ移動します": "Moves one step forward",
  "1つ奥へ移動します": "Moves one step back",
  "左右のハンドルが別々に動きます": "The two handles move separately",
  "左右のハンドルが一直線を保ちます": "The two handles stay in line",
  "左右のハンドルが同じ長さで一直線を保ちます": "The two handles stay in line and equally long",
  "隣の点に合わせてハンドルを自動で決めます": "Sets the handles from the neighboring points",
  "接続点を少し動かして G2 にします": "Moves joints slightly to reach G2",
  "左右のハンドルの張りをそろえます": "Evens the tension of the two handles",
  "曲率の連続性 (G2) を固定します": "Keeps the curvature continuous (G2)",
  "滑らかな接続点を選ぶと使えます": "Select a smooth joint to use this",
  "カーブの先端に点を追加します": "Adds points at the tips of curves",
  "端をつなぐか、パスを閉じます": "Joins ends or closes the path",
  "選択した点でパスを切り開きます": "Cuts the path open at the selected point",
  "アンカーポイントを選ぶと使えます": "Select an anchor point to use this",
  "対称な相手や反対側を連動させます": "Links the matching point or the opposite side",
  "別の対称軸や相手に切り替えます": "Switches to another axis or partner",
  "切り替えられる対称候補がありません": "There is no other symmetry to switch to",
  "近くの点も一緒に動かします": "Moves nearby points as well",
  "輪郭沿いの距離（クリックで直線距離に切替）": "Distance along the outline. Click for straight distance",
  "直線距離（クリックで輪郭沿いに切替）": "Straight distance. Click for distance along the outline",
  "Proportional を有効にすると切り替えられます": "Turn on Proportional to change this",
  "点を選択すると使えます": "Select a point to use this",
  "パスを選択すると使えます": "Select a path to use this",
  "周囲の点もなだらかに連動させます": "Moves surrounding points with a gentle falloff",
  "図形を選択すると使えます": "Select a shape to use this",
  "エフェクト一覧をアイコンから選びます": "Choose an effect by its icon",
  "対称の種類をアイコンから選びます": "Choose a kind of symmetry by its icon",
  "合体・くり抜き・Metaball・Blend・Mask": "Merge, cut, Metaball, Blend and Mask",
  "アイコンをクリックして実行　·　Esc または Tab で閉じる": "Click an icon to run it　·　Esc or Tab to close",
  "方向へ動かして Tab を離すと実行　·　動かさず離すとクリック選択": "Move toward a command and release Tab to run it　·　Release without moving to click instead",
  "操作を選んでクリック　·　Esc で閉じる": "Click a command　·　Esc to close",
};
