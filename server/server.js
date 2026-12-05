'use strict';
// Boutique d'impression 3D — version de test : catalogue, devis STL, panier, commandes, administration.
// Aucun paiement et aucun pilotage d'imprimante à ce stade.
const http = require('http');
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const { DEFAUTS, prixLigne, prixColis, cents } = require('./prix');
const { analyserSTL, estimer, tientSurPlateau } = require('./stl');

const PORT = Number(process.env.BOUTIQUE_PORT) || 8430;
const DATA = process.env.BOUTIQUE_DATA || path.join(__dirname, '..', 'data');
const WEB = process.env.BOUTIQUE_WEB || path.join(__dirname, '..', 'web');
const VERSION = process.env.BOUTIQUE_VERSION || 'dev';
const FICHIERS = path.join(DATA, 'fichiers');
const MAX_FICHIER = 30 * 1024 * 1024;
const MAX_JSON = 200 * 1024;
const STATUTS = ['Nouvelle', 'En impression', 'Prête', 'Expédiée', 'Annulée'];

fs.mkdirSync(FICHIERS, { recursive: true });

// ---------------------------------------------------------------- code d'accès de l'administration
let CODE = (process.env.BOUTIQUE_CODE || '').trim();
if (CODE.length < 8 || CODE === 'change-moi') {
  CODE = crypto.randomBytes(9).toString('base64url');
  console.log('Aucun code d\'administration valable (8 caractères ou plus) : code généré pour cette session = ' + CODE);
}
const jetons = new Map(); // jeton -> expiration
const essais = new Map(); // adresse -> [dates]

// ---------------------------------------------------------------- stockage (fichiers JSON)
function lire(nom, defaut) {
  try { return JSON.parse(fs.readFileSync(path.join(DATA, nom), 'utf8')); } catch (e) { return defaut; }
}
function ecrire(nom, valeur) {
  const cible = path.join(DATA, nom), tmp = cible + '.tmp';
  fs.writeFileSync(tmp, JSON.stringify(valeur, null, 1));
  fs.renameSync(tmp, cible);
}
const REGLAGES_DEPART = {
  boutique: { nom: 'Atelier 3D', delai: 5 },
  params: { ...DEFAUTS },
  plateau: [256, 256, 256],
  couleurs: [
    { id: 'noir', nom: 'Noir mat', hex: '#1d2321' },
    { id: 'blanc', nom: 'Blanc', hex: '#f4f4f0' },
    { id: 'gris', nom: 'Gris pierre', hex: '#8d9692' },
    { id: 'orange', nom: 'Orange', hex: '#e06a2c' },
  ],
  produits: [
    { id: 'support-casque', nom: 'Support de casque', categorie: 'Bureau', description: 'Se fixe sous un bureau ou une étagère. Modèle d\'exemple.', poids: 85, minutes: 240 },
    { id: 'pot-crayons', nom: 'Pot à crayons hexagonal', categorie: 'Bureau', description: 'Pot à crayons à six faces. Modèle d\'exemple.', poids: 120, minutes: 360 },
    { id: 'crochet-mural', nom: 'Crochet mural', categorie: 'Maison', description: 'Crochet à visser pour vestes et sacs. Modèle d\'exemple.', poids: 18, minutes: 50 },
    { id: 'boite-vis', nom: 'Boîte à vis 6 cases', categorie: 'Atelier', description: 'Boîte de rangement à six compartiments. Modèle d\'exemple.', poids: 140, minutes: 420 },
  ],
};
function reglages() {
  const r = lire('reglages.json', null);
  if (!r) return JSON.parse(JSON.stringify(REGLAGES_DEPART));
  r.params = { ...DEFAUTS, ...(r.params || {}) };
  return r;
}

// ---------------------------------------------------------------- validation des réglages envoyés par l'administration
const texte = (v, max) => String(v == null ? '' : v).replace(/[\u0000-\u001f]/g, ' ').trim().slice(0, max);
const nombre = (v, min, max, defaut) => { const n = Number(v); return Number.isFinite(n) ? Math.min(max, Math.max(min, n)) : defaut; };
const slug = (v) => texte(v, 60).toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');

