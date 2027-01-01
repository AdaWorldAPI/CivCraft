// The landscape of CivCraft's own tileset. The sheets are loaded once and stay in the browser;
// every tile only names the piece it shows. Which piece that is follows the desktop's rules in
// src/client/resources/tileset/ (ground.rs, overlays.rs, overlay_variants.rs) and maps/rivers.rs,
// so that the same map looks the same. Left out are the polar caps and the finer variation.
"use strict";
const Land = (() => {
  const W = 128, H = 64;
  const [GRASS, PLAINS, DESERT, TUNDRA, COAST, SEA, OCEAN] = [0, 1, 2, 3, 4, 5, 6];
  const LAND = [
    ["desert-grass-plains", [DESERT, GRASS, PLAINS]], ["desert-grass-coast", [DESERT, GRASS, COAST]],
    ["desert-plains-coast", [DESERT, PLAINS, COAST]], ["plains-grass-coast", [PLAINS, GRASS, COAST]],
    ["tundra-grass-coast", [TUNDRA, GRASS, COAST]], ["grass-coast", [GRASS, GRASS, COAST]],
  ];
  // Terrain as the game numbers it.
  const T = { sea: 0, ocean: 1, lake: 2, glacier: 3, jungle: 4, desert: 5, forest: 6, grass: 7, hills: 8, mountains: 9, plains: 10, marsh: 11, tundra: 12, coast: 13, flood: 14, volcano: 15, shield: 16 };
  const SOIL = [GRASS, PLAINS, DESERT, TUNDRA, COAST, SEA, OCEAN, TUNDRA];
  const OPEN = { [T.sea]: SEA, [T.ocean]: OCEAN, [T.lake]: COAST, [T.coast]: COAST, [T.glacier]: TUNDRA, [T.tundra]: TUNDRA, [T.desert]: DESERT, [T.flood]: DESERT, [T.plains]: PLAINS, [T.grass]: GRASS, [T.shield]: GRASS };
  const water = t => t === T.sea || t === T.ocean || t === T.lake || t === T.coast;
  const high = t => t === T.hills || t === T.mountains || t === T.volcano;
  const SHEETS = [...LAND.map(l => l[0]), "water", "sea", "ocean", "vegetation", "vegetation-plains", "vegetation-tundra", "marsh",
    "hills", "hills-plains", "hills-forest", "hills-jungle", "mountains", "mountains-snow", "mountains-forest", "mountains-jungle",
    "volcano", "volcano-snow", "volcano-forest", "volcano-jungle", "floodplains", "river-delta", "river-mountain",
    "irrigation", "irrigation-plains", "irrigation-desert", "irrigation-tundra"];
  const PLACES = "cities", UNITS = "freeciv/units";
  const PIXELS = new Set(SHEETS.slice(0, 9));
  const image = {}, pixels = {};
  const canvas = (w, h) => { const c = document.createElement("canvas"); c.width = w; c.height = h; return c; };

  async function load(v) {
    version = v;
    await Promise.all([...SHEETS, PLACES, UNITS, "resources"].map(async name => {
      const i = new Image(); i.src = `/art/${name}.webp?${version}`; await i.decode(); image[name] = i;
      if (PIXELS.has(name)) { const c = canvas(i.width, i.height), g = c.getContext("2d", { willReadFrequently: true }); g.drawImage(i, 0, 0); pixels[name] = { w: i.width, d: g.getImageData(0, 0, i.width, i.height).data }; }
    }));
  }

  // The same place always looks the same, and its neighbour a little different.
  function pick(x, y, layer, count) {
    let h = Math.imul(x + 1, 0x9e3779b1) ^ Math.imul(y + 1, 0x85ebca6b) ^ Math.imul(layer, 0xc2b2ae35);
    h = Math.imul(h ^ h >>> 15, 0x2c1b3c6d); h = Math.imul(h ^ h >>> 12, 0x297a2d39);
    return ((h ^ h >>> 15) >>> 0) % count;
  }

  // ---- the ground: a piece for each corner where four tiles meet ----
  const cell = (name, row, col) => ({ p: pixels[name], at: (row * H * pixels[name].w + col * W) });
  const lookup = (name, [n, e, s, w]) => cell(name, e + 3 * s, n + 3 * w);
  const nearCoast = (t, i) => t[(i + 1) % 4] === COAST || t[(i + 3) % 4] === COAST;
  function landSheet(t, tip) {
    if (tip === undefined && t.includes(GRASS) && t.every(g => g === GRASS || g === COAST)) return 5;
    let best = 0, most = 0;
    LAND.forEach(([, codes], i) => {
      if (t.includes(COAST) && !codes.includes(COAST)) return;
      const score = t.filter(g => codes.includes(g)).length + (tip !== undefined && codes.includes(tip) ? 5 : 0);
      if (score > most) { most = score; best = i; }
    });
    return best;
  }
  const smooth = v => { v = Math.min(1, Math.max(0, v)); return v * v * (3 - 2 * v); };
  function paint(ground, variant) { // one piece, 130 x 66, a pixel more than the diamond on each side
    const wet = ground.map(g => g >= COAST), allWet = wet.every(Boolean), deep = ground.map(g => g === SEA ? 1 : g === OCEAN ? 2 : 0);
    let main, blend = false; const patch = [], shallow = lookup("water", deep);
    if (allWet) main = ground.every(g => g === SEA) ? cell("sea", Math.floor(variant / 9), variant % 9) : ground.every(g => g === OCEAN) ? cell("ocean", Math.floor(variant / 9), variant % 9) : shallow;
    else {
      const land = ground.map(g => g > COAST ? COAST : g);
      blend = land.includes(TUNDRA) && land.some(g => g !== TUNDRA && g !== GRASS && g !== COAST);
      const index = blend ? 4 : landSheet(land), codes = LAND[index][1];
      land.forEach((g, i) => {
        if (codes.includes(g)) return;
        const [name, others] = LAND[landSheet(land, g)], none = Math.max(0, others.indexOf(g));
        patch[i] = lookup(name, land.map(o => others.includes(o) ? others.indexOf(o) : none));
      });
      main = lookup(LAND[index][0], land.map((g, i) => {
        if (index === 5 && g === GRASS) { const bit = variant >> i & 1; return nearCoast(land, i) ? 1 - bit : bit; }
        return codes.includes(g) ? codes.indexOf(g) : blend ? 1 : 0;
      }));
    }
    const out = new ImageData(W + 2, H + 2), c = [0, 0, 0, 0];
    const solid = (from, sx, sy) => { // the nearest painted pixel towards the middle
      for (let i = 0; ; i++) {
        const k = 4 * (from.at + sy * from.p.w + sx), d = from.p.d;
        if (d[k + 3] || i === 4) { c[0] = d[k]; c[1] = d[k + 1]; c[2] = d[k + 2]; c[3] = d[k + 3]; return c; }
        sx = sx < W / 2 ? sx + 1 : sx - 1; sy = sy < H / 2 ? sy + 1 : sy - 1;
      }
    };
    for (let oy = 0; oy < H + 2; oy++) for (let ox = 0; ox < W + 2; ox++) {
      if (Math.abs(ox - W / 2 - .5) / (W / 2) + Math.abs(oy - H / 2 - .5) / (H / 2) > 1.045) continue;
      const y = Math.min(H - 2, Math.max(1, oy - 1)), half = Math.max(1, 2 * Math.min(y, H - 1 - y) - 1), x = Math.min(63 + half, Math.max(64 - half, ox - 1));
      const dx = (x + .5) / 64 - 1, dy = (y + .5) / 32 - 1, tips = [-dy - Math.abs(dx), dx - Math.abs(dy), dy - Math.abs(dx), -dx - Math.abs(dy)];
      solid(main, x, y); let r = c[0], g = c[1], b = c[2];
      const mix = (from, part) => { if (part <= 0) return; solid(from, x, y); if (!c[3]) return; r += (c[0] - r) * part; g += (c[1] - g) * part; b += (c[2] - b) * part; };
      for (let i = 0; i < 4; i++) {
        if (!allWet && ground[i] > COAST) mix(shallow, smooth((tips[i] - .25) / .45));
        else if (patch[i]) mix(patch[i], smooth(.5 + tips[i] / (blend ? .28 : .08)));
      }
      const k = 4 * (oy * (W + 2) + ox); out.data[k] = r; out.data[k + 1] = g; out.data[k + 2] = b; out.data[k + 3] = 255;
    }
    return out;
  }
  const PAGE = 12, CW = W + 4, CH = H + 4, pages = [], painted = new Map();
  function piece(ground, jx, jy) {
    const same = ground.every(g => g === ground[0]);
    let variant = 0;
    if (same && ground[0] >= SEA) variant = pick(jx, jy, 1, 81);
    else if (ground.every(g => g === GRASS || g === COAST) && ground.includes(GRASS)) ground.forEach((g, i) => { if (g === GRASS && !nearCoast(ground, i)) variant |= pick(jx, jy, 2 + i, 2) << i; });
    const key = ground.join("") + "." + variant;
    let found = painted.get(key);
    if (!found) {
      const n = painted.size, page = Math.floor(n / (PAGE * PAGE)), at = n % (PAGE * PAGE);
      if (!pages[page]) pages[page] = canvas(PAGE * CW, PAGE * CH);
      found = { from: pages[page], x: at % PAGE * CW + 1, y: Math.floor(at / PAGE) * CH + 1 };
      pages[page].getContext("2d").putImageData(paint(ground, variant), found.x, found.y);
      painted.set(key, found);
    }
    return found;
  }

  // ---- what every known tile shows, worked out once for each state ----
  function prepare(S) {
    const at = (px, y) => { // in staggered columns, two to a tile
      if (y < 0 || y >= S.h) return null;
      let x = (px - (y & 1)) / 2; if (S.wrap) x = ((x % S.w) + S.w) % S.w; else if (x < 0 || x >= S.w) return null;
      const k = (y * S.w + x) * 6, t = S.tiles; return t[k] ? { kind: t[k] - 1, flags: t[k + 1], owner: t[k + 2], thing: t[k + 3], soil: t[k + 4], edges: t[k + 5], x, y, px: 2 * x + (y & 1) } : null;
    };
    const groundOf = t => OPEN[t.kind] ?? SOIL[t.soil];
    // Civ III leaves some links out, so that ranges and fields do not become solid blocks.
    const linked = (a, b, rising) => { const x = (a.px + b.px) >> 1, y = (a.y + b.y) >> 1, m = (v, n) => v % n !== 0; return rising ? m(3 * x - y, 7) && m(x + 2 * y, 5) && m(7 * x + y, 11) : m(3 * x - y, 5) && m(x - 2 * y, 5); };
    const ground = [], mouths = [], rivers = [], raised = [], fields = [], roads = [], dark = [], hidden = new Map(), corners = new Map(), known = [];
    for (let y = 0; y < S.h; y++) for (let x = 0; x < S.w; x++) { const t = at(2 * x + (y & 1), y); if (t) known.push(t); }
    const round = S.wrap ? 2 * S.w : 0, turn = px => round ? ((px % round) + round) % round : px;
    for (const t of known) {
      for (const [dx, dy] of [[0, -1], [1, 0], [0, 1], [-1, 0]]) { const px = turn(t.px + dx), y = t.y + dy; corners.set(px + "," + y, [px, y]); }
      for (const [dx, dy] of [[0, -2], [1, -1], [2, 0], [1, 1], [0, 2], [-1, 1], [-2, 0], [-1, -1]]) if (!at(t.px + dx, t.y + dy)) { const px = turn(t.px + dx), y = t.y + dy; hidden.set(px + "," + y, [px, y]); }
      if (!(t.flags & 64)) dark.push([t.px, t.y]);
    }
    for (const [jx, jy] of corners.values()) {
      const four = [at(jx, jy - 1), at(jx + 1, jy), at(jx, jy + 1), at(jx - 1, jy)], some = four.find(Boolean);
      ground.push({ px: jx, y: jy, piece: piece(four.map(t => groundOf(t || some)), jx, jy) });
      const junction = e => { const b = (i, d) => e[i] >> d & 1; return (b(0, 5) || b(3, 1) ? 1 : 0) | (b(1, 7) || b(0, 3) ? 2 : 0) | (b(3, 3) || b(2, 7) ? 4 : 0) | (b(2, 1) || b(1, 5) ? 8 : 0); };
      const index = junction(four.map(t => t ? t.edges : 0));
      if (!index) continue;
      const flood = junction(four.map(t => t && t.kind === T.flood ? t.edges : 0));
      if (flood) mouths.push({ px: jx, y: jy, sheet: "floodplains", cell: flood });
      // Where it meets the sea it has a mouth, and no second arm along the shore.
      let shore = 0, inland = 0;
      for (const [arm, a, b] of [[1, 0, 3], [2, 0, 1], [4, 2, 3], [8, 2, 1]]) if (index & arm && four[a] && four[b]) { const wa = water(four[a].kind), wb = water(four[b].kind); if (!wa && !wb) inland |= arm; else if (wa !== wb) shore |= arm; }
      const mouth = shore && !(shore & shore - 1) && (shore | inland) === index;
      if (mouth && !inland) continue;
      const drawn = mouth ? (inland & inland - 1 ? index : inland) : index, several = drawn & drawn - 1;
      (mouth ? mouths : rivers).push({ px: jx, y: jy, sheet: mouth || several && flood ? "river-delta" : "river-mountain", cell: drawn });
    }
    for (const t of known) {
      const near = [[-1, -1], [1, -1], [-1, 1], [1, 1]].map(([dx, dy]) => at(t.px + dx, t.y + dy)); // NW, NE, SW, SE
      const cold = t.soil === 3 || t.soil === 7, edge = Math.min(t.y, S.h - 1 - t.y);
      let sheet = null, row = 0, col = 0, h = 88;
      const group = (name, first, columns) => { const v = pick(t.x, t.y, 7, 2 * columns); sheet = name; row = first + Math.floor(v / columns); col = v % columns; };
      const small = near.some((n, i) => n && (n.kind === T.coast || n.kind === T.lake || i < 2 && high(n.kind)));
      if (t.kind === T.forest) {
        const name = cold ? "vegetation-tundra" : t.soil === 1 ? "vegetation-plains" : "vegetation";
        if (pick(t.x, t.y, 8, 100) < (cold ? 75 : 90 - 400 * edge / S.h)) group(name, 8, 6); else if (small) group(name, 6, 5); else group(name, 4, 4);
      } else if (t.kind === T.jungle) group("vegetation", small ? 2 : 0, small ? 6 : 4);
      else if (t.kind === T.marsh) group("marsh", small ? 2 : 0, small ? 5 : 4);
      else if (high(t.kind)) {
        let mask = 0, shore = 0, forests = 0, jungles = 0, open = false, land = 0, plains = 0, grass = 0;
        near.forEach((n, i) => {
          if (n && high(n.kind)) { if (linked(t, n, i === 1 || i === 2)) mask |= 1 << i; }
          else if (n && n.kind === T.forest) forests++; else if (n && n.kind === T.jungle) jungles++;
          else { open = true; if (n && water(n.kind)) shore |= 1 << i; else if (n) { land++; if (n.kind === T.plains) plains++; if (n.kind === T.grass || n.kind === T.shield) grass++; } }
        });
        const snow = t.kind !== T.hills && cold || t.kind === T.mountains && pick(t.x, t.y, 9, 100) < 250 - 1000 * edge / S.h;
        const woods = snow || open || !(forests + jungles) ? "" : forests >= jungles ? "-forest" : "-jungle";
        row = mask >> 2; col = mask & 3;
        if (t.kind === T.hills) {
          h = 72;
          if (woods) sheet = "hills" + woods;
          else { sheet = plains * 2 > land || !(grass * 2 > land) && t.soil === 1 ? "hills-plains" : "hills"; col += 4 * (shore % 4); row += 4 * (shore >> 2); }
        } else { h = 104; sheet = (t.kind === T.mountains ? "mountains" : "volcano") + (snow ? "-snow" : woods); }
      }
      if (sheet) { // it stands back from a river along its edges
        const e = d => t.edges >> d & 1, banks = t.edges & 0xaa, clamp = v => Math.max(-1, Math.min(1, v));
        const size = banks ? (high(t.kind) ? .86 : .82) : 1;
        raised.push({ px: t.px, y: t.y, sheet, row, col, h, size, dx: banks ? clamp(e(7) + e(5) - e(1) - e(3)) * .08 * W : 0, dy: banks ? clamp(e(7) + e(1) - e(5) - e(3)) * .12 * H : 0 });
      }
      if (t.flags & 8) { let mask = 0; near.forEach((n, i) => { if (n && n.flags & 8 && linked(t, n, i === 1 || i === 2)) mask |= 1 << i; }); fields.push({ px: t.px, y: t.y, sheet: "irrigation" + ["", "-plains", "-desert", "-tundra"][groundOf(t)] || "irrigation", cell: mask }); }
      if (t.flags & 6) roads.push({ px: t.px, y: t.y, rail: t.flags & 4, to: [[0, -2], [1, -1], [2, 0], [1, 1], [0, 2], [-1, 1], [-2, 0], [-1, -1]].filter(([dx, dy]) => { const n = at(t.px + dx, t.y + dy); return n && (n.flags & 6 || S.cities.some(c => c.x === n.x && c.y === n.y)); }) });
    }
    return { ground, mouths, rivers, raised, fields, roads, dark, hidden: [...hidden.values()], known };
  }

  // ---- drawing; `all` calls back for each thing in sight with its middle ----
  function draw(g, L, all) {
    all(L.ground, (o, x, y) => g.drawImage(o.piece.from, o.piece.x, o.piece.y, W + 2, H + 2, x - W / 2 - 1, y - H / 2 - 1, W + 2, H + 2));
    const flat = (o, x, y) => g.drawImage(image[o.sheet], o.cell % 4 * W, (o.cell >> 2) * H, W, H, x - W / 2, y - H / 2, W, H);
    // The order of `MAP_LAYERS`: a river runs over trees and hills, so that none of it is hidden,
    // and under roads. Only its mouth lies under them.
    all(L.mouths, flat);
    all(L.raised, (o, x, y) => { const w = W * o.size, h = o.h * o.size; g.drawImage(image[o.sheet], o.col * W, o.row * o.h, W, o.h, x + o.dx - w / 2, y + o.dy + H * o.size / 2 - h, w, h); });
    all(L.fields, flat); all(L.rivers, flat);
    for (const [color, wide] of [["#4a3520", 7], ["#a9844f", 4]]) {
      all(L.roads, (o, x, y) => {
        g.strokeStyle = o.rail ? (wide === 7 ? "#2a2522" : "#9a938a") : color; g.lineWidth = o.rail && wide === 4 ? 2 : wide; g.lineCap = "round"; g.beginPath();
        if (!o.to.length) { g.moveTo(x - 9, y); g.lineTo(x + 9, y); }
        for (const [dx, dy] of o.to) { g.moveTo(x, y); g.lineTo(x + dx * W / 4, y + dy * H / 4); } g.stroke();
      });
    }
  }
  function veil(g, L, all, soft) { // what is out of sight is darker, and what nobody has seen is night
    const shade = (list, grow) => { g.beginPath(); all(list, (o, x, y) => { const w = W / 2 * grow, h = H / 2 * grow; g.moveTo(x, y - h); g.lineTo(x + w, y); g.lineTo(x, y + h); g.lineTo(x - w, y); g.closePath(); }); g.fill(); };
    g.fillStyle = "#0a0e0b73"; shade(L.dark, 1);
    g.fillStyle = "#10140f"; g.shadowColor = "#10140f"; g.shadowBlur = soft; shade(L.hidden, 1.06); g.shadowBlur = 0;
  }
  // The colours of the small map, by terrain.
  const HUES = ["#23649a", "#1a4778", "#3d84ad", "#e8eef0", "#3f6b2c", "#d3b878", "#456a2b", "#7f9a3f", "#8d8a4c", "#8b8478", "#b5a152", "#5f7a45", "#b9b9a4", "#3b8fb8", "#a9a04e", "#6f5a4e", "#7f9a3f"];
  // A city, by culture group and size, or in the last row a village or a mine. They are rendered
  // twice as large by scripts/table-cities.py, which also says where the middle of the tile is.
  const place = (g, row, col, x, y, s = 1) => g.drawImage(image[PLACES], col * 384, row * 320, 384, 320, x - 96 * s, y - 104 * s, 192 * s, 160 * s);
  const hue = kind => HUES[kind];
  // Our own figures stand on sheets of cells of 384, in the row above the figures and below their cloth,
  // which takes the colour of the nation. A sheet is fetched when one of its units is first seen. A
  // unit that has none yet shows one of Freeciv's: 128 by 96, ten in a row.
  const CELL = 384, sheets = new Map(), dyed = new Map(); let figures = new Map(), version = "", arrived = () => {};
  const own = (places, then) => { figures = places; arrived = then; };
  function fetched(n) {
    let s = sheets.get(n);
    if (!s) {
      s = { image: null, waiting: [] }; sheets.set(n, s);
      const i = new Image(); i.src = `/art/units-${n}.webp?${version}`;
      i.decode().then(() => { s.image = i; s.waiting.splice(0).forEach(f => f()); arrived(); }, () => setTimeout(() => sheets.delete(n), 3000)); // the next look tries again
    }
    return s;
  }
  // Once as it is and once half as large, since a browser makes a picture much smaller badly.
  function dye(sheet, n, cell, color) {
    const key = n + "." + cell + color; let both = dyed.get(key);
    if (!both) {
      const cut = (d, row) => d.drawImage(sheet, cell * CELL, row * CELL, CELL, CELL, 0, 0, CELL, CELL);
      const c = canvas(CELL, CELL), d = c.getContext("2d"), all = canvas(CELL, CELL), a = all.getContext("2d"), half = canvas(CELL / 2, CELL / 2), h = half.getContext("2d");
      cut(d, 1); d.globalCompositeOperation = "multiply"; d.fillStyle = color; d.fillRect(0, 0, CELL, CELL); d.globalCompositeOperation = "destination-in"; cut(d, 1);
      cut(a, 0); a.drawImage(c, 0, 0); h.imageSmoothingQuality = "high"; h.drawImage(all, 0, 0, CELL / 2, CELL / 2);
      both = [all, half]; dyed.set(key, both);
    }
    return both;
  }
  // Its feet stand at (x, y); `h` is how high a cell of ours is.
  function unit(g, kind, color, x, y, h) {
    const at = figures.get(kind);
    if (!at) { const w = h * .96; g.drawImage(image[UNITS], kind % 10 * 128, Math.floor(kind / 10) * 96, 128, 96, x - w / 2, y + h * .09 - w * .75, w, w * .75); return; }
    const sheet = fetched(at[0]).image; if (!sheet) return;
    const m = g.getTransform(), [all, half] = dye(sheet, at[0], at[1], color);
    g.drawImage(h * Math.hypot(m.a, m.b) > CELL * .55 ? all : half, x - h / 2, y - h * 174 / 192, h, h);
  }
  // A resource lies on its tile, 128 a cell and eight in a row.
  function thing(g, cell, x, y, s) { g.drawImage(image.resources, cell % 8 * 128, Math.floor(cell / 8) * 128, 128, 128, x - s / 2, y - s / 2, s, s); }
  function face(kind, color) {
    const c = canvas(256, 192), d = c.getContext("2d"), at = figures.get(kind); c.className = "face";
    if (!at) d.drawImage(image[UNITS], kind % 10 * 128, Math.floor(kind / 10) * 96, 128, 96, 0, 0, 256, 192);
    else { const s = fetched(at[0]), show = () => unit(d, kind, color, 128, 176, 192); s.image ? show() : s.waiting.push(show); }
    return c;
  }
  return { load, prepare, draw, veil, place, unit, face, own, thing, hue, W, H };
})();
