import assert from 'node:assert/strict';
import test from 'node:test';
import { compareCatalogs, extractPlaceholders, flattenLeaves } from './check-parity.mjs';

test('flattenLeaves flattens nested objects into dotted paths', () => {
    const map = flattenLeaves({
        A: 'hello',
        B: { C: 'world', D: { E: 'nested' } },
    });
    assert.deepEqual([...map.entries()], [
        ['A', 'hello'],
        ['B.C', 'world'],
        ['B.D.E', 'nested'],
    ]);
});

test('extractPlaceholders extracts sorted unique interpolation tokens', () => {
    assert.deepEqual(
        extractPlaceholders('Found {{count}} items in {{ playlist }} ({{count}})'),
        ['count', 'playlist']
    );
});

test('compareCatalogs passes when keys and placeholders match', () => {
    const result = compareCatalogs(
        { TITLE: 'StreamVault', MSG: 'Hello {{name}}' },
        { TITLE: 'StreamVault', MSG: 'Xin chào {{name}}' }
    );
    assert.equal(result.diagnostics.length, 0);
    assert.equal(result.enCount, 2);
    assert.equal(result.viCount, 2);
});

test('compareCatalogs reports missing, extra, and mismatched placeholders', () => {
    const result = compareCatalogs(
        { A: 'One {{x}}', B: 'Missing in vi' },
        { A: 'Một {{y}}', C: 'Extra in vi' }
    );
    assert.equal(result.diagnostics.length, 3);
    assert.ok(result.diagnostics.some((d) => d.includes('Placeholder mismatch for "A"')));
    assert.ok(result.diagnostics.some((d) => d.includes('Missing Vietnamese key: B')));
    assert.ok(result.diagnostics.some((d) => d.includes('Extra Vietnamese key not in en.json: C')));
});
