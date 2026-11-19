<script setup lang="ts">
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { API_GROUPS, ERRORS_NOTE, agentPrompt } from '@/lib/agentApi'
import { toast } from '@/lib/toast'
import Breadcrumbs, { type Crumb } from '@/components/layout/Breadcrumbs.vue'
import Button from '@/components/ui/Button.vue'
import Card from '@/components/ui/Card.vue'
import { ArrowLeft, Copy } from 'lucide-vue-next'

const { t } = useI18n()
const router = useRouter()

const crumbs = computed<Crumb[]>(() => [{ label: t('agents.title') }])
const base = window.location.origin
const prompt = computed(() => agentPrompt(base))
const shown = ref(false)
const box = ref<HTMLTextAreaElement>()

// Gamebit is served over plain http, so navigator.clipboard is usually missing (it needs a
// secure context). Fall back to selecting a hidden textarea and execCommand('copy').
function legacyCopy(text: string): boolean {
  const area = document.createElement('textarea')
  area.value = text
  area.setAttribute('readonly', '')
  area.style.position = 'fixed'
  area.style.opacity = '0'
  document.body.appendChild(area)
  area.select()
  let done = false
  try {
    done = document.execCommand('copy')
  } catch {
    done = false
  }
  area.remove()
  return done
}

async function copy() {
  let done = false
  if (navigator.clipboard && window.isSecureContext) {
    try {
      await navigator.clipboard.writeText(prompt.value)
      done = true
    } catch {
      done = false
    }
  }
  if (!done) done = legacyCopy(prompt.value)
  if (done) {
    toast(t('agents.copied'))
    return
  }
  toast(t('agents.copyFailed'))
  shown.value = true
  requestAnimationFrame(() => box.value?.select())
}

function goBack() {
  router.push({ name: 'dashboard', params: { tab: 'tools' } })
}

const methodClass: Record<string, string> = {
  GET: 'text-muted-foreground',
  POST: 'text-warn',
  PUT: 'text-warn',
  PATCH: 'text-warn',
  DELETE: 'text-destructive',
}
</script>

<template>
  <div class="mx-auto max-w-[1600px] p-6 space-y-6">
    <div class="flex items-center gap-3">
      <Button variant="ghost" size="icon" @click="goBack">
        <ArrowLeft class="h-5 w-5" />
      </Button>
      <div class="flex-1 min-w-0">
        <Breadcrumbs :items="crumbs" />
      </div>
    </div>

    <div class="mx-auto w-full max-w-4xl space-y-6">
      <Card class="space-y-4">
        <p>{{ $t('agents.intro') }}</p>
        <div>
          <h2 class="font-semibold mb-2">{{ $t('agents.howTitle') }}</h2>
          <ol class="list-decimal pl-5 space-y-1 text-muted-foreground">
            <li>{{ $t('agents.how1') }}</li>
            <li>{{ $t('agents.how2') }}</li>
            <li>{{ $t('agents.how3') }}</li>
          </ol>
        </div>
        <p class="text-sm text-muted-foreground">{{ $t('agents.notMcp') }}</p>
        <div class="flex flex-col items-center gap-3 pt-2">
          <Button size="lg" class="w-full sm:w-auto sm:min-w-72" @click="copy">
            <Copy class="h-5 w-5" />{{ $t('agents.copyPrompt') }}
          </Button>
          <p class="text-sm text-muted-foreground">
            {{ $t('agents.baseUrl') }}: <code class="text-foreground">{{ base }}</code>
          </p>
          <button
            type="button"
            class="text-sm text-muted-foreground underline hover:text-foreground cursor-pointer"
            @click="shown = !shown"
          >
            {{ $t('agents.showPrompt') }}
          </button>
        </div>
        <textarea
          v-if="shown"
          ref="box"
          readonly
          :value="prompt"
          class="w-full h-80 rounded-lg border border-border bg-surface-sunken p-3 font-mono text-xs"
        />
      </Card>

      <Card class="space-y-2">
        <h2 class="font-semibold">{{ $t('agents.authTitle') }}</h2>
        <ul class="list-disc pl-5 space-y-1 text-sm text-muted-foreground">
          <li>{{ $t('agents.auth1') }}</li>
          <li>{{ $t('agents.auth2') }}</li>
          <li>{{ $t('agents.auth3') }}</li>
        </ul>
        <pre class="overflow-x-auto rounded-lg bg-surface-sunken p-3 text-xs"><code>curl -u slot:PIN {{ base }}/api/tags</code></pre>
      </Card>

      <Card class="space-y-2">
        <h2 class="font-semibold">{{ $t('agents.unclearTitle') }}</h2>
        <ul class="list-disc pl-5 space-y-1 text-sm text-muted-foreground">
          <li>{{ $t('agents.unclear1') }}</li>
          <li>{{ $t('agents.unclear2') }}</li>
          <li>{{ $t('agents.unclear3') }}</li>
          <li>{{ $t('agents.unclear4') }}</li>
        </ul>
      </Card>

      <section class="space-y-4">
        <div>
          <h2 class="text-lg font-semibold">{{ $t('agents.referenceTitle') }}</h2>
          <p class="text-sm text-muted-foreground">{{ $t('agents.referenceNote') }}</p>
          <p class="text-sm text-muted-foreground mt-1">{{ ERRORS_NOTE }}</p>
        </div>
        <Card v-for="group in API_GROUPS" :key="group.id" class="space-y-3">
          <h3 class="font-semibold">{{ group.title }}</h3>
          <div
            v-for="(e, i) in group.endpoints"
            :key="i"
            class="border-t border-border pt-3 first-of-type:border-t-0 first-of-type:pt-0 space-y-1 text-sm"
          >
            <div class="font-mono break-all">
              <span class="font-semibold mr-2" :class="methodClass[e.method] ?? ''">{{ e.method }}</span>{{ e.path }}
            </div>
            <p v-if="e.params" class="text-muted-foreground"><span class="text-foreground">{{ $t('agents.params') }}:</span> {{ e.params }}</p>
            <p v-if="e.body" class="text-muted-foreground"><span class="text-foreground">{{ $t('agents.body') }}:</span> {{ e.body }}</p>
            <p class="text-muted-foreground break-words"><span class="text-foreground">{{ $t('agents.returns') }}:</span> <code>{{ e.returns }}</code></p>
            <p v-if="e.note" class="text-muted-foreground">{{ e.note }}</p>
          </div>
        </Card>
      </section>
    </div>
  </div>
</template>
