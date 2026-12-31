import { useEffect, useState } from "preact/hooks";
import { parseRoute } from "./routes.js";

const listeners = new Set();
let lastNavigation = "push";
// True when the current route was reached with the browser's Back/Forward.
export function cameFromHistory() {
  return lastNavigation === "pop";
}
export function navigate(path) {
  lastNavigation = "push";
  window.history.pushState({}, "", path);
  emit();
  // Start a new page at its heading; Back/Forward use their saved scroll position.
  window.scrollTo(0, 0);
}
function emit() {
  const { pathname, search } = window.location;
  const route = parseRoute(pathname, search);
  listeners.forEach((l) => l(route));
}
if (typeof window !== "undefined") {
  window.addEventListener("popstate", () => {
    lastNavigation = "pop";
    emit();
  });
}

export function useRoute() {
  const [route, setRoute] = useState(() => parseRoute(window.location.pathname, window.location.search));
  useEffect(() => {
    listeners.add(setRoute);
    return () => listeners.delete(setRoute);
  }, []);
  return route;
}

// intercept plain <a href> clicks inside the app for SPA navigation
export function onLinkClick(event) {
  const a = event.target.closest("a[href^='/']");
  if (!a || a.target || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
  event.preventDefault();
  navigate(a.getAttribute("href"));
}
