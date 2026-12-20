<script lang="ts">
  import { href, router } from '../lib/state/router.svelte';
  import EmptyState from '../lib/components/EmptyState.svelte';
  import { S } from '../lib/strings';

  // An address that the catalogue does not have: the blank card, with the address as its call number.
  // The page stays mounted from one unknown address to the next: read the address again on each route.
  const address = $derived.by(() => {
    void router.route;
    try {
      return decodeURI(location.hash);
    } catch {
      return location.hash;
    }
  });
</script>

<div class="frame pt-10 md:pt-16">
  <h1 tabindex="-1" class="sr-only">{S.notFound.title}</h1>
  <EmptyState title={S.notFound.title} text={S.notFound.text} detail={address || null}><a class="btn btn-primary" href={href.discover()}>{S.notFound.action}</a></EmptyState>
</div>
