import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import ts from "typescript";

const source = readFileSync(new URL("../src/lib/projectNews.ts", import.meta.url), "utf8");
const code = ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 },
}).outputText;
const news = await import(`data:text/javascript;base64,${Buffer.from(code).toString("base64")}`);
const fixtures = new URL("../../../news/fixtures/", import.meta.url);
const sample = JSON.parse(readFileSync(new URL("releases-sample.json", fixtures), "utf8"));
const expected = JSON.parse(readFileSync(new URL("releases-expected.json", fixtures), "utf8"));
const fallback = JSON.parse(readFileSync(new URL("../../../news/news-fallback.json", import.meta.url), "utf8"));

function memoryStorage(seed) {
  const values = new Map(seed ? Object.entries(seed) : []);
  return {
    values,
    getItem: (key) => values.get(key) ?? null,
    setItem: (key, value) => values.set(key, value),
  };
}

function response(body, ok = true) {
  return { ok, text: async () => body };
}

function offline() {
  return { ok: false, text: async () => "" };
}

const releaseJson = (tag, extra = "") => JSON.stringify([{
  id: 1,
  tag_name: tag,
  name: `Nimbo ${tag}`,
  body: "Новость",
  published_at: "2026-11-10T16:25:00Z",
  html_url: `https://github.com/BBGGVP5/nimbo/releases/tag/${tag}`,
  draft: false,
  prerelease: false,
  ...extra,
}]);

test("typescript parser matches the checked-in Kotlin fixture", () => {
  assert.deepEqual(news.parseProjectNewsPayload(sample), expected);
  assert.equal(expected.length, 10);
  assert.deepEqual(
    expected.slice(0, 5).map((item) => item.tag),
    ["v1.4.0-beta.1", "v1.3.0", "v1.3.0-beta.1", "v1.2.0", "v1.1.0"],
  );
  assert.ok(expected.every((item) => !["android-deps", "v1.2.9", "v1.2.1"].includes(item.tag)));
});

test("malformed payloads are invalid while an empty array is a valid empty list", () => {
  assert.equal(news.parseProjectNews("{"), null);
  assert.equal(news.parseProjectNews("null"), null);
  assert.equal(news.parseProjectNews('"releases"'), null);
  assert.deepEqual(news.parseProjectNews("[]"), []);
});

test("summaries strip markdown and html and never exceed the cap", () => {
  assert.equal(news.summarizeProjectNews("## Заголовок\n\n<p>Привет <b>мир</b></p>"), "Привет мир");
  const long = news.summarizeProjectNews("слово ".repeat(100));
  assert.ok(long.length <= news.PROJECT_NEWS_SUMMARY_LIMIT + 1);
  assert.ok(long.endsWith("…"));
  assert.equal(news.summarizeProjectNews(""), "");
  assert.equal(
    news.summarizeProjectNews("| Платформа | Скачать |\n|:--|:--|\n| Android | APK |\n\n![Скриншот](https://example.com/a.png)\n\n> [!IMPORTANT]\n\nГотово"),
    "Готово",
  );
});

test("only nimbo github release urls survive the allowlist", () => {
  assert.equal(news.isReleaseUrlAllowed("https://github.com/BBGGVP5/nimbo/releases/tag/v1.3.0"), true);
  assert.equal(news.isReleaseUrlAllowed("https://github.com/bbggvp5/nimbo"), true);
  assert.equal(news.isReleaseUrlAllowed("https://github.com/attacker/nimbo/releases/tag/v1.3.0"), false);
  assert.equal(news.isReleaseUrlAllowed("https://evil.example/BBGGVP5/nimbo"), false);
  const parsed = news.parseProjectNews(JSON.stringify([{
    id: 2,
    tag_name: "v1.3.0",
    name: "Nimbo 1.3.0",
    body: "",
    published_at: "2026-11-10T16:25:00Z",
    html_url: "https://github.com/attacker/nimbo/releases/tag/v1.3.0",
    draft: false,
    prerelease: false,
  }]));
  assert.deepEqual(parsed, []);
});

test("cache round-trips, rejects corruption and is fresh for six hours", () => {
  const cache = { fetchedAtEpochMillis: 1000, items: expected.slice(0, 2) };
  assert.deepEqual(news.decodeProjectNewsCache(news.encodeProjectNewsCache(cache)), cache);
  assert.equal(news.decodeProjectNewsCache("not json"), null);
  assert.equal(news.decodeProjectNewsCache('{"fetchedAtEpochMillis":"x","items":[]}'), null);
  assert.equal(news.isProjectNewsCacheFresh(cache, 1000 + news.PROJECT_NEWS_CACHE_TTL_MILLIS), true);
  assert.equal(news.isProjectNewsCacheFresh(cache, 1001 + news.PROJECT_NEWS_CACHE_TTL_MILLIS), false);
});

test("network success wins and fills the cache", async () => {
  const storage = memoryStorage();
  const snapshot = await news.loadProjectNews({
    now: 5000,
    storage,
    fetchImpl: async () => response(releaseJson("v1.3.0")),
  });
  assert.equal(snapshot.origin, "network");
  assert.equal(snapshot.items.length, 1);
  assert.equal(news.decodeProjectNewsCache(storage.values.get(news.PROJECT_NEWS_CACHE_KEY)).items.length, 1);
});

