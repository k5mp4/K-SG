// GPUI 版と共通の掲載順。各行はジャンル、ツール、台本、旧 URL 用の名前。
export function catalog(text) {
  const genres = [];
  for (const line of text.trim().split(/\r?\n/)) {
    const [genre, tool, id, ...aliases] = line.split("\t");
    if (genres.at(-1)?.[0] !== genre) genres.push([genre, []]);
    genres.at(-1)[1].push([tool, id, aliases]);
  }
  return { genres, tutorials: genres.flatMap(([, lessons]) => lessons) };
}
