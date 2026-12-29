// 文字の入力。キャンバスに重ねた見えない textarea に、入力中の文字と選択範囲を写しておく。
// 日本語入力、音声入力、貼り付けなどはブラウザが textarea を書き換えるので、その差を編集エンジンに渡す。
// 編集の結果は必ずエンジンから textarea へ戻す。
const KEYS = ["arrowleft", "arrowright", "arrowup", "arrowdown", "home", "end", "backspace", "delete"];
/** 字間の1段。Size の 1/1000 が単位。 */
const SPACE = 10;

export function createTyping(host) {
  const input = document.getElementById("letters");
  const typing = () => host.typing();
  // 変換を始めた場所と、その後ろに残る文字数。
  let compose = null;
  // 書体を待つ間に文字を受け取る場所。打った文字は textarea にためておく。
  let waiting = null;

  /** エンジンの文字と選択範囲を textarea に写し、変換の候補が出る位置に置く。 */
  function show() {
    const t = typing();
    if (!t && waiting) return place([waiting, waiting]);
    waiting = null;
    if (!t) {
      compose = null;
      if (document.activeElement === input) input.blur();
      input.value = "";
      return;
    }
    place(t.start ?? t.caret);
    if (compose) return;
    if (input.value !== t.content) input.value = t.content;
    const [from, to] = t.range;
    if (input.selectionStart !== from || input.selectionEnd !== to)
      input.setSelectionRange(from, to, t.backward ? "backward" : "forward");
  }
  function place(line) {
    const [a, b] = line.map(host.screen);
    const { clientWidth: w, clientHeight: h } = input.parentElement;
    const clamp = (v, most) => Math.max(0, Math.min(v, Math.max(0, most)));
    const tall = clamp(Math.hypot(b[0] - a[0], b[1] - a[1]), h / 2);
    input.style.height = input.style.lineHeight = Math.max(16, tall) + "px";
    input.style.left = clamp(Math.min(a[0], b[0]), w - 4) + "px";
    input.style.top = clamp(Math.min(a[1], b[1]), h - tall) + "px";
  }
  /** 変換中は、前の変換の結果を置き換え続ける。 */
  function convert(marked) {
    const { value, selectionStart: a, selectionEnd: b } = input;
    const { from, tail } = compose;
    const text = value.slice(from, Math.max(from, value.length - tail));
    const inside = (v) => Math.max(0, Math.min(v - from, text.length));
    host.edit("typeText", text, marked, inside(a), inside(b));
  }
  /** textarea とエンジンの文字の違う部分だけを置き換える。 */
  function change() {
    const t = typing();
    if (!t || input.value === t.content) return;
    const [old, now] = [t.content, input.value];
    // 同じ文字が続くときは、文字カーソルの場所で入力したとみなす。
    const most = Math.min(old.length, now.length, t.range[0]);
    let head = 0;
    while (head < most && old[head] === now[head]) head++;
    let tail = 0;
    while (tail < Math.min(old.length, now.length) - head && old.at(-1 - tail) === now.at(-1 - tail))
      tail++;
    // 2つの単位でできた文字を分けない。
    const low = (s, k) => s.charCodeAt(k) >= 0xdc00 && s.charCodeAt(k) < 0xe000;
    if (head && (low(old, head) || low(now, head))) head--;
    if (tail && (low(old, old.length - tail) || low(now, now.length - tail))) tail--;
    const text = now.slice(head, now.length - tail);
    host.edit("typeText", text, false, null, null, head, old.length - tail);
  }
  input.addEventListener("compositionstart", () => {
    if (!typing() && !waiting) return;
    compose = {
      from: input.selectionStart,
      tail: input.value.length - input.selectionEnd,
    };
  });
  input.addEventListener("input", (e) => {
    if (waiting) return;
    if (!typing()) return void (input.value = "");
    if (compose && e.isComposing) convert(true);
    else if (!compose) change();
  });
  input.addEventListener("compositionend", () => {
    if (!compose) return;
    if (!waiting) convert(false);
    compose = null;
    host.sync();
  });
  input.addEventListener("beforeinput", (e) => {
    if (waiting) return;
    const redo = { historyUndo: false, historyRedo: true }[e.inputType];
    if (redo === undefined) return;
    e.preventDefault();
    host.undo(redo);
  });
  // 携帯端末では、選択範囲をブラウザが変えることがある。
  document.addEventListener("selectionchange", () => {
    const t = typing();
    if (!t || compose || document.activeElement !== input || input.value !== t.content) return;
    const { selectionStart: a, selectionEnd: b } = input;
    if (a === t.range[0] && b === t.range[1]) return;
    const back = input.selectionDirection === "backward";
    host.edit("typeSelect", back ? b : a, back ? a : b);
  });

  return {
    show,
    get composing() {
      return !!compose;
    },
    get waiting() {
      return !!waiting;
    },
    /** 書体を読む間、この場所に打つ文字を受け取る。 */
    wait(at) {
      compose = null;
      input.value = "";
      waiting = at;
    },
    /** 待つのをやめ、受け取った文字を捨てる。 */
    drop() {
      if (waiting) waiting = compose = null;
    },
    /** 入力が始まったので、待つ間に受け取った文字を渡す。変換中なら、そのまま続ける。 */
    resume() {
      waiting = null;
      const { value, selectionStart, selectionEnd, selectionDirection } = input;
      const base = typing().range[0];
      const { from, tail } = compose ?? { from: value.length, tail: 0 };
      const ready = value.slice(0, from) + value.slice(value.length - tail);
      if (ready) {
        host.edit("typeText", ready, false);
        // 読み込み中に文字カーソルを移動した場合も、元の位置で変換を続ける。
        const a = base + (compose ? from : selectionStart);
        const b = base + (compose ? from : selectionEnd);
        const back = selectionDirection === "backward";
        if (a !== base + ready.length || a !== b)
          host.edit("typeSelect", back ? b : a, back ? a : b);
      }
      if (compose) convert(true);
    },
    focus: () => (typing() || waiting) && input.focus({ preventScroll: true }),
    /** 台本の文字。日本語入力の代わりに渡す。 */
    type: (text, marked) => host.edit("typeText", text, marked),
    /** 入力中のキー。false なら、ふだんのショートカットとして扱う。 */
    key(e) {
      // 変換の確定や取り消しに使うキーは、日本語入力に任せる。
      if (e.isComposing || compose || e.keyCode === 229) return true;
      const key = e.key.toLowerCase();
      const ctrl = (e.ctrlKey || e.metaKey) && !e.altKey;
      const done = (run) => {
        e.preventDefault();
        run();
        return true;
      };
      if (waiting) {
        if (key === "escape") return done(host.end);
        // 打った文字は textarea が受け取る。図形のショートカットは働かせない。
        return key === "tab" ? done(() => {}) : true;
      }
      if (key === "escape" || (key === "enter" && ctrl)) return done(host.end);
      if (key === "tab") return done(() => {});
      if (e.altKey && (key === "arrowleft" || key === "arrowright")) {
        const step = (key === "arrowleft" ? -1 : 1) * (e.shiftKey ? 5 : 1) * SPACE;
        return done(() => host.edit("typeSpace", step));
      }
      if (KEYS.includes(key)) return done(() => host.edit("typeKey", key, e.shiftKey, ctrl));
      if (ctrl) {
        if (key === "a") return done(() => host.edit("typeAll"));
        if (key === "z" || key === "y") return done(() => host.undo(key === "y" || e.shiftKey));
        // 書き出しは、入力を確定してから行う。
        if (key === "e") return false;
        // 図形のショートカットは働かせない。コピー、切り取り、貼り付けはブラウザに任せる。
        return "dgjkmbo[]".includes(key) ? done(() => {}) : true;
      }
      if (e.script) {
        const text = key === "enter" ? "\n" : e.shiftKey ? key.toUpperCase() : key;
        if (text.length === 1) host.edit("typeText", text, false);
      }
      return true;
    },
  };
}
