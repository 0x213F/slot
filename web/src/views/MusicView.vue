<script setup lang="ts">
// Josh's build: manage the albums the SP's Music screen plays (MENU > Music on the device).
import { onMounted, onUnmounted, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  albumCoverBlob,
  createAlbum,
  deleteAlbum,
  deleteAlbumCover,
  deleteTrack,
  listAlbums,
  renameAlbum,
  reorderTracks,
  retitleTrack,
  setAlbumCover,
  trackBlob,
  uploadTracks,
  type MusicAlbum,
} from '@/api/client'
import { confirm } from '@/lib/confirm'
import { toast } from '@/lib/toast'
import { formatSize } from '@/lib/format'
import { moved, plainCover } from '@/lib/plainCover'
import Button from '@/components/ui/Button.vue'
import Progress from '@/components/ui/Progress.vue'
import { ArrowDown, ArrowUp, ImagePlus, Pause, Play, Plus, Trash2, Type, Upload } from 'lucide-vue-next'

const { t } = useI18n()

const albums = ref<MusicAlbum[]>([])
const loaded = ref(false)
const busy = ref(false)
const newName = ref('')
const covers = reactive<Record<string, string | null>>({})
const editingAlbum = ref<string | null>(null)
const albumDraft = ref('')
const editingTrack = ref<string | null>(null)
const trackDraft = ref('')
const progress = ref<{ album: string; pct: number } | null>(null)
const dragOver = ref<string | null>(null)
const playing = ref<string | null>(null)
const audio = new Audio()
let audioUrl: string | null = null

function key(album: string, file: string) {
  return `${album}/${file}`
}

async function loadCovers() {
  for (const a of albums.value) {
    const old = covers[a.name]
    if (old) URL.revokeObjectURL(old)
    covers[a.name] = a.coverUrl ? await albumCoverBlob(a.coverUrl) : null
  }
}

async function load() {
  albums.value = await listAlbums()
  loaded.value = true
  await loadCovers()
}

async function run(job: () => Promise<unknown>, done?: string) {
  busy.value = true
  try {
    await job()
    if (done) toast(done)
  } catch (e) {
    toast((e as Error).message || t('music.failed'))
  } finally {
    busy.value = false
    await load().catch(() => {})
  }
}

function addAlbum() {
  const name = newName.value.trim()
  if (!name) return
  newName.value = ''
  run(() => createAlbum(name))
}

function startRename(a: MusicAlbum) {
  editingAlbum.value = a.name
  albumDraft.value = a.name
}

function saveRename(a: MusicAlbum) {
  const name = albumDraft.value.trim()
  editingAlbum.value = null
  if (!name || name === a.name) return
  run(() => renameAlbum(a.name, name))
}

async function removeAlbum(a: MusicAlbum) {
  const ok = await confirm({
    title: t('music.deleteAlbumTitle', { name: a.name }),
    body: t('music.deleteAlbumBody', { n: a.trackCount }),
    confirmLabel: t('music.delete'),
    destructive: true,
  })
  if (ok) run(() => deleteAlbum(a.name))
}

function upload(a: MusicAlbum, list: FileList | File[] | null | undefined) {
  const files = Array.from(list ?? [])
  if (!files.length) return
  progress.value = { album: a.name, pct: 0 }
  busy.value = true
  const job = uploadTracks(a.name, files, pct => { if (progress.value) progress.value.pct = pct })
  job.promise
    .then(r => toast(r.skipped.length ? t('music.addedSkipped', { n: r.added, skipped: r.skipped.join(', ') }) : t('music.added', { n: r.added })))
    .catch(() => toast(t('music.uploadFailed')))
    .finally(() => {
      progress.value = null
      busy.value = false
      load().catch(() => {})
    })
}

function pickedTracks(a: MusicAlbum, event: Event) {
  const el = event.target as HTMLInputElement
  const files = Array.from(el.files ?? [])
  el.value = ''
  upload(a, files)
}

function dropped(a: MusicAlbum, event: DragEvent) {
  dragOver.value = null
  const files = Array.from(event.dataTransfer?.files ?? [])
  const images = files.filter(f => /\.(png|jpe?g)$/i.test(f.name))
  const tracks = files.filter(f => !images.includes(f))
  const image = images[0]
  if (image && !tracks.length) return run(() => setAlbumCover(a.name, image), t('music.coverSet'))
  upload(a, tracks)
}

