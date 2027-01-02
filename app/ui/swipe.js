// Swipes, in the new look only (Astra's pull request 6; Joey, Dec 31, 2026: "you build astra's stuff"). With a finger on the screen or
// two on a trackpad:
//
// - A page goes back when it is swiped to the right, and forward to the left. An arrow comes in from the edge, its ring fills with
//   the way, and once that is full the page goes. The pages slide over each other then, also with the keys for it (`turnPage`).
// - A song has its keys beside it: to the right Play next and Add to queue, to the left Love. In the queue Play next and Take out.
//   What was done can be taken back for a while.
//
// A mouse never swipes: pulled over songs it picks them (several.js). How it looks, and every distance and time, is in
// refresh/look.css, under the names that begin with --sw-. The Mac, the iPhone and the iPad do the same, by docs/SWIPES.md.
//
// Read after library.js, queue.js and several.js.
"use strict";

// Over a song a swipe is the song's, but this near the edge of the page it is the page's. A trackpad that was quiet for this
// long, in ms, is let go. A row under this width has its keys without words.
const SWIPE_EDGE = 40, SWIPE_QUIET = 120, SWIPE_NARROW = 480;
const swipeSize = (name) => parseFloat(getComputedStyle(document.documentElement).getPropertyValue(`--sw-${name}`));

// What is under way. `by` is how far to the right, `finger` the pointer it is, or null on a trackpad. Before it is clear what it
// is, `does` is null. `spent` once nothing more comes of it.
let swipe = null;
// The song whose keys are open, or on their way: {row, side, x, open, acts, ...}. One that shuts already is not it any more, and
// stands at its row only (`row.tray`).
let swipeTray = null;
let swipeQuiet = 0, swipeSpent = 0;

// ---- One page to another

// `does` is `back` or `forward`. The page on top leaves to the right, and the one before it comes up from under it; forward the
// other way round. The large cover of an album flies to where its card is. A press that shuts the Settings slides nothing.
function turnPage(does) {
  swipeShuts();
  const to = (does === back ? trail : ahead).at(-1);
  // Back to the one that had only stayed until the next one is there: nothing has to slide.
  if (!refreshOn || !to?.nodes || to === stays || !byId("settings").hidden || nowIsOpen() || isCalm() || document.hidden || !document.startViewTransition) return does();
  const root = document.documentElement, from = pageSeen(), album = [from, to.place].find((place) => place?.kind === "album")?.id;
  const card = album && `.card[data-album="${CSS.escape(album)}"] .cover`, pane = byId("library").getBoundingClientRect();
  const sleeve = () => {
    const seen = pageSeen();
    return [...view.querySelectorAll(seen.kind === "album" && seen.id === album ? ".release-cover" : card)].find((one) => {
      const { top, bottom, left, right } = one.getBoundingClientRect();
      return right > left && top >= pane.top - 1 && bottom <= pane.bottom + 1;
    });
  };
  // On a page that has no card of the album the cover goes with its own page.
  const flies = album && (from.kind !== "album" || from.id !== album || to.nodes.some((node) => node.querySelector?.(card))) ? sleeve() : null;
  flies?.classList.add("sw-sleeve");
  root.style.setProperty("--sw-pane", `${pane.width}px`);
  root.classList.add("is-turning", does === back ? "turns-back" : "turns-on");
  // The map lies behind the whole window. To it and from it one simply turns into the other.
  root.classList.toggle("turns-map", [from, to.place].some((place) => place?.kind === "orbits"));
  const turn = document.startViewTransition(() => {
    flies?.classList.remove("sw-sleeve");
    does();
    const lands = flies && sleeve();
    lands?.classList.add("sw-sleeve");
    root.classList.toggle("no-sleeve", !lands);
    turn.lands = lands;
  });
  swipeTurn = turn;
  // (one that is skipped because the next one began, or because the window is not in sight, is not an error)
  turn.ready.catch(() => {});
  turn.finished.catch(() => {}).then(() => {
    turn.lands?.classList.remove("sw-sleeve");
    if (swipeTurn !== turn) return;
    root.classList.remove("is-turning", "turns-back", "turns-on", "turns-map", "no-sleeve");
  });
}
let swipeTurn = null;

