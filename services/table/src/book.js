"use strict";
// The book: the tree of advances, age by age, and a page for every advance, unit, building and
// government. What stands in it is `book.rs`; what is known and where it goes is in the state.
const Book = (() => {
  const AGES = ["Ancient Times", "Middle Ages", "Industrial Age", "Modern Times"], MORE = ["Units", "Buildings", "Wonders", "Governments"];
  const WIDE = 176, HIGH = 58, GAP = 58, ROW = 16;
  let b = null, tab = 0, entry = null, moved = true;
  const num = s => s === "" ? null : +s;

  function load(text) {
    b = { t: new Map(), u: new Map(), b: new Map(), g: new Map(), r: new Map() };
    for (const line of text.split("\n")) {
      const p = line.split("\t");
      if (p[0] === "t") b.t.set(+p[1], { id: +p[1], name: p[2], age: +p[3], must: p[4] === "1", from: p[5] ? p[5].split(",").map(Number) : [], text: p[6] });
      else if (p[0] === "u") b.u.set(+p[1], { id: +p[1], tech: num(p[2]), whose: p[3], needs: p[4], next: num(p[5]), text: p[6] });
      else if (p[0] === "b") b.b.set(+p[1], { id: +p[1], tech: num(p[2]), kind: p[3], upkeep: +p[4], culture: +p[5], needs: p[6], ends: num(p[7]), text: p[8] });
      else if (p[0] === "g") b.g.set(p[1], { id: p[1], tech: num(p[2]), text: p[3] });
      else if (p[0] === "r") b.r.set(+p[1], { id: +p[1], tech: num(p[2]) });
    }
    AGES.forEach((_, age) => arrange([...b.t.values()].filter(t => t.age === age)));
  }
  // An advance stands right of all it needs in its age, and as near as it can to their height.
  function arrange(all) {
    const inside = t => t.from.map(f => b.t.get(f)).filter(f => f.age === t.age), depth = t => t.col ??= Math.max(-1, ...inside(t).map(depth)) + 1;
    all.forEach(depth);
    const cols = Array.from({ length: Math.max(...all.map(t => t.col)) + 1 }, (_, c) => all.filter(t => t.col === c));
    const mean = (list, other) => list.length ? list.reduce((s, t) => s + t.row, 0) / list.length : other;
    const settle = (list, want) => { const at = new Map(list.map(t => [t, want(t)])); list.sort((x, y) => at.get(x) - at.get(y)); let low = -1e9; list.forEach(t => { t.row = Math.max(at.get(t), low + 1); low = t.row; }); const off = list.reduce((s, t) => s + t.row - at.get(t), 0) / list.length; list.forEach(t => t.row -= off); };
    cols.forEach(list => list.forEach((t, i) => t.row = i));
    for (let k = 0; k < 24; k++) {
      cols.forEach(list => settle(list, t => mean(inside(t), t.row)));
      [...cols].reverse().forEach(list => settle(list, t => mean(all.filter(o => o.from.includes(t.id)), t.row)));
    }
    const top = Math.min(...all.map(t => t.row)); all.forEach(t => t.row -= top);
  }

  const mine = u => !u.whose || u.whose.split(", ").includes(names.n[S.seats[S.seat].nation]);
  const opened = tech => ({ u: [...b.u.values()].filter(u => u.tech === tech && mine(u)), b: [...b.b.values()].filter(x => x.tech === tech), g: [...b.g.values()].filter(g => g.tech === tech), r: [...b.r.values()].filter(r => r.tech === tech) });
  // Everything that has to be known first: what it is built on, and what the ages before it ask for.
  function missing(id) {
    const out = new Set(), add = t => { if (S.known.has(t) || out.has(t)) return; out.add(t); const a = b.t.get(t); a.from.forEach(add); b.t.forEach(o => { if (o.must && o.age < a.age) add(o.id); }); };
    add(id); return out;
  }
  const state = id => S.known.has(id) ? "known" : S.tech === id ? "now" : S.techs.some(t => t.id === id) ? "open" : S.path.includes(id) ? "way" : "";

  const face = (kind, size) => { const f = Land.face(kind, colorOf(S.seat)), d = el("span", { class: "small-face" }); d.style.width = size + "px"; d.style.height = size * .75 + "px"; f.style.transform = `scale(${size / 128})`; d.append(f); return d; };
  const link = (kind, id, label, ...more) => el("button", { class: "link", type: "button", onclick: () => open(kind, id) }, ...more, label);
  const tech = id => link("t", id, b.t.get(id).name);
  const list = (title, items) => items.length ? [el("h3", {}, title), el("div", { class: "links" }, ...items)] : [];
  const told = (title, items) => items.length ? [el("h3", {}, title), ...items.map(([a, text]) => el("div", { class: "what" }, a, el("div", { class: "dim" }, text)))] : [];
  const unitLink = u => link("u", u.id, names.u[u.id].name + (u.whose && !mine(u) ? ` (${u.whose})` : ""), face(u.id, 44));
  const numbers = (...pairs) => el("dl", {}, ...pairs.filter(p => p && p[1] !== "" && p[1] !== null).flatMap(([k, v]) => [el("dt", {}, k), el("dd", {}, v)]));

  function page() {
    if (!entry) return [el("p", { class: "dim" }, tab < 4 ? "Choose an advance to see what it gives you and what it leads to." : "Choose something from the list.")];
    const [kind, id] = entry;
    if (kind === "t") {
      const t = b.t.get(id), o = opened(id), need = missing(id), now = state(id), turns = (S.techs.find(x => x.id === id) || {}).turns;
      const what = { known: "You know this.", now: `Your scholars work on it${S.techTurns ? `, ${many(S.techTurns)} turns left` : ""}.`, open: `You can research it now${turns ? `, ${many(turns)} turns` : ""}.` }[now] || `${need.size - 1} ${need.size === 2 ? "advance comes" : "advances come"} before it.`;
      const leads = [...b.t.values()].filter(x => x.from.includes(id));
      return [el("h2", {}, t.name), el("p", { class: "dim" }, `${AGES[t.age]}. ${what}`), t.text ? el("p", {}, t.text) : null,
        S.alive && !S.known.has(id) && S.goal !== id ? el("div", { class: "row" }, button(now === "open" || now === "now" ? "Research this" : "Make it the goal", () => act([1, 8], [2, id]), { class: "main" })) : S.goal === id && !S.known.has(id) ? el("p", {}, el("b", {}, "This is your goal. "), "Your scholars find the way there by themselves.") : null,
        ...list("New units", o.u.map(unitLink)), ...told("New buildings and wonders", o.b.map(x => [link("b", x.id, names.b[x.id].name), x.text])), ...told("New governments", o.g.map(g => [link("g", g.id, g.id), g.text])),
        ...(o.r.length ? [el("h3", {}, "Shows on the map"), el("p", {}, o.r.map(r => names.r[r.id]).join(", "))] : []),
        ...list("Built on", t.from.map(tech)), ...list("Leads to", leads.map(x => tech(x.id))),
        t.age < 3 ? el("p", { class: "dim" }, t.must ? `Needed to enter the ${AGES[t.age + 1]}.` : "You can enter the next age without it.") : null];
    }
    if (kind === "u") {
      const u = b.u.get(id), n = names.u[id];
      return [el("h2", {}, n.name), Land.face(id, colorOf(S.seat)), u.text ? el("p", {}, u.text) : null, numbers(["Attack", n.a], ["Defence", n.d], ["Moves", n.m], ["Cost", `${n.cost} shields`], ["Needs", u.needs], ["Only for", u.whose]),
        ...list("Comes with", u.tech === null ? [] : [tech(u.tech)]), ...list("Becomes later", u.next === null ? [] : [unitLink(b.u.get(u.next))])];
    }
    if (kind === "b") {
      const x = b.b.get(id), n = names.b[id];
      return [el("h2", {}, n.name), el("p", { class: "dim" }, x.kind), x.text ? el("p", {}, x.text) : null, x.kind === "No building" ? null : numbers(["Cost", `${n.cost} shields`], ["Upkeep", x.upkeep ? `${x.upkeep} gold a turn` : "none"], ["Culture", x.culture ? `${x.culture} a turn` : ""], ["Needs", x.needs]),
        ...list("Comes with", x.tech === null ? [] : [tech(x.tech)]), ...list("Ends with", x.ends === null ? [] : [tech(x.ends)])];
    }
    const g = b.g.get(id);
    return [el("h2", {}, g.id), el("p", { class: "dim" }, "Government"), g.text ? el("p", {}, g.text) : null, ...list("Comes with", g.tech === null ? [] : [tech(g.tech)])];
  }

  function tree(age) {
    const all = [...b.t.values()].filter(t => t.age === age), x = t => 14 + t.col * (WIDE + GAP), y = t => 14 + t.row * (HIGH + ROW);
    const w = Math.max(...all.map(x)) + WIDE + 14, h = Math.max(...all.map(y)) + HIGH + 14, field = el("div", { class: "tree" }); field.style.width = w + "px"; field.style.height = h + "px";
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg"); svg.setAttribute("width", w); svg.setAttribute("height", h);
    const chosen = entry && entry[0] === "t" ? entry[1] : null;
    for (const t of all) for (const f of t.from.map(i => b.t.get(i)).filter(f => f.age === age)) {
      const line = document.createElementNS("http://www.w3.org/2000/svg", "path"), [x1, y1, x2, y2] = [x(f) + WIDE, y(f) + HIGH / 2, x(t), y(t) + HIGH / 2], bend = Math.min(60, (x2 - x1) / 2 + 8);
      line.setAttribute("d", `M${x1} ${y1}C${x1 + bend} ${y1} ${x2 - bend} ${y2} ${x2} ${y2}`);
      line.setAttribute("class", t.id === chosen || f.id === chosen ? "lit" : S.known.has(f.id) ? "done" : ""); svg.append(line);
    }
    field.append(svg);
    for (const t of all) {
      const o = opened(t.id), step = S.path.indexOf(t.id), gives = [...o.b.map(i => names.b[i.id].name), ...o.g.map(g => g.id), ...o.u.map(u => names.u[u.id].name), ...o.r.map(r => names.r[r.id])].join(", ") || t.text || "A step to more.";
      const unit = o.u.find(u => u.whose) || o.u[0];
      const card = el("button", { type: "button", class: `advance ${state(t.id)}${t.id === chosen ? " chosen" : ""}`, onclick: () => open("t", t.id), title: gives }, el("b", {}, t.name), el("span", {}, gives), unit ? face(unit.id, 44) : null, step >= 0 && S.path.length > 1 ? el("i", {}, step + 1) : null);
      card.style.left = x(t) + "px"; card.style.top = y(t) + "px"; field.append(card);
    }
    return field;
  }
  function shelf(which) {
    const by = x => x.tech === null ? -1 : b.t.get(x.tech).age;
    const pick = { Units: () => [...b.u.values()].map(u => [by(u), unitLink(u)]), Buildings: () => [...b.b.values()].filter(x => x.kind === "Building").map(x => [by(x), link("b", x.id, names.b[x.id].name)]), Wonders: () => [...b.b.values()].filter(x => /wonder|ship/.test(x.kind)).map(x => [by(x), link("b", x.id, names.b[x.id].name)]), Governments: () => [...b.g.values()].map(x => [by(x), link("g", x.id, x.id)]) }[which]();
    return el("div", { class: "shelf" }, ...["Without an advance", ...AGES].flatMap((title, i) => list(title, pick.filter(p => p[0] === i - 1).map(p => p[1]))));
  }

  function show() {
    const box = $("book"); if (box.style.display !== "flex" || !b || !S.known) return;
    const old = box.querySelector(".left"), at = old && !moved ? [old.scrollLeft, old.scrollTop] : null; moved = false;
    const tabs = [...AGES, ...MORE].map((t, i) => button(t, () => { tab = i; entry = null; moved = true; show(); }, { class: i === tab ? "on" : "" }));
    const left = el("div", { class: "left" }, tab < 4 ? tree(tab) : shelf(MORE[tab - 4]));
    box.replaceChildren(el("div", { class: "row tabs" }, ...tabs, el("span", { class: "grow" }), button("Close", close, { class: "main" })), el("div", { class: "pages" }, left, el("div", { class: "right" }, ...page().filter(Boolean))));
    if (at) [left.scrollLeft, left.scrollTop] = at;
    else { const c = left.querySelector(".chosen") || left.querySelector(".now") || left.querySelector(".open"); if (c) { left.scrollLeft = c.offsetLeft - left.clientWidth / 2 + WIDE / 2; left.scrollTop = c.offsetTop - left.clientHeight / 2; } }
  }
  function open(kind, id) {
    if (!b || !S || !S.alive) return;
    const was = tab;
    if (kind) { entry = [kind, id]; if (kind === "t") tab = b.t.get(id).age; else if (kind === "u") tab = 4; else if (kind === "b") tab = b.b.get(id).kind === "Building" ? 5 : 6; else tab = 7; }
    else { const t = b.t.get(S.goal) || b.t.get(S.tech); entry = t ? ["t", t.id] : null; tab = t ? t.age : 0; }
    moved = was !== tab || $("book").style.display !== "flex"; $("book").style.display = "flex"; show();
  }
  const close = () => { $("book").style.display = "none"; };
  const isOpen = () => $("book").style.display === "flex";
  return { load, open, close, show, isOpen };
})();