function pickedCover(a: MusicAlbum, event: Event) {
  const el = event.target as HTMLInputElement
  const file = el.files?.[0]
  el.value = ''
  if (file) run(() => setAlbumCover(a.name, file), t('music.coverSet'))
}

function makePlainCover(a: MusicAlbum) {
  run(async () => setAlbumCover(a.name, await plainCover(a.name)), t('music.coverSet'))
}

async function removeCover(a: MusicAlbum) {
  if (await confirm({ title: t('music.removeCoverTitle'), confirmLabel: t('music.remove'), destructive: true })) {
    run(() => deleteAlbumCover(a.name))
  }
}

function move(a: MusicAlbum, from: number, to: number) {
  const files = moved(a.tracks.map(tr => tr.file), from, to)
  run(() => reorderTracks(a.name, files))
}

function startRetitle(a: MusicAlbum, file: string, title: string) {
  editingTrack.value = key(a.name, file)
  trackDraft.value = title
}

function saveRetitle(a: MusicAlbum, file: string, title: string) {
  const next = trackDraft.value.trim()
  editingTrack.value = null
  if (!next || next === title) return
  run(() => retitleTrack(a.name, file, next))
}

async function removeTrack(a: MusicAlbum, file: string, title: string) {
  if (await confirm({ title: t('music.deleteTrackTitle', { title }), confirmLabel: t('music.delete'), destructive: true })) {
    run(() => deleteTrack(a.name, file))
  }
}

async function listen(a: MusicAlbum, file: string) {
  const k = key(a.name, file)
  if (playing.value === k) {
    audio.pause()
    playing.value = null
    return
  }
  audio.pause()
  if (audioUrl) URL.revokeObjectURL(audioUrl)
  playing.value = k
  try {
    audioUrl = await trackBlob(a.name, file)
    if (playing.value !== k) return
    audio.src = audioUrl
    await audio.play()
  } catch {
    playing.value = null
    toast(t('music.failed'))
  }
}

audio.addEventListener('ended', () => { playing.value = null })

onMounted(() => load().catch(() => { loaded.value = true }))
onUnmounted(() => {
  audio.pause()
  if (audioUrl) URL.revokeObjectURL(audioUrl)
  Object.values(covers).forEach(u => u && URL.revokeObjectURL(u))
})
</script>

