// Ссылки на скачивание и исходники. Поменяй здесь — обновятся все места на странице.
const VERSION = "v0.1.2";
const DOWNLOAD_WIN = "https://github.com/Kingrane/Desklin/releases/latest/download/Desklin.exe";
const DOWNLOAD_MAC = "https://github.com/Kingrane/Desklin/releases/latest/download/Desklin-macos-arm64.zip";
const GITHUB_URL = "https://github.com/Kingrane/Desklin";

const MEDIA = {
  webm: "media/desklin.webm",
  mp4: "media/desklin.mp4",
  poster: "media/poster.png",
};

const I18N = {
  ru: {
    "meta.title": "Desklin — питомец, который живёт поверх окон",
    "meta.description":
      "Desklin — лёгкий десктопный питомец на Rust. Около 10 МБ ОЗУ, прозрачное окно, совместимость с Codex. Один .exe для Windows, отдельная сборка для macOS. MIT.",
    "a11y.skip": "Перейти к содержанию",
    "a11y.brand": "Desklin — наверх",
    "a11y.nav": "Навигация по странице",
    "a11y.github": "Исходники на GitHub",
    "nav.features": "Фичи",
    "nav.faq": "FAQ",
    "hero.title": "Питомец, который живёт поверх окон",
    "hero.lede": "Desklin написан на Rust: около 10 МБ ОЗУ, прозрачное окно и совместимость с Codex.",
    "cta.win": "Скачать для Windows",
    "cta.mac": "Скачать для macOS",
    "meta.build": "1,2 МБ · MIT",
    "meta.os": "Windows 10/11 · macOS arm64",
    "note.warn": "Windows может предупредить о сборке без подписи.",
    "note.link": "Что делать",
    "features.title": "Что внутри",
    "f1.title": "~10 МБ ОЗУ",
    "f1.text": "Ни Electron, ни WebView2 — только нативное окно.",
    "f2.title": "Прозрачное окно",
    "f2.text": "Питомец висит поверх остальных окон и не мешает.",
    "f3.title": "Скины",
    "f3.text": "Рыжик, Мини-CRT и Уточка — плюс питомцы из Codex.",
    "f4.title": "Open source",
    "f4.text": "Исходники и сборки на GitHub. Лицензия MIT.",
    "features.note":
      "Codex — формат питомцев-спрайтшитов: Desklin открывает такие наборы без конвертации и сам находит их в системе.",
    "faq.title": "Вопросы",
    q1: "Почему Windows предупреждает о файле?",
    a1: "Файл не подписан платным сертификатом, поэтому SmartScreen показывает предупреждение для любого нового .exe. Нажми «Подробнее» → «Выполнить в любом случае»: сборка идёт в открытом репозитории через GitHub Actions, код и сборку можно проверить.",
    q2: "Сколько ресурсов он занимает?",
    a2: "Около 10 МБ ОЗУ в простое. Окно перерисовывается редко, сетевых запросов нет.",
    q3: "Каких питомцев можно добавить?",
    a3: "Встроенных — трёх. Ещё Desklin совместим с Codex: питомца можно импортировать прямо из него.",
    q4: "Есть версия для macOS?",
    a4: "Да, отдельная сборка для Apple Silicon (arm64). Она без подписи Apple, поэтому при первом запуске нужно нажать по приложению правой кнопкой и выбрать «Открыть».",
    "footer.releases": "Releases",
    "footer.issues": "Issues",
    "theme.toggle": "Сменить тему",
    "theme.dark": "Включить тёмную тему",
    "theme.light": "Включить светлую тему",
    "lang.switch": "Switch to English",
  },
  en: {
    "meta.title": "Desklin — a pet that lives on top of your windows",
    "meta.description":
      "Desklin is a tiny Rust desktop pet: about 10 MB of RAM, a transparent window and Codex support. One .exe for Windows, a separate macOS build. MIT.",
    "a11y.skip": "Skip to content",
    "a11y.brand": "Desklin — back to top",
    "a11y.nav": "Page navigation",
    "a11y.github": "Source code on GitHub",
    "nav.features": "Features",
    "nav.faq": "FAQ",
    "hero.title": "A pet that lives on top of your windows",
    "hero.lede": "Desklin is written in Rust: about 10 MB of RAM, a transparent window and no installer.",
    "cta.win": "Download for Windows",
    "cta.mac": "Download for macOS",
    "meta.build": "1.2 MB · MIT",
    "meta.os": "Windows 10/11 · macOS arm64",
    "note.warn": "Windows may warn about the unsigned build.",
    "note.link": "What to do",
    "features.title": "What's inside",
    "f1.title": "~10 MB of RAM",
    "f1.text": "No Electron, no WebView2 — just a native window.",
    "f2.title": "Transparent window",
    "f2.text": "The pet floats above other windows and stays out of the way.",
    "f3.title": "Skins",
    "f3.text": "Ryzhik, Mini-CRT and Utya — plus pets from Codex.",
    "f4.title": "Open source",
    "f4.text": "Sources and builds on GitHub. MIT license.",
    "features.note":
      "Codex is a spritesheet pet format: Desklin opens such sets without conversion and finds them on your system by itself.",
    "faq.title": "Questions",
    q1: "Why does Windows warn about the file?",
    a1: "The file is not signed with a paid certificate, so SmartScreen warns about any new .exe. Click “More info” → “Run anyway”: the build runs in a public repository via GitHub Actions, so both the code and the build can be checked.",
    q2: "How much does it use?",
    a2: "About 10 MB of RAM at rest. The window redraws rarely and makes no network requests.",
    q3: "Which pets can I add?",
    a3: "Three are built in. Desklin is also Codex-compatible: a pet can be imported straight from it.",
    q4: "Is there a macOS build?",
    a4: "Yes, a separate build for Apple Silicon (arm64). It is not signed by Apple, so on the first launch right-click the app and choose “Open”.",
    "footer.releases": "Releases",
    "footer.issues": "Issues",
    "theme.toggle": "Change theme",
    "theme.dark": "Switch to dark theme",
    "theme.light": "Switch to light theme",
    "lang.switch": "Переключить на русский",
  },
};

