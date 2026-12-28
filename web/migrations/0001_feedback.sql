-- 感想1件を1行に保存する。画像もファイルではなく、行の中に入れる。
CREATE TABLE feedback (
  id TEXT PRIMARY KEY,        -- 受信日時と乱数。同じ番号は2つ入らない
  received TEXT NOT NULL,     -- 受信日時（UTC）
  comment TEXT NOT NULL,      -- 感想
  scene TEXT,                 -- チュートリアルの場面
  title TEXT,                 -- 場面の題名
  tool TEXT,                  -- 使っていたツール
  viewport TEXT,              -- 画面の幅、高さ、倍率（JSON）
  browser TEXT,               -- ブラウザの種類
  screenshot BLOB             -- PNG。付けなかったときは NULL
);
