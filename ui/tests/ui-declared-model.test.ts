import { describe, expect, it } from 'vitest';
import {
  branchNote,
  changesSummary,
  drift,
  flowFromForm,
  flowsEmpty,
  layerTree,
  lensChain,
  moved,
  phrasesByHealth,
  splitList,
  termsFromRows,
  termsHeadline,
  worstStatus,
} from '../src/lib/declared-model';
import type { WireLayer, WireLayers, WireTerms } from '../src/lib/wire';

function layer(id: number, parent: number | null, over: Partial<WireLayer> = {}): WireLayer {
  return {
    id, branch: id === 1 ? null : `b${id}`, parent, worktree: null, worktreeExists: false,
    epoch: 5, status: 'active', head: null, pinned: false, children: 0, ownFiles: 0,
    current: false, reanchorDue: false, branchState: null, pins: [], ...over,
  };
}

describe('declared model', () => {
  it('the worst status wins, and an empty list is ok', () => {
    expect(worstStatus([])).toBe('ok');
    expect(worstStatus(['ok', 'moved', 'missing', 'ambiguous'])).toBe('missing');
    expect(worstStatus(['ok', 'ambiguous', 'moved'])).toBe('ambiguous');
  });

  it('puts a phrase that names nothing first, then keeps table order', () => {
    const name = (status: 'ok' | 'missing') => ({ name: 'n', status, locations: [], flows: [] });
    const sorted = phrasesByHealth([
      { phrase: 'a', applies: true, flows: [], names: [name('ok')] },
      { phrase: 'b', applies: true, flows: [], names: [name('missing')] },
      { phrase: 'c', applies: true, flows: [], names: [name('ok')] },
    ]);
    expect(sorted.map((p) => p.phrase)).toEqual(['b', 'a', 'c']);
  });

  it('counts a missing name once however many phrases use it', () => {
    const missing = { name: 'Gone.fn', status: 'missing' as const, locations: [], flows: [] };
    const terms: WireTerms = {
      declared: true, unreadable: null, clashes: 1, warnings: [], rev: 'r', readOnly: false, readOnlyReason: null,
      phrases: [
        { phrase: 'x', applies: true, flows: [], names: [missing] },
        { phrase: 'y', applies: true, flows: [], names: [missing] },
      ],
    };
    expect(termsHeadline(terms)).toBe('2 phrases · 1 name missing · 1 conflicting group');
  });

  it('says why there is nothing to list', () => {
    const empty = {
      declared: false, unreadable: null, dir: null, flows: [], problems: [], warnings: [],
      roles: [], readOnly: false, readOnlyReason: null,
    };
    expect(flowsEmpty(empty)).toContain('flows guide');
    expect(flowsEmpty({ ...empty, unreadable: 'boom' })).toContain('boom');
  });

  it('orders layers depth first and chains the lens root to current', () => {
    const layers = [layer(1, null), layer(2, 1), layer(3, 2, { current: true }), layer(4, 1)];
    expect(layerTree(layers).map((e) => [e.layer.id, e.depth])).toEqual([[1, 0], [2, 1], [3, 2], [4, 1]]);
    const payload: WireLayers = { layered: true, current: 3, layers };
    expect(lensChain(payload).map((l) => l.id)).toEqual([1, 2, 3]);
  });

  it('reports drift only when the parent moved past the pin', () => {
    const pin = (behind: number) => [{ ancestor: 1, branch: 'root', pin: 2, epoch: 2 + behind, behind }];
    expect(drift(layer(2, 1, { pins: pin(0) }))).toBeNull();
    expect(drift(layer(2, 1, { pins: pin(3) }))).toBe('3 epochs behind root');
  });

  it('explains a branch that is gone or already merged, and nothing else', () => {
    expect(branchNote(layer(2, 1, { branchState: 'deleted' }))?.tone).toBe('red');
    expect(branchNote(layer(2, 1, { branchState: 'contained' }))?.text).toContain('merged into its parent');
    expect(branchNote(layer(2, 1, { branchState: 'present' }))).toBeNull();
    expect(branchNote(layer(2, 1, { branchState: null }))).toBeNull();
  });

  it('summarises what a layer changes', () => {
    const list = (total: number) => ({ total, items: [] });
    expect(changesSummary({ id: 2, added: list(3), modified: list(0), deleted: list(2) })).toBe('3 added · 2 deleted');
    expect(changesSummary({ id: 2, added: list(0), modified: list(0), deleted: list(0) })).toBe('no changes');
  });

  it('turns the editor forms into what a file holds, and back out of blanks', () => {
    expect(splitList('a, b\n a ,,c')).toEqual(['a', 'b', 'c']);
    expect(moved([1, 2, 3], 2, -1)).toEqual([1, 3, 2]);
    expect(moved([1, 2, 3], 0, -1)).toEqual([1, 2, 3]);
    const flow = flowFromForm({
      id: ' refund ', title: 'Refund', description: 'd', phrases: 'hoàn tiền, ', related: '',
      steps: [
        { role: 'logic', symbol: 'A.b', file: '', kind: '', via: '', note: ' n ' },
        { role: 'entry', symbol: '', file: 'src/x.ts', kind: '', via: '', note: '' },
      ],
    });
    expect(flow).toEqual({
      id: 'refund', title: 'Refund', description: 'd', phrases: ['hoàn tiền'],
      steps: [{ role: 'logic', symbol: 'A.b', note: 'n' }, { role: 'entry', file: 'src/x.ts' }],
    });
    expect(termsFromRows([
      { phrase: ' học viên ', names: 'A, B  C' },
      { phrase: '', names: '' },
    ])).toEqual([{ phrase: 'học viên', names: ['A', 'B', 'C'] }]);
  });
});
