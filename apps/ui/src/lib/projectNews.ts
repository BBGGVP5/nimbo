/**
 * Project news feed — the desktop/React mirror of the shared Kotlin parser.
 *
 * Both implementations must produce byte-identical items for the same GitHub
 * payload; `news/fixtures/releases-expected.json` is checked by the Kotlin
 * desktop test and by `tests/projectNews.test.mjs`.
 *
 * This module is deliberately dependency-free so Node tests can transpile and
 * import it directly; `projectNewsClient.ts` supplies the app version and the
 * bundled fallback file.
 */

export const PROJECT_NEWS_URL = "https://api.github.com/repos/BBGGVP5/nimbo/releases?per_page=10";
export const PROJECT_NEWS_MAX_ITEMS = 10;
export const PROJECT_NEWS_SUMMARY_LIMIT = 200;
export const PROJECT_NEWS_CACHE_TTL_MILLIS = 6 * 60 * 60 * 1000;
export const PROJECT_NEWS_CACHE_KEY = "nimbo.projectNews.cache.v1";
export const PROJECT_NEWS_FETCH_TIMEOUT_MILLIS = 8000;

export type ProjectNewsOrigin = "network" | "cache" | "fallback" | "none";

export interface ProjectNewsItem {
  id: number;
  tag: string;
  title: string;
  summary: string;
  publishedAt: string;
  url: string;
  prerelease: boolean;
  version: string;
}

export interface ProjectNewsCache {
  fetchedAtEpochMillis: number;
  items: ProjectNewsItem[];
}

export interface ProjectNewsSnapshot {
  items: ProjectNewsItem[];
  origin: ProjectNewsOrigin;
  fetchedAtEpochMillis: number;
}

const VERSION_TAG = /^[vV]?\d+\.\d+(?:\.\d+)?(?:[-+][0-9A-Za-z.\-]+)?$/;
const RELEASE_URL = /^https:\/\/github\.com\/BBGGVP5\/nimbo(?:\/.*)?$/i;
const CODE_FENCE = /```[\s\S]*?```/g;
const HTML_TAG = /<[^>]+>/g;
const MARKDOWN_IMAGE = /!\[([^\]]*)\]\([^)]*\)/g;
const MARKDOWN_LINK = /\[([^\]]+)\]\([^)]*\)/g;
const EMPHASIS_UNDERSCORE = /_([^_]+)_/g;
const HEADING = /^#{1,6}\s/;
const HORIZONTAL_RULE = /^(-{3,}|\*{3,}|_{3,})$/;
const TABLE_ROW = /^\|.*\|?$/;
const GITHUB_ALERT = /^\[![A-Za-z]+\]$/;
const LIST_BULLET = /^([-*+]|\d+\.)\s+/;
const BLOCK_QUOTE = /^>\s?/;

export function isReleaseUrlAllowed(url: string): boolean {
  return RELEASE_URL.test(url.trim());
}

export function summarizeProjectNews(body: string, limit = PROJECT_NEWS_SUMMARY_LIMIT): string {
  if (!body.trim()) return "";
  const lines = body
    .replace(CODE_FENCE, " ")
    .replace(HTML_TAG, " ")
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line.length > 0)
    .filter((line) => !HEADING.test(line))
    .filter((line) => !HORIZONTAL_RULE.test(line))
    .filter((line) => !TABLE_ROW.test(line))
    .map(stripInlineMarkdown)
    .filter((line) => line.length > 0)
    .filter((line) => !GITHUB_ALERT.test(line))
    .filter((line) => !line.toLowerCase().startsWith("full changelog"));
  return truncate(lines.join(" ").replace(/\s+/g, " ").trim(), limit);
}

