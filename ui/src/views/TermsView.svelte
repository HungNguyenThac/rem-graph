<script lang="ts">
  /**
   * Query terms — the phrases the project maps to code names (`rem-graph
   * terms`), each name looked up in the index as it is now.
   *
   * A term only adds words to a search, so an `ambiguous` name is a note, not a
   * failure; a `missing` one is a phrase that points at nothing and is listed
   * first. Phrases that read the same once normalised clash and none applies.
   *
   * Every name links to the symbol it resolves to and to the flows that run
   * through it. Edit rewrites the table (`terms.json`) the viewer read: the
   * save names that file's revision, so a change made meanwhile is a conflict,
   * not an overwrite. The order of phrases is meaning — of two equally long
   * matches the earlier wins — so rows can be moved.
   */
  import Icon from '../components/Icon.svelte';
  import { fetchTerms, saveTerms } from '../lib/api';
  import { loader } from '../lib/loader.svelte';
  import { fileHref, flowsHref, symbolHref } from '../lib/navigation';
  import {
    editFailure,
    moved,
    phraseStatus,
    phrasesByHealth,
    rowsFromTerms,
    statusLabel,
    statusTone,
    termsEmpty,
    termsFromRows,
    termsHeadline,
    type TermRow,
  } from '../lib/declared-model';

  const read = loader(fetchTerms, 'The terms');

  let filter = $state('');
  let phrases = $derived(
    phrasesByHealth(read.data?.phrases ?? []).filter((p) => {
      const q = filter.trim().toLowerCase();
      return q === '' || p.phrase.toLowerCase().includes(q) || p.names.some((n) => n.name.toLowerCase().includes(q));
    })
  );
  let empty = $derived(termsEmpty(read.data));

  /* Editing: a copy of the table, and the revision it was copied at. */
  let rows = $state<TermRow[] | null>(null);
  let base = $state('');
  let saving = $state(false);
  let problem = $state<string | null>(null);
  let canEdit = $derived(read.data !== null && read.data.unreadable === null && !read.data.readOnly);

  function edit(): void {
    if (!read.data?.rev) return;
    rows = rowsFromTerms(read.data);
    base = read.data.rev;
    problem = null;
  }

  async function save(): Promise<void> {
    if (rows === null) return;
    saving = true;
    problem = null;
    try {
      await saveTerms(termsFromRows(rows), base);
      rows = null;
      read.reload();
    } catch (error) {
      problem = editFailure(error);
    } finally {
      saving = false;
    }
  }
</script>