function nettoyerReglages(e) {
  const d = REGLAGES_DEPART, p = e.params || {}, P = DEFAUTS;
  const params = {
    bobine: nombre(p.bobine, 0, 1000, P.bobine), puissance: nombre(p.puissance, 0, 5000, P.puissance), kwh: nombre(p.kwh, 0, 10, P.kwh),
    machine: nombre(p.machine, 0, 100000, P.machine), vie: nombre(p.vie, 1, 1000000, P.vie), echec: nombre(p.echec, 0, 500, P.echec),
    manut: nombre(p.manut, 0, 600, P.manut), taux: nombre(p.taux, 0, 1000, P.taux), colis: nombre(p.colis, 0, 1000, P.colis),
    marge: nombre(p.marge, 0, 1000, P.marge), mini: nombre(p.mini, 0, 1000, P.mini), tva: p.tva === true,
    densite: nombre(p.densite, 0.5, 5, P.densite), debit: nombre(p.debit, 1, 500, P.debit), demarrage: nombre(p.demarrage, 0, 120, P.demarrage), paroi: nombre(p.paroi, 0.2, 10, P.paroi),
  };
  const vus = new Set();
  const unique = (id) => { let x = id || 'article', i = 2; while (vus.has(x)) x = id + '-' + i++; vus.add(x); return x; };
  const couleurs = (Array.isArray(e.couleurs) ? e.couleurs : []).slice(0, 24).map((c) => ({
    id: unique(slug(c.id || c.nom)), nom: texte(c.nom, 40), hex: /^#[0-9a-fA-F]{6}$/.test(c.hex) ? c.hex : '#888888',
  })).filter((c) => c.nom);
  vus.clear();
  const produits = (Array.isArray(e.produits) ? e.produits : []).slice(0, 200).map((x) => ({
    id: unique(slug(x.id || x.nom)), nom: texte(x.nom, 80), categorie: texte(x.categorie, 40), description: texte(x.description, 600),
    poids: nombre(x.poids, 1, 20000, 10), minutes: nombre(x.minutes, 1, 20000, 60),
  })).filter((x) => x.nom);
  const pl = Array.isArray(e.plateau) ? e.plateau : d.plateau;
  return {
    boutique: { nom: texte((e.boutique || {}).nom, 60) || d.boutique.nom, delai: nombre((e.boutique || {}).delai, 1, 90, d.boutique.delai) },
    params, plateau: [0, 1, 2].map((i) => nombre(pl[i], 10, 2000, 256)),
    couleurs: couleurs.length ? couleurs : d.couleurs, produits,
  };
}

// ---------------------------------------------------------------- prix
function vueBoutique() {
  const r = reglages();
  return {
    version: VERSION, boutique: r.boutique, couleurs: r.couleurs, plateau: r.plateau, tva: r.params.tva,
    colis: prixColis(r.params), maxFichier: MAX_FICHIER,
    produits: r.produits.map((x) => ({ ...x, prix: prixLigne(r.params, x.poids, x.minutes, 1) })),
  };
}
function chiffrer(articles) {
  const r = reglages(), devis = lire('devis.json', {});
  const couleur = (id) => (r.couleurs.find((c) => c.id === id) || r.couleurs[0]);
  const lignes = [], erreurs = [];
  for (const a of (Array.isArray(articles) ? articles : []).slice(0, 50)) {
    const q = Math.min(500, Math.max(1, Math.round(Number(a.quantite)) || 1)), c = couleur(a.couleur);
    if (a.type === 'catalogue') {
      const x = r.produits.find((y) => y.id === a.id);
      if (!x) { erreurs.push('Un article du panier n\'existe plus dans le catalogue.'); continue; }
      lignes.push({ type: 'catalogue', id: x.id, libelle: x.nom, couleur: c.id, couleurNom: c.nom, quantite: q, poids: x.poids, minutes: x.minutes, prix: prixLigne(r.params, x.poids, x.minutes, q) });
    } else if (a.type === 'fichier') {
      const d = devis[a.devisId];
      if (!d || !d.imprimable) { erreurs.push('Un devis du panier a expiré : déposez le fichier à nouveau.'); continue; }
      const solidite = a.solidite === 'renforcee' ? 'renforcee' : 'standard';
      const est = estimer(r.params, d.geo, solidite);
      lignes.push({ type: 'fichier', devisId: a.devisId, libelle: d.nom, solidite, couleur: c.id, couleurNom: c.nom, quantite: q, poids: est.poids, minutes: est.minutes, prix: prixLigne(r.params, est.poids, est.minutes, q) });
    }
  }
  const colis = lignes.length ? prixColis(r.params) : 0;
  return { lignes, colis, total: cents(lignes.reduce((s, l) => s + l.prix, 0) + colis), erreurs, tva: r.params.tva };
}
function vueDevis(id, d) {
  const r = reglages(), options = {};
  for (const s of ['standard', 'renforcee']) {
    const est = estimer(r.params, d.geo, s);
    options[s] = { ...est, prix: prixLigne(r.params, est.poids, est.minutes, 1) };
  }
  return { id, nom: d.nom, dims: d.geo.dims.map((v) => Math.round(v * 10) / 10), volume: Math.round(d.geo.volume / 100) / 10, imprimable: d.imprimable, raison: d.raison || '', options };
}
function purgerDevis() {
  const devis = lire('devis.json', {}), gardes = new Set();
  for (const c of lire('commandes.json', [])) for (const l of c.lignes) if (l.devisId) gardes.add(l.devisId);
  const limite = Date.now() - 7 * 24 * 3600 * 1000;
  let change = false;
  for (const id of Object.keys(devis)) if (devis[id].date < limite && !gardes.has(id)) {
    delete devis[id]; change = true;
    try { fs.unlinkSync(path.join(FICHIERS, id + '.stl')); } catch (e) { /* déjà supprimé */ }
  }
  if (change) ecrire('devis.json', devis);
}

