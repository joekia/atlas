// What is picked up goes along with the hand (Joey, Dec 27): a playlist or a folder by its card, onto a folder, and a song
// in a playlist by its number. A small cover with the name goes beside the pointer. Escape voids it. Ctrl+Z, or Command+Z on
// a Mac, takes back the last move that was made on the page that is on show, and the one before that.
//
// Folders that are out of sight stand at the foot of the page meanwhile, so that nothing has to be scrolled to with a full
// hand.
"use strict";

// How far the mouse is moved before a press is a pull, in dots, and how many moves can be taken back.
const CARRY_FROM = 8, CARRY_KEEPS = 30;
// `folders` are all there are, as they were drawn last. `moves` are the moves that can be taken back, the last one last:
// what the Rust side is told for it (`tell`), and for songs, moved or taken out, the playlist they are in (`list`). `failed` is
// one that was tried once and did not go.
const carry = { folders: [], moves: [], back: false };

// The small cover beside the pointer: `follow` puts it there and `gone` takes it away. A folder has its sign.
function inHand(name, cover) {
  const box = el("div", "in-hand"), picture = cover ? cover.cloneNode() : el("span", "in-hand-sign");
  if (cover) picture.loading = "eager";
  else picture.innerHTML = `<svg width="20" height="20" viewBox="0 0 14 14">${SIGNS.folder}</svg>`;
  picture.classList.add("in-hand-cover");
  box.append(picture, el("span", "", name.length > 28 ? `${name.slice(0, 27)}…` : name));
  box.setAttribute("aria-hidden", "true");
  document.body.append(box);
  const { width, height } = box.getBoundingClientRect();
  return {
    follow: ({ clientX, clientY }) => (box.style.translate = `${Math.min(clientX + 12, innerWidth - width - 4)}px ${Math.min(clientY + 10, innerHeight - height - 4)}px`),
    gone: () => box.remove(),
  };
}

// Escape voids what is in the hand, and does nothing else then. Answers with what takes this off again.
function voidsOnEscape(end) {
  const key = (event) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopImmediatePropagation();
    end();
  };
  window.addEventListener("keydown", key, { capture: true });
  return () => window.removeEventListener("keydown", key, { capture: true });
}

// The press that ends a pull opens nothing.
function opensNothing() {
  const still = (click) => {
    click.preventDefault();
    click.stopPropagation();
  };
  window.addEventListener("click", still, { capture: true, once: true });
  setTimeout(() => window.removeEventListener("click", still, { capture: true }), 0);
}

// The folders that `id` can go into and that nobody sees now, at the foot of the page. The top of it all has no id.
function carryFoot({ id, isFolder, was }) {
  const room = scroller().getBoundingClientRect(), end = Math.min(room.bottom, byId("bar").getBoundingClientRect().top);
  const seen = new Set([...view.querySelectorAll("[data-folder]")].filter((one) => {
    const box = one.getBoundingClientRect(), middle = box.top + box.height / 2;
    return box.width && middle > room.top && middle < end;
  }).map((one) => one.dataset.folder));
  const within = (folder) => {
    for (let at = folder; at; at = carry.folders.find((one) => one.id === at.parent)) if (at.id === id) return true;
    return false;
  };
  const all = [...(was ? [{ id: "", name: "No folder" }] : []), ...carry.folders.filter((one) => !(isFolder && within(one)))];
  const offered = all.filter((one) => one.id !== was && !seen.has(one.id));
  if (!offered.length) return null;
  const foot = el("div", "carry-foot"), grid = el("div", "carry-offers");
  grid.append(...offered.map((one) => {
    const spot = el("div", "carry-offer");
    spot.dataset.folder = one.id;
    spot.innerHTML = `<svg width="14" height="14" viewBox="0 0 14 14">${SIGNS[one.id ? "folder" : "playlists"]}</svg>`;
    spot.append(el("span", "", one.name));
    return spot;
  }));
  foot.append(el("p", "ma-label", "Drop it in"), grid);
  Object.assign(foot.style, { left: `${room.left}px`, width: `${room.width - 16}px`, bottom: `${innerHeight - end + 12}px` });
  foot.setAttribute("aria-hidden", "true");
  document.body.append(foot);
  return foot;
}

