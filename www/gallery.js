// The pictures of the modules: the theme that they wear, and to see them large.
const pictures = [...document.querySelectorAll('.modules a')];
const buttons = [...document.querySelectorAll('.switch button')];

function wear(theme) {
  for (const a of pictures) {
    const src = a.getAttribute('href').replace(/_[a-z]+\.webp$/, `_${theme}.webp`);
    a.href = src;
    a.querySelector('img').src = src;
  }
  for (const b of buttons) b.setAttribute('aria-pressed', String(b.dataset.theme === theme));
}
for (const b of buttons) b.addEventListener('click', () => wear(b.dataset.theme));
for (const s of document.querySelectorAll('.switch')) s.hidden = false;

const large = document.createElement('dialog');
large.className = 'large';
const image = document.createElement('img');
const words = document.createElement('p');
large.append(image, words);
document.body.append(large);
let at = 0;

function show(n) {
  at = (n + pictures.length) % pictures.length;
  image.src = pictures[at].href;
  image.alt = pictures[at].querySelector('img').alt;
  words.replaceChildren(...pictures[at].parentElement.querySelector('figcaption').cloneNode(true).childNodes);
  if (!large.open) large.showModal();
}
pictures.forEach((a, n) => a.addEventListener('click', (e) => {
  if (e.ctrlKey || e.metaKey || e.shiftKey) return; // in another tab, as any link
  e.preventDefault();
  show(n);
}));
large.addEventListener('click', () => large.close());
large.addEventListener('keydown', (e) => {
  if (e.key === 'ArrowRight') show(at + 1);
  if (e.key === 'ArrowLeft') show(at - 1);
});