// ---------------------------------------------------------------- outils HTTP
function json(res, code, obj) {
  const corps = JSON.stringify(obj);
  res.writeHead(code, { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store', 'Content-Length': Buffer.byteLength(corps) });
  res.end(corps);
}
function corps(req, max) {
  return new Promise((ok, ko) => {
    const morceaux = []; let taille = 0;
    req.on('data', (m) => {
      taille += m.length;
      if (taille > max) { ko(Object.assign(new Error('Envoi trop volumineux.'), { code: 413 })); req.destroy(); return; }
      morceaux.push(m);
    });
    req.on('end', () => ok(Buffer.concat(morceaux)));
    req.on('error', ko);
  });
}
async function corpsJson(req) {
  const b = await corps(req, MAX_JSON);
  try { const o = JSON.parse(b.toString('utf8') || '{}'); if (o && typeof o === 'object') return o; } catch (e) { /* ci-dessous */ }
  throw Object.assign(new Error('Requête illisible.'), { code: 400 });
}
function admin(req) {
  const m = /^Bearer (.+)$/.exec(req.headers.authorization || '');
  const exp = m && jetons.get(m[1]);
  if (!exp || exp < Date.now()) { if (m) jetons.delete(m[1]); return false; }
  return true;
}
const TYPES = { '.html': 'text/html; charset=utf-8', '.css': 'text/css; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.svg': 'image/svg+xml', '.png': 'image/png', '.ico': 'image/x-icon', '.json': 'application/json', '.webmanifest': 'application/manifest+json' };
function statique(req, res, chemin) {
  let rel;
  try { rel = decodeURIComponent(chemin); } catch (e) { rel = '/'; }
  if (rel.endsWith('/')) rel += 'index.html';
  const fichier = path.join(WEB, path.normalize(rel));
  if (!fichier.startsWith(WEB + path.sep)) { res.writeHead(403); res.end(); return; }
  fs.readFile(fichier, (err, data) => {
    if (err) { res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' }); res.end('Page introuvable'); return; }
    const ext = path.extname(fichier);
    if (ext === '.html') data = Buffer.from(data.toString('utf8').replace(/__V__/g, VERSION));
    res.writeHead(200, {
      'Content-Type': TYPES[ext] || 'application/octet-stream',
      'Cache-Control': ext === '.html' ? 'no-cache' : 'public, max-age=3600',
      'X-Content-Type-Options': 'nosniff', 'Referrer-Policy': 'same-origin', 'X-Frame-Options': 'SAMEORIGIN',
    });
    res.end(data);
  });
}

// ---------------------------------------------------------------- routes
async function api(req, res, url) {
  const p = url.pathname, m = req.method;

  if (p === '/api/boutique' && m === 'GET') return json(res, 200, vueBoutique());

  if (p === '/api/devis' && m === 'POST') {
    const buf = await corps(req, MAX_FICHIER);
    const nom = texte(url.searchParams.get('nom') || 'piece.stl', 80).replace(/[\\/]/g, '_') || 'piece.stl';
    if (!/\.stl$/i.test(nom)) return json(res, 400, { erreur: 'Cette version de test accepte uniquement les fichiers STL.' });
    let geo;
    try { geo = analyserSTL(buf); } catch (e) { return json(res, 400, { erreur: e.message }); }
    const r = reglages(), ok = tientSurPlateau(geo.dims, r.plateau);
    const id = crypto.randomBytes(12).toString('hex');
    const d = { nom, date: Date.now(), geo: { volume: geo.volume, aire: geo.aire, dims: geo.dims }, imprimable: ok,
      raison: ok ? '' : 'La pièce dépasse le volume d\'impression (' + r.plateau.join(' × ') + ' mm).' };
    purgerDevis();
    if (ok) fs.writeFileSync(path.join(FICHIERS, id + '.stl'), buf);
    const devis = lire('devis.json', {}); devis[id] = d; ecrire('devis.json', devis);
    return json(res, 200, vueDevis(id, d));
  }

  if (p === '/api/panier' && m === 'POST') return json(res, 200, chiffrer((await corpsJson(req)).articles));

  if (p === '/api/commandes' && m === 'POST') {
    const e = await corpsJson(req), c = e.client || {};
    const client = { nom: texte(c.nom, 80), email: texte(c.email, 120), adresse: texte(c.adresse, 300), remarque: texte(c.remarque, 500) };
    if (!client.nom || !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(client.email)) return json(res, 400, { erreur: 'Indiquez votre nom et une adresse e-mail valable.' });
    const prix = chiffrer(e.articles);
    if (!prix.lignes.length) return json(res, 400, { erreur: prix.erreurs[0] || 'Le panier est vide.' });
    if (prix.erreurs.length) return json(res, 409, { erreur: prix.erreurs[0] });
    const commandes = lire('commandes.json', []);
    const numero = commandes.reduce((n, x) => Math.max(n, x.numero), 0) + 1;
    commandes.push({ numero, date: new Date().toISOString(), statut: STATUTS[0], client, lignes: prix.lignes, colis: prix.colis, total: prix.total, tva: prix.tva });
    ecrire('commandes.json', commandes);
    return json(res, 200, { numero, total: prix.total });
  }

  if (p === '/api/admin/connexion' && m === 'POST') {
    const ip = req.socket.remoteAddress || '?', maintenant = Date.now();
    const liste = (essais.get(ip) || []).filter((t) => t > maintenant - 10 * 60 * 1000);
    if (liste.length >= 10) return json(res, 429, { erreur: 'Trop d\'essais. Réessayez dans dix minutes.' });
    const saisi = crypto.createHash('sha256').update(String((await corpsJson(req)).code || '')).digest();
    const attendu = crypto.createHash('sha256').update(CODE).digest();
    if (!crypto.timingSafeEqual(saisi, attendu)) { liste.push(maintenant); essais.set(ip, liste); return json(res, 401, { erreur: 'Code incorrect.' }); }
    const jeton = crypto.randomBytes(24).toString('base64url');
    jetons.set(jeton, maintenant + 12 * 3600 * 1000);
    return json(res, 200, { jeton });
  }

  if (p.startsWith('/api/admin/')) {
    if (!admin(req)) return json(res, 401, { erreur: 'Connexion requise.' });
    if (p === '/api/admin/commandes' && m === 'GET') return json(res, 200, { statuts: STATUTS, commandes: lire('commandes.json', []).reverse() });
    let r;
    if ((r = /^\/api\/admin\/commandes\/(\d+)$/.exec(p)) && m === 'PUT') {
      const statut = (await corpsJson(req)).statut, commandes = lire('commandes.json', []);
      const c = commandes.find((x) => x.numero === Number(r[1]));
      if (!c || !STATUTS.includes(statut)) return json(res, 400, { erreur: 'Commande ou statut inconnu.' });
      c.statut = statut; ecrire('commandes.json', commandes);
      return json(res, 200, { ok: true });
    }
    if ((r = /^\/api\/admin\/fichiers\/([0-9a-f]{24})$/.exec(p)) && m === 'GET') {
      const f = path.join(FICHIERS, r[1] + '.stl');
      if (!fs.existsSync(f)) return json(res, 404, { erreur: 'Fichier introuvable.' });
      res.writeHead(200, { 'Content-Type': 'application/octet-stream', 'Cache-Control': 'no-store' });
      return fs.createReadStream(f).pipe(res);
    }
    if (p === '/api/admin/reglages' && m === 'GET') return json(res, 200, reglages());
    if (p === '/api/admin/reglages' && m === 'PUT') {
      const propre = nettoyerReglages(await corpsJson(req));
      ecrire('reglages.json', propre);
      return json(res, 200, propre);
    }
  }
  return json(res, 404, { erreur: 'Adresse inconnue.' });
}

http.createServer((req, res) => {
  const url = new URL(req.url, 'http://localhost');
  if (!url.pathname.startsWith('/api/')) {
    if (req.method !== 'GET' && req.method !== 'HEAD') { res.writeHead(405); res.end(); return; }
    return statique(req, res, url.pathname);
  }
  api(req, res, url).catch((e) => {
    if (!e.code) console.error(e);
    if (!res.headersSent) json(res, e.code || 500, { erreur: e.code ? e.message : 'Erreur du serveur.' });
  });
}).listen(PORT, () => console.log('Boutique impression 3D (version ' + VERSION + ') sur le port ' + PORT));
