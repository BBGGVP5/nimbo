import uiPackage from "../../package.json";
import fallbackPayload from "../data/news-fallback.json";
import { loadProjectNews, type ProjectNewsLoadOptions, type ProjectNewsSnapshot } from "./projectNews";

/** Bundled offline feed, generated from the same GitHub payload by tools/news. */
export const PROJECT_NEWS_FALLBACK: unknown = fallbackPayload;

/** The one entry point UI code should call: app version + bundled fallback. */
export function loadNimboProjectNews(
  options: Omit<ProjectNewsLoadOptions, "fallback" | "userAgent"> = {},
): Promise<ProjectNewsSnapshot> {
  return loadProjectNews({
    ...options,
    fallback: fallbackPayload,
    userAgent: `Nimbo/${uiPackage.version}`,
  });
}
