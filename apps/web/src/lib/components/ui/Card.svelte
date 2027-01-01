<script lang="ts">
  import { cn } from '$lib/utils.ts';

  let { class: className = '', children, ...rest } = $props();
</script>

<section class={cn('card', className)} {...rest}>
  {@render children?.()}
</section>