const STORE_LANG = "desklin-lang";
let currentLang = "ru";

function t(key) {
  const dict = I18N[currentLang] || I18N.ru;
  return dict[key] !== undefined ? dict[key] : I18N.ru[key] || "";
}

function pickLang() {
  const saved = localStorage.getItem(STORE_LANG);
  if (saved === "ru" || saved === "en") return saved;

  const list = navigator.languages && navigator.languages.length
    ? navigator.languages
    : [navigator.language || ""];

  return list.some((tag) => /^ru(\b|-|$)/i.test(tag)) ? "ru" : "en";
}

function updateThemeLabel() {
  const toggle = document.getElementById("theme-toggle");
  if (!toggle) return;
  const isDark = currentTheme() === "dark";
  toggle.setAttribute("aria-label", t(isDark ? "theme.light" : "theme.dark"));
  toggle.title = t("theme.toggle");
}

function updateLangButton() {
  const toggle = document.getElementById("lang-toggle");
  if (!toggle) return;
  toggle.textContent = currentLang === "ru" ? "EN" : "RU";
  toggle.setAttribute("aria-label", t("lang.switch"));
}

function applyLang(lang) {
  currentLang = I18N[lang] ? lang : "ru";
  document.documentElement.lang = currentLang;

  document.querySelectorAll("[data-i18n]").forEach((node) => {
    const value = t(node.dataset.i18n);
    if (!value) return;
    if (node.tagName === "META") node.setAttribute("content", value);
    else node.textContent = value;
  });

  document.querySelectorAll("[data-i18n-aria]").forEach((node) => {
    const value = t(node.dataset.i18nAria);
    if (!value) return;
    node.setAttribute("aria-label", value);
  });

  document.title = t("meta.title");
  updateLangButton();
  updateThemeLabel();
}

function setupLang() {
  applyLang(pickLang());

  const toggle = document.getElementById("lang-toggle");
  if (!toggle) return;

  toggle.addEventListener("click", () => {
    const next = currentLang === "ru" ? "en" : "ru";
    localStorage.setItem(STORE_LANG, next);
    applyLang(next);
  });
}

function detectPlatform() {
  const uaData = navigator.userAgentData;
  const platform = (uaData && uaData.platform) || navigator.platform || "";
  const ua = navigator.userAgent || "";
  if (/mac/i.test(platform) || /Mac OS X/i.test(ua)) return "mac";
  if (/win/i.test(platform) || /Windows/i.test(ua)) return "win";
  return "win";
}

function setupDownloads() {
  const win = document.getElementById("dl-win");
  const mac = document.getElementById("dl-mac");
  if (!win || !mac) return;

  win.href = DOWNLOAD_WIN;
  mac.href = DOWNLOAD_MAC;

  const platform = detectPlatform();
  const primary = platform === "mac" ? mac : win;
  const secondary = platform === "mac" ? win : mac;
  primary.classList.add("is-primary");
  secondary.classList.remove("is-primary");
}

