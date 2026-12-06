<script lang="ts">
  /**
   * Layers — the branches that share one index, and the lens this viewer reads
   * through (`rem-graph layers`).
   *
   * A layer is a branch: it stores only what its own tree changes and reads
   * everything else from its parents as they were when it was made (its pin).
   * "Behind" is how many epochs a parent moved since; when the branch already
   * holds what the parent last indexed, re-anchoring is due and the layer would
   * shrink to what the branch itself changes.
   */
  import Icon from '../components/Icon.svelte';
  import { fetchLayerChanges, fetchLayers, ApiFailure, type WireLayer, type WireLayerChanges } from '../lib/api';
  import { fileHref } from '../lib/navigation';
  import { loader } from '../lib/loader.svelte';
  import { branchNote, changesSummary, drift, layerName, layerTree, lensChain } from '../lib/declared-model';

  const read = loader(fetchLayers, 'The layers');

  let tree = $derived(read.data ? layerTree(read.data.layers) : []);
  let chain = $derived(read.data ? lensChain(read.data) : []);

  /** Layers whose changes are open, and what was read for them. */
  let opened = $state<Record<number, { changes?: WireLayerChanges; failure?: string }>>({});

  function toggle(layer: WireLayer): void {
    if (opened[layer.id]) {
      const { [layer.id]: _closed, ...rest } = opened;
      opened = rest;
      return;
    }
    opened = { ...opened, [layer.id]: {} };
    fetchLayerChanges(layer.id)
      .then((changes) => (opened = { ...opened, [layer.id]: { changes } }))
      .catch((error: unknown) => {
        const failure = error instanceof ApiFailure ? error.message : 'The changes could not be read.';
        opened = { ...opened, [layer.id]: { failure } };
      });
  }

  // The index moving makes every open list stale: close them rather than show old files.
  $effect(() => {
    void read.data;
    opened = {};
  });

  const GROUPS = [
    ['added', '+', 'Added'],
    ['modified', '~', 'Modified'],
    ['deleted', '−', 'Deleted'],
  ] as const;

  function pinOnParent(layer: WireLayer): string | null {
    const pin = layer.pins[0];
    return pin ? `pinned on ${pin.branch} at epoch ${pin.pin}` : null;
  }
</script>

