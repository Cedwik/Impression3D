'use strict';
// Lecture d'un fichier STL (binaire ou texte) : volume, surface et dimensions, en millimètres.
const MAX_TRIANGLES = 5000000;

function analyserSTL(buf) {
  let tri = null;
  if (buf.length >= 84) {
    const n = buf.readUInt32LE(80);
    if (n > 0 && n <= MAX_TRIANGLES && buf.length === 84 + n * 50) tri = lireBinaire(buf, n);
  }
  if (!tri) tri = lireTexte(buf);
  if (!tri || tri.length < 9 * 4) throw new Error('Ce fichier n\'est pas un STL lisible.');
  let vol = 0, aire = 0;
  const min = [Infinity, Infinity, Infinity], max = [-Infinity, -Infinity, -Infinity];
  for (let i = 0; i < tri.length; i += 9) {
    const ax = tri[i], ay = tri[i + 1], az = tri[i + 2], bx = tri[i + 3], by = tri[i + 4], bz = tri[i + 5], cx = tri[i + 6], cy = tri[i + 7], cz = tri[i + 8];
    vol += ax * (by * cz - bz * cy) - ay * (bx * cz - bz * cx) + az * (bx * cy - by * cx);
    const ux = bx - ax, uy = by - ay, uz = bz - az, vx = cx - ax, vy = cy - ay, vz = cz - az;
    const nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx;
    aire += Math.sqrt(nx * nx + ny * ny + nz * nz) / 2;
    for (let k = 0; k < 9; k++) { const v = tri[i + k], d = k % 3; if (v < min[d]) min[d] = v; if (v > max[d]) max[d] = v; }
  }
  const dims = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
  const volume = Math.abs(vol) / 6;
  if (![volume, aire, ...dims].every(Number.isFinite) || volume <= 0) throw new Error('La pièce de ce fichier n\'a pas de volume mesurable.');
  return { volume, aire, dims, triangles: tri.length / 9 };
}
function lireBinaire(buf, n) {
  const t = new Float64Array(n * 9);
  for (let i = 0, o = 84; i < n; i++, o += 50) for (let k = 0; k < 9; k++) t[i * 9 + k] = buf.readFloatLE(o + 12 + k * 4);
  return t;
}
function lireTexte(buf) {
  if (buf.length > 60 * 1024 * 1024) return null;
  const txt = buf.toString('latin1');
  if (!/^\s*solid/.test(txt.slice(0, 200))) return null;
  const re = /vertex\s+([-+\d.eE]+)\s+([-+\d.eE]+)\s+([-+\d.eE]+)/g, v = [];
  let m;
  while ((m = re.exec(txt))) { v.push(+m[1], +m[2], +m[3]); if (v.length > MAX_TRIANGLES * 9) return null; }
  return v.length % 9 === 0 ? Float64Array.from(v) : null;
}

// Estimation sans trancheur : une coque d'épaisseur fixe + un remplissage partiel de l'intérieur.
const REMPLISSAGE = { standard: 0.15, renforcee: 0.40 };
function estimer(p, geo, solidite) {
  const coque = Math.min(geo.volume, geo.aire * p.paroi);
  const plein = coque + (geo.volume - coque) * (REMPLISSAGE[solidite] || REMPLISSAGE.standard);
  const poids = plein / 1000 * p.densite;
  const minutes = p.demarrage + poids / Math.max(1, p.debit) * 60;
  return { poids: Math.max(1, Math.round(poids)), minutes: Math.max(1, Math.round(minutes)) };
}
function tientSurPlateau(dims, plateau) {
  const a = [...dims].sort((x, y) => x - y), b = [...plateau].sort((x, y) => x - y);
  return a.every((d, i) => d <= b[i]);
}
module.exports = { analyserSTL, estimer, tientSurPlateau, REMPLISSAGE };