function setupLinks() {
  const map = {
    "gh-link": GITHUB_URL,
    "footer-github": GITHUB_URL,
    "footer-releases": `${GITHUB_URL}/releases`,
    "footer-issues": `${GITHUB_URL}/issues`,
  };

  Object.entries(map).forEach(([id, href]) => {
    const node = document.getElementById(id);
    if (node) node.href = href;
  });
}

function setupFaq() {
  const items = Array.from(document.querySelectorAll(".faq-item"));

  function openItem(item) {
    const panel = item.querySelector(".faq-panel");
    const trigger = item.querySelector(".faq-trigger");
    if (!panel) return;

    item.classList.add("is-open");
    if (trigger) trigger.setAttribute("aria-expanded", "true");

    panel.style.height = "auto";
    const target = panel.offsetHeight;
    panel.style.height = "0px";
    void panel.offsetHeight;
    panel.style.height = `${target}px`;

    panel.addEventListener(
      "transitionend",
      () => {
        if (item.classList.contains("is-open")) panel.style.height = "auto";
      },
      { once: true }
    );
  }

  function closeItem(item) {
    const panel = item.querySelector(".faq-panel");
    const trigger = item.querySelector(".faq-trigger");
    if (!panel) return;

    if (trigger) trigger.setAttribute("aria-expanded", "false");
    if (!item.classList.contains("is-open")) {
      panel.style.height = "0px";
      return;
    }

    panel.style.height = `${panel.offsetHeight}px`;
    void panel.offsetHeight;
    item.classList.remove("is-open");
    panel.style.height = "0px";
  }

  items.forEach((item) => {
    const trigger = item.querySelector(".faq-trigger");
    const panel = item.querySelector(".faq-panel");

    if (item.classList.contains("is-open") && panel) {
      panel.style.height = "auto";
      if (trigger) trigger.setAttribute("aria-expanded", "true");
    }

    if (!trigger) return;

    trigger.addEventListener("click", () => {
      const isOpen = item.classList.contains("is-open");
      items.forEach((other) => {
        if (other !== item) closeItem(other);
      });
      if (isOpen) closeItem(item);
      else openItem(item);
    });
  });
}

function setupReveal() {
  const items = document.querySelectorAll(".reveal");
  if (!("IntersectionObserver" in window)) {
    items.forEach((item) => item.classList.add("in"));
    return;
  }

  const observer = new IntersectionObserver(
    (entries) => {
      entries.forEach((entry) => {
        if (!entry.isIntersecting) return;
        entry.target.classList.add("in");
        observer.unobserve(entry.target);
      });
    },
    { threshold: 0.15, rootMargin: "0px 0px -32px 0px" }
  );

  items.forEach((item) => observer.observe(item));
}

function currentTheme() {
  return (
    document.documentElement.dataset.theme ||
    (window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light")
  );
}

function setupTheme() {
  const root = document.documentElement;
  const toggle = document.getElementById("theme-toggle");
  const stored = localStorage.getItem("desklin-theme");

  if (stored === "light" || stored === "dark") {
    root.dataset.theme = stored;
  }

  updateThemeLabel();
  if (!toggle) return;

  toggle.addEventListener("click", () => {
    root.dataset.theme = currentTheme() === "dark" ? "light" : "dark";
    localStorage.setItem("desklin-theme", root.dataset.theme);
    updateThemeLabel();
  });

  window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
    if (!root.dataset.theme) updateThemeLabel();
  });
}

function setupYear() {
  const node = document.getElementById("year");
  if (node) node.textContent = String(new Date().getFullYear());
}

function setupVersion() {
  document.querySelectorAll("[data-version]").forEach((node) => {
    node.textContent = VERSION;
  });
}

async function setupMedia() {
  const host = document.getElementById("media");
  if (!host) return;

  const response = await fetch(MEDIA.webm, { method: "HEAD" }).catch(() => null);
  if (!response || !response.ok) return;

  const frame = document.createElement("figure");
  frame.className = "media-frame";

  const video = document.createElement("video");
  video.autoplay = true;
  video.muted = true;
  video.loop = true;
  video.playsInline = true;
  video.preload = "metadata";
  video.poster = MEDIA.poster;
  video.setAttribute("aria-label", "Desklin on the desktop");

  [
    [MEDIA.webm, "video/webm"],
    [MEDIA.mp4, "video/mp4"],
  ].forEach(([src, type]) => {
    const source = document.createElement("source");
    source.src = src;
    source.type = type;
    video.appendChild(source);
  });

  frame.appendChild(video);
  host.replaceChildren(frame);
  host.hidden = false;
}

setupLang();
setupDownloads();
setupLinks();
setupFaq();
setupReveal();
setupTheme();
setupYear();
setupVersion();
setupMedia();
