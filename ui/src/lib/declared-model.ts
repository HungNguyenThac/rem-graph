/**
 * The pure half of the Flows, Terms and Layers screens: what a status is
 * called and coloured, how phrases and layers are ordered, which layers the
 * viewer reads through. Plain data in, plain data out, so vitest can prove it.
 */

import type {
  WireDeclStatus,
  WireLayerChanges,
  WireDeclaredFlow,
  WireDeclaredFlows,
  WireFlowDraft,
  WireLayer,
  WireLayers,
  WireTermPhrase,
  WireTerms,
  WireTermsDraft,
} from './wire';

export type Tone = 'green' | 'amber' | 'red';

const STATUS: Record<WireDeclStatus, { tone: Tone; label: string; rank: number }> = {
  ok: { tone: 'green', label: 'ok', rank: 0 },
  moved: { tone: 'amber', label: 'moved', rank: 1 },
  ambiguous: { tone: 'amber', label: 'ambiguous', rank: 2 },
  missing: { tone: 'red', label: 'missing', rank: 3 },
};

export function statusTone(status: WireDeclStatus): Tone {
  return STATUS[status].tone;
}

export function statusLabel(status: WireDeclStatus): string {
  return STATUS[status].label;
}

/** The worst status among several; `ok` for none. */
export function worstStatus(statuses: readonly WireDeclStatus[]): WireDeclStatus {
  let worst: WireDeclStatus = 'ok';
  for (const status of statuses) if (STATUS[status].rank > STATUS[worst].rank) worst = status;
  return worst;
}

function counted(count: number, one: string): string {
  return `${count} ${one}${count === 1 ? '' : 's'}`;
}

/** `55 flows · 2 with a missing or ambiguous step`. */
export function flowsHeadline(payload: WireDeclaredFlows | null): string {
  if (!payload) return '';
  const broken = payload.flows.filter((flow) => flow.broken).length;
  const base = counted(payload.flows.length, 'flow');
  return broken > 0 ? `${base} · ${broken} with a missing or ambiguous step` : `${base} · every step resolves`;
}

/** Why the Flows screen has nothing to list, or null when it has something. */
export function flowsEmpty(payload: WireDeclaredFlows | null): string | null {
  if (!payload || payload.flows.length > 0) return null;
  if (payload.unreadable) return `The flows could not be read — ${payload.unreadable}`;
  if (payload.problems.length > 0) return 'No flow could be read. The declarations that failed are listed below.';
  return 'This project declares no business flows. `rem-graph flows guide` says how to write one.';
}

/** `82 phrases · 2 names missing · 1 conflicting group`. */
export function termsHeadline(payload: WireTerms | null): string {
  if (!payload) return '';
  const missing = new Set<string>();
  for (const phrase of payload.phrases)
    for (const name of phrase.names) if (name.status === 'missing') missing.add(name.name);
  const parts = [counted(payload.phrases.length, 'phrase')];
  if (missing.size > 0) parts.push(`${counted(missing.size, 'name')} missing`);
  if (payload.clashes > 0) parts.push(counted(payload.clashes, 'conflicting group'));
  return parts.join(' · ');
}

export function termsEmpty(payload: WireTerms | null): string | null {
  if (!payload || payload.phrases.length > 0) return null;
  if (payload.unreadable) return `The terms could not be read — ${payload.unreadable}`;
  return 'This project declares no query terms. `rem-graph terms guide` says when one helps.';
}

/** A phrase's health: the worst of its names. */
export function phraseStatus(phrase: WireTermPhrase): WireDeclStatus {
  return worstStatus(phrase.names.map((name) => name.status));
}

/** Broken phrases first (a term that names nothing is the one to fix), then table order. */
export function phrasesByHealth(phrases: readonly WireTermPhrase[]): WireTermPhrase[] {
  return phrases
    .map((phrase, index) => ({ phrase, index, status: phraseStatus(phrase) }))
    .sort((a, b) => STATUS[b.status].rank - STATUS[a.status].rank || a.index - b.index)
    .map((entry) => entry.phrase);
}

/** What a layer is called on screen: its branch, or the root. */
export function layerName(layer: WireLayer): string {
  return layer.branch ?? 'root';
}

/** Layers depth first, root first, each with its depth, for an indented tree. */
export function layerTree(layers: readonly WireLayer[]): Array<{ layer: WireLayer; depth: number }> {
  const out: Array<{ layer: WireLayer; depth: number }> = [];
  const known = new Set(layers.map((layer) => layer.id));
  const visit = (layer: WireLayer, depth: number): void => {
    out.push({ layer, depth });
    for (const child of layers) if (child.parent === layer.id) visit(child, depth + 1);
  };
  // A layer whose parent is not in the list still shows, at the top.
  for (const layer of layers) if (layer.parent === null || !known.has(layer.parent)) visit(layer, 0);
  return out;
}