<div class="layersview island">
  <div class="head">
    <span class="tile"><Icon name="layers" /></span>
    <div class="ht">
      <h1>Layers</h1>
      <p>
        {#if read.data}
          {read.data.layered ? `${read.data.layers.length} layers share this index` : 'a single-layer index'}
        {:else}branches that share one index{/if}
      </p>
    </div>
    <button type="button" class="navbtn" aria-label="Reload" onclick={() => read.reload()}>
      <Icon name="refresh-cw" size={16} />
    </button>
  </div>

  {#if read.failure}
    <p class="state">Could not read the layers — {read.failure}</p>
  {:else if read.loading && read.data === null}
    <div class="state"><span class="pill"><Icon name="refresh-cw" size={14} />Reading the layers…</span></div>
  {:else if read.data}
    {#if !read.data.layered}
      <p class="callout">
        <Icon name="info" /><span>This index has only its root layer. `rem-graph init --parent` in another worktree of the repository gives its branch a layer of its own.</span>
      </p>
    {/if}

    <div class="micro sec">The lens this viewer reads through</div>
    <div class="lens">
      {#each chain as layer, i (layer.id)}
        {#if i > 0}<Icon name="chevron-right" size={16} />{/if}
        <span class="pill" class:primary={layer.current}>
          {layerName(layer)}
          <!-- The pin is what the NEXT layer reads this one as of. -->
          {#if chain[i + 1]?.pins[0]}<span class="dim">@{chain[i + 1]?.pins[0]?.pin}</span>{/if}
        </span>
      {/each}
    </div>
    <p class="dim">Rows of the left layers are read as of the pin; the last layer’s own rows are read live.</p>

    <div class="micro sec">Layers</div>
    {#each tree as { layer, depth } (layer.id)}
      <div class="layer" class:cur={layer.current} style:margin-left={`${depth * 22}px`}>
        <div class="line">
          <Icon name={layer.branch === null ? 'database' : 'git-branch'} size={16} />
          <b>{layerName(layer)}</b>
          {#if layer.current}<span class="pill primary">this viewer</span>{/if}
          {#if layer.status !== 'active'}<span class="pill red">{layer.status}</span>{/if}
          {#if layer.pinned}<span class="pill bordered">pinned by a child</span>{/if}
          {#if layer.reanchorDue}<span class="pill amber">re-anchor due</span>{/if}
          {#if branchNote(layer)}{@const note = branchNote(layer)}<span class="pill {note?.tone}">{note?.text}</span>{/if}
        </div>
        <div class="facts">
          <span>epoch <b>{layer.epoch}</b></span>
          <span>{layer.ownFiles.toLocaleString()} own files</span>
          <span>{layer.children} {layer.children === 1 ? 'child' : 'children'}</span>
          {#if pinOnParent(layer)}<span>{pinOnParent(layer)}</span>{/if}
          {#if drift(layer)}<span class="warn">{drift(layer)}</span>{/if}
          {#if layer.head}<span class="mono">{layer.head.slice(0, 10)}</span>{/if}
        </div>
        {#if layer.branch !== null}
          <button type="button" class="more" aria-expanded={!!opened[layer.id]} onclick={() => toggle(layer)}>
            <Icon name={opened[layer.id] ? 'chevron-down' : 'chevron-right'} size={14} />
            {opened[layer.id]?.changes ? changesSummary(opened[layer.id]!.changes!) : 'What this layer changes'}
          </button>
          {#if opened[layer.id]?.failure}<p class="dim">{opened[layer.id]?.failure}</p>{/if}
          {#if opened[layer.id]?.changes}
            {@const changes = opened[layer.id]!.changes!}
            {#each GROUPS as [key, mark, label] (key)}
              {#if changes[key].total > 0}
                <div class="micro grp">{label} · {changes[key].total}</div>
                <ul class="files">
                  {#each changes[key].items as path (path)}
                    <li>
                      <span class="mark">{mark}</span>
                      <!-- The viewer reads only its own layer: another layer's file
                           has no page here, and a deleted one has none anywhere. -->
                      {#if layer.current && key !== 'deleted'}
                        <a href={fileHref(path)}>{path}</a>
                      {:else}<span>{path}</span>{/if}
                    </li>
                  {/each}
                </ul>
                {#if changes[key].total > changes[key].items.length}
                  <p class="dim">+{changes[key].total - changes[key].items.length} more not listed</p>
                {/if}
              {/if}
            {/each}
          {/if}
        {/if}
        {#if layer.worktree}
          <div class="wt" class:gone={!layer.worktreeExists}>{layer.worktree}{layer.worktreeExists ? '' : ' (worktree is gone)'}</div>
        {/if}
      </div>
    {/each}
  {/if}
</div>

<style>
  .layersview {
    height: 100%;
    overflow: auto;
    padding: 20px 24px 28px;
  }

  .head {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 14px;
  }

  .tile {
    display: inline-flex;
    width: 40px;
    height: 40px;
    align-items: center;
    justify-content: center;
    border-radius: 12px;
    background: var(--raised);
    color: var(--fg-2);
  }

  .ht {
    min-width: 0;
    flex: 1;
  }

  h1 {
    margin: 0;
    color: var(--fg);
    font: var(--t-h1);
  }

  .ht p,
  .dim {
    margin: 0;
    color: var(--fg-3);
    font: var(--t-small);
  }

  .state {
    padding: 14px 0;
    color: var(--fg-2);
    font: var(--t-body);
  }

  .sec {
    margin: 20px 0 8px;
  }

  .lens {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin-bottom: 6px;
    color: var(--fg-3);
  }

  .lens .dim {
    margin-left: 4px;
  }

  .layer {
    margin-bottom: 8px;
    padding: 10px 14px;
    border: 1px solid var(--line-faint);
    border-radius: 10px;
    background: var(--card);
  }

  .layer.cur {
    border-color: var(--primary-line);
    background: var(--primary-soft);
  }

  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    color: var(--fg);
  }

  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    margin-top: 6px;
    color: var(--fg-2);
    font: var(--t-small);
  }

  .facts .warn {
    color: var(--amber);
  }

  .more {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-top: 8px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--primary-ink);
    font: var(--t-small-500);
    cursor: pointer;
  }

  .grp {
    margin: 10px 0 4px;
  }

  .files {
    margin: 0;
    padding: 0;
    list-style: none;
    color: var(--fg-2);
    font: var(--t-mono-sm);
  }

  .files .mark {
    display: inline-block;
    width: 14px;
    color: var(--fg-3);
  }

  .files a:hover {
    text-decoration: underline;
  }

  .wt {
    margin-top: 10px;
    color: var(--fg-3);
    font: var(--t-mono-sm);
    overflow-wrap: anywhere;
  }

  .wt.gone {
    color: var(--red);
  }
</style>