const swipeArrow = document.createElement("div");
swipeArrow.setAttribute("aria-hidden", "true");
swipeArrow.innerHTML = '<svg viewBox="0 0 52 52" fill="none" stroke="currentColor"><circle class="sw-arc" cx="26" cy="26" r="24" pathLength="100" transform="rotate(-90 26 26)"/><path d="M29 18l-8 8 8 8" stroke-width="2"/></svg>';

// How far a page is swiped: the arrow at the edge it comes from, and whether letting go counts.
const pageSwipe = {
  begin(it) {
    it.does = it.by > 0 ? back : forward;
    it.can = !(it.by > 0 ? byId("back") : forwardKey).disabled;
    if (!it.can) return;
    const pane = it.pane.getBoundingClientRect(), foot = Math.min(pane.bottom, byId("bar").getBoundingClientRect().top);
    swipeArrow.className = `sw-arrow${it.by > 0 ? "" : " sw-ahead"}`;
    Object.assign(swipeArrow.style, { left: `${it.by > 0 ? pane.left : pane.right}px`, top: `${(Math.max(pane.top, 0) + foot) / 2}px` });
    document.body.append(swipeArrow);
  },
  move(it) {
    it.share = Math.min(1, Math.max(0, (it.does === back ? it.by : -it.by) / swipeSize("go")));
    swipeArrow.style.setProperty("--sw-progress", it.share.toFixed(3));
    // A trackpad does not say when it is let go, and what runs out after that looks the same.
    if (it.can && it.share === 1 && it.finger === null) swipeEnds(true);
  },
  end(it, counts) {
    if (!it.can) return;
    const goes = counts && it.share === 1;
    swipeArrow.classList.add(goes ? "sw-fired" : "sw-dismiss");
    setTimeout(() => swipeArrow.matches(".sw-fired, .sw-dismiss") && swipeArrow.remove(), swipeSize(goes ? "flash" : "retract"));
    if (goes) turnPage(it.does);
  },
};

// ---- A song and its keys

// The songs of a row, and what its keys do: sign, words, what comes of it. The first of two is the one that a long pull does.
function swipeKeys(row, right) {
  const queued = row.matches(".queue-row"), song = queued ? queue.songs[songAt(row)] : row.several.song;
  if (!right) return lineUp ? [[song.loved ? "loved" : "love", song.loved ? "Take back" : "Love", () => swipeLoves(row, !song.loved)]] : [];
  if (!queued) return [["playNext", "Play next", () => swipeAdds(row, true)], ["playLast", "Add to queue", () => swipeAdds(row, false)]];
  return [...(songAt(row) > nextPlace() ? [["playNext", "Play next", () => swipeMoves(row)]] : []), ["out", "Take out", () => swipeTakes(row)]];
}

