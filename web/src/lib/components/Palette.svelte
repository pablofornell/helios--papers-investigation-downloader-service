<script lang="ts">
  import ArrowRight from '@lucide/svelte/icons/arrow-right';
  import BookOpen from '@lucide/svelte/icons/book-open';
  import Compass from '@lucide/svelte/icons/compass';
  import Download from '@lucide/svelte/icons/download';
  import FileInput from '@lucide/svelte/icons/file-input';
  import LibraryIcon from '@lucide/svelte/icons/library';
  import LogOut from '@lucide/svelte/icons/log-out';
  import Monitor from '@lucide/svelte/icons/monitor';
  import Moon from '@lucide/svelte/icons/moon';
  import Pause from '@lucide/svelte/icons/pause';
  import Play from '@lucide/svelte/icons/play';
  import Search from '@lucide/svelte/icons/search';
  import SettingsIcon from '@lucide/svelte/icons/settings-2';
  import Sun from '@lucide/svelte/icons/sun';
  import { tick } from 'svelte';
  import { signOut } from '../actions';
  import { searchJobs } from '../library';
  import { parseInput } from '../paperref';
  import { live } from '../state/live.svelte';
  import { href, router } from '../state/router.svelte';
  import { theme } from '../state/theme.svelte';
  import { S } from '../strings';
  import { tex } from '../tex';
  import Dialog from './Dialog.svelte';

  let { onclose }: { onclose: () => void } = $props();

  type Command = {
    id: string;
    group: string;
    label: string;
    icon: typeof Search;
    run: () => void;
    /** A second, quiet line of words. */
    note?: string;
  };

  let text = $state('');
  let index = $state(0);
  let list = $state<HTMLElement>();
  const groups = S.palette.groups;
  const go = (target: string) => () => router.go(target);

  const commands = $derived.by((): Command[] => {
    const parsed = parseInput(text);
    if (parsed.kind === 'arxiv') {
      const job = live.jobOfArxiv(parsed.ref);
      return [
        { id: 'open', group: groups.open, label: S.palette.openPaper(parsed.ref), icon: ArrowRight, run: go(href.paper(parsed.ref)) },
        ...(job?.state === 'done' ? [{ id: 'read', group: groups.library, label: tex(job.paper.title), icon: BookOpen, run: go(href.read(job.id)) }] : []),
      ];
    }
    if (parsed.kind === 'pdf') return [{ id: 'open', group: groups.open, label: S.palette.openPdf(parsed.host), icon: ArrowRight, run: go(href.import({ text: parsed.url })) }];

    const fixed: Command[] = [
      { id: 'discover', group: groups.go, label: S.nav.discover, icon: Compass, run: go(href.discover()) },
      { id: 'import', group: groups.go, label: S.nav.import, icon: FileInput, run: go(href.import()) },
      { id: 'downloads', group: groups.go, label: S.nav.downloads, icon: Download, run: go(href.downloads()) },
      { id: 'library', group: groups.go, label: S.nav.library, icon: LibraryIcon, run: go(href.library()) },
      { id: 'settings', group: groups.go, label: S.nav.settings, icon: SettingsIcon, run: go(href.settings()) },
      live.queue.paused
        ? { id: 'queue', group: groups.actions, label: S.downloads.resumeQueue, icon: Play, run: () => void live.setPaused(false) }
        : { id: 'queue', group: groups.actions, label: S.downloads.pauseQueue, icon: Pause, run: () => void live.setPaused(true) },
      { id: 't-system', group: groups.actions, label: S.palette.themeTo(S.settings.themes.system), icon: Monitor, run: () => theme.set('system') },
      { id: 't-light', group: groups.actions, label: S.palette.themeTo(S.settings.themes.light), icon: Sun, run: () => theme.set('light') },
      { id: 't-dark', group: groups.actions, label: S.palette.themeTo(S.settings.themes.dark), icon: Moon, run: () => theme.set('dark') },
      { id: 'out', group: groups.actions, label: S.nav.signOut, icon: LogOut, run: () => void signOut() },
    ];
    const needle = text.trim();
    if (!needle) return fixed;
    const words = needle.toLowerCase().split(/\s+/);
    const found = fixed.filter((item) => words.every((word) => item.label.toLowerCase().includes(word)));
    for (const job of searchJobs(live.done, needle).slice(0, 8)) {
      const note = [job.paper.authors[0] && tex(job.paper.authors[0]), job.paper.year].filter(Boolean).join(', ');
      found.push({ id: `lib-${job.id}`, group: groups.library, label: tex(job.paper.title), note, icon: BookOpen, run: go(href.read(job.id)) });
    }
    found.push(
      { id: 'arxiv', group: groups.search, label: S.palette.searchArxiv(needle), icon: Search, run: go(href.discover({ q: needle })) },
      { id: 'scholar', group: groups.search, label: S.palette.searchScholar(needle), icon: Search, run: go(href.discover({ source: 'scholar', q: needle })) },
    );
    return found;
  });

  $effect(() => {
    void text;
    index = 0;
  });

  async function move(to: number) {
    const n = commands.length;
    if (!n) return;
    index = (to + n) % n;
    await tick();
    list?.querySelector(`#palette-${index}`)?.scrollIntoView({ block: 'nearest' });
  }

  function choose(command: Command | undefined) {
    if (!command) return;
    onclose();
    // After the dialog gave the focus back, so the new page can take it.
    setTimeout(command.run);
  }

  /** A pasted id or link opens at once, like in the search on Discover. */
  function onpaste(event: ClipboardEvent) {
    const found = parseInput(event.clipboardData?.getData('text') ?? '');
    if (found.kind === 'text' || text.trim()) return;
    event.preventDefault();
    onclose();
    setTimeout(go(found.kind === 'arxiv' ? href.paper(found.ref) : href.import({ text: found.url })));
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.isComposing) return;
    if (event.key === 'ArrowDown') void move(index + 1);
    else if (event.key === 'ArrowUp') void move(index - 1);
    else if (event.key === 'Home' && event.ctrlKey) void move(0);
    else if (event.key === 'End' && event.ctrlKey) void move(commands.length - 1);
    else if (event.key === 'Enter') choose(commands[index]);
    else return;
    event.preventDefault();
  }
