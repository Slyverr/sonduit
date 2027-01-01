<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import { cn } from '$lib/utils.ts';

  type Variant = 'default' | 'secondary' | 'ghost' | 'destructive';
  type Size = 'sm' | 'md' | 'lg' | 'icon';

  let {
    variant = 'default',
    size = 'md',
    class: className = '',
    children,
    ...rest
  }: HTMLButtonAttributes & {
    variant?: Variant;
    size?: Size;
    class?: string;
    children?: Snippet;
  } = $props();

  const variants: Record<Variant, string> = {
    default: 'bg-primary text-primary-foreground hover:brightness-105 active:brightness-90',
    secondary: 'bg-secondary text-secondary-foreground border border-border hover:bg-muted active:bg-muted',
    ghost:
      'bg-transparent text-muted-foreground hover:text-foreground hover:bg-muted active:bg-muted active:text-foreground',
    destructive: 'bg-destructive/12 text-destructive border border-destructive/35 hover:bg-destructive/20',
  };

  const sizes: Record<Size, string> = {
    sm: 'h-8 px-3 text-xs rounded-lg gap-1',
    md: 'h-10 px-4 text-sm rounded-xl gap-2',
    lg: 'h-12 px-6 text-sm rounded-xl gap-2',
    icon: 'h-8 w-8 rounded-lg p-0',
  };
</script>

<button
  class={cn(
    'inline-flex items-center justify-center font-semibold whitespace-nowrap transition duration-150 active:scale-[0.94] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/60 cursor-pointer disabled:opacity-45 disabled:pointer-events-none',
    variants[variant],
    sizes[size],
    className
  )}
  {...rest}
>
  {@render children?.()}
</button>
