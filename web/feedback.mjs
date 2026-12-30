// D1 に届いた感想を feedback/ にダウンロードし、見るためのページを作る。
// 使い方: node feedback.mjs [--remote] [delete 受付番号]
import { execFile } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdir, readFile, readdir, rename, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";
import { expiry } from "./expiry.js";
import { page } from "./feedback-page.mjs";

const wrangler = join(import.meta.dirname, "node_modules/wrangler/bin/wrangler.js");
const BATCH = 2_000_000;
// 番号はフォルダー名と SQL に使うので、決まった文字だけを受け付ける。
const valid = (id) => typeof id === "string" && /^[\w-]{1,64}$/.test(id);
const quote = (ids) => ids.map((id) => `'${id}'`).join(", ");

/** target は wrangler に渡す接続先（--local か --remote）、folder は保存先。 */
export function createInbox({ target, folder }) {
  async function query(sql) {
    const { stdout } = await promisify(execFile)(
      process.execPath,
      [wrangler, "d1", "execute", "DB", ...target, "--json", "--command", sql],
      {
        cwd: import.meta.dirname,
        maxBuffer: 64 * 1024 * 1024,
        env: { ...process.env, WRANGLER_HIDE_BANNER: "true" },
      },
    ).catch((error) => {
      throw Error("データベースを読めませんでした。\n" + (error.stderr || error.stdout || error.message));
    });
    return JSON.parse(stdout)[0].results;
  }
  async function save({ screenshot, viewport, ...row }) {
    // 途中で止まっても、書きかけの記録が正しい記録に見えないようにする。
    const draft = join(folder, "." + row.id);
    await rm(draft, { recursive: true, force: true });
    await mkdir(draft, { recursive: true });
    if (screenshot) await writeFile(join(draft, "screenshot.png"), Buffer.from(screenshot, "hex"));
    const record = {
      ...row,
      viewport: viewport && JSON.parse(viewport),
      screenshot: screenshot ? "screenshot.png" : null,
    };
    await writeFile(join(draft, "feedback.json"), JSON.stringify(record, null, 2) + "\n");
    await rename(draft, join(folder, row.id));
  }
  /** 手元にある感想を [番号, 内容] の配列で返す。読めない記録は除く。 */
  async function saved() {
    const list = [];
    for (const id of await readdir(folder).catch(() => [])) {
      if (!valid(id)) continue;
      const text = await readFile(join(folder, id, "feedback.json"), "utf8").catch(() => null);
      if (text) list.push([id, JSON.parse(text)]);
    }
    return list;
  }
  return {
    /** まだ手元にない感想だけを保存し、件数を返す。 */
    async download() {
      const list = await query(
        "SELECT id, coalesce(length(screenshot), 0) AS bytes FROM feedback ORDER BY id",
      );
      const batches = [];
      let size = Infinity;
      for (const { id, bytes } of list) {
        if (!valid(id) || existsSync(join(folder, id))) continue;
        if (size + bytes > BATCH) {
          batches.push([]);
          size = 0;
        }
        batches.at(-1).push(id);
        // 文だけの感想が続いても、1回の問い合わせが長くなりすぎないようにする。
        size += bytes + 20_000;
      }
      for (const ids of batches) {
        const rows = await query(
          `SELECT id, received, comment, scene, title, tool, viewport, browser,
            hex(screenshot) AS screenshot FROM feedback WHERE id IN (${quote(ids)})`,
        );
        for (const row of rows) await save(row);
      }
      return batches.flat().length;
    },
    /** 保存期間を過ぎた手元の写しを消し、件数を返す。 */
    async expire(now = new Date()) {
      const limit = expiry(now);
      let count = 0;
      for (const [id, { received }] of await saved()) {
        if (!(received < limit)) continue;
        await rm(join(folder, id), { recursive: true });
        count++;
      }
      return count;
    },
    /** データベースと手元の両方から1件消す。どちらにもなければ false を返す。 */
    async remove(id) {
      if (!valid(id)) throw Error("受付番号の形が正しくありません。");
      const rows = await query(`DELETE FROM feedback WHERE id = '${id}' RETURNING id`);
      const copy = existsSync(join(folder, id));
      if (copy) await rm(join(folder, id), { recursive: true });
      return rows.length > 0 || copy;
    },
    /** 手元にある感想を並べたページを作り、その場所を返す。 */
    async writePage(place) {
      const records = (await saved()).map(([id, record]) => ({ ...record, id }));
      const file = join(folder, "index.html");
      await mkdir(folder, { recursive: true });
      await writeFile(file, page(records, place));
      return file;
    },
  };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const args = process.argv.slice(2);
  const remote = args.includes("--remote");
  const [command, id, ...rest] = args.filter((arg) => arg !== "--remote");
  const folder = join(import.meta.dirname, "../feedback", remote ? "public" : "local");
  const inbox = createInbox({ target: [remote ? "--remote" : "--local"], folder });
  const place = remote ? "公開中のデータベース" : "手元のデータベース";
  try {
    if (command === "delete" && id && !rest.length) {
      const found = await inbox.remove(id);
      await inbox.writePage(place);
      console.log(found ? `${id} を${place}と保存先から削除しました。` : `${id} は見つかりませんでした。`);
      process.exitCode = +!found;
    } else if (command) {
      throw Error("使い方: node feedback.mjs [--remote] [delete 受付番号]");
    } else {
      const added = await inbox.download();
      const expired = await inbox.expire();
      console.log(`${place}から${added}件ダウンロードしました。保存先: ${folder}`);
      if (expired) console.log(`1年を過ぎた${expired}件を保存先から削除しました。`);
      console.log(`ブラウザで見る: ${pathToFileURL(await inbox.writePage(place)).href}`);
    }
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
