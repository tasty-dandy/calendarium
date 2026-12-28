import init, * as engine from "./pkg/calendarium_web.js";

const $ = (id) => document.getElementById(id);
const call = (name, ...args) => JSON.parse(engine[name](...args));

// dates are handled in UTC: they have no time nor time zone
const formatter = (options) => new Intl.DateTimeFormat("fr", { timeZone: "UTC", ...options });
const longDate = formatter({ weekday: "long", day: "numeric", month: "long" });
const fullDate = formatter({ weekday: "long", day: "numeric", month: "long", year: "numeric" });
const monthName = formatter({ month: "long" });
const format = (formatter, iso) => formatter.format(new Date(iso));

let countries = new Map();

/** Create an element; strings are inserted as text. */
function el(tag, properties = {}, ...children) {
  const element = Object.assign(document.createElement(tag), properties);
  element.append(...children);
  return element;
}

const label = (event) =>
  event.french && event.french !== event.name ? `${event.french} (${event.name})` : event.name;

const isoDate = (year, month, day) =>
  `${String(year).padStart(4, "0")}-${String(month).padStart(2, "0")}-${String(day).padStart(2, "0")}`;

// -- choice -----------------------------------------------------------------

function loadCountries() {
  const names = new Intl.DisplayNames("fr", { type: "region" });
  const list = call("countries").map((c) => ({
    ...c,
    // the culture ends with the country code: "sr-Latn-RS", "fr-FR", "be"
    name: names.of(c.culture.split("-").pop().toUpperCase()),
  }));
  list.sort((a, b) => a.name.localeCompare(b.name, "fr"));
  countries = new Map(list.map((c) => [c.country, c]));
  $("country").replaceChildren(...list.map((c) => new Option(c.name, c.country)));
}

function loadRegions(selected = "") {
  const { regions } = countries.get($("country").value);
  $("region-field").hidden = regions.length === 0;
  $("region").replaceChildren(
    new Option("Tout le pays", ""),
    ...regions.map((key) => new Option(key, key)),
  );
  $("region").value = regions.includes(selected) ? selected : "";
}

/** Restore the choice of a shared link, or guess it. */
function restoreChoice() {
  const query = new URLSearchParams(location.search);
  const country = query.get("pays");
  $("country").value = countries.has(country) ? country : "France";
  loadRegions(query.get("region") ?? "");
  const now = new Date();
  $("year").value = query.get("annee") ?? now.getFullYear();
  if (!$("year").checkValidity()) $("year").value = now.getFullYear();
  $("date").value = isoDate(now.getFullYear(), now.getMonth() + 1, now.getDate());
}

function saveChoice() {
  const query = new URLSearchParams({ pays: $("country").value, annee: $("year").value });
  if ($("region").value) query.set("region", $("region").value);
  history.replaceState(null, "", `?${query}`);
}

// -- results ----------------------------------------------------------------

function showError(message) {
  $("error").textContent = message;
  $("error").hidden = !message;
}

function update() {
  if (!$("year").checkValidity()) {
    showError("L'année doit être un nombre entre 1900 et 2100.");
    $("results").hidden = true;
    return;
  }
  const [country, region, year] = [$("country").value, $("region").value, Number($("year").value)];
  saveChoice();
  let result;
  try {
    result = call("year", country, region, year);
  } catch (error) {
    showError(`Les dates de ce pays ne sont pas calculables pour ${year}. Essaie une année plus proche. Détail : ${error}`);
    $("results").hidden = true;
    return;
  }
  showError("");
  $("results").hidden = false;

  const count = result.free.length;
  const place = countries.get(country).name + (region ? `, région ${region}` : "");
  $("summary").textContent =
    `${place} : ${count} ${count > 1 ? "jours chômés" : "jour chômé"} en ${year}` +
    (result.optional.length ? `, dont ${result.optional.length} au choix de l'employeur` : "");
  $("unpublished").textContent = unpublishedNote(result.unpublished, year);
  $("unpublished").hidden = result.unpublished.length === 0;
  showMonths(year, result);
  showList(result.events);
  updateDay();
  updateRule();
}

/** The official date of some festivities is published year after year. */
function unpublishedNote(names, year) {
  const list = new Intl.ListFormat("fr").format(names);
  return names.length > 1
    ? `Il manque des fêtes : ${list}. Leur date officielle pour ${year} n'est pas encore connue ici.`
    : `Il manque une fête : ${list}. Sa date officielle pour ${year} n'est pas encore connue ici.`;
}

