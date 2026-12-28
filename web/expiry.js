/** 感想を保存する期間は1年。これより前に受け取ったものを消す。 */
export function expiry(now) {
  const limit = new Date(now);
  limit.setUTCFullYear(limit.getUTCFullYear() - 1);
  return limit.toISOString();
}