</script>

<Dialog labelledby="palette-title" class="palette" {onclose}>
  <h2 id="palette-title" class="sr-only">{S.palette.title}</h2>
  <div class="flex items-center gap-3 border-b border-line px-4 sm:px-5">
    <Search size={19} class="shrink-0 text-ink-3" aria-hidden="true" />
    <!-- svelte-ignore a11y_autofocus -->
    <input
      bind:value={text}
      {onkeydown}
      {onpaste}
      autofocus
      type="text"
      class="h-15 w-full min-w-0 bg-transparent text-base outline-none sm:text-lg"
      placeholder={S.palette.placeholder}
      aria-label={S.palette.title}
      role="combobox"
      aria-expanded="true"
      aria-controls="palette-list"
      aria-autocomplete="list"
      aria-activedescendant={commands.length ? `palette-${index}` : undefined}
      autocomplete="off"
      autocapitalize="off"
      spellcheck="false"
    />
  </div>
  <div bind:this={list} id="palette-list" role="listbox" aria-label={S.palette.title} class="max-h-[min(26rem,55dvh)] overflow-y-auto p-2">
    {#each commands as command, i (command.id)}
      {@const Icon = command.icon}
      {#if i === 0 || commands[i - 1]?.group !== command.group}
        <div class={['label-caps px-3 pb-1.5', i === 0 ? 'pt-1.5' : 'pt-3.5']} role="presentation">{command.group}</div>
      {/if}
      <!-- The input keeps the focus; arrow keys and Enter work there. -->
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div
        id="palette-{i}"
        role="option"
        tabindex="-1"
        aria-selected={i === index}
        class={['option flex min-h-11 cursor-pointer items-center gap-3 rounded-ctl px-2 py-1', i === index && 'active']}
        onpointermove={() => (index = i)}
        onclick={() => choose(command)}
      >
        <span class="icon" aria-hidden="true"><Icon size={16} /></span>
        <span class={['min-w-0 flex-1 truncate', command.group === groups.library && 'font-serif font-semibold']}>{command.label}</span>
        {#if command.note}<span class="nums shrink-0 text-sm text-ink-3 max-sm:hidden">{command.note}</span>{/if}
        <!-- Drawn by CSS, so the hint is not part of the text of the option. -->
        <span class={['kbd hint shrink-0 max-sm:hidden', i !== index && 'invisible']} data-key={S.palette.keys.enter} aria-hidden="true"></span>
      </div>
    {:else}
      <p class="px-3 py-6 text-center text-ink-2">{S.palette.empty}</p>
    {/each}
  </div>
  <div class="hidden gap-5 border-t border-line bg-sunk px-5 py-2.5 text-xs text-ink-3 sm:flex" aria-hidden="true">
    <span><kbd class="kbd">{S.palette.keys.up}</kbd> <kbd class="kbd">{S.palette.keys.down}</kbd> {S.palette.hintMove}</span>
    <span><kbd class="kbd">{S.palette.keys.enter}</kbd> {S.palette.hintSelect}</span>
    <span><kbd class="kbd">{S.palette.keys.escape}</kbd> {S.palette.hintClose}</span>
  </div>
  <div class="sr-only" role="status">{S.palette.count(commands.length)}</div>
</Dialog>

<style>
  :global(dialog.modal.palette) {
    margin-top: min(6rem, 8dvh);
    width: min(38rem, calc(100vw - 1.5rem));
    overflow: hidden;
  }
  .icon {
    display: grid;
    flex-shrink: 0;
    place-items: center;
    width: 1.875rem;
    height: 1.875rem;
    border: 1px solid var(--line);
    border-radius: var(--radius-ctl);
    background: var(--sunk);
    color: var(--ink-3);
  }
  /* The chosen line: raised, with the stamp at its edge, like the current page in the rail. */
  .option.active {
    background: var(--raised);
    box-shadow: inset 2px 0 0 var(--stamp);
  }
  .option.active .icon {
    border-color: var(--line-strong);
    background: var(--surface);
    color: var(--ink);
  }
  .hint::after {
    content: attr(data-key);
  }
  @media (forced-colors: active) {
    .option.active {
      outline: 2px solid Highlight;
    }
  }
</style>
