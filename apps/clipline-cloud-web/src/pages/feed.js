import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { html } from "../lib/html.js";
import { api, apiWriteCount } from "../lib/api.js";
import { cameFromHistory, navigate } from "../lib/router.js";
import { useApiResource } from "../lib/use-api-resource.js";
import { formatDuration, formatViews } from "../lib/format.js";
import { publicMediaPath, publicPosterPath, publicThumbPath } from "../lib/media.js";
import { ClipCard, clipAuthor } from "../components/ClipCard.js";
import { EmptyState } from "../components/EmptyState.js";

// Sort values are API contract keys and must stay synchronized with the server.
const SORTS = [
  ["uploaded_at_desc", "Uploaded newest"],
  ["uploaded_at_asc", "Uploaded oldest"],
  ["recorded_at_desc", "Recorded newest"],
  ["recorded_at_asc", "Recorded oldest"],
  ["created_at_desc", "Created newest"],
  ["created_at_asc", "Created oldest"],
  ["duration_desc", "Duration longest"],
  ["duration_asc", "Duration shortest"],
  ["title_asc", "Title A-Z"],
  ["title_desc", "Title Z-A"],
];

const MAX_GAME_CHIPS = 6;
const PUBLIC_PAGE_SIZE = 60;
const GAME_CATEGORY_ID_PATTERN = /^[0-9A-HJKMNP-TV-Z]{26}$/i;

export function isGameCategoryId(value) {
  return GAME_CATEGORY_ID_PATTERN.test(String(value || "").trim());
}

export function publicFeedParams(query) {
  const params = new URLSearchParams();
  params.set("page_size", String(PUBLIC_PAGE_SIZE));
  if (query.sort !== "uploaded_at_desc") params.set("sort", query.sort);
  if (query.game) {
    params.set(isGameCategoryId(query.game) ? "game_category_id" : "game", query.game);
  }
  if (query.q) params.set("q", query.q);
  if (query.cursor) params.set("cursor", query.cursor);
  return params;
}

export function gameLabel(clip) {
  return clip?.game_display_name || clip?.game_name || "No game";
}

export function feedGameChips(games, activeGame, max = MAX_GAME_CHIPS) {
  const sortedGames = [...(games || [])].sort((a, b) => (b.clip_count || 0) - (a.clip_count || 0));
  const topGames = sortedGames.slice(0, max);
  const normalizedActiveGame = String(activeGame || "").trim();
  const activeInTop = normalizedActiveGame && topGames.some((game) => game.category_id === normalizedActiveGame);
  const activeGameChip =
    normalizedActiveGame && !activeInTop
      ? sortedGames.find((game) => game.category_id === normalizedActiveGame) || { category_id: normalizedActiveGame, clip_count: 0 }
      : null;
  const chips = activeGameChip ? [activeGameChip, ...topGames] : topGames;
  const visibleGames = new Set(chips.map((game) => game.category_id));
  const extraGameCount = sortedGames.filter((game) => !visibleGames.has(game.category_id)).length;
  return { chips, extraGameCount };
}

// Outlives FeedPage so Back from a clip or profile restores the loaded batches
// and scroll position. ponytail: only the last-viewed feed is kept.
// Any write since the snapshot (e.g. a clip made private or deleted) discards it.
let feedSnapshot = null; // { key, firstPage, clips, next, scrollY, writes }

// Infinite scroll: the first page comes from useApiResource; later pages are
// appended as the sentinel below the grid nears the viewport. Everything resets
// when the filter (and so the first-page URL) changes.
function useMoreClips(feedResource, query, firstPage, restore) {
  const [more, setMore] = useState(() => restore
    ? { key: feedResource, clips: restore.clips, next: restore.next, error: null }
    : { key: feedResource, clips: [], next: undefined, error: null });
  const loading = useRef(null);
  const current = more.key === feedResource ? more : { key: feedResource, clips: [], next: undefined, error: null };
  const next = current.next === undefined ? firstPage?.next_cursor || null : current.next;

  const loadMore = useCallback(() => {
    if (!next || loading.current === feedResource) return;
    const key = feedResource;
    loading.current = key;
    const done = () => { if (loading.current === key) loading.current = null; };
    api(`/api/v1/public/clips?${publicFeedParams({ ...query, cursor: next })}`).then(
      (page) => {
        done();
        setMore((s) => ({ key, clips: [...(s.key === key ? s.clips : []), ...(page?.clips || [])],
          next: page?.next_cursor || null, error: null }));
      },
      (error) => {
        done();
        setMore((s) => ({ ...(s.key === key ? s : { key, clips: [] }), next, error }));
      }
    );
  }, [feedResource, next]);

  return { clips: current.clips, next, hasMore: Boolean(next), error: current.error, loadMore };
}

