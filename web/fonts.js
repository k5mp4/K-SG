// Google Fonts の日本語書体。CSS が返す woff2 は文字ごとに分かれていて輪郭に使えないので、
// 全部の文字が入った TTF を選ばれたときに読む。URL の版は変わらず、ブラウザが1年間保存する。
// 書体を足すときは、ブラウザ以外の User-Agent で
// https://fonts.googleapis.com/css2?family=名前:wght@400 を開くと TTF の URL が分かる。
const HOST = "https://fonts.gstatic.com/s/";
export const FIRST = { Gothic: "Noto Sans JP", Mincho: "Noto Serif JP" };
export const families = [
  {
    name: "Noto Sans JP",
    kind: "Gothic",
    path: "notosansjp/v57/-F6jfjtqLzI2JPCgQBnw7HFyzSD-AsregP8",
    styles: {
      Light: "VFE8j75s",
      Regular: "VFBEj75s",
      Medium: "VFCMj75s",
      Bold: "VFPYk75s",
      Black: "VFLgk75s",
    },
  },
  {
    name: "Zen Kaku Gothic New",
    kind: "Gothic",
    path: "zenkakugothicnew/v19/gNM",
    styles: {
      Light: "VW2drQpDw0GjzrVNFf_valaDBcznOqpdKaWQ",
      Regular: "YW2drQpDw0GjzrVNFf_valaDBcznOkjs",
      Medium: "VW2drQpDw0GjzrVNFf_valaDBcznOqs9LaWQ",
      Bold: "VW2drQpDw0GjzrVNFf_valaDBcznOqodNaWQ",
      Black: "VW2drQpDw0GjzrVNFf_valaDBcznOqr9PaWQ",
    },
  },
  {
    name: "BIZ UDPGothic",
    kind: "Gothic",
    path: "bizudpgothic/v16/hES",
    styles: { Regular: "36X5pHAIBjmS84VL0Bue83nU", Bold: "q6X5pHAIBjmS84VL0Bue85skjZWE" },
  },
  {
    name: "M PLUS 1p",
    kind: "Gothic",
    path: "mplus1p/v33/e3t",
    styles: {
      Light: "meuShHdiFyPFzBRrQVBYgew",
      Regular: "jeuShHdiFyPFzBRro-A",
      Medium: "meuShHdiFyPFzBRrQDBcgew",
      Bold: "meuShHdiFyPFzBRrQRBEgew",
      Black: "meuShHdiFyPFzBRrQfBMgew",
    },
  },
  {
    name: "Zen Maru Gothic",
    kind: "Gothic",
    path: "zenmarugothic/v20/o-0",
    styles: {
      Light: "XIpIxzW5b-RxT-6A8jWAtCp-cQWpCPA",
      Regular: "SIpIxzW5b-RxT-6A8jWAtCp-k7Q",
      Medium: "XIpIxzW5b-RxT-6A8jWAtCp-cGWtCPA",
      Bold: "XIpIxzW5b-RxT-6A8jWAtCp-cUW1CPA",
      Black: "XIpIxzW5b-RxT-6A8jWAtCp-caW9CPA",
    },
  },
  {
    name: "Dela Gothic One",
    kind: "Gothic",
    path: "delagothicone/v19/",
    styles: { Regular: "hESp6XxvMDRA-2eD0lXpDa6QkBAGRQ" },
  },
  {
    name: "Noto Serif JP",
    kind: "Mincho",
    path: "notoserifjp/v34/xn71YHs72GKoTvER4Gn3b5eMRtWGkp6o7MjQ2b",
    styles: {
      Light: "xvOubA",
      Regular: "wxOubA",
      Medium: "wDOubA",
      Bold: "zWPebA",
      Black: "yYPebA",
    },
  },
  {
    name: "Shippori Mincho",
    kind: "Mincho",
    path: "shipporimincho/v17/VdG",
    styles: {
      Regular: "GAZweH5EbgHY6YExcZfDoj0BA2w",
      Medium: "DAZweH5EbgHY6YExcZfDoj0B4L9am5A",
      SemiBold: "DAZweH5EbgHY6YExcZfDoj0B4A9Gm5A",
      Bold: "DAZweH5EbgHY6YExcZfDoj0B4Z9Cm5A",
      ExtraBold: "DAZweH5EbgHY6YExcZfDoj0B4e9Om5A",
    },
  },
  {
    name: "Zen Old Mincho",
    kind: "Mincho",
    path: "zenoldmincho/v14/tss",
    styles: {
      Regular: "0ApVaYytLwxTqcxfMyBveyYb3",
      Medium: "3ApVaYytLwxTqcxfMyBveyb4Dqlla",
      Bold: "3ApVaYytLwxTqcxfMyBveyb5LrFla",
      Black: "3ApVaYytLwxTqcxfMyBveyb5zrlla",
    },
  },
  {
    name: "BIZ UDPMincho",
    kind: "Mincho",
    path: "bizudpmincho/v11/",
    styles: { Regular: "ypvfbXOBrmYppy7oWWTg1_58nhg" },
  },
  {
    name: "Hina Mincho",
    kind: "Mincho",
    path: "hinamincho/v16/",
    styles: { Regular: "2sDaZGBRhpXa2Jjz5w5LAGW8" },
  },
  {
    name: "Kaisei Tokumin",
    kind: "Mincho",
    path: "kaiseitokumin/v12/Gg8",
    styles: {
      Regular: "sN5wdZg7xCwuMsylww2ZiQkJf",
      Medium: "vN5wdZg7xCwuMsylww2ZiQnqr_3kh",
      Bold: "vN5wdZg7xCwuMsylww2ZiQnrj-Xkh",
      ExtraBold: "vN5wdZg7xCwuMsylww2ZiQnr_-nkh",
    },
  },
];
export const family = (name) => families.find((f) => f.name === name);
/** 同じ名前の太さか、なければ Regular。 */
export const styleLike = (f, style) => (f.styles[style] ? style : "Regular");
export function url(name, style) {
  const f = family(name);
  return f?.styles[style] && HOST + f.path + f.styles[style] + ".ttf";
}

/** add は読んだファイルを編集エンジンに渡し、使えないときに例外を投げる。 */
export function createFonts(add) {
  const files = new Map();
  let busy = 0;
  async function read(name, style) {
    const address = url(name, style);
    if (!address) throw Error(`${name} ${style} は一覧にありません`);
    const response = await fetch(address);
    if (!response.ok) throw Error(response.status);
    add(name, style, new Uint8Array(await response.arrayBuffer()));
  }
  return {
    get busy() {
      return busy > 0;
    },
    /** 一度だけ読む。読めたかどうかを返し、失敗したものは次に呼んだときに読み直す。 */
    load(name, style) {
      const key = name + "\n" + style;
      if (!files.has(key)) {
        busy++;
        const file = read(name, style).then(
          () => true,
          (error) => {
            console.warn("Font", name, style, error);
            files.delete(key);
            return false;
          },
        );
        files.set(
          key,
          file.finally(() => busy--),
        );
      }
      return files.get(key);
    },
  };
}
let shown = false;
/** 一覧の書体名をその書体で表示する。名前の文字だけの小さなファイルを読む。 */
export function showNames() {
  if (shown) return;
  shown = true;
  const text = [...new Set(families.map((f) => f.name).join(""))].join("");
  const query = families.map((f) => "family=" + f.name.replaceAll(" ", "+")).join("&");
  const link = document.createElement("link");
  link.rel = "stylesheet";
  link.href = `https://fonts.googleapis.com/css2?${query}&display=swap&text=${encodeURIComponent(text)}`;
  document.head.append(link);
}