const songSwipe = {
  begin(it) {
    // The keys that are open already are pulled on, or shut.
    it.from = 0;
    if (swipeTray?.row === it.row) {
      cancelAnimationFrame(swipeTray.frame);
      it.from = swipeTray.x;
      return;
    }
    swipeShuts();
    if (it.row.tray) swipeClears(it.row.tray);
    const right = it.by > 0, keys = swipeKeys(it.row, right);
    if (!keys.length) return;
    const wide = it.row.clientWidth, short = wide < SWIPE_NARROW;
    const widths = right ? keys.map((_, nth) => (short ? swipeSize("short") : swipeSize(nth ? "queue" : "key"))) : [swipeSize("love")];
    const words = it.row.querySelector(".track-title, .past-words, .queue-song"), box = el("div", "sw-tray");
    box.append(...keys.map(([icon, name, act]) => {
      const key = press(`sw-action${right ? "" : " sw-heart"}`, (event) => {
        event.stopPropagation();
        swipeShuts();
        act();
      });
      buttonIcon(key, icon, name);
      key.append(el("span", "", name));
      return key;
    }));
    const text = words.getBoundingClientRect().left - it.row.getBoundingClientRect().left;
    // (`acts`: what a long pull does. Nothing is taken out that way.)
    swipeTray = it.row.tray = { row: it.row, side: right ? 1 : -1, x: 0, wide, text, open: widths.reduce((sum, one) => sum + one, 0), acts: keys[0][0] !== "out" ? keys[0][2] : null, frame: 0, scrolled: swipeScrolled(it.row) };
    for (const [name, value] of [["row", wide], ["text-start", text]]) it.row.style.setProperty(`--sw-${name}`, `${value}px`);
    it.row.classList.add("sw-active");
    it.row.classList.toggle("sw-left", !right);
    it.row.classList.toggle("sw-short", right && short);
    it.row.append(box);
  },
  move(it) {
    if (!swipeTray) return;
    const { side, open } = swipeTray, far = swipeFar(), most = it.finger === null ? open : far;
    let x = Math.max(0, (it.from + it.by) * side);
    // Further than it has to go it gives way less and less.
    if (x > most) x = most + (x - most) * (it.finger === null ? 0 : 0.2);
    drawTray(swipeTray, x * side, it.finger !== null && Boolean(swipeTray.acts) && x >= far);
  },
  end(it, counts) {
    if (!swipeTray) return;
    const { x, side, acts, row, open } = swipeTray;
    if (counts && row.classList.contains("sw-ready")) {
      swipeShuts();
      acts();
    } else if (x * side >= swipeSize("open")) trayLands(swipeTray, open);
    else swipeShuts();
  },
};
// From where on letting go does the first key at once.
const swipeFar = () => (swipeTray.side > 0 ? swipeTray.open : 0) + swipeSize("toggle");
const swipeScrolled = (row) => (row.closest("#queue-box") || scroller()).scrollTop;

// Draws the row with its keys open by `x`, to the left when it is below 0.
function drawTray(tray, x, ready) {
  const { row, wide, text, open } = tray, reveal = Math.abs(x);
  tray.x = x;
  row.classList.toggle("sw-ready", ready);
  const set = (name, value) => row.style.setProperty(`--sw-${name}`, value);
  set("x", `${x}px`);
  set("reveal", `${reveal}px`);
  set("letter", Math.min(1, Math.max(0, (reveal / open - 0.6) / 0.4)).toFixed(3));
  // The name goes along to the left until it is at the edge. Beside it stands the time.
  set("lead", `${Math.max(x, Math.min(0, 12 - text))}px`);
  set("title", `${Math.max(48, wide - reveal - 84 - Math.max(12, text + x))}px`);
}

// Lets the keys run to where they stay: open by `to`, or shut.
function trayLands(tray, to) {
  const from = Math.abs(tray.x), began = performance.now(), takes = isCalm() ? 0 : swipeSize("land");
  tray.row.classList.remove("sw-ready");
  cancelAnimationFrame(tray.frame);
  const step = (now) => {
    const share = takes ? Math.min(1, Math.max(0, (now - began) / takes)) : 1;
    drawTray(tray, (from + (to - from) * (1 - (1 - share) ** 3)) * tray.side, false);
    if (share < 1) tray.frame = requestAnimationFrame(step);
    else if (!to) swipeClears(tray);
  };
  step(began);
}

function swipeClears(tray) {
  cancelAnimationFrame(tray.frame);
  tray.row.classList.remove("sw-active", "sw-left", "sw-short", "sw-ready");
  for (const name of ["x", "reveal", "letter", "lead", "title", "row", "text-start"]) tray.row.style.removeProperty(`--sw-${name}`);
  tray.row.querySelector(":scope > .sw-tray")?.remove();
  delete tray.row.tray;
}

// The keys that are open go: another page comes, or something else was pressed.
function swipeShuts() {
  const tray = swipeTray;
  swipeTray = null;
  if (tray?.row.checkVisibility()) trayLands(tray, 0);
  else if (tray) swipeClears(tray);
}

