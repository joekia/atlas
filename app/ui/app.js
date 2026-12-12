// The first screen. It asks the Rust side what the app is and shows the answer: proof that a page can call a
// command and get something back. Every later screen leans on that.
"use strict";

const answer = document.getElementById("answer");
const asked = document.getElementById("asked");
let times = 0;

async function ask() {
  times += 1;
  const tauri = window.__TAURI__;
  if (!tauri) {
    say("This page is open outside the app, so there is no Rust side to ask.", true);
    return;
  }
  try {
    const about = await tauri.core.invoke("about");
    say(`The Rust side answered: ${about.name} ${about.version} on ${about.system}.`, false);
  } catch (why) {
    say(`The Rust side did not answer: ${why}`, true);
  }
}

function say(text, wrong) {
  answer.textContent = text;
  answer.classList.toggle("is-wrong", wrong);
  asked.textContent = `ASKED ${times} ${times === 1 ? "TIME" : "TIMES"}`;
}

document.getElementById("ask").addEventListener("click", ask);
ask();