<div class="termsview island">
  <div class="head">
    <span class="tile"><Icon name="key-round" /></span>
    <div class="ht">
      <h1>Query terms</h1>
      <p>{termsHeadline(read.data) || 'declared in the project'} · broken first</p>
    </div>
    {#if rows === null}
      <input type="search" placeholder="Filter phrases or names" bind:value={filter} aria-label="Filter terms" />
      {#if canEdit}
        <button type="button" class="btn" onclick={edit}>Edit terms</button>
      {:else if read.data?.readOnly}
        <span class="pill bordered" title={read.data.readOnlyReason ?? 'Restart without --read-only to edit.'}>read-only</span>
      {/if}
    {:else}
      <button type="button" class="btn" disabled={saving} onclick={() => (rows = null)}>Cancel</button>
      <button type="button" class="btn primary" disabled={saving} onclick={save}>{saving ? 'Saving…' : 'Save terms'}</button>
    {/if}
    <button type="button" class="navbtn" aria-label="Reload the declarations" onclick={() => read.reload()}>
      <Icon name="refresh-cw" size={16} />
    </button>
  </div>

  {#if read.data && read.data.clashes > 0}
    <p class="callout amber">
      <Icon name="triangle-alert" /><span>{read.data.clashes} group(s) of phrases read the same once normalised, so none of them applies.
      `rem-graph terms check` fails on this.</span>
    </p>
  {/if}
  {#each read.data?.warnings ?? [] as warning (warning)}
    <p class="callout amber"><Icon name="triangle-alert" /><span>{warning}</span></p>
  {/each}

  {#if rows !== null}
    <p class="hint">
      A phrase is the words a question uses; its names are code identifiers (no spaces), separated by a space or comma.
      Of two equally long matches the earlier row wins.
    </p>
    {#if problem}<p class="callout red" role="alert"><Icon name="triangle-alert" /><span>{problem}</span></p>{/if}
    {#each rows as row, i (i)}
      <div class="editrow">
        <input class="ph-in" placeholder="phrase" aria-label="Phrase" bind:value={row.phrase} />
        <input class="nm-in" placeholder="Name another.Name …" aria-label="Names" bind:value={row.names} />
        <button type="button" class="btn sm" aria-label="Move up" disabled={i === 0} onclick={() => (rows = moved(rows ?? [], i, -1))}>↑</button>
        <button type="button" class="btn sm" aria-label="Move down" disabled={i === rows.length - 1} onclick={() => (rows = moved(rows ?? [], i, 1))}>↓</button>
        <button type="button" class="btn sm" aria-label="Remove phrase" onclick={() => (rows = (rows ?? []).filter((_, j) => j !== i))}>
          <Icon name="x" size={14} />
        </button>
      </div>
    {/each}
    <button type="button" class="btn" onclick={() => (rows = [...(rows ?? []), { phrase: '', names: '' }])}>
      <Icon name="plus" size={14} />Add phrase
    </button>
  {:else}
    {#if read.failure}
      <p class="state">Could not read the terms — {read.failure}</p>
    {:else if read.loading && read.data === null}
      <div class="state"><span class="pill"><Icon name="refresh-cw" size={14} />Reading the terms…</span></div>
    {:else if empty}
      <p class="state">{empty}</p>
      {#if canEdit}<button type="button" class="btn" onclick={edit}>Add the first term</button>{/if}
    {:else if phrases.length === 0}
      <p class="state">No phrase or name matches “{filter}”.</p>
    {/if}

    {#each phrases as phrase (phrase.phrase)}
      <div class="phrase">
        <div class="ph">
          <span class="q">“{phrase.phrase}”</span>
          {#if !phrase.applies}<span class="pill amber" title="Another phrase reads the same, so neither applies.">clashes</span>{/if}
          <span class="pill {statusTone(phraseStatus(phrase))}"><i class="dot"></i>{statusLabel(phraseStatus(phrase))}</span>
        </div>
        {#each phrase.flows as flow (flow.id)}
          <div class="rel">
            <span class="micro">Flow for this phrase</span>
            <a class="pill primary" href={flowsHref(flow.id)}><Icon name="route" size={13} />{flow.title}</a>
          </div>
        {/each}
        {#each phrase.names as name (name.name)}
          <div class="name">
            <code>{name.name}</code>
            <span class="pill {statusTone(name.status)}">{statusLabel(name.status)}</span>
            {#each name.locations as place (place.id)}
              <a href={symbolHref(place.id, { line: place.line })} title={place.signature ?? place.kind}>{place.name}</a>
              <a class="ln" href={fileHref(place.file, { source: true, line: place.line })}>{place.file}:{place.line}</a>
            {/each}
          </div>
          {#if name.flows.length > 0}
            <div class="rel">
              <span class="micro">In flows</span>
              {#each name.flows as flow (flow.id + flow.step)}
                <a class="pill primary" href={flowsHref(flow.id)} title={flow.role}>
                  <Icon name="route" size={13} />{flow.title} · step {flow.step}/{flow.of}
                </a>
              {/each}
            </div>
          {/if}
        {/each}
      </div>
    {/each}
  {/if}
</div>

<style>
  .termsview {
    height: 100%;
    overflow: auto;
    padding: 20px 24px 28px;
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px 14px;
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

  .ht p {
    margin: 0;
    color: var(--fg-3);
    font: var(--t-small);
  }

  input {
    height: 34px;
    min-width: 220px;
    padding: 0 12px;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--card);
    color: var(--fg);
    font: var(--t-small);
  }

  .callout {
    margin: 0 0 8px;
  }

  .state {
    padding: 14px 0;
    color: var(--fg-2);
    font: var(--t-body);
  }

  .phrase {
    margin-bottom: 8px;
    padding: 10px 14px;
    border: 1px solid var(--line-faint);
    border-radius: 10px;
    background: var(--card);
  }

  .ph {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .q {
    flex: 1;
    color: var(--fg);
    font: var(--t-body-500);
  }

  .name {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 12px;
    margin-top: 6px;
    padding-left: 12px;
    color: var(--fg-2);
    font: var(--t-mono-sm);
  }

  .ln {
    color: var(--fg-3);
  }

  .name a:not(.ln):hover {
    text-decoration: underline;
  }

  .rel {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 8px;
    margin-top: 6px;
    padding-left: 12px;
  }

  .hint {
    margin: 0 0 10px;
    color: var(--fg-3);
    font: var(--t-small);
  }

  .editrow {
    display: flex;
    gap: 8px;
    margin-bottom: 6px;
  }

  .editrow input {
    min-width: 0;
  }

  .ph-in {
    flex: 1;
  }

  .nm-in {
    flex: 2;
    font-family: var(--font-mono, monospace);
  }

  .btn {
    display: inline-flex;
    height: 34px;
    align-items: center;
    gap: 6px;
    padding: 0 12px;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--card);
    color: var(--fg);
    font: var(--t-small-500);
    cursor: pointer;
  }

  .btn:hover:not(:disabled) {
    background: var(--raised);
  }

  .btn:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .btn.primary {
    border-color: var(--primary-line);
    background: var(--primary-soft);
  }

  .btn.sm {
    width: 34px;
    justify-content: center;
    padding: 0;
  }

  .ln:hover {
    text-decoration: underline;
  }
</style>