function ScrollSentinel({ onVisible }) {
  const ref = useRef(null);
  useEffect(() => {
    if (!ref.current || typeof IntersectionObserver === "undefined") return undefined;
    const observer = new IntersectionObserver((entries) => {
      if (entries.some((e) => e.isIntersecting)) onVisible();
    }, { rootMargin: "800px 0px" });
    observer.observe(ref.current);
    return () => observer.disconnect();
  }, [onVisible]);
  return html`<div ref=${ref} class="feed-more" aria-hidden="true"></div>`;
}

export function FeedPage({ route }) {
  const query = {
    sort: "uploaded_at_desc",
    q: "",
    ...route.query,
    game: route.name === "publicGame" ? route.game : route.query?.game || "",
  };
  const feedResource = `/api/v1/public/clips?${publicFeedParams(query)}`;
  const [restore] = useState(() =>
    cameFromHistory() && feedSnapshot?.key === feedResource && feedSnapshot.writes === apiWriteCount()
      ? feedSnapshot : null);
  const restoring = restore?.key === feedResource ? restore : null;
  const { data, error } = useApiResource(feedResource, 0, restoring?.firstPage || null);
  const more = useMoreClips(feedResource, query, data, restoring);

  useLayoutEffect(() => {
    if (restoring) window.scrollTo(0, restoring.scrollY);
  }, []);
  useEffect(() => {
    if (!data) return;
    const scrollY = feedSnapshot?.key === feedResource ? feedSnapshot.scrollY : 0;
    feedSnapshot = { key: feedResource, firstPage: data, clips: more.clips, next: more.next, scrollY,
      writes: apiWriteCount() };
  }, [feedResource, data, more.clips, more.next]);
  useEffect(() => {
    const onScroll = () => {
      if (feedSnapshot?.key === feedResource) feedSnapshot.scrollY = window.scrollY;
    };
    window.addEventListener("scroll", onScroll, { passive: true });
    return () => window.removeEventListener("scroll", onScroll);
  }, [feedResource]);
  const { data: gameData } = useApiResource("/api/v1/public/games", 0, { games: [] });
  const games = gameData?.games || [];

  const setQ = (patch) => navigate(feedPath({ ...query, ...patch }));

  if (error) {
    return html`<main class="page">
      <${EmptyState} name="alert" title="Couldn't load the feed" body=${error.message} />
    </main>`;
  }

  const clips = data?.clips && [...data.clips, ...more.clips];
  const hasFilter = Boolean(query.game || query.q);
  const isDefaultView = !hasFilter;

  const { chips: gameChips, extraGameCount } = feedGameChips(games, query.game);

  return html`<main class="page">
    ${clips == null
      ? html`<${SkeletonGrid} />`
      : clips.length === 0
      ? html`<${EmptyState} name="film"
          title=${hasFilter ? "No clips match this filter" : "No public clips yet"}
          body=${hasFilter
            ? "Try a different game, search, or clear your filters."
            : "Clips shared as public from a library will show up here."}
          action=${hasFilter && html`<a class="btn" href="/">Clear filters</a>`} />`
      : html`
        ${isDefaultView ? renderHero(clips) : ""}
        <div class="feed-toolbar">
          <h2>Latest uploads</h2>
          <select class="input" aria-label="Sort clips" value=${query.sort} onChange=${(e) => setQ({ sort: e.target.value })}>
            ${SORTS.map(([v, l]) => html`<option value=${v}>${l}</option>`)}
          </select>
          <div class="chips">
            <button class=${`chip ${!query.game ? "chip-on" : ""}`} onClick=${() => setQ({ game: "" })}>All</button>
            ${gameChips.map((g) => html`<button
              class=${`chip ${query.game === g.category_id ? "chip-on" : ""}`}
              onClick=${() => setQ({ game: g.category_id })}>${g.display_name}</button>`)}
            ${extraGameCount > 0 && html`<a class="chip" href="/games">+${extraGameCount}</a>`}
          </div>
        </div>
        <div class="card-grid">
          ${(isDefaultView ? clips.slice(4) : clips).map(
            // Override the API's absolute thumbnail_url with the relative
            // path so ClipCard's poster survives host-alias CSP (see media.js).
            // media_url is likewise supplied so ClipCard's HoverPreview has
            // something to play — the public listing response never sends one.
            (c) => html`<${ClipCard} clip=${{ ...c, thumbnail_url: publicThumbPath(c), media_url: publicMediaPath(c) }}
              href=${shareHref(c)} showAuthor />`
          )}
        </div>
        ${more.error
          ? html`<div class="feed-more">
              <span class="muted">Couldn't load more clips.</span>
              <button class="btn" type="button" onClick=${more.loadMore}>Retry</button>
            </div>`
          : more.hasMore && html`<${ScrollSentinel} onVisible=${more.loadMore} />`}
      `}
  </main>`;
}