function stripInlineMarkdown(line: string): string {
  let text = line.replace(BLOCK_QUOTE, "");
  text = text.replace(LIST_BULLET, "");
  text = text.replace(MARKDOWN_IMAGE, "");
  text = text.replace(MARKDOWN_LINK, "$1");
  text = text.replace(/\*\*/g, "").replace(/__/g, "").replace(/~~/g, "");
  text = text.replace(EMPHASIS_UNDERSCORE, "$1");
  text = text.replace(/\*/g, "").replace(/`/g, "");
  text = text.replace(HTML_TAG, " ");
  return text.trim();
}

function truncate(text: string, limit: number): string {
  if (text.length <= limit) return text;
  const hard = text.slice(0, limit);
  const boundary = hard.lastIndexOf(" ");
  const cut = boundary >= limit / 2 ? hard.slice(0, boundary) : hard;
  return `${cut.replace(/[\s,;:\-—("']+$/u, "").trimEnd()}…`;
}

function itemFromRelease(raw: unknown): ProjectNewsItem | null {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return null;
  const release = raw as Record<string, unknown>;
  if (release.draft === true) return null;

  const tag = typeof release.tag_name === "string" ? release.tag_name.trim() : "";
  if (!tag || !VERSION_TAG.test(tag)) return null;

  const url = typeof release.html_url === "string" ? release.html_url.trim() : "";
  if (!isReleaseUrlAllowed(url)) return null;

  const name = typeof release.name === "string" ? release.name.trim() : "";
  const body = typeof release.body === "string" ? release.body : "";
  const id = typeof release.id === "number" && Number.isFinite(release.id) ? release.id : hashString(tag);
  return {
    id,
    tag,
    title: name || tag,
    summary: summarizeProjectNews(body),
    publishedAt: typeof release.published_at === "string" ? release.published_at : "",
    url,
    prerelease: release.prerelease === true,
    version: tag.replace(/^[vV]/, ""),
  };
}

function hashString(value: string): number {
  let hash = 0;
  for (let index = 0; index < value.length; index += 1) {
    hash = ((hash << 5) - hash + value.charCodeAt(index)) | 0;
  }
  return hash;
}

/** Parses an already-decoded payload. `null` means "not a JSON array". */
export function parseProjectNewsPayload(payload: unknown): ProjectNewsItem[] | null {
  if (!Array.isArray(payload)) return null;
  return payload
    .map(itemFromRelease)
    .filter((item): item is ProjectNewsItem => item !== null)
    .sort((left, right) => {
      if (left.publishedAt !== right.publishedAt) return left.publishedAt < right.publishedAt ? 1 : -1;
      if (left.id === right.id) return 0;
      return left.id < right.id ? 1 : -1;
    })
    .slice(0, PROJECT_NEWS_MAX_ITEMS);
}

/** Parses raw GitHub JSON. `null` means "malformed", `[]` means "no releases". */
export function parseProjectNews(raw: string): ProjectNewsItem[] | null {
  try {
    return parseProjectNewsPayload(JSON.parse(raw));
  } catch {
    return null;
  }
}

export function encodeProjectNewsCache(cache: ProjectNewsCache): string {
  return JSON.stringify(cache);
}

export function decodeProjectNewsCache(raw: string | null | undefined): ProjectNewsCache | null {
  if (!raw) return null;
  try {
    const parsed = JSON.parse(raw) as Partial<ProjectNewsCache> | null;
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return null;
    if (typeof parsed.fetchedAtEpochMillis !== "number" || !Number.isFinite(parsed.fetchedAtEpochMillis)) return null;
    if (!Array.isArray(parsed.items)) return null;
    const items = parsed.items
      .map((item) => normalizeItem(item))
      .filter((item): item is ProjectNewsItem => item !== null);
    return { fetchedAtEpochMillis: parsed.fetchedAtEpochMillis, items };
  } catch {
    return null;
  }
}

function normalizeItem(raw: unknown): ProjectNewsItem | null {
  if (!raw || typeof raw !== "object") return null;
  const item = raw as Partial<ProjectNewsItem>;
  if (typeof item.id !== "number" || typeof item.tag !== "string" || typeof item.url !== "string") return null;
  if (!isReleaseUrlAllowed(item.url)) return null;
  return {
    id: item.id,
    tag: item.tag,
    title: typeof item.title === "string" ? item.title : item.tag,
    summary: typeof item.summary === "string" ? item.summary : "",
    publishedAt: typeof item.publishedAt === "string" ? item.publishedAt : "",
    url: item.url,
    prerelease: item.prerelease === true,
    version: typeof item.version === "string" ? item.version : item.tag.replace(/^[vV]/, ""),
  };
}

export function isProjectNewsCacheFresh(
  cache: ProjectNewsCache,
  nowEpochMillis: number,
  ttlMillis = PROJECT_NEWS_CACHE_TTL_MILLIS,
): boolean {
  return nowEpochMillis - cache.fetchedAtEpochMillis <= ttlMillis;
}

type ProjectNewsStorage = Pick<Storage, "getItem" | "setItem">;

function browserStorage(): ProjectNewsStorage | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
}

export interface ProjectNewsLoadOptions {
  now?: number;
  forceRefresh?: boolean;
  fetchImpl?: typeof fetch;
  storage?: ProjectNewsStorage | null;
  fallback?: unknown;
  ttlMillis?: number;
  userAgent?: string;
}

/**
 * Same five rules as the shared Kotlin repository: fresh cache wins, network
 * refresh fills the cache, failures fall back to the (stale) cache and then to
 * the bundled releases. `origin: "none"` is the only state that shows Retry.
 */
export async function loadProjectNews(options: ProjectNewsLoadOptions = {}): Promise<ProjectNewsSnapshot> {
  const now = options.now ?? Date.now();
  const ttl = options.ttlMillis ?? PROJECT_NEWS_CACHE_TTL_MILLIS;
  const storage = options.storage === undefined ? browserStorage() : options.storage;
  const fallback = options.fallback ?? [];
  const fetcher = options.fetchImpl ?? fetch;

  const cached = decodeProjectNewsCache(readCache(storage));
  if (!options.forceRefresh && cached && isProjectNewsCacheFresh(cached, now, ttl)) {
    return snapshot(cached, "cache");
  }

  const fetched = await fetchReleases(fetcher, options.userAgent ?? "Nimbo/desktop");
  if (fetched !== null) {
    const fresh = { fetchedAtEpochMillis: now, items: fetched };
    writeCache(storage, encodeProjectNewsCache(fresh));
    return snapshot(fresh, "network");
  }

  if (cached) return snapshot(cached, "cache");

  const bundled = parseProjectNewsPayload(fallback) ?? [];
  return snapshot(
    { fetchedAtEpochMillis: 0, items: bundled },
    bundled.length > 0 ? "fallback" : "none",
  );
}

async function fetchReleases(fetcher: typeof fetch, userAgent: string): Promise<ProjectNewsItem[] | null> {
  const controller = typeof AbortController === "undefined" ? null : new AbortController();
  const timer = controller ? setTimeout(() => controller.abort(), PROJECT_NEWS_FETCH_TIMEOUT_MILLIS) : null;
  try {
    const response = await fetcher(PROJECT_NEWS_URL, {
      headers: {
        Accept: "application/vnd.github+json",
        "User-Agent": userAgent,
      },
      signal: controller?.signal,
    });
    if (!response.ok) return null;
    return parseProjectNews(await response.text());
  } catch {
    return null;
  } finally {
    if (timer !== null) clearTimeout(timer);
  }
}

function readCache(storage: ProjectNewsStorage | null): string | null {
  try {
    return storage?.getItem(PROJECT_NEWS_CACHE_KEY) ?? null;
  } catch {
    return null;
  }
}

function writeCache(storage: ProjectNewsStorage | null, value: string): void {
  try {
    storage?.setItem(PROJECT_NEWS_CACHE_KEY, value);
  } catch {
    // Private mode or a full quota: the feed still renders from the network.
  }
}

function snapshot(cache: ProjectNewsCache, origin: ProjectNewsOrigin): ProjectNewsSnapshot {
  return { items: cache.items, origin, fetchedAtEpochMillis: cache.fetchedAtEpochMillis };
}