<template>
  <div class="mx-auto max-w-[1100px] p-6 space-y-6">
    <div class="flex flex-wrap items-end justify-between gap-4">
      <div>
        <h1 class="text-2xl font-semibold">{{ $t('music.title') }}</h1>
        <p class="text-sm text-muted-foreground">{{ $t('music.subtitle') }}</p>
      </div>
      <form class="flex gap-2" @submit.prevent="addAlbum">
        <input
          v-model="newName"
          :placeholder="$t('music.newAlbum')"
          class="h-10 w-56 rounded-md border border-input bg-background px-3 text-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
        />
        <Button :disabled="busy || !newName.trim()"><Plus class="h-4 w-4" />{{ $t('music.add') }}</Button>
      </form>
    </div>

    <p v-if="loaded && !albums.length" class="rounded-xl border border-dashed border-border p-10 text-center text-muted-foreground">
      {{ $t('music.empty') }}
    </p>

    <section
      v-for="a in albums"
      :key="a.name"
      class="rounded-xl border bg-card p-4 transition-all"
      :class="dragOver === a.name ? 'border-accent ring-2 ring-accent' : 'border-border'"
      @dragover.prevent="dragOver = a.name"
      @dragleave="dragOver = null"
      @drop.prevent="dropped(a, $event)"
    >
      <div class="flex flex-col gap-4 sm:flex-row">
        <div class="shrink-0 space-y-2">
          <div class="grid h-40 w-40 place-items-center overflow-hidden rounded-lg bg-white ring-1 ring-border">
            <img v-if="covers[a.name]" :src="covers[a.name]!" :alt="a.name" class="h-full w-full object-cover" />
            <span v-else class="px-3 text-center text-sm text-black">{{ a.name }}</span>
          </div>
          <div class="flex flex-wrap gap-1">
            <label class="cursor-pointer" :title="$t('music.setCover')">
              <span class="inline-flex h-8 items-center gap-1 rounded-lg border border-border px-2 text-xs hover:bg-muted"><ImagePlus class="h-3.5 w-3.5" />{{ $t('music.cover') }}</span>
              <input type="file" accept="image/png,image/jpeg" class="hidden" @change="pickedCover(a, $event)" />
            </label>
            <Button variant="outline" size="sm" :disabled="busy" :title="$t('music.plainCoverHint')" @click="makePlainCover(a)">
              <Type class="h-3.5 w-3.5" />{{ $t('music.plainCover') }}
            </Button>
            <Button v-if="a.hasCover" variant="ghost" size="sm" :disabled="busy" @click="removeCover(a)">{{ $t('music.remove') }}</Button>
          </div>
        </div>

        <div class="min-w-0 flex-1 space-y-3">
          <div class="flex items-start justify-between gap-3">
            <div class="min-w-0">
              <input
                v-if="editingAlbum === a.name"
                v-model="albumDraft"
                class="h-9 w-full rounded-md border border-input bg-background px-2 text-lg font-semibold focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                autofocus
                @keydown.enter="saveRename(a)"
                @keydown.esc="editingAlbum = null"
                @blur="saveRename(a)"
              />
              <button v-else class="truncate text-left text-lg font-semibold hover:underline" :title="$t('music.renameHint')" @click="startRename(a)">{{ a.name }}</button>
              <p class="text-sm text-muted-foreground">{{ $t('music.trackCount', { n: a.trackCount }) }} · {{ formatSize(a.size) }}</p>
            </div>
            <div class="flex shrink-0 gap-1">
              <label class="cursor-pointer">
                <span class="inline-flex h-8 items-center gap-1.5 rounded-lg bg-accent px-3 text-xs font-medium text-accent-foreground hover:bg-accent-light"><Upload class="h-3.5 w-3.5" />{{ $t('music.addTracks') }}</span>
                <input type="file" multiple accept=".mp3,audio/mpeg" class="hidden" @change="pickedTracks(a, $event)" />
              </label>
              <Button variant="ghost" size="icon" :disabled="busy" :title="$t('music.deleteAlbum')" @click="removeAlbum(a)"><Trash2 class="h-4 w-4" /></Button>
            </div>
          </div>

          <Progress v-if="progress?.album === a.name" :value="progress.pct" />

          <ol v-if="a.tracks.length" class="divide-y divide-border rounded-lg border border-border">
            <li v-for="(tr, i) in a.tracks" :key="tr.file" class="flex items-center gap-2 px-2 py-1.5">
              <button class="grid h-8 w-8 shrink-0 place-items-center rounded-md hover:bg-muted" :title="$t('music.listen')" @click="listen(a, tr.file)">
                <Pause v-if="playing === key(a.name, tr.file)" class="h-4 w-4" />
                <Play v-else class="h-4 w-4" />
              </button>
              <span class="w-6 shrink-0 text-right text-sm tabular-nums text-muted-foreground">{{ i + 1 }}</span>
              <div class="min-w-0 flex-1">
                <input
                  v-if="editingTrack === key(a.name, tr.file)"
                  v-model="trackDraft"
                  class="h-8 w-full rounded-md border border-input bg-background px-2 text-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                  autofocus
                  @keydown.enter="saveRetitle(a, tr.file, tr.title)"
                  @keydown.esc="editingTrack = null"
                  @blur="saveRetitle(a, tr.file, tr.title)"
                />
                <button v-else class="block w-full truncate text-left text-sm hover:underline" :title="$t('music.retitleHint')" @click="startRetitle(a, tr.file, tr.title)">{{ tr.title }}</button>
              </div>
              <span class="hidden shrink-0 text-xs text-muted-foreground sm:inline">{{ formatSize(tr.size) }}</span>
              <Button variant="ghost" size="icon" :disabled="busy || i === 0" :title="$t('music.up')" @click="move(a, i, i - 1)"><ArrowUp class="h-4 w-4" /></Button>
              <Button variant="ghost" size="icon" :disabled="busy || i === a.tracks.length - 1" :title="$t('music.down')" @click="move(a, i, i + 1)"><ArrowDown class="h-4 w-4" /></Button>
              <Button variant="ghost" size="icon" :disabled="busy" :title="$t('music.delete')" @click="removeTrack(a, tr.file, tr.title)"><Trash2 class="h-4 w-4" /></Button>
            </li>
          </ol>
          <p v-else class="rounded-lg border border-dashed border-border p-6 text-center text-sm text-muted-foreground">{{ $t('music.noTracks') }}</p>
        </div>
      </div>
    </section>
  </div>
</template>