// ---- What the keys do, each with its way back

async function swipeAdds(row, next) {
  const [song] = await severalSongs([row]), before = new Set(queue.serials);
  if (!song || !(await addToQueue([song], next))) return;
  // The note says it, where the hand is.
  said("library-said", "", false);
  const serial = queue.serials.find((one) => !before.has(one));
  swipeSays(next ? "playNext" : "playLast", song, next ? "plays next" : "is in the queue", () => {
    const at = queue.serials.indexOf(serial);
    // It plays by now: it is not cut off.
    if (at >= 0 && at !== queue.at) change(tauri.core.invoke("queue_remove", { at }));
  });
}

// Where a song that stood at `at` belongs: behind the nearest one before it that is still in the queue by then.
function placeBehind(at) {
  const before = queue.serials.slice(0, at).reverse();
  return () => queue.serials.indexOf(before.find((serial) => queue.serials.includes(serial))) + 1;
}

async function swipeMoves(row) {
  const at = songAt(row), song = queue.songs[at], serial = queue.serials[at], place = placeBehind(at);
  if (!(await moveInQueue(row, nextPlace()))) return;
  swipeSays("playNext", song, "plays next", () => {
    const now = queue.serials.indexOf(serial), back = place() - 1;
    if (now > (queue.at ?? -1) && back > now) change(tauri.core.invoke("queue_move", { at: now, to: back }));
  });
}

async function swipeTakes(row) {
  const at = songAt(row), song = queue.songs[at], serial = queue.serials[at], place = placeBehind(at);
  if (!(await change(tauri.core.invoke("queue_remove", { at })))) return;
  swipeSays("out", song, "is out of the queue", () => change(tauri.core.invoke("queue_put_back", { song, serial, at: place() })));
}

async function swipeLoves(row, on) {
  const [song] = row.matches(".queue-row") ? [queue.songs[songAt(row)]] : await severalSongs([row]);
  if (!song) return;
  // Of a song of the past it is only known now. One that had its heart already keeps it, and there is nothing to take back.
  if (Boolean(song.loved) === on) return swipeSays("loved", song, "is loved already");
  if (await loveOrSay(song, on)) swipeSays(on ? "loved" : "love", song, on ? "is loved" : "is not loved any more", () => loveOrSay(song, !on));
}

// Says for a while what was done, with an Undo when there is one (notices.js).
const swipeSays = (icon, song, words, undo) => stackSays({ icon, name: song.title || "No title", words, about: song.id, undo });

// ---- What is a swipe

// What a swipe that begins here would do, or null. What can be scrolled to the side, or is pulled itself, keeps that.
function swipeAt(target, x) {
  const pane = target.closest?.("#library, #settings, #queue-box");
  if (!pane || document.querySelector("dialog[open], .in-hand") || !editMenu.hidden) return null;
  for (let box = target; box !== pane; box = box.parentElement) {
    const style = getComputedStyle(box);
    if (style.touchAction === "none" || box.matches("input, textarea") || (box.scrollWidth > box.clientWidth + 1 && /auto|scroll/.test(style.overflowX))) return null;
  }
  const { left, right } = pane.getBoundingClientRect(), queued = pane.id === "queue-box", row = target.closest(queued ? ".queue-row:not(.queue-now, .is-before-now, .is-gone)" : ".track[data-song]");
  if (queued) return row ? { kind: songSwipe, row } : null;
  if (row?.several && x > left + SWIPE_EDGE && x < right - SWIPE_EDGE) return several.rows.size || !pageIsFree() ? null : { kind: songSwipe, row };
  return { kind: pageSwipe, pane };
}

function swipeGoes(by) {
  swipe.by = by;
  if (!swipe.goes) {
    swipe.goes = true;
    swipe.kind.begin(swipe);
  }
  if (!swipe.waits) swipe.waits = requestAnimationFrame(() => {
    if (swipe) swipe.waits = 0;
    if (swipe?.goes && !swipe.spent) swipe.kind.move(swipe);
  });
}

