'use strict';
// Fonctions partagées par toutes les pages.
var I3D = (function () {
  var CLE = 'i3d-panier', memoire = [];
  function el(tag, attrs) {
    var n = document.createElement(tag), i, k;
    for (k in (attrs || {})) {
      if (k === 'class') n.className = attrs[k];
      else if (k === 'text') n.textContent = attrs[k];
      else if (k.slice(0, 2) === 'on') n.addEventListener(k.slice(2), attrs[k]);
      else if (attrs[k] !== false && attrs[k] != null) n.setAttribute(k, attrs[k] === true ? '' : attrs[k]);
    }
    for (i = 2; i < arguments.length; i++) {
      var c = arguments[i];
      if (c == null || c === false) continue;
      n.appendChild(typeof c === 'object' ? c : document.createTextNode(String(c)));
    }
    return n;
  }
  var fmt = new Intl.NumberFormat('fr-BE', { style: 'currency', currency: 'EUR' });
  function eur(v) { return fmt.format(v); }
  function duree(min) { var h = Math.floor(min / 60), m = Math.round(min % 60); return h + ' h ' + (m < 10 ? '0' : '') + m; }
  function api(chemin, options) {
    options = options || {};
    var init = { method: options.method || 'GET', headers: {} };
    if (options.jeton) init.headers.Authorization = 'Bearer ' + options.jeton;
    if (options.brut) { init.body = options.brut; init.headers['Content-Type'] = 'application/octet-stream'; }
    else if (options.corps) { init.body = JSON.stringify(options.corps); init.headers['Content-Type'] = 'application/json'; }
    return fetch(chemin, init).then(function (r) {
      return r.json().catch(function () { return {}; }).then(function (d) {
        if (!r.ok) { var e = new Error(d.erreur || 'Le serveur ne répond pas correctement.'); e.code = r.status; throw e; }
        return d;
      });
    });
  }
  var panier = {
    lire: function () { try { var p = JSON.parse(localStorage.getItem(CLE)); if (Array.isArray(p)) memoire = p; } catch (e) {} return memoire.slice(); },
    ecrire: function (p) { memoire = p; try { localStorage.setItem(CLE, JSON.stringify(p)); } catch (e) {} compteur(); },
    ajouter: function (a) { var p = panier.lire(); p.push(a); panier.ecrire(p); },
    nombre: function () { return panier.lire().reduce(function (s, a) { return s + (a.quantite || 1); }, 0); }
  };
  function compteur() { var n = document.getElementById('nb-panier'); if (n) n.textContent = panier.nombre(); }
  var promesse;
  function boutique() { return promesse || (promesse = api('/api/boutique')); }
  function entete(actif) {
    function lien(href, txt, id) { return el('a', { href: href, class: (id === actif ? 'actif' : ''), text: txt }); }
    var logo = el('a', { href: '/', class: 'logo', text: 'Atelier 3D' });
    var pan = el('a', { href: '/panier.html', class: 'panier' + (actif === 'panier' ? ' actif' : '') }, 'Panier (', el('span', { id: 'nb-panier', text: panier.nombre() }), ')');
    document.body.prepend(
      el('div', { class: 'test', text: 'Version de test : aucun paiement, aucune commande réelle.' }),
      el('header', { class: 'site wrap' }, logo, el('nav', { 'aria-label': 'Navigation principale' },
        lien('/#catalogue', 'Catalogue', 'catalogue'), lien('/devis.html', 'Sur mesure', 'devis'), lien('/#etapes', 'Comment ça marche', 'etapes'), pan)));
    var pied = el('footer', { class: 'site' }, el('div', { class: 'wrap rang entre' }, el('span', { id: 'pied-nom', text: 'Atelier 3D' }), el('a', { href: '/admin.html', text: 'Administration' })));
    document.body.append(pied);
    return boutique().then(function (b) {
      logo.textContent = b.boutique.nom; document.getElementById('pied-nom').textContent = b.boutique.nom + ' · version ' + b.version;
      return b;
    });
  }
  // Sélecteurs réutilisés : pastilles de couleur et quantité.
  function choixCouleur(couleurs, etat, maj) {
    var boite = el('div', { class: 'pastilles' });
    couleurs.forEach(function (c) {
      boite.appendChild(el('button', { type: 'button', class: 'pastille', style: 'background:' + c.hex, 'aria-label': c.nom, 'aria-pressed': String(c.id === etat.couleur),
        onclick: function () { etat.couleur = c.id; Array.prototype.forEach.call(boite.children, function (b) { b.setAttribute('aria-pressed', String(b === this)); }, this); maj(); } }));
    });
    return boite;
  }
  function choixQuantite(etat, maj) {
    var n = el('span', { text: etat.quantite, 'aria-live': 'polite' });
    function pas(d) { return function () { etat.quantite = Math.min(500, Math.max(1, etat.quantite + d)); n.textContent = etat.quantite; maj(); }; }
    return el('div', { class: 'qte' }, el('button', { type: 'button', 'aria-label': 'Diminuer la quantité', onclick: pas(-1), text: '−' }), n, el('button', { type: 'button', 'aria-label': 'Augmenter la quantité', onclick: pas(1), text: '+' }));
  }
  return { el: el, eur: eur, duree: duree, api: api, panier: panier, boutique: boutique, entete: entete, choixCouleur: choixCouleur, choixQuantite: choixQuantite };
})();
