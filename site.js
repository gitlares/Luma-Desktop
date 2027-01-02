const params = new URLSearchParams(location.search);
const language = params.get('lang') || 'en';
const locale = document.querySelector('#locale');
if (/^es(-|$)/i.test(language)) {
  document.documentElement.lang = 'es';
  document.querySelectorAll('[data-es]').forEach(node => node.textContent = node.dataset.es);
  locale.href = '?lang=en';
  locale.lang = 'en';
  locale.textContent = 'EN';
}
locale.title = locale.lang === 'es' ? 'Español' : 'English';
locale.setAttribute('aria-label', locale.title);
locale.addEventListener('click', () => locale.hash = location.hash);

const controls = document.querySelectorAll('.picker button');
const captions = document.querySelectorAll('.captions p');
const preview = document.querySelector('.screen');
const picture = preview.querySelector('img');
const viewer = document.querySelector('dialog');
const enlarged = viewer.querySelector('.slide');
const spanish = document.documentElement.lang === 'es';
const shot = button => (spanish && button.dataset.shotEs) || button.dataset.shot;
if (spanish) {
  document.querySelectorAll('[data-alt]').forEach(img => img.alt = img.dataset.alt);
}

function selectScene(button, index) {
  controls.forEach((item, i) => {
    item.setAttribute('aria-pressed', i === index);
    captions[i].hidden = i !== index;
  });
  preview.href = picture.src = shot(button);
  picture.alt = button.textContent + ' · Luma Desktop';
}

controls.forEach((button, index) => {
  button.addEventListener('click', () => selectScene(button, index));
});
selectScene(controls[0], 0);
const picker = document.querySelector('.picker');
picker.addEventListener('keydown', event => {
  const direction = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
  if (!direction) return;
  event.preventDefault();
  const index = (Array.from(controls).indexOf(event.target) + controls.length + direction) % controls.length;
  controls[index].focus();
  selectScene(controls[index], index);
});

const strip = viewer.querySelector('.filmstrip');
const title = viewer.querySelector('strong');
let current = 0;

function showSlide(index) {
  current = (index + controls.length) % controls.length;
  const button = controls[current];
  enlarged.src = shot(button);
  enlarged.alt = button.textContent + ' · Luma Desktop';
  title.textContent = button.textContent + '  ·  ' + (current + 1) + ' / ' + controls.length;
  Array.from(strip.children).forEach((thumb, i) => {
    thumb.setAttribute('aria-pressed', i === current);
  });
}

controls.forEach((button, i) => {
  const thumb = document.createElement('button');
  const image = new Image();
  image.alt = button.textContent;
  image.loading = 'lazy';
  image.src = shot(button);
  thumb.append(image);
  thumb.addEventListener('click', () => showSlide(i));
  strip.append(thumb);
});

viewer.addEventListener('keydown', event => {
  const direction = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
  if (!direction) return;
  event.preventDefault();
  showSlide(current + direction);
  if (strip.contains(event.target)) strip.children[current].focus();
});

document.querySelectorAll('#gallery, .display, .screen').forEach(trigger => {
  trigger.addEventListener('click', event => {
    if (trigger.href && (event.metaKey || event.ctrlKey || event.shiftKey)) return;
    event.preventDefault();
    const source = trigger.querySelector('img') || picture;
    showSlide(Array.from(controls).findIndex(button => shot(button) === source.getAttribute('src')));
    viewer.showModal();
  });
});
viewer.addEventListener('click', event => {
  if (event.target === viewer) viewer.close();
});
