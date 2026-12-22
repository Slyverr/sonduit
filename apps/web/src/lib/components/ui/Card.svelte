<script>
  import { cn } from '$lib/utils.js';

  let { class: className = '', children, ...rest } = $props();
</script>

<section class={cn('card', className)} {...rest}>
  {@render children?.()}
</section>