/** The layers the viewer reads through, root first, ending at its own. */
export function lensChain(payload: WireLayers): WireLayer[] {
  const byId = new Map(payload.layers.map((layer) => [layer.id, layer]));
  const chain: WireLayer[] = [];
  let at = byId.get(payload.current);
  while (at && !chain.includes(at)) {
    chain.unshift(at);
    at = at.parent === null ? undefined : byId.get(at.parent);
  }
  return chain;
}

/** `3 epochs behind its parent`, or null when the parent has not moved. */
export function drift(layer: WireLayer): string | null {
  const behind = layer.pins[0]?.behind ?? 0;
  return behind > 0 ? `${counted(behind, 'epoch')} behind ${layer.pins[0]?.branch}` : null;
}

/** What a layer's branch state means, and how loudly to say it; null for the normal state. */
export function branchNote(layer: WireLayer): { tone: Tone; text: string } | null {
  switch (layer.branchState) {
    case 'deleted':
      return { tone: 'red', text: 'branch deleted' };
    case 'contained':
      return { tone: 'amber', text: 'merged into its parent, or no commit of its own' };
    default:
      return null;
  }
}

/** `3 added · 1 modified · 2 deleted`, or `no changes` for a layer that holds nothing of its own. */
export function changesSummary(changes: WireLayerChanges): string {
  const parts = [
    changes.added.total > 0 ? `${changes.added.total} added` : '',
    changes.modified.total > 0 ? `${changes.modified.total} modified` : '',
    changes.deleted.total > 0 ? `${changes.deleted.total} deleted` : '',
  ].filter(Boolean);
  return parts.length > 0 ? parts.join(' · ') : 'no changes';
}

/* ---------------------------------------------------------------- editing -- */

/** `a, b` or one per line → `['a', 'b']`; blanks and repeats dropped. */
export function splitList(text: string, separator: RegExp = /[,\n]/): string[] {
  return [...new Set(text.split(separator).map((part) => part.trim()).filter(Boolean))];
}

/** A flow in the editor: every field text, so a half-typed one is just a string. */
export interface FlowForm {
  id: string;
  title: string;
  description: string;
  phrases: string;
  related: string;
  steps: Array<{ role: string; symbol: string; file: string; kind: string; via: string; note: string }>;
}

export function blankStep(): FlowForm['steps'][number] {
  return { role: 'logic', symbol: '', file: '', kind: '', via: '', note: '' };
}

export function blankFlow(): FlowForm {
  return { id: '', title: '', description: '', phrases: '', related: '', steps: [blankStep()] };
}

export function formFromFlow(flow: WireDeclaredFlow): FlowForm {
  return {
    id: flow.id,
    title: flow.title,
    description: flow.description,
    phrases: flow.phrases.join(', '),
    related: flow.related.join(', '),
    steps: flow.steps.map((step) => ({
      role: step.role,
      symbol: step.symbol ?? '',
      file: step.file ?? '',
      kind: step.kind ?? '',
      via: step.via ?? '',
      note: step.note ?? '',
    })),
  };
}

/** What the server is sent: empty optional fields left out, as a file would. */
export function flowFromForm(form: FlowForm): WireFlowDraft {
  const out: WireFlowDraft = {
    id: form.id.trim(),
    title: form.title.trim(),
    description: form.description.trim(),
    steps: form.steps.map((step) => {
      const sent: WireFlowDraft['steps'][number] = { role: step.role.trim() };
      for (const key of ['symbol', 'file', 'kind', 'via', 'note'] as const) {
        const value = step[key].trim();
        if (value) sent[key] = value;
      }
      return sent;
    }),
  };
  const phrases = splitList(form.phrases);
  const related = splitList(form.related);
  if (phrases.length > 0) out.phrases = phrases;
  if (related.length > 0) out.related = related;
  return out;
}

/** The same list with the item at `index` moved by `by` places (kept in range). */
export function moved<T>(items: readonly T[], index: number, by: number): T[] {
  const to = index + by;
  if (to < 0 || to >= items.length) return [...items];
  const out = [...items];
  const [item] = out.splice(index, 1);
  out.splice(to, 0, item as T);
  return out;
}

export interface TermRow {
  phrase: string;
  /** Names are code identifiers, so whitespace or a comma separates them. */
  names: string;
}

export function rowsFromTerms(payload: WireTerms): TermRow[] {
  return payload.phrases.map((p) => ({ phrase: p.phrase, names: p.names.map((n) => n.name).join(' ') }));
}

/** A row with neither a phrase nor a name is a blank line, not an entry. */
export function termsFromRows(rows: readonly TermRow[]): WireTermsDraft {
  return rows
    .map((row) => ({ phrase: row.phrase.trim(), names: splitList(row.names, /[\s,]+/) }))
    .filter((row) => row.phrase !== '' || row.names.length > 0);
}

/** An error the editor shows: what went wrong and what to do about it. */
export function editFailure(error: unknown): string {
  if (error instanceof Error) {
    const guidance = (error as { guidance?: string | null }).guidance;
    return guidance ? `${error.message} ${guidance}` : error.message;
  }
  return 'The change could not be saved.';
}
