<script lang="ts">
  let { onback }: { onback: () => void } = $props();
</script>

<button onclick={onback}>← Back</button>