function renderHero(clips) {
  const [hero, ...rest] = clips;
  const sideRows = rest.slice(0, 3);
  return html`<p class="kicker">Now playing on this server</p>
    <section class="hero">
      <a class="hero-main" href=${shareHref(hero)}>
        <img src=${publicPosterPath(hero)} alt="" loading="lazy" />
        <span class="hero-caption"><span class="hero-title">▶ ${hero.title}</span><span class="hero-game">${gameLabel(hero)} · ${formatDuration(hero.duration_ms)}</span></span>
      </a>
      <div class="hero-side">
        ${sideRows.map(
          (c) => html`<a class="hero-row" href=${shareHref(c)}>
            <span class="hero-thumb">
              <img src=${publicThumbPath(c)} alt="" loading="lazy" />
              <span class="dur-pill">${formatDuration(c.duration_ms)}</span>
            </span>
            <span class="hero-copy"><b>${c.title}</b>
              <small>${clipAuthor(c)} · ${gameLabel(c)} · ${formatViews(c.view_count)}</small></span>
          </a>`
        )}
      </div>
    </section>`;
}

function SkeletonGrid({ count = 8 }) {
  return html`<div class="card-grid">
    ${Array.from({ length: count }, (_, i) => html`<div class="clip-card" key=${i}>
      <div class="skeleton-thumb"></div>
      <div class="skeleton-line"></div>
      <div class="skeleton-line is-short"></div>
    </div>`)}
  </div>`;
}

function shareHref(clip) {
  return `/c/${encodeURIComponent(clip.share_id)}`;
}

// Keep public feed URLs compact: the default sort is omitted; a `q` filter routes to /search
// (carrying `game` along as a query param if present); a bare `game` filter
// routes to /game/<name>; otherwise falls back to /search or / when empty.
export function feedPath({ sort = "uploaded_at_desc", game = "", q = "" } = {}) {
  const params = new URLSearchParams();
  const normalizedSort = sort || "uploaded_at_desc";
  const normalizedGame = String(game || "").trim();
  const normalizedQuery = String(q || "").trim();
  if (normalizedSort !== "uploaded_at_desc") {
    params.set("sort", normalizedSort);
  }
  if (normalizedQuery) {
    params.set("q", normalizedQuery);
    if (normalizedGame) {
      params.set("game", normalizedGame);
    }
    return `/search?${params.toString()}`;
  }
  if (normalizedGame) {
    const query = params.toString();
    return `/game/${encodeURIComponent(normalizedGame)}${query ? `?${query}` : ""}`;
  }
  const query = params.toString();
  return query ? `/search?${query}` : "/";
}
