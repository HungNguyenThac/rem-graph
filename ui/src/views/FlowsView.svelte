<script lang="ts">
  /**
   * Business flows — what the project declares (`rem-graph flows`), each step
   * looked up in the index as it is now.
   *
   * A flow names what takes part in a piece of business behaviour, including
   * what the call graph cannot connect (an event, a queue). The screen shows
   * the declared skeleton and, per step, whether the index still finds it:
   * `ok`, `moved`, `ambiguous` or `missing`. Between two steps it says whether
   * the index confirms a call; a `via` link is declared, not observed, and is
   * shown as such. The files are read on every load, so an edit shows after
   * Reload without a sync.
   *
   * Edit writes the flow's own file (the one `flows import` writes) through the
   * same checks; the save names the revision the screen read, so a change made
   * since is a conflict, not an overwrite. Each step links to the query terms
   * that name its symbol, and each phrase to the terms table.
   */
  import Icon from '../components/Icon.svelte';
  import {
    deleteFlow,
    fetchDeclaredFlows,
    fetchSearch,
    saveFlow,
    type WireDeclaredFlow,
  } from '../lib/api';
  import { loader } from '../lib/loader.svelte';
  import { fileHref, flowsHref, navigate, symbolHref, termsHref } from '../lib/navigation';
  import {
    blankFlow,
    blankStep,
    editFailure,
    flowFromForm,
    flowsEmpty,
    flowsHeadline,
    formFromFlow,
    moved,
    statusLabel,
    statusTone,
    type FlowForm,
  } from '../lib/declared-model';

  interface Props {
    /** The flow open on the right; null opens the first. */
    id?: string | null;
  }

  let { id = null }: Props = $props();

  const read = loader(fetchDeclaredFlows, 'The flows');

  let flows = $derived(read.data?.flows ?? []);
  let selected = $derived<WireDeclaredFlow | null>(flows.find((f) => f.id === id) ?? flows[0] ?? null);
  let empty = $derived(flowsEmpty(read.data));

  function observed(flow: WireDeclaredFlow, from: number): boolean {
    return flow.observedCalls.some((c) => c.fromStep === from);
  }

  /* Editing: a copy of the flow, and the revision it was copied at (null: new). */
  let form = $state<FlowForm | null>(null);
  let base = $state<string | null>(null);
  let saving = $state(false);
  let problem = $state<string | null>(null);
  let confirmDelete = $state(false);
  let canEdit = $derived(read.data !== null && read.data.unreadable === null && !read.data.readOnly);
  let roles = $derived(read.data?.roles ?? []);
  /** Symbol names the search offers while one is typed. */
  let suggestions = $state<string[]>([]);

  function create(): void {
    form = blankFlow();
    base = null;
    problem = null;
  }

  function edit(flow: WireDeclaredFlow): void {
    form = formFromFlow(flow);
    base = flow.rev;
    problem = null;
    confirmDelete = false;
  }

  async function save(): Promise<void> {
    if (form === null) return;
    saving = true;
    problem = null;
    try {
      const sent = flowFromForm(form);
      await saveFlow(sent, base);
      form = null;
      read.reload();
      navigate(flowsHref(sent.id));
    } catch (error) {
      problem = editFailure(error);
    } finally {
      saving = false;
    }
  }

  async function remove(flow: WireDeclaredFlow): Promise<void> {
    if (!flow.rev) return;
    if (!confirmDelete) {
      confirmDelete = true;
      return;
    }
    saving = true;
    problem = null;
    try {
      await deleteFlow(flow.id, flow.rev);
      confirmDelete = false;
      read.reload();
      navigate(flowsHref());
    } catch (error) {
      problem = editFailure(error);
    } finally {
      saving = false;
    }
  }

  let lastAsked = 0;
  async function suggest(text: string): Promise<void> {
    const asked = ++lastAsked;
    if (text.trim().length < 2) {
      suggestions = [];
      return;
    }
    try {
      const found = await fetchSearch(text.trim(), { limit: 8 });
      // A slower answer to an older keystroke must not replace a newer one.
      if (asked === lastAsked) suggestions = [...new Set(found.results.items.map((n) => n.qualifiedName))];
    } catch {
      if (asked === lastAsked) suggestions = [];
    }
  }