test("a fresh cache is served without touching the network", async () => {
  const storage = memoryStorage({
    [news.PROJECT_NEWS_CACHE_KEY]: news.encodeProjectNewsCache({ fetchedAtEpochMillis: 1000, items: expected }),
  });
  let calls = 0;
  const snapshot = await news.loadProjectNews({
    now: 2000,
    storage,
    fetchImpl: async () => { calls += 1; return offline(); },
  });
  assert.equal(snapshot.origin, "cache");
  assert.equal(calls, 0);
});

test("an offline refresh serves the stale cache", async () => {
  const storage = memoryStorage({
    [news.PROJECT_NEWS_CACHE_KEY]: news.encodeProjectNewsCache({ fetchedAtEpochMillis: 1, items: expected }),
  });
  const snapshot = await news.loadProjectNews({
    now: 10_000_000_000,
    storage,
    fetchImpl: async () => { throw new Error("offline"); },
  });
  assert.equal(snapshot.origin, "cache");
  assert.equal(snapshot.items.length, expected.length);
});

test("no cache and no network falls back to the bundled feed", async () => {
  const snapshot = await news.loadProjectNews({
    now: 1,
    storage: memoryStorage(),
    fallback,
    fetchImpl: async () => offline(),
  });
  assert.equal(snapshot.origin, "fallback");
  assert.ok(snapshot.items.length >= 5);
});

test("everything empty reports origin none so the UI can offer Retry", async () => {
  const snapshot = await news.loadProjectNews({
    now: 1,
    storage: memoryStorage(),
    fallback: [],
    fetchImpl: async () => offline(),
  });
  assert.equal(snapshot.origin, "none");
  assert.deepEqual(snapshot.items, []);
});

test("a valid empty response is an empty feed, not an error", async () => {
  const snapshot = await news.loadProjectNews({
    now: 1,
    storage: memoryStorage(),
    fallback,
    fetchImpl: async () => response("[]"),
  });
  assert.equal(snapshot.origin, "network");
  assert.deepEqual(snapshot.items, []);
});

test("retry forces a refresh even when the cache is fresh", async () => {
  const storage = memoryStorage({
    [news.PROJECT_NEWS_CACHE_KEY]: news.encodeProjectNewsCache({ fetchedAtEpochMillis: 1000, items: expected }),
  });
  let calls = 0;
  const snapshot = await news.loadProjectNews({
    now: 2000,
    forceRefresh: true,
    storage,
    fetchImpl: async () => { calls += 1; return response("[]"); },
  });
  assert.equal(snapshot.origin, "network");
  assert.equal(calls, 1);
});

test("the checked-in fallback file is a valid release payload", () => {
  const parsed = news.parseProjectNewsPayload(fallback);
  assert.ok(Array.isArray(parsed));
  assert.ok(parsed.length >= 5);
  assert.ok(parsed.every((item) => news.isReleaseUrlAllowed(item.url)));
});

test("settings renders every news state and both locales have strings", () => {
  const settings = readFileSync(new URL("../src/pages/Settings.tsx", import.meta.url), "utf8");
  assert.match(settings, /import \{ ProjectNewsSection \} from "\.\.\/components\/ProjectNewsSection"/);
  assert.match(settings, /<Section title=\{m\.settings\.newsTitle\} nested>/);
  assert.match(settings, /<ProjectNewsSection \/>/);

  const component = readFileSync(new URL("../src/components/ProjectNewsSection.tsx", import.meta.url), "utf8");
  assert.match(component, /status: "loading"/);
  assert.match(component, /status: "error"/);
  assert.match(component, /state\.snapshot\.items\.length === 0/);
  assert.match(component, /className="news-card-title"/);
  assert.match(component, /m\.settings\.newsTitle/);
  assert.match(component, /m\.settings\.newsRetry/);
  assert.match(component, /target="_blank"/);
  assert.match(component, /rel="noreferrer noopener"/);

  const i18n = readFileSync(new URL("../src/lib/i18n.ts", import.meta.url), "utf8");
  for (const key of ["newsTitle", "newsLoading", "newsEmpty", "newsError", "newsRetry", "newsPrerelease", "newsOffline"]) {
    assert.equal((i18n.match(new RegExp(`\\b${key}:`, "g")) ?? []).length, 2, `${key} in ru and en`);
  }

  const css = readFileSync(new URL("../src/pages/settings-shell.css", import.meta.url), "utf8");
  assert.match(css, /\.news-item \{/);
  assert.match(css, /\.news-skeleton-row \{/);
  assert.match(css, /prefers-reduced-motion: reduce\) \{ \.news-skeleton-row/);

  const client = readFileSync(new URL("../src/lib/projectNewsClient.ts", import.meta.url), "utf8");
  assert.match(client, /userAgent: `Nimbo\/\$\{uiPackage\.version\}`/);
  assert.match(client, /fallback: fallbackPayload/);
  assert.doesNotMatch(client, /token|secret|password/i);
});

