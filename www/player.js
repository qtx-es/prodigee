// One song at a time. Nothing is downloaded until somebody presses play.
const audio = new Audio();
audio.preload = "none";
let on = null;

const name = (song) => song.querySelector("h3").textContent;
const tell = () => document.querySelectorAll(".song").forEach((song) => {
  const sounds = song === on && !audio.paused;
  song.classList.toggle("on", song === on);
  song.classList.toggle("sounds", sounds);
  song.querySelector(".play").setAttribute("aria-label", `${sounds ? "Pause" : "Play"} ${name(song)}`);
});

document.querySelectorAll(".song").forEach((song) => {
  song.querySelector(".play").addEventListener("click", () => {
    if (on !== song) {
      on = song;
      audio.src = song.dataset.src;
      song.querySelector(".seek").value = 0;
    } else if (!audio.paused) {
      audio.pause();
      return;
    }
    audio.play().catch(tell);
  });
  song.querySelector(".seek").addEventListener("input", (e) => {
    if (audio.duration) audio.currentTime = (e.target.value / 1000) * audio.duration;
  });
});
["play", "pause", "ended", "error"].forEach((what) => audio.addEventListener(what, tell));
audio.addEventListener("timeupdate", () => {
  if (on && audio.duration) on.querySelector(".seek").value = (audio.currentTime / audio.duration) * 1000;
});
