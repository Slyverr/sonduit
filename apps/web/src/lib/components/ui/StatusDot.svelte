<script lang="ts">
  let { tone = 'muted', size = 'sm', class: className = '' } = $props();
</script>

<span class="dot {className}" data-tone={tone} data-size={size}></span>
