import { useEffect, useState } from "react";
import { Surface } from "./Universal";
import { useMessages } from "../lib/i18n";
import type { ProjectNewsSnapshot } from "../lib/projectNews";
import { loadNimboProjectNews } from "../lib/projectNewsClient";

type NewsState =
  | { status: "loading" }
  | { status: "ready"; snapshot: ProjectNewsSnapshot }
  | { status: "error" };

/**
 * «Новости проекта» из GitHub Releases.
 *
 * Загрузка идёт через TTL-кэш (6 часов), поэтому повторные открытия About не
 * дёргают API. `origin: "none"` — единственный случай, когда показываем
 * «Повторить»; пустой ответ API — это честное «Пока нет новостей».
 */
export function ProjectNewsSection() {
  const m = useMessages();
  const [state, setState] = useState<NewsState>({ status: "loading" });
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let cancelled = false;
    setState({ status: "loading" });
    loadNimboProjectNews({ forceRefresh: attempt > 0 })
      .then((snapshot) => {
        if (cancelled) return;
        setState(snapshot.origin === "none" ? { status: "error" } : { status: "ready", snapshot });
      })
      .catch(() => {
        if (!cancelled) setState({ status: "error" });
      });
    return () => { cancelled = true; };
  }, [attempt]);

  return <Surface className="news-card">
    <div className="news-card-head">
      <span className="news-card-title">{m.settings.newsTitle}</span>
    </div>
    {state.status === "loading" && (
      <div className="news-skeleton" role="status" aria-label={m.settings.newsLoading}>
        <span className="settings-visually-hidden">{m.settings.newsLoading}</span>
        {[0, 1, 2].map((index) => <span key={index} className="news-skeleton-row" aria-hidden="true" />)}
      </div>
    )}
    {state.status === "error" && (
      <div className="news-error" role="alert">
        <span>{m.settings.newsError}</span>
        <button type="button" className="news-retry" onClick={() => setAttempt((value) => value + 1)}>
          {m.settings.newsRetry}
        </button>
      </div>
    )}
    {state.status === "ready" && state.snapshot.items.length === 0 && (
      <p className="news-empty">{m.settings.newsEmpty}</p>
    )}
    {state.status === "ready" && state.snapshot.items.length > 0 && (
      <>
        {state.snapshot.origin === "fallback" && <p className="news-note">{m.settings.newsOffline}</p>}
        <div className="news-list">
          {state.snapshot.items.map((item) => (
            <a
              key={item.id}
              className="news-item"
              href={item.url}
              target="_blank"
              rel="noreferrer noopener"
            >
              <span className="news-item-head">
                <span className="news-item-title">{item.title}</span>
                <span className="news-item-tag">{item.version}</span>
                {item.prerelease && <span className="news-item-badge">{m.settings.newsPrerelease}</span>}
              </span>
              {item.summary && <span className="news-item-summary">{item.summary}</span>}
              <span className="news-item-date">{item.publishedAt.slice(0, 10)}</span>
            </a>
          ))}
        </div>
      </>
    )}
  </Surface>;
}
