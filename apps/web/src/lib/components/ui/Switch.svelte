<script lang="ts">
  import { Switch } from 'bits-ui';
  import { cn } from '$lib/utils.ts';

  let {
    checked = $bindable(false),
    onCheckedChange,
    disabled = false,
    class: className = '',
  }: {
    checked?: boolean;
    onCheckedChange?: (checked: boolean) => unknown;
    disabled?: boolean;
    class?: string;
  } = $props();
</script>

<Switch.Root
  bind:checked
  {onCheckedChange}
  {disabled}
  class={cn(
    'disabled:opacity-50 disabled:cursor-default peer inline-flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-full border border-border transition-colors focus-visible:outline-none data-[state=checked]:bg-primary data-[state=unchecked]:bg-muted',
    className
  )}
>
  <Switch.Thumb
    class="pointer-events-none block h-4 w-4 rounded-full bg-white shadow-sm ring-0 transition-transform data-[state=checked]:translate-x-5 data-[state=unchecked]:translate-x-1 rtl:data-[state=checked]:-translate-x-5 rtl:data-[state=unchecked]:-translate-x-1"
  />
</Switch.Root>
