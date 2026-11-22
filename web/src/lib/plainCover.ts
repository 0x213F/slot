// Josh's build: the "plain cover" for an album: a white square with the title centred in black,
// in a clean sans. Made in the browser and uploaded as the album's cover.png.

export const COVER_SIZE = 600
export const COVER_FONT = '"Helvetica Neue", Helvetica, Arial, sans-serif'
const MAX_PX = 64
const MIN_PX = 12

/** The biggest font size (stepping by 2 from 64) whose line fits in 80% of the cover. */
export function fitFontSize(measure: (px: number) => number, size = COVER_SIZE): number {
  let px = MAX_PX
  while (px > MIN_PX && measure(px) > size * 0.8) px -= 2
  return px
}

export function drawPlainCover(ctx: CanvasRenderingContext2D, title: string, size = COVER_SIZE) {
  ctx.fillStyle = '#ffffff'
  ctx.fillRect(0, 0, size, size)
  const px = fitFontSize(p => {
    ctx.font = `${p}px ${COVER_FONT}`
    return ctx.measureText(title).width
  }, size)
  ctx.font = `${px}px ${COVER_FONT}`
  ctx.fillStyle = '#000000'
  ctx.textAlign = 'center'
  ctx.textBaseline = 'middle'
  ctx.fillText(title, size / 2, size / 2)
}

export function plainCover(title: string, size = COVER_SIZE): Promise<Blob> {
  const canvas = document.createElement('canvas')
  canvas.width = size
  canvas.height = size
  const ctx = canvas.getContext('2d')
  if (!ctx) return Promise.reject(new Error('no canvas'))
  drawPlainCover(ctx, title, size)
  return new Promise((resolve, reject) =>
    canvas.toBlob(b => (b ? resolve(b) : reject(new Error('toBlob failed'))), 'image/png'),
  )
}

/** Move the item at `from` to `to`, returning a new list. */
export function moved<T>(list: T[], from: number, to: number): T[] {
  const out = list.slice()
  if (from < 0 || from >= out.length || to < 0 || to >= out.length) return out
  const [item] = out.splice(from, 1)
  out.splice(to, 0, item as T)
  return out
}