</script>

<div class="flowsview">
  <aside class="list island">
    <div class="head">
      <span class="tile"><Icon name="route" /></span>
      <div class="ht">
        <h1>Business flows</h1>
        <p>{flowsHeadline(read.data) || 'declared in the project'}</p>
      </div>
      {#if canEdit}<button type="button" class="btn" disabled={form !== null} onclick={create}>New flow</button>{/if}
      <button type="button" class="navbtn" aria-label="Reload the declarations" onclick={() => read.reload()}>
        <Icon name="refresh-cw" size={16} />
      </button>
    </div>

    {#if read.data?.readOnly}
      <p class="callout"><Icon name="lock" size={14} /><span>Read-only{read.data.readOnlyReason ? ` — ${read.data.readOnlyReason}` : ': restart the viewer without --read-only to edit.'}</span></p>
    {/if}
    {#if read.failure}
      <p class="state">Could not read the flows — {read.failure}</p>
    {:else if read.loading && read.data === null}
      <div class="state"><span class="pill"><Icon name="refresh-cw" size={14} />Reading the flows…</span></div>
    {:else if empty}
      <p class="state">{empty}</p>
    {/if}

    <ul>
      {#each flows as flow (flow.id)}
        <li>
          <a
            class="item"
            class:on={selected?.id === flow.id}
            href={flowsHref(flow.id)}
            onclick={(event) => {
              event.preventDefault();
              navigate(flowsHref(flow.id));
            }}
          >
            <span class="t">{flow.title}</span>
            <span class="pill" class:red={flow.broken} class:green={!flow.broken}>{flow.summary}</span>
          </a>
        </li>
      {/each}
    </ul>

    {#if read.data && read.data.problems.length > 0}
      <div class="micro sec">Could not be read</div>
      {#each read.data.problems as problem (problem.file)}
        <p class="callout amber"><Icon name="triangle-alert" /><span><b>{problem.file}</b> — {problem.message}</span></p>
      {/each}
    {/if}
    {#each read.data?.warnings ?? [] as warning (warning)}
      <p class="callout amber"><Icon name="triangle-alert" /><span>{warning}</span></p>
    {/each}
  </aside>

  <section class="detail island">
    {#if form !== null}
      <h2>{base === null ? 'New flow' : `Edit ${form.id}`}</h2>
      <p class="hint">
        Written to the flow's own file. A step names a symbol as the index defines it (bare or qualified), or a file;
        a step is looked up when read, so it needs no node id.
      </p>
      {#if problem}<p class="callout red" role="alert"><Icon name="triangle-alert" /><span>{problem}</span></p>{/if}
      <div class="fields">
        <label>Id<input bind:value={form.id} readonly={base !== null} placeholder="enrollment" /></label>
        <label>Title<input bind:value={form.title} /></label>
        <label class="wide">Description<textarea rows="2" bind:value={form.description}></textarea></label>
        <label>Phrases <small>(business wording, comma separated)</small><input bind:value={form.phrases} /></label>
        <label>Related flows <small>(ids)</small><input bind:value={form.related} /></label>
      </div>
      <datalist id="roles">{#each roles as role (role)}<option value={role}></option>{/each}</datalist>
      <datalist id="symbols">{#each suggestions as name (name)}<option value={name}></option>{/each}</datalist>
      <div class="micro sec">Steps, in the order they run</div>
      {#each form.steps as step, i (i)}
        <div class="stepform">
          <div class="num">{i + 1}</div>
          <div class="sf">
            <input class="role" list="roles" placeholder="role" aria-label="Role" bind:value={step.role} />
            <input class="sym" list="symbols" placeholder="Symbol or Class.method" aria-label="Symbol" bind:value={step.symbol} oninput={() => suggest(step.symbol)} />
            <input class="file" placeholder="file (when the step is a file, or to tell same names apart)" aria-label="File" bind:value={step.file} />
            <input placeholder="kind (optional)" aria-label="Kind" bind:value={step.kind} />
            <input placeholder="via — how it is reached when the graph sees no call" aria-label="Via" bind:value={step.via} />
            <input class="wide" placeholder="note" aria-label="Note" bind:value={step.note} />
          </div>
          <div class="ctl">
            <button type="button" class="btn sm" aria-label="Move step up" disabled={i === 0} onclick={() => form && (form.steps = moved(form.steps, i, -1))}>↑</button>
            <button type="button" class="btn sm" aria-label="Move step down" disabled={i === form.steps.length - 1} onclick={() => form && (form.steps = moved(form.steps, i, 1))}>↓</button>
            <button type="button" class="btn sm" aria-label="Remove step" onclick={() => form && (form.steps = form.steps.filter((_, j) => j !== i))}><Icon name="x" size={14} /></button>
          </div>
        </div>
      {/each}
      <div class="actions">
        <button type="button" class="btn" onclick={() => form && (form.steps = [...form.steps, blankStep()])}><Icon name="plus" size={14} />Add step</button>
        <span class="grow"></span>
        <button type="button" class="btn" disabled={saving} onclick={() => (form = null)}>Cancel</button>
        <button type="button" class="btn primary" disabled={saving} onclick={save}>{saving ? 'Saving…' : 'Save flow'}</button>
      </div>
    {:else if selected}
      <div class="titlebar">
        <h2>{selected.title}</h2>
        {#if canEdit}
          <button type="button" class="btn" onclick={() => selected && edit(selected)}>Edit</button>
          <button type="button" class="btn" class:danger={confirmDelete} disabled={saving} onclick={() => selected && remove(selected)} onblur={() => (confirmDelete = false)}>
            {confirmDelete ? 'Really delete?' : 'Delete'}
          </button>
        {/if}
      </div>
      {#if problem}<p class="callout red" role="alert"><Icon name="triangle-alert" /><span>{problem}</span></p>{/if}
      <p class="desc">{selected.description}</p>
      <div class="meta">
        <span class="pill mono">{selected.id}</span>
        {#each selected.phrases as phrase (phrase)}<a class="pill bordered" href={termsHref()} title="Open the query terms">{phrase}</a>{/each}
        {#each selected.related as other (other)}
          <a class="pill primary" href={flowsHref(other)}>related: {other}</a>
        {/each}
      </div>

      <ol class="steps">
        {#each selected.steps as step, i (i)}
          <li class="step">
            <div class="num">{i + 1}</div>
            <div class="card">
              <div class="line">
                <span class="pill violet">{step.role}</span>
                <span class="nm">{step.symbol ?? step.file}</span>
                <span class="pill {statusTone(step.status)}"><i class="dot"></i>{statusLabel(step.status)}</span>
              </div>
              {#each step.locations as place (place.id)}
                <div class="where">
                  <a href={symbolHref(place.id, { line: place.line })}>{place.name}</a>
                  <a class="ln" href={fileHref(place.file, { source: true, line: place.line })}>{place.file}:{place.line}</a>
                  {#if place.signature}<code>{place.signature}</code>{/if}
                  {#each place.terms ?? [] as term (term)}
                    <a class="pill violet" href={termsHref()} title="A query term names this symbol">“{term}”</a>
                  {/each}
                </div>
              {/each}
              {#if step.file && step.locations.length === 0 && step.status !== 'missing'}
                <div class="where"><a class="ln" href={fileHref(step.file)}>{step.file}</a></div>
              {/if}
              {#if step.via}<div class="via"><Icon name="zap" size={13} />via {step.via}</div>{/if}
              {#if step.note}<div class="note">{step.note}</div>{/if}
            </div>
            {#if i < selected.steps.length - 1}
              <div class="link" class:seen={observed(selected, i + 1)}>
                {#if observed(selected, i + 1)}
                  <Icon name="corner-down-right" size={13} />the index sees step {i + 1} call step {i + 2}
                {:else}
                  <Icon name="circle-dashed" size={13} />no call between them in the index (declared only)
                {/if}
              </div>
            {/if}
          </li>
        {/each}
      </ol>
    {:else if !read.loading}
      <p class="state">Nothing to show.</p>
    {/if}
  </section>
</div>

<style>
  .flowsview {
    display: grid;
    grid-template-columns: 360px minmax(0, 1fr);
    gap: var(--gap);
    height: 100%;
    min-height: 0;
  }

  @media (max-width: 899px) {
    .flowsview {
      grid-template-columns: minmax(0, 1fr);
      grid-auto-rows: minmax(0, auto);
      overflow: auto;
    }
  }

  .list,
  .detail {
    min-height: 0;
    overflow: auto;
    padding: 20px 22px 28px;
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

  .ht p {
    margin: 0;
    color: var(--fg-3);
    font: var(--t-small);
  }

  ul,
  ol {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .item {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    margin-bottom: 6px;
    padding: 10px 14px;
    border: 1px solid var(--line-faint);
    border-radius: 10px;
    background: var(--card);
    text-decoration: none;
  }

  .item:hover {
    border-color: var(--line);
    background: var(--raised);
  }

  .item.on {
    border-color: var(--primary-line);
    background: var(--primary-soft);
  }

  .item .t {
    color: var(--fg);
    font: var(--t-body-500);
  }

  .state {
    padding: 14px 0;
    color: var(--fg-2);
    font: var(--t-body);
  }

  .sec {
    margin: 18px 0 8px;
  }

  .callout {
    margin: 0 0 8px;
  }

  h2 {
    margin: 0 0 4px;
    color: var(--fg);
    font: var(--t-h1);
  }

  .desc {
    margin: 0 0 12px;
    color: var(--fg-2);
    font: var(--t-body);
  }

  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 18px;
  }

  .step {
    display: grid;
    grid-template-columns: 28px minmax(0, 1fr);
    column-gap: 12px;
  }

  .num {
    display: inline-flex;
    width: 28px;
    height: 28px;
    align-items: center;
    justify-content: center;
    border-radius: 14px;
    background: var(--raised);
    color: var(--fg-2);
    font: var(--t-small-500);
  }

  .card {
    padding: 10px 14px;
    border: 1px solid var(--line-faint);
    border-radius: 10px;
    background: var(--card);
  }

  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .nm {
    min-width: 0;
    flex: 1;
    color: var(--fg);
    font: var(--t-mono);
    overflow-wrap: anywhere;
  }

  .where {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 12px;
    margin-top: 6px;
    color: var(--fg-2);
    font: var(--t-mono-sm);
  }

  .where a:hover {
    text-decoration: underline;
  }

  .where code {
    color: var(--fg-3);
  }

  .via,
  .note {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 6px;
    color: var(--fg-3);
    font: var(--t-small);
  }

  .link {
    grid-column: 2;
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 6px 0 6px 4px;
    color: var(--fg-3);
    font: var(--t-caption);
  }

  .link.seen {
    color: var(--green);
  }

  .titlebar {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 4px;
  }

  .titlebar h2 {
    flex: 1;
    margin: 0;
  }

  .hint {
    margin: 0 0 10px;
    color: var(--fg-3);
    font: var(--t-small);
  }

  .fields {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px 12px;
  }

  .fields label,
  .sf {
    display: flex;
    flex-direction: column;
    gap: 4px;
    color: var(--fg-3);
    font: var(--t-small);
  }

  .fields .wide {
    grid-column: 1 / -1;
  }

  input,
  textarea {
    min-width: 0;
    padding: 6px 10px;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--card);
    color: var(--fg);
    font: var(--t-small);
  }

  .stepform {
    display: grid;
    grid-template-columns: 28px minmax(0, 1fr) auto;
    gap: 10px;
    margin-bottom: 10px;
    padding: 10px 12px;
    border: 1px solid var(--line-faint);
    border-radius: 10px;
    background: var(--card);
  }

  .sf {
    display: grid;
    grid-template-columns: 130px minmax(0, 1fr);
    gap: 6px 8px;
  }

  .sf .file,
  .sf .wide {
    grid-column: 1 / -1;
  }

  .sf .sym {
    font-family: var(--font-mono, monospace);
  }

  .ctl {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 8px;
  }

  .grow {
    flex: 1;
  }

  .btn {
    display: inline-flex;
    height: 32px;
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

  .btn.danger {
    border-color: var(--red);
    color: var(--red);
  }

  .btn.sm {
    width: 28px;
    height: 28px;
    justify-content: center;
    padding: 0;
  }
</style>
