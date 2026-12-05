'use strict';
// Formule de prix : [(matière + électricité + machine) × (1 + échec) + travail] × (1 + marge), avec un minimum par pièce.
const DEFAUTS = {
  bobine: 20, puissance: 120, kwh: 0.36, machine: 749, vie: 5000, echec: 10,
  manut: 10, taux: 20, colis: 0.5, marge: 40, mini: 5, tva: false,
  densite: 1.24, debit: 20, demarrage: 10, paroi: 1.2,
};
const cents = (v) => Math.round(v * 100) / 100;

function coutPiece(p, poids, minutes) {
  const h = minutes / 60;
  const matiere = poids * p.bobine / 1000;
  const elec = p.puissance / 1000 * h * p.kwh;
  const machine = h * p.machine / Math.max(1, p.vie);
  return (matiere + elec + machine) * (1 + p.echec / 100) + p.manut / 60 * p.taux;
}
function prixLigne(p, poids, minutes, quantite) {
  const q = Math.max(1, Math.round(quantite) || 1);
  const ht = Math.max(p.mini * q, coutPiece(p, poids, minutes) * q * (1 + p.marge / 100));
  return cents(ht * (p.tva ? 1.21 : 1));
}
function prixColis(p) {
  return cents(p.colis * (1 + p.marge / 100) * (p.tva ? 1.21 : 1));
}
module.exports = { DEFAUTS, coutPiece, prixLigne, prixColis, cents };
