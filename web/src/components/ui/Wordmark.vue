<script setup lang="ts">
defineProps<{ class?: string }>()
</script>

<template>
  <span class="font-bold leading-none text-foreground" style="letter-spacing: -0.02em" :class="$props.class">sp.<span class="font-normal text-muted-foreground">local</span></span>
</template>