// It is let go, or with `counts` false taken away.
function swipeEnds(counts) {
  const was = swipe;
  if (!was || was.spent) return;
  cancelAnimationFrame(was.waits);
  // (the last bit of the way, which no picture has shown yet)
  if (was.goes && was.finger !== null) was.kind.move(was);
  was.spent = true;
  if (was.finger !== null) swipe = null;
  if (!was.goes) return;
  document.documentElement.classList.remove("sw-drag");
  swipeSpent = performance.now() + 60;
  was.kind.end(was, counts);
}

if (refreshOn) {
  // Two fingers on a trackpad. A mouse has whole clicks of 120, also with Shift, and none of them counts.
  addEventListener("wheel", (event) => {
    if (event.ctrlKey || event.shiftKey || (!swipe && event.wheelDeltaX && event.wheelDeltaX % 120 === 0)) return;
    if (swipe && swipe.finger !== null) return;
    if (!swipe) {
      if (Math.abs(event.deltaX) <= Math.abs(event.deltaY)) return;
      swipe = { by: 0, along: 0, finger: null, waits: 0, ...(swipeAt(event.target, event.clientX) || { spent: true }) };
    }
    // Until it is quiet everything is still the same swipe.
    clearTimeout(swipeQuiet);
    swipeQuiet = setTimeout(() => {
      swipeEnds(true);
      swipe = null;
    }, SWIPE_QUIET);
    if (swipe.spent) return;
    swipe.along += Math.abs(event.deltaY);
    const by = swipe.by - event.deltaX;
    if (!swipe.goes && Math.abs(by) < swipeSize("start")) return void (swipe.by = by);
    if (!swipe.goes && swipe.along > Math.abs(by)) return void (swipe.spent = true);
    swipeGoes(by);
  }, { passive: true });

  addEventListener("pointerdown", (event) => {
    // A press anywhere else shuts the keys that are open.
    if (swipeTray && !swipeTray.row.contains(event.target)) swipeShuts();
    if (event.pointerType === "mouse" || !event.isPrimary || event.button) return;
    const what = sliding ? null : swipeAt(event.target, event.clientX);
    swipe = what && { by: 0, finger: event.pointerId, begun: [event.clientX, event.clientY], waits: 0, ...what };
  });
  addEventListener("pointermove", (event) => {
    if (!swipe || swipe.finger !== event.pointerId) return;
    const [by, along] = [event.clientX - swipe.begun[0], event.clientY - swipe.begun[1]];
    if (!swipe.goes) {
      if (Math.max(Math.abs(by), Math.abs(along)) < swipeSize("start")) return;
      // It scrolls the page, or holds a song to pick it.
      if (Math.abs(by) <= Math.abs(along) || several.pull?.goes || sliding?.goes) return void (swipe = null);
      document.documentElement.classList.add("sw-drag");
    }
    swipeGoes(by);
  });
  addEventListener("pointerup", (event) => swipe?.finger === event.pointerId && swipeEnds(true));
  addEventListener("pointercancel", (event) => swipe?.finger === event.pointerId && swipeEnds(false));
  // What the web view makes of a finger that let go is no press, and beside the keys that are open a press only shuts them.
  addEventListener("click", (event) => {
    const beside = swipeTray?.row.contains(event.target) && !event.target.closest(".sw-tray");
    if (!event.isTrusted || !(beside || performance.now() < swipeSpent)) return;
    event.stopPropagation();
    event.preventDefault();
    if (beside) swipeShuts();
  }, true);
  addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || !swipeTray) return;
    event.stopImmediatePropagation();
    swipeShuts();
  }, true);
  addEventListener("scroll", () => {
    if (swipeTray && !swipe?.goes && Math.abs(swipeScrolled(swipeTray.row) - swipeTray.scrolled) > 8) swipeShuts();
  }, { passive: true, capture: true });
}
