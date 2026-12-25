// The handbook: a second page beside the game, a spoiler that nothing in play opens.
import { buildDb, FILES } from './data.js';
import { entryModel } from './model.js';
import { showPray } from './pray-view.js';
import { showPrice } from './price-view.js';
import { el, entryNode, listNode } from './render.js';
import { CALCULATORS, entryHref, listHref, parseHash, prayHref, priceHref, spellHref } from './route.js';
import { search } from './search.js';
import { showSpell } from './spell-view.js';
import { UI } from './strings.js';

const PAGE = 100;
const CALCS = { price: [showPrice, priceHref], spell: [showSpell, spellHref], pray: [showPray, prayHref] };
const lang = new URLSearchParams(location.search).get('lang') === 'uk' ? 'uk' : 'en';
const t = UI[lang];
const $ = (id) => document.getElementById(id);
const view = $('view');
const input = $('q');
const kinds = () => [...document.querySelectorAll('input[name="kind"]')];
let db = null;
let shown = PAGE;
let lastList = '#/';
let lastEntry = '';

function fillShell() {
  document.documentElement.lang = lang;
  $('home').textContent = t.title;
  $('spoiler').textContent = t.spoiler;
  $('q-label').textContent = t.search;
  $('kind-label').textContent = t.filter;
  $('lang-nav').setAttribute('aria-label', t.language);
  $('k-all').textContent = t.all;
  for (const [kind, name] of Object.entries(t.kinds)) $(`k-${kind}`).textContent = name;
  $(`lang-${lang}`).setAttribute('aria-current', 'true');
  for (const name of CALCULATORS) {
    $(`${name}-link`).textContent = t[`${name}Link`];
    $(`${name}-link`).href = CALCS[name][1]();
  }
}

function langLinks() {
  for (const l of ['en', 'uk']) $(`lang-${l}`).href = `?lang=${l}${location.hash}`;
}

function showList(route) {
  if (input.value !== route.q) input.value = route.q;
  for (const radio of kinds()) radio.checked = radio.value === route.kind;
  const found = search(db.entries, route.q, route.kind, lang);
  $('status').textContent = found.length ? t.results(found.length) : t.none;
  view.replaceChildren(listNode(found, shown, lang, t, entryHref, (before) => {
    shown += PAGE;
    showList(route);
    view.querySelectorAll('.results a')[before]?.focus();
  }));
  document.title = t.title;
}

function showEntry(route) {
  const model = entryModel(db, route.kind, route.id, lang);
  $('status').textContent = '';
  if (!model) {
    view.replaceChildren(el('p', {}, t.missing), el('p', {}, el('a', { href: lastList }, t.back)));
    document.title = t.title;
    return;
  }
  view.replaceChildren(entryNode(model, t, lastList));
  document.title = `${model.title} — ${t.title}`;
}

// A calculator has a form of its own, so the search is put away.
function setView(shownView) {
  $('search').hidden = CALCULATORS.includes(shownView);
  for (const name of CALCULATORS) {
    if (shownView === name) $(`${name}-link`).setAttribute('aria-current', 'page');
    else $(`${name}-link`).removeAttribute('aria-current');
  }
}

function openCalculator(route, moved) {
  document.title = `${t[`${route.view}Link`]} — ${t.title}`;
  lastList = '#/';
  $('status').textContent = '';
  CALCS[route.view][0]({ db, t, lang, view, moved: langLinks }, route.values);
  if (moved) {
    window.scrollTo(0, 0);
    view.querySelector('h2')?.focus({ preventScroll: true });
  }
}

// `moved`: the address changed under a reader, so the focus goes where they now are.
function render(moved) {
  const route = parseHash(location.hash);
  langLinks();
  setView(route.view);
  if (CALCULATORS.includes(route.view)) {
    openCalculator(route, moved);
    return;
  }
  if (route.view === 'entry') {
    lastEntry = entryHref(route.kind, route.id);
    showEntry(route);
    if (moved) {
      window.scrollTo(0, 0);
      view.querySelector('h2')?.focus({ preventScroll: true });
    }
    return;
  }
  const href = listHref(route.q, route.kind);
  if (href !== lastList) shown = PAGE;
  lastList = href;
  showList(route);
  if (moved && document.activeElement === document.body && lastEntry) {
    view.querySelector(`a[href="${CSS.escape(lastEntry)}"]`)?.focus();
  }
}

// Typing keeps one step of history: from an entry a new one, then the same.
function searchChanged() {
  const href = listHref(input.value, kinds().find((r) => r.checked)?.value ?? '');
  const onList = parseHash(location.hash).view === 'list';
  history[onList ? 'replaceState' : 'pushState'](null, '', href);
  render(false);
}

async function load() {
  const parsed = new Map(await Promise.all(FILES.map(async (name) => {
    const res = await fetch(name);
    if (!res.ok) throw new Error(`${name}: ${res.status}`);
    return [name, await res.json()];
  })));
  return buildDb((name) => parsed.get(name));
}

async function start() {
  fillShell();
  langLinks();
  $('status').textContent = t.loading;
  try {
    db = await load();
  } catch (e) {
    console.error(e);
    $('status').textContent = t.failed;
    return;
  }
  $('search').addEventListener('input', searchChanged);
  $('search').addEventListener('submit', (e) => {
    e.preventDefault();
    searchChanged();
    view.querySelector('.results a')?.focus();
  });
  window.addEventListener('hashchange', () => render(true));
  render(false);
}

start();
