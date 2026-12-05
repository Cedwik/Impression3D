'use strict';
const test = require('node:test');
const assert = require('node:assert');
const { DEFAUTS, prixLigne, prixColis } = require('./prix');
const { analyserSTL, estimer, tientSurPlateau } = require('./stl');

// Cube de 20 mm en STL binaire (12 triangles)
function cube(c) {
  const s = [[0, 0, 0], [c, 0, 0], [c, c, 0], [0, c, 0], [0, 0, c], [c, 0, c], [c, c, c], [0, c, c]];
  const f = [[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7], [0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7]];
  const b = Buffer.alloc(84 + f.length * 50);
  b.writeUInt32LE(f.length, 80);
  f.forEach((t, i) => t.forEach((v, j) => s[v].forEach((x, k) => b.writeFloatLE(x, 84 + i * 50 + 12 + j * 12 + k * 4))));
  return b;
}

test('prix du catalogue : 85 g en 4 h', () => {
  assert.strictEqual(prixLigne(DEFAUTS, 85, 240, 1), 8.47);
  assert.strictEqual(prixColis(DEFAUTS), 0.7);
});
test('prix minimum par pièce', () => {
  assert.strictEqual(prixLigne({ ...DEFAUTS, manut: 0 }, 2, 5, 3), 15);
});
test('TVA 21 %', () => {
  assert.strictEqual(prixLigne({ ...DEFAUTS, tva: true }, 85, 240, 1), 10.25);
});
test('cube STL de 20 mm', () => {
  const g = analyserSTL(cube(20));
  assert.ok(Math.abs(g.volume - 8000) < 0.01);
  assert.ok(Math.abs(g.aire - 2400) < 0.01);
  assert.deepStrictEqual(g.dims, [20, 20, 20]);
  assert.deepStrictEqual(estimer(DEFAUTS, g, 'standard'), { poids: 5, minutes: 24 });
  assert.ok(tientSurPlateau(g.dims, [256, 256, 256]));
  assert.ok(!tientSurPlateau([300, 10, 10], [256, 256, 256]));
});
test('fichier illisible refusé', () => {
  assert.throws(() => analyserSTL(Buffer.from('bonjour')));
});
module.exports = { cube };
