<script lang="ts">
  /**
   * Symbol empty screen (`#/s` when no symbol is chosen yet).
   *
   * Keeps the Symbol destination visually distinct from Start (`#/`) while
   * giving a one-click jump into search or the most depended-on symbols.
   */
  import Icon from '../components/Icon.svelte';
  import KindGlyph from '../components/KindGlyph.svelte';
  import { command } from '../lib/command.svelte';
  import { entryHref } from '../lib/navigation';
  import { palette } from '../lib/palette.svelte';
  import { walkTo } from '../lib/walk';
  import type { WireEntryHub } from '../lib/api';

  $effect(() => {
    void palette.ensureEntries();
  });

  let hubs = $derived((palette.entries?.hubs.items ?? []).slice(0, 8));

  function openHub(hub: WireEntryHub): void {
    walkTo({ id: hub.id, name: hub.name, kind: hub.kind }, 'start');
  }
</script>

<div class="symempty">
  <section class="island hero">
    <span class="tile"><Icon name="braces" size={20} /></span>
    <div class="ht">
      <h1>Inspect a symbol</h1>
      <p>
        Pick any function, class, method, or type to read its callers on the left, verbatim source in the middle, and
        callees on the right.
      </p>
    </div>
    <div class="actions">
      <button type="button" class="btn primary lg" onclick={() => command.requestSearch()}>
        <Icon name="search" />Search symbols
      </button>
      <a class="btn secondary lg" href={entryHref()}><Icon name="bookmark" />Browse entry points</a>
    </div>
  </section>

  <section class="island picks">
    <div class="ph">
      <Icon name="zap" />
      <h2>Jump to a key symbol</h2>
      {#if hubs.length > 0}<span class="pill mono">{hubs.length} hubs</span>{/if}
    </div>
    <p class="sub">Most depended-on production symbols in this index — click any row to open it in Symbol view.</p>

    {#if palette.entries}
      {#if hubs.length > 0}
        <div class="grid">
          {#each hubs as hub (hub.id)}
            <button
              type="button"
              class="row"
              onclick={() => openHub(hub)}
              title={`${hub.qualifiedName} — ${hub.file}:${hub.line}`}
            >
              <KindGlyph kind={hub.kind} size={22} />
              <span class="rt">
                <span class="mono nm">{hub.name}</span>
                <span class="mono dim">{hub.file}:{hub.line}</span>
              </span>
              <span class="pill primary mono">{hub.dependents.toLocaleString()} dep{hub.dependents === 1 ? '' : 's'}</span>
            </button>
          {/each}
        </div>
      {:else}
        <p class="dim">No indexed symbols found yet. Press <kbd>/</kbd> to search once indexing completes.</p>
      {/if}
    {:else}
      <div class="sk">
        {#each Array.from({ length: 6 }, (_, i) => i) as i (i)}
          <span class="skeleton" style:width={`${50 + ((i * 29) % 45)}%`}></span>
        {/each}
      </div>
    {/if}
  </section>
</div>

<style>
  .symempty {
    display: flex;
    height: 100%;
    flex-direction: column;
    gap: var(--gap);
    overflow: auto;
  }

  .hero {
    display: flex;
    flex: 0 0 auto;
    flex-wrap: wrap;
    align-items: center;
    gap: 14px 20px;
    padding: 20px 22px;
  }

  .tile {
    display: inline-flex;
    width: 48px;
    height: 48px;
    flex: 0 0 auto;
    align-items: center;
    justify-content: center;
    border: 1px solid var(--primary-line);
    border-radius: 12px;
    background: var(--primary-soft);
    color: var(--primary-ink);
  }

  .ht {
    min-width: 0;
    flex: 1;
  }

  .ht h1 {
    margin: 0;
    color: var(--fg);
    font: var(--t-h1);
  }

  .ht p {
    margin: 4px 0 0;
    max-width: 64ch;
    color: var(--fg-2);
    font: var(--t-body);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .picks {
    flex: 1 0 auto;
    padding: 18px 20px 20px;
  }

  .ph {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--fg-3);
  }

  .ph h2 {
    margin: 0;
    color: var(--fg);
    font: var(--t-label);
  }

  .sub {
    margin: 6px 0 14px;
    color: var(--fg-3);
    font: var(--t-caption);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
  }

  .row {
    display: grid;
    grid-template-columns: 22px minmax(0, 1fr) auto;
    align-items: center;
    gap: 12px;
    min-height: 54px;
    padding: 8px 12px;
    border: 1px solid var(--line-faint);
    border-radius: 10px;
    background: var(--card);
    text-align: left;
    transition: border-color 120ms;
  }

  .row:hover {
    border-color: var(--primary-line);
  }

  .row:hover .nm {
    color: var(--primary-ink);
  }

  .rt {
    display: flex;
    min-width: 0;
    flex-direction: column;
    gap: 2px;
  }

  .rt .nm,
  .rt .dim {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .rt .nm {
    color: var(--fg);
    font: var(--t-mono-500);
  }

  .rt .dim {
    color: var(--fg-3);
    font: var(--t-mono-sm);
  }

  .sk {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding-top: 6px;
  }

  @media (max-width: 900px) {
    .grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
