import { expiry } from "./expiry.js";

// 感想を受け取り、D1 に保存する。画面のファイルは public から直接配信され、ここには届かない。
const LIMIT = {
  body: 1_050_000,
  // 16進にすると2倍になる。D1 が1つの値として受け取れる200万バイトに収める。
  image: 990_000,
  comment: 4000,
  text: 400,
  rows: 2000,
  // 無料枠のデータベースは1つ 500 MB まで。
  database: 400_000_000,
};
const PNG = "89504e470d0a1a0a";

class Refused extends Error {
  constructor(status, message) {
    super(message);
    this.status = status;
  }
}

async function parse(request) {
  const form = await request.formData().catch(() => null);
  let about;
  try {
    about = JSON.parse(form.get("about"));
  } catch {
    throw new Refused(400, "about");
  }
  const comment = typeof about?.comment === "string" ? about.comment.trim() : "";
  if (!comment || comment.length > LIMIT.comment) throw new Refused(400, "comment");
  const short = (v) => (typeof v === "string" ? v.slice(0, LIMIT.text) : null);
  const { scene, title, tool, viewport, browser } = about;
  let image = null;
  const file = form.get("screenshot");
  if (file !== null) {
    if (typeof file === "string") throw new Refused(400, "screenshot");
    if (file.size > LIMIT.image) throw new Refused(413, "too large");
    image = new Uint8Array(await file.arrayBuffer()).toHex();
    if (!image.startsWith(PNG)) throw new Refused(400, "screenshot");
  }
  return [
    comment,
    short(scene),
    short(title),
    short(tool),
    Array.isArray(viewport) ? JSON.stringify(viewport.slice(0, 3).map(Number)) : null,
    short(browser),
    image,
  ];
}

async function receive(request, env) {
  // ほかのサイトに置かれたフォームからの送信を断る。
  if (request.headers.get("origin") !== new URL(request.url).origin)
    throw new Refused(403, "origin");
  const length = request.headers.get("content-length");
  if (length === null) throw new Refused(411, "length");
  if (Number(length) > LIMIT.body) throw new Refused(413, "too large");
  // IP アドレスは回数を数えるためだけに使い、保存しない。
  const { success } = await env.LIMITER.limit({
    key: request.headers.get("cf-connecting-ip") ?? "local",
  });
  if (!success) throw new Refused(429, "too many");
  const values = await parse(request);
  const { results, meta } = await env.DB.prepare("SELECT count(*) AS rows FROM feedback").run();
  if (results[0].rows >= LIMIT.rows || meta.size_after >= LIMIT.database)
    throw new Refused(507, "full");
  const received = new Date().toISOString();
  const id =
    received.slice(0, 19).replaceAll(/[-:]/g, "").replace("T", "-") +
    "-" +
    crypto.getRandomValues(new Uint8Array(3)).toHex();
  // 画像をそのまま渡すと数値の配列に変換され、無料枠の計算時間（10 ms）を使い切る。
  await env.DB.prepare(
    `INSERT INTO feedback
      (id, received, comment, scene, title, tool, viewport, browser, screenshot)
      VALUES (?, ?, ?, ?, ?, ?, ?, ?, unhex(?))`,
  )
    .bind(id, received, ...values)
    .run();
  return id;
}

export default {
  async fetch(request, env) {
    try {
      if (new URL(request.url).pathname !== "/feedback") throw new Refused(404, "not found");
      if (request.method !== "POST") throw new Refused(405, "POST only");
      return Response.json({ id: await receive(request, env) }, { status: 201 });
    } catch (error) {
      if (error instanceof Refused) return new Response(error.message, { status: error.status });
      console.error(error);
      return new Response("error", { status: 500 });
    }
  },
  /** wrangler.jsonc の crons に書いた時刻に、保存期間を過ぎた感想を消す。 */
  async scheduled({ scheduledTime }, env) {
    await env.DB.prepare("DELETE FROM feedback WHERE received < ?")
      .bind(expiry(scheduledTime))
      .run();
  },
};