// A playlist or a folder is dragged by its card onto a folder. Until it has moved a little way it is a press.
// The browser's own dragging is not used: Windows' web view does not hand it on inside the app's window.
// `what` is `{id, name, isFolder, was}`, where `was` is the folder it is in, or null.
function makeDraggable(card, what) {
  card.addEventListener("dragstart", (event) => event.preventDefault());
  card.addEventListener("pointerdown", (event) => {
    if (!lineUp || event.button !== 0) return;
    const from = { x: event.clientX, y: event.clientY };
    let hand = null, foot = null, over = null, voided = false, unkey = () => {};
    const put = () => {
      if (hand) hand.gone();
      if (foot) foot.remove();
      if (over) over.classList.remove("is-over");
      unkey();
      card.classList.remove("is-held");
      document.body.classList.remove("is-dragging");
    };
    const move = (pointer) => {
      if (voided || (!hand && Math.hypot(pointer.clientX - from.x, pointer.clientY - from.y) < CARRY_FROM)) return;
      if (!hand) {
        hand = inHand(what.name, what.isFolder ? null : card.querySelector(".cover:not(video)"));
        // The folders at the foot stand where the bar with the last Undo is.
        severalOver();
        foot = carryFoot(what);
        unkey = voidsOnEscape(() => {
          voided = true;
          put();
        });
        card.classList.add("is-held");
        document.body.classList.add("is-dragging");
      }
      hand.follow(pointer);
      const found = document.elementFromPoint(pointer.clientX, pointer.clientY), target = found ? found.closest("[data-folder]") : null;
      if (over && over !== target) over.classList.remove("is-over");
      over = target && target !== card ? target : null;
      if (over) over.classList.add("is-over");
    };
    const end = (pointer) => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
      if (!hand) return;
      opensNothing();
      if (voided) return;
      put();
      if (over && pointer.type === "pointerup") carryInto(what, over.dataset.folder || null);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", end);
  });
}

const carryTold = ({ id, isFolder }, to) => (isFolder ? ["folder_move", { id, parent: to }] : ["playlist_put", { id, folder: to }]);

// Puts it into a folder, or with null out of all of them. Where it was is kept, to be taken back.
async function carryInto(what, to) {
  const was = what.was || null;
  if (to === was) return;
  if ((await changeAndShow(...carryTold(what, to))) === undefined) return;
  const move = carryKept(carryTold(what, was)), folder = carry.folders.find((one) => one.id === to);
  severalSay(folder ? `${what.name} is in ${folder.name} now` : `${what.name} is in no folder now`, () => carryBack(move));
}

function carryKept(tell, list) {
  const move = { tell, list };
  carry.moves = [...carry.moves, move].slice(-CARRY_KEEPS);
  return move;
}

// Takes back this move, or else the last one of what is on show: of the playlists and folders, or of one playlist and its songs.
async function carryBack(move = carry.moves.findLast(({ tell, list }) => (here.kind === "playlist" ? here.id === (list || tell[1].id) : !list))) {
  if (carry.back || !carry.moves.includes(move)) return;
  const place = here;
  carry.back = true;
  severalOver();
  const done = await changeAndShow(...move.tell);
  carry.back = false;
  // Maybe nobody answered just now, so it can be tried once more. One that fails twice can't be taken back any more, because
  // its folder is gone. Without a connection nothing was tried.
  if (done === undefined && !(lineUp && move.failed)) {
    move.failed = lineUp;
    if (here === place) saidAtFoot(() => carryBack(move));
    return;
  }
  carry.moves = carry.moves.filter((one) => one !== move);
}

window.addEventListener("keydown", (event) => {
  if (!(event.ctrlKey || event.metaKey) || event.shiftKey || event.altKey || event.key.toLowerCase() !== "z" || event.repeat) return;
  if (event.target.closest?.("input, textarea, [contenteditable]") || byId("ask").open || document.body.classList.contains("is-dragging")) return;
  if (!pageIsFree() || !["playlists", "playlist"].includes(here.kind)) return;
  event.preventDefault();
  carryBack();
});