function showMonths(year, { events, free, optional }) {
  const freeDays = new Set(free);
  const optionalDays = new Set(optional);
  const names = new Map();
  const add = (day, name) => names.set(day, [...(names.get(day) ?? []), name]);
  for (const event of events) {
    add(event.date, label(event));
    if (event.observed !== event.date) add(event.observed, `${label(event)}, jour chômé`);
  }

  const months = Array.from({ length: 12 }, (_, index) => {
    const month = index + 1;
    const first = isoDate(year, month, 1);
    const offset = (new Date(first).getUTCDay() + 6) % 7; // Monday first
    const length = new Date(Date.UTC(year, month, 0)).getUTCDate();
    const cells = Array.from({ length: offset }, () => el("td"));
    for (let day = 1; day <= length; day++) {
      const iso = isoDate(year, month, day);
      const cell = el("td", {}, String(day));
      if (optionalDays.has(iso)) cell.className = "optional";
      else if (freeDays.has(iso)) cell.className = "free";
      else if (names.has(iso)) cell.className = "worked";
      if (names.has(iso)) cell.title = names.get(iso).join("\n");
      cells.push(cell);
    }
    const rows = [];
    while (cells.length) rows.push(el("tr", {}, ...cells.splice(0, 7)));
    const head = [..."LMMJVSD"].map((letter) => el("th", { scope: "col" }, letter));
    return el(
      "table",
      { className: "month" },
      el("caption", {}, format(monthName, first)),
      el("thead", {}, el("tr", {}, ...head)),
      el("tbody", {}, ...rows),
    );
  });
  $("months").replaceChildren(...months);
}

function showList(events) {
  $("empty").hidden = events.length > 0;
  $("list").hidden = events.length === 0;
  $("list").tBodies[0].replaceChildren(
    ...events.map((event) => {
      const name = el("td", {}, event.french ?? event.name);
      if (event.french && event.french !== event.name) name.append(el("small", {}, event.name));
      let status = "non chômé";
      if (event.free) {
        status = event.observed === event.date ? "chômé" : `reporté au ${format(longDate, event.observed)}`;
        if (event.optional) status += ", au choix de l'employeur";
      }
      return el("tr", {}, el("td", {}, format(longDate, event.date)), name, el("td", {}, status));
    }),
  );
}

function updateDay() {
  const date = $("date").value;
  if (!date || !$("date").checkValidity()) {
    $("day-result").replaceChildren(el("p", {}, "Choisis une date entre 1900 et 2100."));
    return;
  }
  const country = $("country").value;
  let result;
  try {
    result = call("day", country, $("region").value, date);
  } catch (error) {
    $("day-result").replaceChildren(
      el("p", { className: "error" }, "Cette date n'est pas calculable pour ce pays."),
      el("p", { className: "muted" }, `Détail : ${error}`),
    );
    return;
  }
  const day = `${format(fullDate, date)} (${countries.get(country).name})`;
  let answer = result.free ? `Oui, jour chômé le ${day}` : `Non, pas de jour chômé le ${day}`;
  answer += result.optional ? ", au choix de l'employeur." : ".";
  const events = result.events.map((event) => {
    let note = "";
    if (event.date !== date) note = `, fête du ${format(longDate, event.date)}`;
    else if (event.observed !== date) note = `, reporté au ${format(longDate, event.observed)}`;
    return el("li", {}, label(event) + note);
  });
  $("day-result").replaceChildren(el("p", { className: "answer" }, answer), el("ul", {}, ...events));
  if (!result.free && result.unpublished.length) {
    const note = unpublishedNote(result.unpublished, Number(date.slice(0, 4)));
    $("day-result").append(el("p", { className: "notice" }, note));
  }
}

function updateRule() {
  const year = Number($("year").value);
  let dates;
  try {
    dates = call("rule", $("rule").value, $("calendar").value, year);
  } catch (error) {
    $("rule-result").replaceChildren(
      el("p", { className: "error" }, "Cette règle ne donne pas de date. Corrige-la ou pars d'un exemple."),
      el("p", { className: "muted" }, `Détail : ${error}`),
    );
    return;
  }
  $("rule-result").replaceChildren(
    dates.length
      ? el("ul", {}, ...dates.map((date) => el("li", {}, format(fullDate, date))))
      : el("p", {}, `Cette règle ne donne aucune date en ${year}.`),
  );
}

// -- start ------------------------------------------------------------------

async function start() {
  try {
    await init();
    loadCountries();
  } catch (error) {
    console.error(error);
    $("country").replaceChildren(new Option("Indisponible"));
    showError("Le calculateur n'a pas pu se charger. Recharge la page.");
    return;
  }
  restoreChoice();
  $("country").disabled = $("year").disabled = false;

  $("choice").addEventListener("submit", (event) => event.preventDefault());
  $("country").addEventListener("change", () => {
    loadRegions();
    update();
  });
  $("region").addEventListener("change", update);
  $("year").addEventListener("change", update);
  $("date").addEventListener("change", updateDay);
  $("rule").addEventListener("input", updateRule);
  $("calendar").addEventListener("change", updateRule);
  for (const button of document.querySelectorAll("[data-rule]")) {
    button.addEventListener("click", () => {
      $("rule").value = button.dataset.rule;
      $("calendar").value = button.dataset.calendar ?? "Gregorian";
      updateRule();
    });
  }
  update();
}

start();
