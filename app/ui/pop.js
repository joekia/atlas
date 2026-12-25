// The mini player's other half. The small window (mini.html, mini.js) only shows and presses: this page plays, tells it how
// things stand for as long as it is open, and does what is pressed there, the way the player bar would.
//
// The window is the Rust side's (the `mini` commands, app/src/main.rs). It says here when it opens and when it closes.
// Read last, after everything it asks.
"use strict";

// A small window in the corner of a large one, and out of the small one into the large one.
SIGNS.pop = `<path d="M1 2h12v10H1z" ${SIGN_LINE}/><path d="M7 6.8h4.2v3.4H7z" fill="currentColor"/>`;
SIGNS.popBack = `<path d="M6 2.5H1.5v10h10V8M8.5 1.5h4v4M12.2 1.8 6.5 7.5" ${SIGN_LINE}/>`;
// The ones the small window has on its keys, and an empty cover's.
const POP_SIGNS = ["previous", "play", "pause", "next", "love", "loved", "whole", "shrink", "popBack", "out", "pin", "pinned", "songs"];
// How often it is told where the song is, in ms. Anything else that changes is told at once.
const POP_LOOKS = 500;

// Whether it is open, what it was told last, and the light of the cover `of`: null while that is not known, false when
// there is none.
const pop = { open: false, told: "", of: "", light: null, timer: 0 };

// What plays: a music video while one is on, else the song.
function popState() {
  const film = watch.on, song = film ? film.song : current(), { keys } = playing;
  if (song && pop.of !== song.cover) lightPop(song.cover);
  return {
    media: mediaBase,
    song: song && { id: song.id, title: song.title, artist: song.artist, album: song.album, loved: Boolean(song.loved) },
    cover: song && song.cover ? `${mediaBase}/cover/${encodeURIComponent(song.cover)}/1200` : "",
    moves: song && smalls.albums && smalls.albums.has(song.album_id) ? song.album_id : "",
    light: song ? pop.light : false,
    going: film ? !watchFilm.paused : isGoing(),
    at: Math.round((film ? watchFilm.currentTime : playingAt()) * 10) / 10,
    length: film ? watchLength() : songLength(),
    jumps: film ? true : playing.can_jump,
    can: { previous: Boolean(film) || keys.previous.can, play: Boolean(film) || keys.play.can, next: Boolean(film) || keys.next.can, love: keys.love.can && (!film || film.theirs) },
  };
}

// The colours of a cover, for the light behind it.
async function lightPop(cover) {
  Object.assign(pop, { of: cover, light: cover ? null : false });
  if (!cover) return;
  const colours = await coverColours([cover]).catch(() => ({}));
  if (pop.of !== cover) return;
  const { ground, shines } = colours.read ? shadesOf(colours) : {};
  pop.light = shines ? { ground, shines } : false;
  tellPop();
}

// Says how things stand, when that is not what was said last. A window that has just opened is told whatever was said, and
// gets the signs for its keys.
function tellPop(fresh = false) {
  // Pages that have just come know of no song yet. The small window keeps what the ones before them said.
  if (!pop.open || !(playing.turn || fresh)) return;
  const state = popState(), says = JSON.stringify(state);
  if (says === pop.told && !fresh) return;
  pop.told = says;
  tauri.event.emitTo("mini", "mini-state", fresh ? { ...state, signs: Object.fromEntries(POP_SIGNS.map((name) => [name, SIGNS[name]])) } : state).catch((why) => note(`mini player: it could not be told how things stand. ${why}`));
}

function openPop(open) {
  pop.open = open;
  byId("toggle-pop").setAttribute("aria-pressed", String(open));
  sign("toggle-pop", "pop", open ? "Close the mini player" : "Mini player, over your other apps");
  clearInterval(pop.timer);
  if (open) pop.timer = setInterval(tellPop, POP_LOOKS);
  tellPop();
}

// A press in the small window. While a music video is on, it is the video's.
const POP_DOES = {
  play: () => watchPressed({ press: "toggle" }) || pressPlay(),
  next: () => watchPressed({ press: "next" }) || pressNext(),
  previous: () => watchPressed({ press: "previous" }) || pressPrevious(),
  jump: (seconds) => watchPressed({ press: "jump", seconds }) || jumpTo(seconds),
  love: () => pressLove(),
};

function popPressed({ press, seconds }) {
  if (press === "hello") {
    // It can be there before the Rust side has said that it is open.
    if (!pop.open) openPop(true);
    tellPop(true);
    return;
  }
  note(`mini player: ${press}`);
  POP_DOES[press]?.(seconds);
  tellPop();
}

if (tauri.event) {
  tauri.event.listen("mini", ({ payload }) => openPop(payload === true));
  tauri.event.listen("mini-press", ({ payload }) => popPressed(payload || {}));
  // Whatever the player bar shows of a change, it shows at once: so does the small window.
  new MutationObserver(() => tellPop()).observe(byId("bar"), { subtree: true, childList: true, characterData: true, attributeFilter: ["data-sign", "disabled"] });
}
byId("toggle-pop").addEventListener("click", () => tauri.core.invoke("mini_toggle").catch((why) => said("bar-said", String(why), true)));
openPop(false);
// These pages may have been loaded again for an update, with the small window open all along.
tauri.core.invoke("mini").then((open) => open && openPop(true)).catch((why) => note(`mini player: ${why}`));
