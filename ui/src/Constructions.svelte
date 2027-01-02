<script lang="ts">
  import AboutConstruction from "./AboutConstruction.svelte";
  import {
    getConstructionOutlook,
    ignoreConstructions,
    searchConstructions,
    type SavedConstruction,
  } from "./api";
  import Listing from "./Listing.svelte";

  let { active = true }: { active?: boolean } = $props();
</script>

<Listing
  noun="construction"
  {active}
  key={(construction: SavedConstruction) => construction.id}
  title={(construction) => construction.pattern}
  search={searchConstructions}
  outlook={getConstructionOutlook}
  ignore={ignoreConstructions}
  hint="Click a construction to see how it is used."
>
  {#snippet about(construction)}
    <div><AboutConstruction {construction} /></div>
  {/snippet}
</Listing>

<style>
  div {
    --pinyin-size: 1.2rem;
    margin-block: 0.5rem;
  }
</style>
