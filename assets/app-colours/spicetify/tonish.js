// tonish's Spicetify extension, which keeps a running Spotify in tonish's
// colours: tonish writes this file, lists it in config-xpui.ini's extensions
// and applies Spicetify once, and Spotify runs it from its next start on.
// tonish writes over this file, and takes it out of the list again when its
// Spicetify switch goes off.

(() => {
  // spicetify refresh writes each new scheme into colors.css, which Spotify
  // reads only as its page loads: nothing tells the page that the file
  // changed, so the page reads it again whenever Spotify is shown and every
  // few seconds while it is, and nothing while it is hidden.
  const EVERY_MS = 2000;

  // spicetify links colors.css only where the theme has colours, by a
  // relative href, right after <body> (preprocess.go at v2.46.7). The page's
  // URL moves away from / as Spotify navigates, so the file is fetched from
  // the root.
  if (!document.querySelector("link.userCSS[href$='colors.css']")) {
    return;
  }

  // A <style> rather than a new href on the link, so that the colours change
  // in place without a frame of no colours while a sheet loads. The link
  // stays: spicetify writes colors.css in place rather than through a
  // rename, so a look may read half of it, and the link then gives the
  // variables that half lacks until the next look.
  //
  // The style goes at the end of the body, and stays there, because a
  // theme's script may set the same :root variables later in the page:
  // Comfy's theme.script.js appends a <style class="comfyScheme"> to the
  // body for the scheme picked in its own settings, at load and again once
  // it has fetched its schemes, wherever that scheme isn't color_scheme. It
  // also puts tonish's colours after user.css, which Comfy's keeps: it sets
  // these variables only under :root:has(#main…), which is more specific.
  const style = document.createElement("style");
  style.className = "tonishColours";
  document.body.append(style);

  function sheet(node) {
    return (
      node instanceof HTMLStyleElement ||
      (node instanceof HTMLLinkElement && node.relList.contains("stylesheet"))
    );
  }

  // Only a sheet after the style moves it, not every element the body
  // gains, since a move takes the sheet out of the page and puts it back,
  // which has every element's style worked out again. The move itself is a
  // change to the body's children, which finds nothing after the style, so
  // it doesn't move it again.
  function keepLast() {
    for (let next = style.nextElementSibling; next; next = next.nextElementSibling) {
      if (sheet(next)) {
        document.body.append(style);
        return;
      }
    }
  }

  new MutationObserver(keepLast).observe(document.body, { childList: true });

  let shown = null;
  let asking = false;
  let timer = null;

  async function look() {
    if (asking) {
      return;
    }
    asking = true;
    try {
      // no-store rather than a query that changes: Spotify serves its files
      // from Apps/xpui itself, and no file of its own is asked for with a
      // query, so whether one would still find colors.css is unknown.
      const response = await fetch("/colors.css", { cache: "no-store" });
      if (response.ok) {
        const text = await response.text();
        if (text !== shown) {
          style.textContent = text;
          shown = text;
        }
      }
    } catch {
      // The colours stay as they are until a look that reads the file.
    } finally {
      asking = false;
    }
  }

  function follow() {
    clearInterval(timer);
    timer = null;
    if (document.visibilityState === "visible") {
      look();
      timer = setInterval(look, EVERY_MS);
    }
  }

  document.addEventListener("visibilitychange", follow);
  window.addEventListener("focus", look);
  follow();
})();
